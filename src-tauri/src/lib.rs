mod anixart;
#[cfg(target_os = "windows")]
mod adblock;
mod aniboom;
mod discord;
mod downloads;
mod external;
mod kodik;
mod proxy;
mod shiki;
mod vpn;

use anixart::{Client, DayRail, Home, Release};
use external::{api_external_open, api_external_players};
use futures::future::join_all;
use futures::StreamExt;
use serde_json::{json, Map, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::Manager;

#[tauri::command]
async fn api_uhd_list(state: tauri::State<'_, AppState>) -> Result<Vec<Value>, String> {
    // 4K-рейл: тайтлы, у которых есть поток AniBoom в нашем плеере (Anime4K -> 2160p)
    let mut pool: Vec<Release> = Vec::new();
    for (p, sort) in [(1, 3i64), (1, 0i64), (2, 3i64), (2, 0i64), (3, 3i64), (3, 0i64), (4, 3i64), (4, 0i64)] {
        let body = json!({ "sort": sort });
        pool.extend(state.client.filter(p, body).await.unwrap_or_default());
    }
    let mut seen = std::collections::HashSet::new();
    pool.retain(|r| seen.insert(r.id));
    pool.truncate(120);

    let idx = crate::aniboom::ensure_index(22).await;
    let mut pairs: Vec<(Release, String)> = pool
        .into_iter()
        .filter_map(|r| {
            let ru = r.title_ru.as_deref().unwrap_or("");
            let orig = r.title_original.as_deref().unwrap_or("");
            let slug = crate::aniboom::index_match(&idx, ru)
                .or_else(|| crate::aniboom::index_match(&idx, orig))?;
            let id = crate::aniboom::slug_id(slug)?.to_string();
            Some((r, id))
        })
        .collect();
    let ids: Vec<String> = pairs.iter().map(|p| p.1.clone()).collect();
    let ok = crate::aniboom::verify_ids(ids).await;
    pairs.retain(|(r, id)| {
        let good = ok.contains(id);
        if good {
            crate::aniboom::map_insert(r.id, id);
        }
        good
    });

    let mut out: Vec<Value> = pairs
        .into_iter()
        .take(30)
        .map(|(r, _)| {
            json!({
                "id": r.id,
                "title": r.title_ru.clone().unwrap_or_default(),
                "image": r.image.clone(),
                "grade": r.grade,
                "year": r.year.clone(),
                "qualities": "AniBoom",
                "uhd": true,
            })
        })
        .collect();
    out.truncate(30);
    Ok(out)
}
#[tauri::command]
fn api_aniboom_by_release(release_id: i64) -> Option<String> {
    crate::aniboom::map_get(release_id)
}

#[tauri::command]
async fn api_aniboom_probe(id: String) -> Result<Value, String> {
    match crate::aniboom::has_aniboom(&id).await {
        Ok(v) => Ok(json!({ "ok": v })),
        Err(e) => Ok(json!({ "err": e })),
    }
}

#[tauri::command]
async fn api_uhd_more(state: tauri::State<'_, AppState>, page: i64) -> Result<Vec<Value>, String> {
    let body = json!({ "sort": 0 });
    let rels = state.client.filter(page, body).await.map_err(|e| e.to_string())?;
    let idx = crate::aniboom::load_index();
    let mut pairs: Vec<(Release, String)> = rels
        .into_iter()
        .filter_map(|r| {
            let ru = r.title_ru.as_deref().unwrap_or("");
            let orig = r.title_original.as_deref().unwrap_or("");
            let slug = crate::aniboom::index_match(&idx, ru)
                .or_else(|| crate::aniboom::index_match(&idx, orig))?;
            let id = crate::aniboom::slug_id(slug)?.to_string();
            Some((r, id))
        })
        .collect();
    let ids: Vec<String> = pairs.iter().map(|p| p.1.clone()).collect();
    let ok = crate::aniboom::verify_ids(ids).await;
    pairs.retain(|(r, id)| {
        let good = ok.contains(id);
        if good {
            crate::aniboom::map_insert(r.id, id);
        }
        good
    });
    let out: Vec<Value> = pairs
        .into_iter()
        .map(|(r, _)| {
            json!({
                "id": r.id,
                "title": r.title_ru.clone().unwrap_or_default(),
                "image": r.image.clone(),
                "grade": r.grade,
                "year": r.year.clone(),
                "qualities": "AniBoom",
                "uhd": true,
            })
        })
        .collect();
    Ok(out)
}

pub struct AppState {
    pub client: Client,
    pub dl: std::sync::Arc<downloads::Downloads>,
    pub xray: std::sync::Mutex<Option<std::process::Child>>,
}

impl AppState {
    pub fn client_clone(&self) -> Client {
        self.client.shared()
    }
}

#[derive(Clone)]
pub struct Client2(pub Client);

#[tauri::command]
async fn api_home(state: tauri::State<'_, AppState>) -> Result<Home, String> {
    state.client.home().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn api_release(state: tauri::State<'_, AppState>, id: i64) -> Result<Release, String> {
    state.client.release(id).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn api_random(state: tauri::State<'_, AppState>) -> Result<Release, String> {
    state.client.random_release().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn api_filter(
    state: tauri::State<'_, AppState>,
    page: i64,
    status_id: Option<i64>,
    category_id: Option<i64>,
    sort: Option<i64>,
    genres: Option<Vec<String>>,
    start_year: Option<i64>,
    end_year: Option<i64>,
) -> Result<Vec<Release>, String> {
    let mut body = Map::new();
    if let Some(v) = status_id {
        body.insert("status_id".into(), json!(v));
    }
    if let Some(v) = category_id {
        body.insert("category_id".into(), json!(v));
    }
    if let Some(v) = sort {
        body.insert("sort".into(), json!(v));
    }
    if let Some(v) = genres {
        if !v.is_empty() {
            body.insert("genres".into(), json!(v));
        }
    }
    if let Some(v) = start_year {
        body.insert("start_year".into(), json!(v));
    }
    if let Some(v) = end_year {
        body.insert("end_year".into(), json!(v));
    }
    state
        .client
        .filter(page, Value::Object(body))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn api_schedule(state: tauri::State<'_, AppState>) -> Result<Vec<DayRail>, String> {
    state.client.schedule().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn api_episode_types(
    state: tauri::State<'_, AppState>,
    release_id: i64,
) -> Result<Vec<anixart::EpisodeType>, String> {
    state
        .client
        .episode_types(release_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn api_episode_sources(
    state: tauri::State<'_, AppState>,
    release_id: i64,
    type_id: i64,
) -> Result<Vec<anixart::EpisodeSource>, String> {
    state
        .client
        .episode_sources(release_id, type_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn api_episodes(
    state: tauri::State<'_, AppState>,
    release_id: i64,
    type_id: i64,
    source_id: i64,
) -> Result<Vec<anixart::Episode>, String> {
    state
        .client
        .episodes(release_id, type_id, source_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn api_banner(state: tauri::State<'_, AppState>, genre: String) -> Result<anixart::Banner, String> {
    state.client.banner(&genre).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn api_oauth_sign_in(
    state: tauri::State<'_, AppState>,
    provider: String,
    token: String,
) -> Result<Value, String> {
    let (path, field) = match provider.as_str() {
        "vk" => ("/auth/vk", "vkAccessToken"),
        "google" => ("/auth/google", "googleIdToken"),
        "telegram" => ("/auth/telegram", "telegramIdToken"),
        "yandex" => ("/auth/yandex", "yandexAccessToken"),
        _ => return Err("неизвестный провайдер".into()),
    };
    let v = state
        .client
        .call_form(path, vec![(field.to_string(), token)])
        .await
        .map_err(|e| e.to_string())?;
    let code = v.get("code").and_then(|x| x.as_i64()).unwrap_or(-1);
    if code == 0 {
        if let Some(tok) = v.pointer("/profileToken/token").and_then(|x| x.as_str()) {
            state.client.set_token(Some(tok.to_string()));
        }
    }
    Ok(v)
}

/* ── VK OAuth ── */

#[tauri::command]
fn api_oauth_vk(app: tauri::AppHandle) -> Result<(), String> {
    use tauri::Emitter;
    let url = "https://oauth.vk.com/authorize?client_id=54941247&display=page&redirect_uri=https%3A%2F%2Foauth.vk.com%2Fblank.html&scope=email&response_type=token&v=5.131&revoke=1";
    let app2 = app.clone();
    tauri::WebviewWindowBuilder::new(
        &app,
        "vk-oauth",
        tauri::WebviewUrl::External(url.parse().map_err(|e| format!("{e:?}"))?),
    )
    .title("VK — вход в Anix")
    .inner_size(560.0, 720.0)
    .on_navigation(move |u| {
        if u.host_str() == Some("oauth.vk.com") && u.path() == "/blank.html" {
            let frag = u.fragment().unwrap_or("");
            let params: std::collections::HashMap<String, String> =
                url::form_urlencoded::parse(frag.as_bytes()).into_owned().collect();
            if let Some(tok) = params.get("access_token") {
                let _ = app2.emit("oauth-vk", tok.clone());
            }
            if let Some(w) = app2.get_webview_window("vk-oauth") {
                let _ = w.close();
            }
            return false;
        }
        true
    })
    .build()
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn api_sign_in(
    state: tauri::State<'_, AppState>,
    login: String,
    password: String,
) -> Result<Value, String> {
    let v = state
        .client
        .sign_in(&login, &password)
        .await
        .map_err(|e| e.to_string())?;
    let code = v.get("code").and_then(|x| x.as_i64()).unwrap_or(-1);
    if code == 0 {
        if let Some(tok) = v.pointer("/profileToken/token").and_then(|x| x.as_str()) {
            state.client.set_token(Some(tok.to_string()));
        }
    }
    Ok(v)
}

#[tauri::command]
async fn api_sign_out(state: tauri::State<'_, AppState>) -> Result<(), String> {
    state.client.set_token(None);
    Ok(())
}

#[tauri::command]
async fn api_raw_get(state: tauri::State<'_, AppState>, path: String) -> Result<Value, String> {
    let p = path.trim_start_matches('/').to_string();
    if p.contains("..") {
        return Err("bad path".into());
    }
    let allowed = p.starts_with("profile/")
        || p.starts_with("search/profileCollections/")
        || p.starts_with("release/")
        || p.starts_with("episode/")
        || p.starts_with("collection/")
        || p.starts_with("discover/")
        || p.starts_with("history/")
        || p.starts_with("favorite/")
        || p.starts_with("notification/")
        || p.starts_with("feed/")
        || p.starts_with("channel/mute/")
        || p.starts_with("profile/health/")
        || p.starts_with("profile/blocklist/")
        || p.starts_with("profile/deletion/");
    if !allowed {
        return Err("запрещённый путь".into());
    }
    state
        .client
        .call(reqwest::Method::GET, &format!("/{p}"), None, None)
        .await
        .map_err(|e| e.to_string())
}

/* ── VPN / прокси только для API Anixart ── */

const API_UA: &str = "AnixartApp/11.0-26111702 (Android 11; SDK 30; arm64; ru)";

#[tauri::command]
fn api_vpn_apply(state: tauri::State<'_, AppState>, url: Option<String>) -> Result<(), String> {
    state.client.set_proxy(url)
}

#[tauri::command]
fn api_vpn_mirrors() -> Vec<&'static str> {
    anixart::MIRRORS.to_vec()
}

#[tauri::command]
async fn api_vpn_ping(
    url: Option<String>,
    target: Option<String>,
    mode: Option<String>,
    host: Option<String>,
    port: Option<u16>,
) -> Result<Value, String> {
    let mode = mode.unwrap_or_else(|| "get".into());
    let targets: Vec<String> = match target.filter(|t| !t.trim().is_empty()) {
        Some(t) => vec![t],
        None => anixart::MIRRORS
            .iter()
            .map(|m| format!("{m}/release/random"))
            .collect(),
    };
    let mut b = reqwest::Client::builder()
        .user_agent(API_UA)
        .timeout(std::time::Duration::from_secs(10))
        .connect_timeout(std::time::Duration::from_secs(6));
    if let Some(u) = url.as_deref().map(str::trim).filter(|u| !u.is_empty()) {
        b = b.proxy(reqwest::Proxy::all(u).map_err(|e| e.to_string())?);
    }
    let http = b.build().map_err(|e| e.to_string())?;

    let host = host.filter(|h| !h.trim().is_empty()).or_else(|| {
        url.as_deref()
            .and_then(|u| url::Url::parse(u).ok())
            .and_then(|u| u.host_str().map(str::to_string))
    });

    if mode == "tcp" || mode == "icmp" {
        let h = host.ok_or("нет хоста для TCP/ICMP пинга")?;
        if mode == "tcp" {
            let addr = format!("{h}:{}", port.unwrap_or(443));
            let sock: std::net::SocketAddr = addr
                .parse()
                .or_else(|_| {
                    use std::net::ToSocketAddrs;
                    addr.to_socket_addrs()
                        .map(|mut it| it.next().unwrap())
                        .map_err(|e| e)
                })
                .map_err(|e| format!("{addr}: {e}"))?;
            let started = std::time::Instant::now();
            std::net::TcpStream::connect_timeout(&sock, std::time::Duration::from_secs(4))
                .map_err(|e| e.to_string())?;
            return Ok(json!({
                "ms": started.elapsed().as_millis() as u64,
                "status": 0,
                "mirror": format!("tcp://{h}"),
            }));
        }
        // ICMP: системный ping (идёт напрямую, не через прокси)
        let started = std::time::Instant::now();
        let mut cmd = std::process::Command::new("ping");
        cmd.args(["-n", "1", "-w", "2000", &h]);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let out = cmd.output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(format!("ICMP: {h} не отвечает"));
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let ms = regex::Regex::new(r"(?:time|время|Время)[=<]\s*(\d+)")
            .ok()
            .and_then(|re| re.captures(&text))
            .and_then(|c| c.get(1))
            .and_then(|m| m.as_str().parse::<u64>().ok())
            .unwrap_or_else(|| started.elapsed().as_millis() as u64);
        return Ok(json!({ "ms": ms, "status": 0, "mirror": format!("icmp://{h}") }));
    }

    let mut last = String::from("нет ответа");
    for t in targets {
        let started = std::time::Instant::now();
        let req = if mode == "head" {
            http.head(&t)
        } else {
            http.get(&t)
        };
        match req
            .header(reqwest::header::USER_AGENT, API_UA)
            .send()
            .await
        {
            Ok(r) => {
                return Ok(json!({
                    "ms": started.elapsed().as_millis() as u64,
                    "status": r.status().as_u16(),
                    "mirror": t.trim_end_matches("/release/random"),
                }));
            }
            Err(e) => last = e.to_string(),
        }
    }
    Err(last)
}

#[tauri::command]
async fn api_vpn_sub(url: String) -> Result<Vec<vpn::SubServer>, String> {
    vpn::fetch_sub(&url).await
}

#[tauri::command]
fn api_xray_status() -> Value {
    json!({
        "installed": vpn::xray_installed(),
        "path": vpn::xray_path().to_string_lossy(),
    })
}

#[tauri::command]
async fn api_xray_install() -> Result<String, String> {
    vpn::install().await
}

#[tauri::command]
fn api_vpn_start(
    state: tauri::State<'_, AppState>,
    uri: String,
    insecure: Option<bool>,
) -> Result<Value, String> {
    let (port, proxy) = vpn::start(&uri, &state.xray, insecure.unwrap_or(false))?;
    state.client.set_proxy(Some(proxy.clone()))?;
    Ok(json!({ "port": port, "proxy": proxy }))
}

#[tauri::command]
fn api_vpn_start_json(state: tauri::State<'_, AppState>, config: String) -> Result<Value, String> {
    let (port, proxy) = vpn::start_json(&config, &state.xray)?;
    state.client.set_proxy(Some(proxy.clone()))?;
    Ok(json!({ "port": port, "proxy": proxy }))
}

#[tauri::command]
fn api_vpn_stop(state: tauri::State<'_, AppState>) -> Result<(), String> {
    vpn::stop(&state.xray);
    state.client.set_proxy(None)
}

/* ── Редактирование профиля ── */

fn profile_path_ok(path: &str) -> Result<String, String> {
    let p = path.trim_start_matches('/').to_string();
    if p.contains("..") || !(p.starts_with("profile/") || p.starts_with("channel/unmute/") || p.starts_with("channel/mute/")) {
        return Err("запрещённый путь".into());
    }
    Ok(p)
}

#[tauri::command]
async fn api_profile_post(
    state: tauri::State<'_, AppState>,
    path: String,
    body: Option<Value>,
) -> Result<Value, String> {
    let p = profile_path_ok(&path)?;
    state
        .client
        .call(reqwest::Method::POST, &format!("/{p}"), body, None)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn api_profile_form(
    state: tauri::State<'_, AppState>,
    path: String,
    form: std::collections::HashMap<String, String>,
) -> Result<Value, String> {
    let p = profile_path_ok(&path)?;
    let pairs: Vec<(String, String)> = form.into_iter().collect();
    state
        .client
        .call_form(&format!("/{p}"), pairs)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn api_profile_avatar(
    state: tauri::State<'_, AppState>,
    data: String,
    filename: String,
) -> Result<Value, String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.trim())
        .map_err(|e| e.to_string())?;
    state
        .client
        .call_image("/profile/preference/avatar/edit", bytes, &filename)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn api_image_base() -> String {
    proxy::image_base()
}

#[tauri::command]
async fn api_kodik_resolve(url: String) -> Result<Value, String> {
    let r = kodik::resolve(&url).await?;
    Ok(json!({
        "hlsUrl": r.hls_url.as_deref().map(proxy::proxy_url),
        "mp4Url": r.mp4_url.as_deref().map(proxy::proxy_url),
        "quality": r.quality,
        "skip": r.skip,
    }))
}

#[tauri::command]
async fn api_dl_start(
    state: tauri::State<'_, AppState>,
    release_id: i64,
    release_title: String,
    episode_name: String,
    position: i64,
    url: String,
    iframe: bool,
    provider: Option<String>,
) -> Result<u64, String> {
    state
        .dl
        .start(
            release_id,
            release_title,
            episode_name,
            position,
            url,
            iframe,
            provider,
        )
        .await
}

#[tauri::command]
async fn api_dl_list(state: tauri::State<'_, AppState>) -> Result<Vec<downloads::Job>, String> {
    Ok(state.dl.list())
}

#[tauri::command]
async fn api_dl_cancel(state: tauri::State<'_, AppState>, id: u64) -> Result<(), String> {
    state.dl.cancel(id);
    Ok(())
}

#[tauri::command]
async fn api_dl_remove(
    state: tauri::State<'_, AppState>,
    id: u64,
    delete_files: bool,
) -> Result<(), String> {
    state.dl.remove(id, delete_files)
}

#[tauri::command]
async fn api_dl_offline(state: tauri::State<'_, AppState>, id: u64) -> Result<Value, String> {
    let jobs = state.dl.list();
    let job = jobs.iter().find(|j| j.id == id).ok_or("задача не найдена")?;
    match &job.state {
        downloads::JobState::Done { path, .. } if std::path::Path::new(path).is_file() => {
            Ok(json!({ "url": proxy::file_url(path), "path": path }))
        }
        downloads::JobState::Done { .. } => Err("Скачанный файл не найден".into()),
        _ => Err("загрузка не завершена".into()),
    }
}

#[tauri::command]
async fn api_dl_dir(state: tauri::State<'_, AppState>) -> Result<String, String> {
    Ok(state.dl.root().to_string_lossy().into_owned())
}

#[tauri::command]
async fn api_dl_open(state: tauri::State<'_, AppState>, id: u64) -> Result<(), String> {
    let jobs = state.dl.list();
    let job = jobs.iter().find(|j| j.id == id).ok_or("задача не найдена")?;
    let dir = state.dl.job_dir(job.release_id, id);
    tauri_plugin_opener::open_path(dir.to_string_lossy().into_owned(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn api_hd_shots(original: String, ru: String) -> Result<Vec<String>, String> {
    shiki::hd_screenshots(&original, &ru).await
}

#[tauri::command]
async fn api_player_map(
    state: tauri::State<'_, AppState>,
    release_id: i64,
) -> Result<Vec<anixart::PlayerEntry>, String> {
    state
        .client
        .player_map(release_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn api_aniboom_find(
    original: String,
    ru: String,
) -> Result<aniboom::AniboomFind, String> {
    aniboom::find(&original, &ru).await
}

#[tauri::command]
async fn api_aniboom_voices(
    animego_id: String,
    episode: i64,
) -> Result<Vec<aniboom::AniboomVoice>, String> {
    aniboom::voices(&animego_id, episode).await
}

#[tauri::command]
async fn api_aniboom_stream(embed_url: String) -> Result<aniboom::AniboomStream, String> {
    let s = aniboom::stream(&embed_url).await?;
    Ok(aniboom::AniboomStream {
        hls_url: proxy::proxy_url(&s.hls_url),
        dash_url: s.dash_url,
        poster: s.poster,
        quality: s.quality,
        duration: s.duration,
    })
}

#[tauri::command]
async fn api_set_adblock(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        adblock::set_enabled(enabled);
    }
    let _ = enabled;
    Ok(())
}

#[tauri::command]
async fn api_auth_status(state: tauri::State<'_, AppState>) -> Result<bool, String> {
    Ok(state.client.has_token())
}

/* ── Happ VPN ── */

const HAPP_SETUP_URL: &str =
    "https://github.com/Happ-proxy/happ-desktop/releases/latest/download/setup-Happ.x64.exe";

fn happ_exe() -> Option<std::path::PathBuf> {
    let mut c: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(p) = std::env::var("LOCALAPPDATA") {
        c.push(std::path::Path::new(&p).join("Programs/Happ/Happ.exe"));
        c.push(std::path::Path::new(&p).join("Happ/Happ.exe"));
        c.push(std::path::Path::new(&p).join("Programs/happ/Happ.exe"));
    }
    if let Ok(p) = std::env::var("ProgramFiles") {
        c.push(std::path::Path::new(&p).join("Happ/Happ.exe"));
    }
    if let Ok(p) = std::env::var("ProgramFiles(x86)") {
        c.push(std::path::Path::new(&p).join("Happ/Happ.exe"));
    }
    c.into_iter().find(|p| p.exists())
}

#[cfg(target_os = "windows")]
fn happ_protocol_registered() -> bool {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("reg")
        .args(["query", r"HKCU\Software\Classes\happ"])
        .creation_flags(0x08000000)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(not(target_os = "windows"))]
fn happ_protocol_registered() -> bool {
    false
}

#[cfg(target_os = "windows")]
fn shell_open(target: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("cmd")
        .args(["/C", "start", "", target])
        .creation_flags(0x08000000)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(not(target_os = "windows"))]
fn shell_open(target: &str) -> Result<(), String> {
    std::process::Command::new("xdg-open")
        .arg(target)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn api_happ_status() -> Value {
    let exe = happ_exe();
    let proto = happ_protocol_registered();
    json!({
        "installed": exe.is_some() || proto,
        "path": exe.map(|p| p.to_string_lossy().into_owned()),
        "protocol": proto,
        "downloadUrl": HAPP_SETUP_URL,
    })
}

#[tauri::command]
fn api_open_happ() -> Result<String, String> {
    if let Some(p) = happ_exe() {
        std::process::Command::new(&p)
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok("app".into());
    }
    if happ_protocol_registered() {
        shell_open("happ://")?;
        return Ok("protocol".into());
    }
    shell_open("https://happ.su/")?;
    Ok("web".into())
}

#[tauri::command]
async fn api_happ_install() -> Result<String, String> {
    let dir = std::env::temp_dir().join("anix");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join("setup-Happ.x64.exe");
    let resp = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .timeout(std::time::Duration::from_secs(600))
        .build()
        .map_err(|e| e.to_string())?
        .get(HAPP_SETUP_URL)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;
    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
    std::process::Command::new(&path)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().into_owned())
}

static QUITTING: AtomicBool = AtomicBool::new(false);
static CLOSE_TO_TRAY: AtomicBool = AtomicBool::new(true);
static INITIAL_DEEPLINK: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn parse_deeplink(raw: &str) -> Option<String> {
    let rest = raw.strip_prefix("anix://")?;
    let rest = rest.trim_start_matches('/');
    if rest.is_empty() {
        return None;
    }
    let path = rest.split(['?', '#']).next().unwrap_or(rest);
    if path.starts_with("release/") || path.starts_with("profile/") || path.starts_with("catalog") {
        Some(format!("/{path}"))
    } else {
        None
    }
}

#[tauri::command]
fn api_take_deeplink() -> Option<String> {
    INITIAL_DEEPLINK.lock().ok().and_then(|mut v| v.take())
}

#[tauri::command]
fn api_set_close_to_tray(enabled: bool) {
    CLOSE_TO_TRAY.store(enabled, Ordering::Relaxed);
}

#[tauri::command]
fn api_close_to_tray() -> bool {
    CLOSE_TO_TRAY.load(Ordering::Relaxed)
}

#[cfg(desktop)]
#[tauri::command]
fn api_autostart_get(app: tauri::AppHandle) -> Result<bool, String> {
    use tauri_plugin_autostart::ManagerExt;
    app.autolaunch().is_enabled().map_err(|e| e.to_string())
}

#[cfg(mobile)]
#[tauri::command]
fn api_autostart_get(_app: tauri::AppHandle) -> Result<bool, String> {
    Ok(false)
}

#[cfg(desktop)]
#[tauri::command]
fn api_autostart_set(app: tauri::AppHandle, enabled: bool) -> Result<(), String> {
    use tauri_plugin_autostart::ManagerExt;
    let auto = app.autolaunch();
    if enabled {
        auto.enable().map_err(|e| e.to_string())
    } else {
        auto.disable().map_err(|e| e.to_string())
    }
}

#[cfg(mobile)]
#[tauri::command]
fn api_autostart_set(_app: tauri::AppHandle, _enabled: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(desktop)]
#[tauri::command]
async fn api_update_check(app: tauri::AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_updater::UpdaterExt;
    let updater = app.updater().map_err(|e| e.to_string())?;
    match updater.check().await {
        Ok(Some(update)) => Ok(Some(update.version)),
        Ok(None) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(mobile)]
#[tauri::command]
async fn api_update_check(_app: tauri::AppHandle) -> Result<Option<String>, String> {
    Ok(None)
}

#[cfg(desktop)]
#[tauri::command]
async fn api_update_install(app: tauri::AppHandle) -> Result<(), String> {
    use tauri_plugin_updater::UpdaterExt;
    let updater = app.updater().map_err(|e| e.to_string())?;
    let Some(update) = updater.check().await.map_err(|e| e.to_string())? else {
        return Ok(());
    };
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| e.to_string())
}

#[cfg(mobile)]
#[tauri::command]
async fn api_update_install(_app: tauri::AppHandle) -> Result<(), String> {
    Ok(())
}

#[cfg(desktop)]
fn show_main(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

#[cfg(desktop)]
fn make_tray(app: &tauri::AppHandle) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    let open = MenuItem::with_id(app, "open", "Открыть Anix", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;

    let mut builder = TrayIconBuilder::with_id("anix-tray")
        .menu(&menu)
        .tooltip("Anix")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main(app),
            "quit" => {
                QUITTING.store(true, Ordering::Relaxed);
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn init_webview_gpu_flags() {
    let cur = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").unwrap_or_default();
    let flags = [
        ("enable-unsafe-webgpu", "--enable-unsafe-webgpu"),
        ("ignore-gpu-blocklist", "--ignore-gpu-blocklist"),
        ("enable-features=WebGPUService", "--enable-features=WebGPUService"),
        (
            "disable-features=CalculateNativeWinOcclusion",
            "--disable-features=CalculateNativeWinOcclusion",
        ),
        (
            "autoplay-policy=no-user-gesture-required",
            "--autoplay-policy=no-user-gesture-required",
        ),
        ("enable-zero-copy", "--enable-zero-copy"),
    ];
    let mut next = cur.trim().to_string();
    for (key, flag) in flags {
        if !next.contains(key) {
            if !next.is_empty() {
                next.push(' ');
            }
            next.push_str(flag);
        }
    }
    // SAFETY: вызывается один раз в run(), до создания WebView2-окружения
    unsafe {
        std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", next.trim());
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // GPU-флаги WebGPU/Anime4K — до создания окна
    #[cfg(target_os = "windows")]
    init_webview_gpu_flags();
    // включаем CDP-порт для блокировщика рекламы до создания окна
    #[cfg(target_os = "windows")]
    adblock::init_env();

    let mut builder = tauri::Builder::default();
    #[cfg(desktop)]
    {
        builder = builder
            .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
                use tauri::Emitter;
                for arg in &argv {
                    if let Some(path) = parse_deeplink(arg) {
                        show_main(app);
                        let _ = app.emit("deep-link", path);
                    }
                }
            }))
            .plugin(tauri_plugin_autostart::init(
                tauri_plugin_autostart::MacosLauncher::LaunchAgent,
                None,
            ))
            .plugin(tauri_plugin_updater::Builder::new().build());
    }
    builder = builder
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_os::init())
        .manage(AppState {
            client: Client::new(),
            dl: std::sync::Arc::new(downloads::Downloads::new()),
            xray: std::sync::Mutex::new(None),
        })
        .on_window_event(|window, event| {
            match event {
                tauri::WindowEvent::CloseRequested { api, .. } => {
                    if window.label() == "main"
                        && CLOSE_TO_TRAY.load(Ordering::Relaxed)
                        && !QUITTING.load(Ordering::Relaxed)
                    {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
                tauri::WindowEvent::Destroyed => {
                    let state = window.app_handle().state::<AppState>();
                    vpn::stop(&state.xray);
                }
                _ => {}
            }
        })
        .setup(|_app| {
            #[cfg(desktop)]
            discord::init();
            if let Some(path) = std::env::args().skip(1).find_map(|a| parse_deeplink(&a)) {
                if let Ok(mut v) = INITIAL_DEEPLINK.lock() {
                    *v = Some(path);
                }
            }
            #[cfg(desktop)]
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                let _ = _app.deep_link().register("anix");
            }
            #[cfg(desktop)]
            if let Err(e) = make_tray(_app.handle()) {
                eprintln!("[tray] {e}");
            }
            // блокировщик рекламы: следит за CDP и переподключается
            #[cfg(target_os = "windows")]
            adblock::attach_loop();
            // локальный прокси для AniBoom HLS + офлайн-файлов
            let root = _app
                .state::<AppState>()
                .dl
                .root()
                .to_path_buf();
            proxy::set_root(&root);
            proxy::set_api_client(_app.state::<AppState>().client.shared());
            tauri::async_runtime::spawn(proxy::start());
            // индекс каталога AnimeGO -> какие тайтлы доступны в AniBoom
            tauri::async_runtime::spawn(async {
                let _ = aniboom::build_index(320).await;
            });
            // медленная проверка AniBoom (лимит AnimeGO: ~1 запрос / 5 сек)
            let worker = _app.state::<AppState>().client.shared();
            tauri::async_runtime::spawn(async move {
                for _ in 0..120 {
                    if aniboom::load_index().len() > 200 {
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                }
                for page in 1..=40i64 {
                    let Ok(rels) = worker.filter(page, json!({ "sort": 0 })).await else {
                        continue;
                    };
                    let idx = aniboom::load_index();
                    for r in rels {
                        let ru = r.title_ru.as_deref().unwrap_or("");
                        let orig = r.title_original.as_deref().unwrap_or("");
                        let slug = aniboom::index_match(&idx, ru)
                            .or_else(|| aniboom::index_match(&idx, orig));
                        let Some(id) = slug.and_then(|s| aniboom::slug_id(s)) else {
                            continue;
                        };
                        if aniboom::load_verified().contains_key(id) {
                            continue;
                        }
                        if aniboom::verify_one(id).await {
                            aniboom::map_insert(r.id, id);
                        }
                        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            api_uhd_list,
            api_uhd_more,
            api_aniboom_probe,
            api_aniboom_by_release,
            api_home,
            api_release,
            api_random,
            api_filter,
            api_schedule,
            api_banner,
            api_episode_types,
            api_episode_sources,
            api_episodes,
            api_player_map,
            api_hd_shots,
            api_image_base,
            api_kodik_resolve,
            api_aniboom_find,
            api_aniboom_voices,
            api_aniboom_stream,
            api_raw_get,
            api_dl_start,
            api_dl_list,
            api_dl_cancel,
            api_dl_remove,
            api_dl_offline,
            api_dl_dir,
            api_dl_open,
            api_sign_in,
            api_oauth_sign_in,
            api_oauth_vk,
            api_sign_out,
            api_auth_status,
            api_set_adblock,
            api_external_players,
            api_external_open,
            discord::api_discord_set,
            discord::api_discord_browsing,
            discord::api_discord_status,
            discord::api_discord_clear,
            discord::api_discord_enabled,
            api_autostart_get,
            api_autostart_set,
            api_take_deeplink,
            api_update_check,
            api_update_install,
            api_close_to_tray,
            api_set_close_to_tray,
            api_happ_status,
            api_open_happ,
            api_happ_install,
            api_profile_post,
            api_profile_form,
            api_profile_avatar,
            api_vpn_apply,
            api_vpn_mirrors,
            api_vpn_ping,
            api_vpn_sub,
            api_xray_status,
            api_xray_install,
            api_vpn_start,
            api_vpn_stop,
            api_vpn_start_json
        ]);
    builder
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

// icons updated (anixart-dark-logo)


// accent icon rebuild

