//! Local HTTP proxy for AniBoom streams.
//! Their CDN sends `Access-Control-Allow-Origin: https://aniboom.one` only,
//! so the webview cannot fetch HLS directly. This server rewrites playlists
//! and streams segments with permissive CORS.

use axum::body::Body;
use axum::extract::Query;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use regex::Regex;
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

static PORT: OnceLock<u16> = OnceLock::new();
static ROOT: OnceLock<String> = OnceLock::new();
static API: OnceLock<crate::anixart::Client> = OnceLock::new();

pub fn set_api_client(c: crate::anixart::Client) {
    let _ = API.set(c);
}

pub fn image_base() -> String {
    match PORT.get() {
        Some(p) => format!("http://127.0.0.1:{p}/img?p="),
        None => String::new(),
    }
}

pub fn set_root(path: &Path) {
    let _ = ROOT.set(path.to_string_lossy().into_owned());
}

pub fn proxy_url(url: &str) -> String {
    match PORT.get() {
        Some(p) => format!("http://127.0.0.1:{p}/ab?p={}", urlencode(url)),
        None => url.to_string(),
    }
}

/// Ссылка на локальный файл через прокси (для офлайн-плейлистов)
pub fn file_url(path: &str) -> String {
    match PORT.get() {
        Some(p) => format!("http://127.0.0.1:{p}/file?p={}", urlencode(path)),
        None => path.to_string(),
    }
}

fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        )
        .timeout(Duration::from_secs(30))
        .build()
        .expect("proxy client")
}

/// Переписывает URL в плейлистах на прокси.
fn rewrite_m3u8(body: &str, base_url: &str) -> String {
    let base = base_url.rsplit_once('/').map(|(b, _)| b).unwrap_or(base_url);
    let uri_re = Regex::new(r#"URI="([^"]+)""#).unwrap();
    let mut out = Vec::new();
    for line in body.lines() {
        let line = line.trim_end().to_string();
        if line.starts_with('#') {
            if line.contains("URI=") {
                let replaced = uri_re.replace(&line, |c: &regex::Captures| {
                    let uri = &c[1];
                    let abs = absolutize(uri, base);
                    format!("URI=\"{}\"", proxy_url(&abs))
                });
                out.push(replaced.into_owned());
            } else {
                out.push(line);
            }
        } else if !line.is_empty() {
            let abs = absolutize(&line, base);
            out.push(proxy_url(&abs));
        } else {
            out.push(line);
        }
    }
    out.join("\n")
}

fn absolutize(uri: &str, base: &str) -> String {
    if uri.starts_with("http://") || uri.starts_with("https://") {
        uri.to_string()
    } else if uri.starts_with('/') {
        let (scheme_host, _) = base.split_once('/').map(|x| x).unwrap_or((base, ""));
        format!("{scheme_host}{uri}")
    } else {
        format!("{base}/{uri}")
    }
}

fn cors(mut headers: HeaderMap) -> HeaderMap {
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        header::HeaderValue::from_static("*"),
    );
    headers
}

async fn healthz() -> impl IntoResponse {
    (StatusCode::OK, "ok")
}

async fn ab(Query(params): Query<HashMap<String, String>>) -> impl IntoResponse {
    let Some(url) = params.get("p") else {
        return (StatusCode::BAD_REQUEST, "missing p").into_response();
    };
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return (StatusCode::BAD_REQUEST, "bad url").into_response();
    }

    let http = client();
    let resp = match http.get(url).send().await {
        Ok(r) => r,
        Err(_) => return (StatusCode::BAD_GATEWAY, "upstream error").into_response(),
    };
    let final_url = resp.url().to_string();
    let status = StatusCode::from_u16(resp.status().as_u16()).unwrap_or(StatusCode::OK);
    let mut headers = HeaderMap::new();
    for (k, v) in resp.headers().iter() {
        if matches!(
            k.as_str(),
            "content-type" | "content-length" | "etag" | "last-modified" | "cache-control"
        ) {
            if let Ok(vv) = v.to_str() {
                if let Ok(hv) = header::HeaderValue::from_str(vv) {
                    headers.insert(k.clone(), hv);
                }
            }
        }
    }
    headers = cors(headers);
    // Разрешаем Range (сегменты) — проксируем как есть
    let is_playlist = {
        let ct = headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_lowercase();
        ct.contains("mpegurl") || final_url.ends_with(".m3u8")
    };

    if is_playlist {
        let text = match resp.text().await {
            Ok(t) => t,
            Err(_) => return (StatusCode::BAD_GATEWAY, "upstream read error").into_response(),
        };
        let rewritten = rewrite_m3u8(&text, &final_url);
        headers.insert(
            header::CONTENT_TYPE,
            header::HeaderValue::from_static("application/vnd.apple.mpegurl"),
        );
        return (status, headers, rewritten).into_response();
    }

    let stream = resp.bytes_stream();
    let body = Body::from_stream(stream);
    (status, headers, body).into_response()
}

async fn preflight() -> impl IntoResponse {
    let mut h = HeaderMap::new();
    h = cors(h);
    h.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        header::HeaderValue::from_static("GET, OPTIONS"),
    );
    h.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        header::HeaderValue::from_static("*"),
    );
    (StatusCode::OK, h).into_response()
}

