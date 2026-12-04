//! Блокировка рекламы в WebView2 через CDP.
//! Сеть: EasyList + EasyPrivacy (движок adblock-rust) и Fetch-перехват.
//! Косметика: CSS-селекторы из фильтров + ручной набор для Kodik.
//! Плюс автопропуск preroll-рекламы Kodik.

use adblock::lists::{FilterSet, ParseOptions};
use adblock::request::Request;
use adblock::Engine;
use futures_util::stream::SplitSink;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::sync::watch;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};

type WsSink = SplitSink<WebSocketStream<MaybeTlsStream<TcpStream>>, Message>;

static STATE: AtomicBool = AtomicBool::new(true);
static WATCH_TX: OnceLock<watch::Sender<bool>> = OnceLock::new();

pub fn set_enabled(v: bool) {
    STATE.store(v, Ordering::Relaxed);
    if let Some(tx) = WATCH_TX.get() {
        let _ = tx.send(v);
    }
}

const DEBUG_PORT: u16 = 9222;

/// Домены-заглушки: работают даже если движок ещё не загрузился.
const BLOCKED_URLS: &[&str] = &[
    "*://*.doubleclick.net/*",
    "*://*.googlesyndication.com/*",
    "*://*.googleadservices.com/*",
    "*://adservice.google.com/*",
    "*://*.adfox.ru/*",
    "*://*.adriver.ru/*",
    "*://an.yandex.ru/*",
    "*://*.betweendigital.com/*",
    "*://*.adsco.re/*",
    "*://*.propellerads.com/*",
    "*://*.luckyads.pro/*",
    "*://*.clickadu.com/*",
    "*://*.hilltopads.net/*",
    "*://*.trafficjunky.net/*",
    "*://*/adv/*",
    "*://*/ads/*",
    "*://*/adservice/*",
];

const HIDE_CSS: &str = "ins.adsbygoogle,[id^='adfox'],[id^='yandex_rtb'],[id^='google_ads'],[id^='google_ads_frame'],[class*='adsbygoogle'],[class*='player-sponsor'],[class*='sponsor-box'],[class*='sponsor-link'],[class*='sponsor__'],[class*='advert'],[class*='ad-banner'],[class*='ad-banner-container'],iframe[src*='doubleclick'],iframe[src*='googlesyndication'],iframe[src*='adservice'],iframe[src*='an.yandex'],iframe[src*='adfox'],iframe[src*='adsco.re']{display:none!important}";

const CLEANUP_JS: &str =
    "(function(){try{for(var id of ['anix-adblock','anix-ab']){var s=document.getElementById(id);if(s)s.remove();}}catch(e){}})();";

const SKIP_JS: &str = r#"(function(){
try{
  var re = /пропустить|пропуск|skip|продолжить просмотр/i;
  var els = document.querySelectorAll('button, a, div[role="button"], div[class*="skip"], span[class*="skip"]');
  for (var i = 0; i < els.length; i++) {
    var el = els[i];
    var txt = ((el.textContent || '') + ' ' + (el.getAttribute('aria-label') || '')).trim();
    if (txt.length > 0 && txt.length < 40 && re.test(txt)) {
      var r = el.getBoundingClientRect();
      if (r.width > 4 && r.height > 4) {
        try { el.click(); } catch (e) {}
        try {
          var ev = document.createEvent('MouseEvents');
          ev.initEvent('click', true, true);
          el.dispatchEvent(ev);
        } catch (e) {}
      }
    }
  }
}catch(e){}
})();"#;

fn build_engine() -> Engine {
    let mut set = FilterSet::new(false);
    set.add_filter_list(
        include_str!("../assets/adblock/easylist.txt").to_string(),
        ParseOptions::default(),
    );
    set.add_filter_list(
        include_str!("../assets/adblock/easyprivacy.txt").to_string(),
        ParseOptions::default(),
    );
    Engine::new_with_filter_set(set)
}

fn injection_script() -> String {
    let css = serde_json::to_string(HIDE_CSS).unwrap_or_else(|_| "\"\"".into());
    format!(
        "(function(){{try{{if(document.getElementById('anix-adblock'))return;var s=document.createElement('style');s.id='anix-adblock';s.textContent={css};(document.head||document.documentElement).appendChild(s);}}catch(e){{}}}})();"
    )
}

