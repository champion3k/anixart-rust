//! Ad blocking for the player webview via Chrome DevTools Protocol (WebView2).
//! 1) blocks known ad/tracker domains at network level;
//! 2) injects CSS hiding ad nodes into every frame (main + iframes like Kodik);
//! 3) inside Kodik frames auto-clicks the "РџСЂРѕРїСѓСЃС‚РёС‚СЊ/Skip" button of in-stream
//!    preroll ads every 2 seconds (the ad video itself is served by Kodik's CDN,
//!    so URL blocking cannot stop it вЂ” clicking skip does).
//! Toggle at runtime via `set_enabled` (watch channel). Windows-only (WebView2).

use futures_util::stream::SplitSink;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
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

/// Network-level URL patterns (CDP Network.setBlockedURLs, wildcard syntax).
const BLOCKED_URLS: &[&str] = &[
    "*://*.doubleclick.net/*",
    "*://*.googlesyndication.com/*",
    "*://*.googleadservices.com/*",
    "*://adservice.google.com/*",
    "*://*.adfox.ru/*",
    "*://*.adriver.ru/*",
    "*://an.yandex.ru/*",
    "*://mc.yandex.ru/*",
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

/// DOM nodes to hide in every frame (includes Kodik sponsor overlays).
const HIDE_CSS: &str = "ins.adsbygoogle,[id^='adfox'],[id^='yandex_rtb'],[id^='google_ads'],[id^='google_ads_frame'],[class*='adsbygoogle'],[class*='player-sponsor'],[class*='sponsor-box'],[class*='sponsor-link'],[class*='sponsor__'],[class*='advert'],[class*='ad-banner'],[class*='ad-banner-container'],iframe[src*='doubleclick'],iframe[src*='googlesyndication'],iframe[src*='adservice'],iframe[src*='an.yandex'],iframe[src*='adfox'],iframe[src*='adsco.re']{display:none!important}";

const CLEANUP_JS: &str =
    "(function(){try{var s=document.getElementById('anix-adblock');if(s)s.remove();}catch(e){}})();";

/// РђРІС‚РѕРїСЂРѕРїСѓСЃРє РїСЂРµСЂРѕР»Р»РѕРІ Kodik: Р¶РјС‘С‚ Р°РєС‚РёРІРЅСѓСЋ РєРЅРѕРїРєСѓ В«РџСЂРѕРїСѓСЃС‚РёС‚СЊВ».
const SKIP_JS: &str = r#"(function(){
try{
  var re = /РїСЂРѕРїСѓСЃС‚РёС‚СЊ|skip/i;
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

fn injection_script() -> String {
    let css = serde_json::to_string(HIDE_CSS).unwrap_or_else(|_| "\"\"".into());
    format!(
        "(function(){{try{{if(document.getElementById('anix-adblock'))return;var s=document.createElement('style');s.id='anix-adblock';s.textContent={css};(document.head||document.documentElement).appendChild(s);}}catch(e){{}}}})();"
    )
}

fn is_our_target(url: &str) -> bool {
    let u = url.to_ascii_lowercase();
    // dev: http://localhost:1420 ; release: http://tauri.localhost (Windows)
    u.contains("1420") || u.contains("tauri") || u.contains("anix")
}

pub fn init_env() {
    // WebView2 reads this env var when creating its environment; must run before window creation.
    let cur = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").unwrap_or_default();
    if !cur.contains("remote-debugging-port") {
        let arg = format!("{} --remote-debugging-port={DEBUG_PORT}", cur.trim());
        // SAFETY: РІС‹Р·С‹РІР°РµС‚СЃСЏ РѕРґРёРЅ СЂР°Р· РІ РЅР°С‡Р°Р»Рµ run(), РґРѕ СЃРѕР·РґР°РЅРёСЏ РїРѕС‚РѕРєРѕРІ
        unsafe {
            std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", arg.trim());
        }
    }
}

async fn send_cdp(
    sink: &mut WsSink,
    id: u64,
    method: &str,
    params: Value,
) -> Result<(), String> {
    let msg = json!({ "id": id, "method": method, "params": params });
    SinkExt::send(sink, Message::text(msg.to_string()))
        .await
        .map_err(|e| e.to_string())
}

/// Р–РёРІР°СЏ СЃРµСЃСЃРёСЏ: С‡РёС‚Р°РµС‚ СЃРѕР±С‹С‚РёСЏ, СЂР°Р· РІ 2СЃ Р¶РјС‘С‚ В«РџСЂРѕРїСѓСЃС‚РёС‚СЊВ» РІ Kodik-С„СЂРµР№РјР°С….
/// Р—Р°РІРµСЂС€Р°РµС‚СЃСЏ РїСЂРё Р·Р°РєСЂС‹С‚РёРё СЃРѕРµРґРёРЅРµРЅРёСЏ РёР»Рё РІС‹РєР»СЋС‡РµРЅРёРё Р±Р»РѕРєРёСЂРѕРІС‰РёРєР°.
async fn run_session(
    http: &reqwest::Client,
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

    let ws_url = target["webSocketDebuggerUrl"]
        .as_str()
        .ok_or("no ws url")?
        .to_string();

    let (ws, _resp) = connect_async(&ws_url).await.map_err(|e| e.to_string())?;
    let (mut sink, mut stream) = ws.split();

    let mut id = 0u64;

    id += 1;
    send_cdp(&mut sink, id, "Page.enable", json!({})).await?;
    id += 1;
    send_cdp(&mut sink, id, "Runtime.enable", json!({})).await?;
    id += 1;
    send_cdp(&mut sink, id, "Network.enable", json!({})).await?;
    id += 1;
    send_cdp(
        &mut sink,
        id,
        "Network.setBlockedURLs",
        json!({ "urls": BLOCKED_URLS }),
    )
    .await?;
    id += 1;
    send_cdp(
        &mut sink,
        id,
        "Page.addScriptToEvaluateOnNewDocument",
        json!({ "source": script }),
    )
    .await?;
    let script_id = {
        // РѕС‚РІРµС‚ РЅР° РїРѕСЃР»РµРґРЅРёР№ addScript
        let mut got = String::new();
        for _ in 0..8 {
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

    // execution contexts (id, origin); РёРЅС‚РµСЂРµСЃСѓСЋС‚ С‚РѕР»СЊРєРѕ Kodik
    let mut contexts: Vec<(i64, String)> = Vec::new();
    let mut tick = tokio::time::interval(Duration::from_secs(2));
    rx.borrow_and_update();

    loop {
        tokio::select! {
            maybe = StreamExt::next(&mut stream) => {
                match maybe {
                    None => break,
                    Some(Err(_)) => break,
                    Some(Ok(Message::Close(_))) => break,
                    Some(Ok(Message::Text(t))) => {
                        if let Ok(v) = serde_json::from_str::<Value>(t.as_str()) {
                            if let Some(method) = v.get("method").and_then(|x| x.as_str()) {
                                match method {
                                    "Runtime.executionContextCreated" => {
                                        let ctx = &v["params"]["context"];
                                        if let (Some(cid), Some(origin)) = (
                                            ctx.get("id").and_then(|x| x.as_i64()),
                                            ctx.get("origin").and_then(|x| x.as_str()),
                                        ) {
                                            if origin.contains("kodik") {
                                                if !contexts.iter().any(|(c, _)| *c == cid) {
                                                    contexts.push((cid, origin.to_string()));
                                                }
                                            }
                                        }
                                    }
                                    "Runtime.executionContextDestroyed" => {
                                        if let Some(cid) = v.pointer("/params/executionContextId").and_then(|x| x.as_i64()) {
                                            contexts.retain(|(c, _)| *c != cid);
                                        }
                                    }
                                    "Runtime.executionContextsCleared" => {
                                        contexts.clear();
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                    Some(Ok(_)) => {}
                }
            }
            _ = tick.tick() => {
                let targets: Vec<i64> = contexts.iter().map(|(c, _)| *c).collect();
                for ctx in targets {
                    id += 1;
                    let _ = send_cdp(
                        &mut sink,
                        id,
                        "Runtime.evaluate",
                        json!({ "contextId": ctx, "expression": SKIP_JS, "silent": true }),
                    )
                    .await;
                }
            }
            changed = rx.changed() => {
                if changed.is_err() || !*rx.borrow() {
                    // РІС‹РєР»СЋС‡РµРЅРёРµ: СЃРЅСЏС‚СЊ РїСЂР°РІРёР»Р° Рё СЃС‚РёР»СЊ, Р·Р°РєСЂС‹С‚СЊ СЃРµСЃСЃРёСЋ
                    id += 1;
                    let _ = send_cdp(
                        &mut sink,
                        id,
                        "Page.removeScriptToEvaluateOnNewDocument",
                        json!({ "identifier": script_id }),
                    )
                    .await;
                    id += 1;
                    let _ = send_cdp(
                        &mut sink,
                        id,
                        "Runtime.evaluate",
                        json!({ "expression": CLEANUP_JS, "silent": true }),
                    )
                    .await;
                    let _ = SinkExt::close(&mut sink).await;
                    return Ok(());
                }
            }
        }
    }
    Ok(())
}

pub async fn attach_loop() {
    let (tx, mut rx) = watch::channel(STATE.load(Ordering::Relaxed));
    let _ = WATCH_TX.set(tx);
    let http = reqwest::Client::new();
    let script = injection_script();

    loop {
        if *rx.borrow_and_update() {
            let _ = run_session(&http, &script, rx.clone()).await;
        }
        tokio::time::sleep(Duration::from_millis(800)).await;
    }
}