/// Раздача скачанных файлов (плейлисты/сегменты/mp4) с поддержкой Range.
async fn img(Query(params): Query<HashMap<String, String>>) -> impl IntoResponse {
    let Some(url) = params.get("p") else {
        return (StatusCode::BAD_REQUEST, "missing p").into_response();
    };
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return (StatusCode::BAD_REQUEST, "bad url").into_response();
    }
    let Some(api) = API.get() else {
        return (StatusCode::SERVICE_UNAVAILABLE, "no client").into_response();
    };
    match api.image(url).await {
        Ok((ct, bytes)) => {
            let mut resp = (StatusCode::OK, bytes).into_response();
            if let Ok(v) = ct.parse() {
                resp.headers_mut().insert(header::CONTENT_TYPE, v);
            }
            resp.headers_mut().insert(
                header::CACHE_CONTROL,
                "public, max-age=86400".parse().unwrap(),
            );
            resp.headers_mut()
                .insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*".parse().unwrap());
            resp
        }
        Err(e) => (StatusCode::BAD_GATEWAY, e.to_string()).into_response(),
    }
}

async fn file_route(Query(params): Query<HashMap<String, String>>, headers: HeaderMap) -> impl IntoResponse {
    let Some(p) = params.get("p") else {
        return (StatusCode::BAD_REQUEST, "missing p").into_response();
    };
    let Some(root) = ROOT.get().and_then(|root| Path::new(root).canonicalize().ok()) else {
        return (StatusCode::NOT_FOUND, "downloads directory unavailable").into_response();
    };
    let path = std::path::PathBuf::from(p);
    let Ok(path) = path.canonicalize() else {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    };
    if !path.starts_with(root) {
        return (StatusCode::FORBIDDEN, "bad path").into_response();
    }

    let mut data = match tokio::fs::read(&path).await {
        Ok(d) => d,
        Err(_) => return (StatusCode::NOT_FOUND, "not found").into_response(),
    };

    let ct = match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "m3u8" => "application/vnd.apple.mpegurl",
        "ts" => "video/mp2t",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        _ => "application/octet-stream",
    };
    if ct == "application/vnd.apple.mpegurl" {
        let Some(dir) = path.parent() else {
            return (StatusCode::NOT_FOUND, "not found").into_response();
        };
        let Ok(playlist) = std::str::from_utf8(&data) else {
            return (StatusCode::UNPROCESSABLE_ENTITY, "invalid playlist").into_response();
        };
        let mut rewritten = String::new();
        for line in playlist.lines() {
            if line.is_empty() || line.starts_with('#') {
                rewritten.push_str(line);
            } else {
                let segment = Path::new(line);
                if segment.file_name() != Some(segment.as_os_str()) {
                    return (StatusCode::UNPROCESSABLE_ENTITY, "invalid segment").into_response();
                }
                rewritten.push_str(&file_url(&dir.join(segment).to_string_lossy()));
            }
            rewritten.push('\n');
        }
        data = rewritten.into_bytes();
    }

    let total = data.len() as u64;
    let mut status = StatusCode::OK;
    let mut out_headers = HeaderMap::new();
    out_headers = cors(out_headers);
    if let Ok(v) = header::HeaderValue::from_str(ct) {
        out_headers.insert(header::CONTENT_TYPE, v);
    }
    out_headers.insert(header::ACCEPT_RANGES, header::HeaderValue::from_static("bytes"));

    if let Some(range) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) {
        let re = Regex::new(r"bytes=(\d*)-(\d*)").unwrap();
        if let Some(c) = re.captures(range) {
            let start: u64 = c.get(1).and_then(|m| m.as_str().parse().ok()).unwrap_or(0);
            let end: u64 = c
                .get(2)
                .and_then(|m| m.as_str().parse().ok())
                .map(|e: u64| e.min(total.saturating_sub(1)))
                .unwrap_or(total.saturating_sub(1));
            if start < total && start <= end {
                let slice = &data[start as usize..=(end as usize)];
                out_headers.insert(
                    header::CONTENT_RANGE,
                    header::HeaderValue::from_str(&format!("bytes {start}-{end}/{total}")).unwrap(),
                );
                status = StatusCode::PARTIAL_CONTENT;
                return (status, out_headers, slice.to_vec()).into_response();
            }
        }
    }

    (status, out_headers, data).into_response()
}

pub async fn start() {
    let app = Router::new()
        .route("/healthz", get(healthz))
        .route("/ab", get(ab))
        .route("/ab/", get(ab))
        .route("/file", get(file_route))
        .route("/img", get(img))
        .route("/abx", axum::routing::options(preflight));

    let listener = match tokio::net::TcpListener::bind("127.0.0.1:38471").await {
        Ok(l) => l,
        Err(_) => tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("proxy bind"),
    };
    let port = listener.local_addr().expect("proxy addr").port();
    let _ = PORT.set(port);
    if let Err(e) = axum::serve(listener, app).await {
        eprintln!("proxy server error: {e}");
    }
}