/// CSS-правила домена из EasyList/EasyPrivacy для конкретного фрейма.
fn cosmetic_script(engine: &Engine, url: &str) -> Option<String> {
    if !url.starts_with("http") {
        return None;
    }
    let res = engine.url_cosmetic_resources(url);
    let mut css = String::new();
    for sel in res.hide_selectors {
        css.push_str(&sel);
        css.push_str("{display:none!important}");
    }
    if css.is_empty() {
        return None;
    }
    let css = serde_json::to_string(&css).ok()?;
    Some(format!(
        "(function(){{try{{var st=document.getElementById('anix-ab');if(!st){{st=document.createElement('style');st.id='anix-ab';(document.head||document.documentElement).appendChild(st);}}st.textContent+={css};}}catch(e){{}}}})();"
    ))
}

fn adb_type(cdp: &str) -> &'static str {
    match cdp {
        "Document" => "document",
        "Stylesheet" => "stylesheet",
        "Image" => "image",
        "Font" => "font",
        "Script" => "script",
        "Media" => "media",
        "XHR" => "xhr",
        "Fetch" => "fetch",
        "WebSocket" => "websocket",
        "Ping" => "ping",
        _ => "other",
    }
}

fn should_block(engine: &Engine, url: &str, source: &str, rtype: &str) -> bool {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return false;
    }
    match Request::new(url, source, rtype, "GET") {
        Ok(req) => engine.check_network_request(&req).should_block(),
        Err(_) => false,
    }
}

fn is_our_target(url: &str) -> bool {
    let u = url.to_ascii_lowercase();
    u.contains("1420") || u.contains("tauri") || u.contains("anix")
}

pub fn init_env() {
    let cur = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").unwrap_or_default();
    if !cur.contains("remote-debugging-port") {
        let arg = format!("{} --remote-debugging-port={DEBUG_PORT}", cur.trim());
        // SAFETY: вызывается один раз в run(), до создания WebView2-окружения
        unsafe {
            std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", arg.trim());
        }
    }
}

async fn send_cdp(sink: &mut WsSink, id: u64, method: &str, params: Value) -> Result<(), String> {
    send_cdp_to(sink, id, None, method, params).await
}

async fn send_cdp_to(
    sink: &mut WsSink,
    id: u64,
    session: Option<&str>,
    method: &str,
    params: Value,
) -> Result<(), String> {
    let mut msg = json!({ "id": id, "method": method, "params": params });
    if let Some(sid) = session {
        msg["sessionId"] = Value::String(sid.to_string());
    }
    SinkExt::send(sink, Message::text(msg.to_string()))
        .await
        .map_err(|e| e.to_string())
}

fn fetch_patterns() -> Value {
    json!({
        "patterns": [
            { "urlPattern": "*", "resourceType": "Document", "requestStage": "Request" },
            { "urlPattern": "*", "resourceType": "Stylesheet", "requestStage": "Request" },
            { "urlPattern": "*", "resourceType": "Script", "requestStage": "Request" },
            { "urlPattern": "*", "resourceType": "Image", "requestStage": "Request" },
            { "urlPattern": "*", "resourceType": "Font", "requestStage": "Request" },
            { "urlPattern": "*", "resourceType": "Other", "requestStage": "Request" }
        ]
    })
}

