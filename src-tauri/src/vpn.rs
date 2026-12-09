//! Встроенный VLESS-клиент: подписки, локальный SOCKS через Xray.
//! Прокси применяется только к API Anixart (см. anixart::Client::set_proxy).

use base64::Engine;
use serde::Serialize;
use serde_json::{json, Value};
use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command};

pub fn xray_url() -> &'static str {
    if cfg!(target_os = "windows") {
        "https://github.com/XTLS/Xray-core/releases/latest/download/Xray-windows-64.zip"
    } else if cfg!(target_os = "android") {
        if cfg!(target_arch = "aarch64") {
            "https://github.com/XTLS/Xray-core/releases/latest/download/Xray-android-arm64-v8a.zip"
        } else {
            "https://github.com/XTLS/Xray-core/releases/latest/download/Xray-android-amd64.zip"
        }
    } else if cfg!(target_os = "macos") {
        "https://github.com/XTLS/Xray-core/releases/latest/download/Xray-macos-64.zip"
    } else {
        "https://github.com/XTLS/Xray-core/releases/latest/download/Xray-linux-64.zip"
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubServer {
    pub id: String,
    pub name: String,
    pub uri: String,
    pub host: String,
    pub port: u16,
    pub protocol: String,
}

fn base_dir() -> PathBuf {
    std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("Anix")
}

pub fn xray_path() -> PathBuf {
    if cfg!(target_os = "windows") {
        base_dir().join("bin").join("xray.exe")
    } else if cfg!(target_os = "android") {
        // Android запрещает exec из writable-каталогов: бинарник кладём в jniLibs
        // и запускаем из nativeLibraryDir (MainActivity экспортирует путь в env).
        let dir = std::env::var("ANIX_NATIVE_LIB_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| base_dir());
        dir.join("libxray.so")
    } else {
        base_dir().join("bin").join("xray")
    }
}

fn config_path() -> PathBuf {
    base_dir().join("xray.json")
}

pub fn xray_installed() -> bool {
    xray_path().exists()
}

fn http(secs: u64) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent("Happ/2.0 (Windows NT 10.0; Win64; x64)")
        .timeout(std::time::Duration::from_secs(secs))
        .build()
        .map_err(|e| e.to_string())
}

pub async fn fetch_sub(url: &str) -> Result<Vec<SubServer>, String> {
    let text = http(30)?
        .get(url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .text()
        .await
        .map_err(|e| e.to_string())?;
    let body = if text.contains("://") {
        text
    } else {
        let raw: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let padded = format!("{}{}", raw, "=".repeat((4 - raw.len() % 4) % 4));
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(&padded)
            .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(&padded))
            .map_err(|e| e.to_string())?;
        String::from_utf8(decoded).map_err(|e| e.to_string())?
    };
    let mut out = Vec::new();
    for (i, line) in body.lines().enumerate() {
        let line = line.trim();
        if !line.starts_with("vless://") {
            continue;
        }
        if let Ok(v) = parse_vless(line) {
            out.push(SubServer {
                id: format!("vless-{i}-{}", v.port),
                name: v.name,
                uri: line.to_string(),
                host: v.host,
                port: v.port,
                protocol: "vless".into(),
            });
        }
    }
    if out.is_empty() {
        return Err("в подписке нет VLESS-серверов".into());
    }
    Ok(out)
}

#[derive(Debug, Clone)]
struct Vless {
    name: String,
    host: String,
    port: u16,
    uuid: String,
    network: String,
    security: String,
    sni: String,
    fp: String,
    pbk: String,
    sid: String,
    spx: String,
    path: String,
    host_header: String,
    flow: String,
    alpn: Vec<String>,
}

fn pct(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_vless(uri: &str) -> Result<Vless, String> {
    let u = url::Url::parse(uri).map_err(|e| e.to_string())?;
    let q: std::collections::HashMap<String, String> =
        u.query_pairs().into_owned().collect();
    let get = |k: &str| q.get(k).cloned().unwrap_or_default();
    let host = u.host_str().ok_or("host")?.to_string();
    let alpn = get("alpn")
        .split(',')
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    Ok(Vless {
        name: pct(u.fragment().unwrap_or("VLESS")),
        host,
        port: u.port().unwrap_or(443),
        uuid: pct(u.username()),
        network: {
            let t = get("type");
            if t.is_empty() { "tcp".into() } else { t }
        },
        security: {
            let s = get("security");
            if s.is_empty() { "none".into() } else { s }
        },
        sni: {
            let s = get("sni");
            if s.is_empty() { get("peer") } else { s }
        },
        fp: get("fp"),
        pbk: get("pbk"),
        sid: get("sid"),
        spx: {
            let s = get("spx");
            if s.is_empty() { "/".into() } else { s }
        },
        path: get("path"),
        host_header: get("host"),
        flow: get("flow"),
        alpn,
    })
}

fn stream_settings(v: &Vless) -> Value {
    let mut ss = json!({ "network": v.network });
    match v.network.as_str() {
        "ws" | "httpupgrade" => {
            let path = if v.path.is_empty() { "/".to_string() } else { v.path.clone() };
            let mut ws = json!({ "path": path });
            if !v.host_header.is_empty() {
                ws["headers"] = json!({ "Host": v.host_header });
            }
            ss["wsSettings"] = ws;
        }
        "grpc" => {
            let mut g = json!({ "serviceName": v.path });
            if !v.host_header.is_empty() {
                g["authority"] = json!(v.host_header);
            }
            ss["grpcSettings"] = g;
        }
        "xhttp" => {
            ss["xhttpSettings"] = json!({ "path": v.path, "host": v.host_header });
        }
        _ => {}
    }
    match v.security.as_str() {
        "tls" => {
            let sni = if v.sni.is_empty() { v.host.clone() } else { v.sni.clone() };
            let mut t = json!({ "serverName": sni, "allowInsecure": false });
            if !v.fp.is_empty() {
                t["fingerprint"] = json!(v.fp);
            }
            if !v.alpn.is_empty() {
                t["alpn"] = json!(v.alpn);
            }
            ss["security"] = json!("tls");
            ss["tlsSettings"] = t;
        }
        "reality" => {
            let sni = if v.sni.is_empty() { v.host.clone() } else { v.sni.clone() };
            ss["security"] = json!("reality");
            ss["realitySettings"] = json!({
                "serverName": sni,
                "fingerprint": if v.fp.is_empty() { "chrome" } else { v.fp.as_str() },
                "publicKey": v.pbk,
                "shortId": v.sid,
                "spiderX": v.spx,
            });
        }
        _ => {
            ss["security"] = json!("none");
        }
    }
    ss
}

fn build_config(v: &Vless, insecure: bool) -> Value {
    let mut user = json!({ "id": v.uuid, "encryption": "none" });
    if !v.flow.is_empty() {
        user["flow"] = json!(v.flow);
    }
    let mut ss = stream_settings(v);
    if insecure {
        if ss.get("tlsSettings").is_some() {
            ss["tlsSettings"]["allowInsecure"] = json!(true);
        }
        if ss.get("realitySettings").is_some() {
            ss["realitySettings"]["allowInsecure"] = json!(true);
        }
    }
    json!({
        "log": { "loglevel": "warning" },
        "outbounds": [
            {
                "tag": "proxy",
                "protocol": "vless",
                "settings": {
                    "vnext": [{
                        "address": v.host,
                        "port": v.port,
                        "users": [user]
                    }]
                },
                "streamSettings": ss
            },
            { "tag": "direct", "protocol": "freedom" }
        ]
    })
}

pub fn free_port() -> u16 {
    for p in 10809..10909u16 {
        if std::net::TcpListener::bind(("127.0.0.1", p)).is_ok() {
            return p;
        }
    }
    10809
}

pub fn stop(slot: &std::sync::Mutex<Option<Child>>) {
    if let Some(mut c) = slot.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}

pub fn start(
    uri: &str,
    slot: &std::sync::Mutex<Option<Child>>,
    insecure: bool,
) -> Result<(u16, String), String> {
    if !xray_installed() {
        return Err("Xray не установлен".into());
    }
    let v = parse_vless(uri)?;
    spawn_cfg(build_config(&v, insecure), slot)
}

/// Готовый JSON-конфиг Xray: подменяем inbound на локальный SOCKS.
pub fn start_json(
    raw: &str,
    slot: &std::sync::Mutex<Option<Child>>,
) -> Result<(u16, String), String> {
    if !xray_installed() {
        return Err("Xray не установлен".into());
    }
    let cfg: Value = serde_json::from_str(raw).map_err(|e| format!("JSON: {e}"))?;
    if cfg.get("outbounds").is_none() {
        return Err("в JSON нет outbounds".into());
    }
    spawn_cfg(cfg, slot)
}

fn spawn_cfg(
    mut cfg: Value,
    slot: &std::sync::Mutex<Option<Child>>,
) -> Result<(u16, String), String> {
    let port = free_port();
    cfg["inbounds"] = json!([{
        "tag": "api-socks",
        "listen": "127.0.0.1",
        "port": port,
        "protocol": "socks",
        "settings": { "auth": "noauth", "udp": false }
    }]);
    let path = config_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, serde_json::to_vec_pretty(&cfg).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    stop(slot);
    let mut cmd = Command::new(xray_path());
    cmd.arg("-c").arg(&path);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let child = cmd.spawn().map_err(|e| e.to_string())?;
    *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(child);

    for _ in 0..40 {
        if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return Ok((port, format!("socks5h://127.0.0.1:{port}")));
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    stop(slot);
    Err("Xray не запустился (проверь конфиг сервера)".into())
}

pub async fn install() -> Result<String, String> {
    let path = xray_path();
    if path.exists() {
        return Ok(path.to_string_lossy().into_owned());
    }
    let bytes = http(300)?
        .get(xray_url())
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .bytes()
        .await
        .map_err(|e| e.to_string())?;
    let mut ar = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let exe_name = if cfg!(target_os = "windows") {
        "xray.exe"
    } else {
        "xray"
    };
    for i in 0..ar.len() {
        let mut f = ar.by_index(i).map_err(|e| e.to_string())?;
        if f.name().to_ascii_lowercase().ends_with(exe_name) {
            let tmp = path.with_file_name(format!("{exe_name}.download"));
            let mut buf = Vec::new();
            f.read_to_end(&mut buf).map_err(|e| e.to_string())?;
            std::fs::write(&tmp, buf).map_err(|e| e.to_string())?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755));
            }
            let mut last = String::new();
            for _ in 0..8 {
                match std::fs::rename(&tmp, &path) {
                    Ok(()) => return Ok(path.to_string_lossy().into_owned()),
                    Err(e) => {
                        last = e.to_string();
                        std::thread::sleep(std::time::Duration::from_millis(250));
                    }
                }
            }
            if path.exists() {
                return Ok(path.to_string_lossy().into_owned());
            }
            return Err(last);
        }
    }
    Err("xray.exe не найден в архиве".into())
}