async fn run_session(
    http: &reqwest::Client,
    engine: &Engine,
    script: &str,
    mut rx: watch::Receiver<bool>,
) -> Result<(), String> {
    let url = format!("http://127.0.0.1:{DEBUG_PORT}/json/list");
    let resp = http
        .get(&url)
        .timeout(Duration::from_secs(2))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let list: Vec<Value> = resp.json().await.map_err(|e| e.to_string())?;

    let target = list
        .iter()
        .find(|t| {
            t.get("type").and_then(|v| v.as_str()) == Some("page")
                && t.get("url")
                    .and_then(|v| v.as_str())
                    .map(is_our_target)
                    .unwrap_or(false)
                && t.get("webSocketDebuggerUrl").is_some()
        })
        .ok_or("no matching target")?;

    let page_url = target["url"].as_str().unwrap_or("").to_string();
    let ws_url = target["webSocketDebuggerUrl"]
        .as_str()
        .ok_or("no ws url")?
        .to_string();

    let (ws, _resp) = connect_async(&ws_url).await.map_err(|e| e.to_string())?;
    let (mut sink, mut stream) = ws.split();
    let mut id = 0u64;

    for (method, params) in [
        ("Page.enable", json!({})),
        ("Runtime.enable", json!({})),
        ("Network.enable", json!({})),
        ("Network.setBlockedURLs", json!({ "urls": BLOCKED_URLS })),
        ("Fetch.enable", fetch_patterns()),
        (
            "Target.setAutoAttach",
            json!({ "autoAttach": true, "waitForDebuggerOnStart": false, "flatten": true }),
        ),
        (
            "Page.addScriptToEvaluateOnNewDocument",
            json!({ "source": script }),
        ),
    ] {
        id += 1;
        send_cdp(&mut sink, id, method, params).await?;
    }
    let script_id = {
        let mut got = String::new();
        for _ in 0..10 {
            let msg = StreamExt::next(&mut stream).await.ok_or("closed")?;
            if let Ok(Message::Text(t)) = msg {
                if let Ok(v) = serde_json::from_str::<Value>(t.as_str()) {
                    if v.get("id").and_then(|x| x.as_u64()) == Some(id) {
                        got = v
                            .pointer("/result/identifier")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string();
                        break;
                    }
                }
            }
        }
        got
    };
    id += 1;
    send_cdp(
        &mut sink,
        id,
        "Runtime.evaluate",
        json!({ "expression": script, "silent": true }),
    )
    .await?;

    let mut frames: HashMap<String, String> = HashMap::new();
    let mut contexts: Vec<(i64, String, String)> = Vec::new();
    let mut sessions: HashMap<String, String> = HashMap::new();
    let mut tick = tokio::time::interval(Duration::from_secs(2));
    rx.borrow_and_update();

    loop {
        tokio::select! {
            maybe = StreamExt::next(&mut stream) => {
                let Some(Ok(Message::Text(t))) = maybe else { break };
                let Ok(v) = serde_json::from_str::<Value>(t.as_str()) else { continue };
                let Some(method) = v.get("method").and_then(|x| x.as_str()) else { continue };
                match method {
                    "Fetch.requestPaused" => {
                        let sid = v.get("sessionId").and_then(|x| x.as_str());
                        let p = &v["params"];
                        let rid = p.get("requestId").and_then(|x| x.as_str()).unwrap_or("");
                        let req_url = p.pointer("/request/url").and_then(|x| x.as_str()).unwrap_or("");
                        let frame_id = p.get("frameId").and_then(|x| x.as_str()).unwrap_or("");
                        let rtype = p.get("resourceType").and_then(|x| x.as_str()).unwrap_or("Other");
                        let source = frames.get(frame_id).map(|s| s.as_str()).unwrap_or(page_url.as_str());
                        let block = should_block(engine, req_url, source, adb_type(rtype));
                        id += 1;
                        let _ = if block {
                            send_cdp_to(&mut sink, id, sid, "Fetch.failRequest", json!({
                                "requestId": rid,
                                "errorReason": "BlockedByClient"
                            })).await
                        } else {
                            send_cdp_to(&mut sink, id, sid, "Fetch.continueRequest", json!({
                                "requestId": rid
                            })).await
                        };
                    }
                    "Target.attachedToTarget" => {
                        let sid = v.pointer("/params/sessionId").and_then(|x| x.as_str()).unwrap_or("");
                        let ttype = v.pointer("/params/targetInfo/type").and_then(|x| x.as_str()).unwrap_or("");
                        let turl = v.pointer("/params/targetInfo/url").and_then(|x| x.as_str()).unwrap_or("");
                        if sid.is_empty() || !(ttype == "iframe" || turl.contains("kodik")) {
                            continue;
                        }
                        sessions.insert(sid.to_string(), turl.to_string());
                        for (method, params) in [
                            ("Runtime.enable", json!({})),
                            ("Page.enable", json!({})),
                            ("Target.setAutoAttach", json!({ "autoAttach": true, "waitForDebuggerOnStart": false, "flatten": true })),
                            ("Fetch.enable", fetch_patterns()),
                            ("Runtime.evaluate", json!({
                                "expression": format!("{script}\n{SKIP_JS}"),
                                "silent": true
                            })),
                        ] {
                            id += 1;
                            let _ = send_cdp_to(&mut sink, id, Some(sid), method, params).await;
                        }
                    }
                    "Target.detachedFromTarget" => {
                        if let Some(sid) = v.pointer("/params/sessionId").and_then(|x| x.as_str()) {
                            sessions.remove(sid);
                        }
                    }
                    "Page.frameNavigated" => {
                        let f = &v["params"]["frame"];
                        if let (Some(fid), Some(furl)) = (
                            f.get("id").and_then(|x| x.as_str()),
                            f.get("url").and_then(|x| x.as_str()),
                        ) {
                            frames.insert(fid.to_string(), furl.to_string());
                            if let Some(js) = cosmetic_script(engine, furl) {
                                for (cid, cfid, _) in contexts.iter().filter(|(_, cfid, _)| cfid == fid) {
                                    id += 1;
                                    let _ = send_cdp(&mut sink, id, "Runtime.evaluate", json!({
                                        "contextId": cid,
                                        "expression": js,
                                        "silent": true
                                    })).await;
                                }
                            }
                        }
                    }
                    "Page.frameDetached" => {
                        if let Some(fid) = v.pointer("/params/frameId").and_then(|x| x.as_str()) {
                            frames.remove(fid);
                        }
                    }
                    "Runtime.executionContextCreated" => {
                        let ctx = &v["params"]["context"];
                        let cid = ctx.get("id").and_then(|x| x.as_i64()).unwrap_or(0);
                        let origin = ctx.get("origin").and_then(|x| x.as_str()).unwrap_or("");
                        let fid = ctx.pointer("/auxData/frameId").and_then(|x| x.as_str()).unwrap_or("");
                        if cid == 0 || origin.is_empty() { continue; }
                        contexts.push((cid, fid.to_string(), origin.to_string()));
                        let furl = frames.get(fid).map(|s| s.as_str()).unwrap_or(origin);
                        if let Some(js) = cosmetic_script(engine, furl) {
                            id += 1;
                            let _ = send_cdp(&mut sink, id, "Runtime.evaluate", json!({
                                "contextId": cid,
                                "expression": js,
                                "silent": true
                            })).await;
                        }
                    }
                    "Runtime.executionContextDestroyed" => {
                        if let Some(cid) = v.pointer("/params/executionContextId").and_then(|x| x.as_i64()) {
                            contexts.retain(|(c, _, _)| *c != cid);
                        }
                    }
                    "Runtime.executionContextsCleared" => contexts.clear(),
                    _ => {}
                }
            }
            _ = tick.tick() => {
                for (cid, _, origin) in &contexts {
                    if !origin.contains("kodik") { continue; }
                    id += 1;
                    let _ = send_cdp(&mut sink, id, "Runtime.evaluate", json!({
                        "contextId": cid,
                        "expression": SKIP_JS,
                        "silent": true
                    })).await;
                }
                for sid in sessions.keys() {
                    id += 1;
                    let _ = send_cdp_to(&mut sink, id, Some(sid), "Runtime.evaluate", json!({
                        "expression": format!("{script}\n{SKIP_JS}"),
                        "silent": true
                    })).await;
                }
            }
            changed = rx.changed() => {
                if changed.is_err() || !*rx.borrow() {
                    id += 1;
                    let _ = send_cdp(&mut sink, id, "Page.removeScriptToEvaluateOnNewDocument", json!({
                        "identifier": script_id
                    })).await;
                    id += 1;
                    let _ = send_cdp(&mut sink, id, "Fetch.disable", json!({})).await;
                    id += 1;
                    let _ = send_cdp(&mut sink, id, "Runtime.evaluate", json!({
                        "expression": CLEANUP_JS,
                        "silent": true
                    })).await;
                    let _ = SinkExt::close(&mut sink).await;
                    return Ok(());
                }
            }
        }
    }
    Ok(())
}

pub fn attach_loop() {
    let _ = std::thread::Builder::new()
        .name("adblock".into())
        .spawn(move || {
            let engine = build_engine();
            let rt = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(_) => return,
            };
            rt.block_on(async move {
                let (tx, mut rx) = watch::channel(STATE.load(Ordering::Relaxed));
                let _ = WATCH_TX.set(tx);
                let http = reqwest::Client::new();
                let script = injection_script();

                loop {
                    if *rx.borrow_and_update() {
                        let _ = run_session(&http, &engine, &script, rx.clone()).await;
                    }
                    tokio::time::sleep(Duration::from_millis(800)).await;
                }
            });
        });
}
