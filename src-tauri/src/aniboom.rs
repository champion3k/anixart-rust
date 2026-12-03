//! AniBoom player (via AnimeGO): search, voices per episode, direct HLS/DASH
//! streams from the embed page. Streams are played through the local proxy
//! (`proxy.rs`) because the AniBoom CDN sends CORS only for aniboom.one.

use regex::Regex;
use reqwest::header::{HeaderMap, HeaderValue, REFERER};
use serde::Serialize;
use std::collections::HashMap;

const BASE: &str = "https://animego.me";
const UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Debug, Clone, Serialize)]
pub struct AniboomFind {
    pub animego_id: String,
    pub slug: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AniboomVoice {
    pub translation: String,
    pub name: String,
    pub embed_url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AniboomStream {
    pub hls_url: String,
    pub dash_url: Option<String>,
    pub poster: Option<String>,
    pub quality: Option<i64>,
    pub duration: Option<i64>,
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(UA)
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .expect("aniboom client")
}

fn player_headers() -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert(REFERER, HeaderValue::from_static("https://animego.me/"));
    h.insert(
        reqwest::header::ACCEPT_LANGUAGE,
        HeaderValue::from_static("ru-RU,ru;q=0.9"),
    );
    h
}

fn decode_entities(s: &str) -> String {
    let mut out = s.to_string();
    for (k, v) in [
        ("&amp;", "&"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&#x5D;", "]"),
    ] {
        out = out.replace(k, v);
    }
    // числовые сущности
    let re_num = Regex::new(r"&#(\d+);").unwrap();
    out = re_num
        .replace_all(&out, |c: &regex::Captures| {
            let n: u32 = c[1].parse().unwrap_or(63);
            char::from_u32(n).map(|c| c.to_string()).unwrap_or_default()
        })
        .into_owned();
    let re_hex = Regex::new(r"&#x([0-9a-fA-F]+);").unwrap();
    out = re_hex
        .replace_all(&out, |c: &regex::Captures| {
            let n = u32::from_str_radix(&c[1], 16).unwrap_or(63);
            char::from_u32(n).map(|c| c.to_string()).unwrap_or_default()
        })
        .into_owned();
    out
}

fn norm_title(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c == 'ё' { 'е' } else { c })
        .filter(|c| c.is_alphanumeric())
        .collect()
}

fn index_path() -> std::path::PathBuf {
    std::env::var("APPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("Anix")
        .join("aniboom-index.json")
}

pub fn load_index() -> HashMap<String, String> {
    std::fs::read_to_string(index_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn index_age_secs() -> Option<u64> {
    let meta = std::fs::metadata(index_path()).ok()?;
    let modified = meta.modified().ok()?;
    Some(modified.elapsed().ok()?.as_secs())
}

fn parse_cards(html: &str) -> Vec<(String, String)> {
    let re = Regex::new(r#"(?s)href="/anime/([a-z0-9\-]+-\d+)"[^>]*>.*?alt="([^"]*)""#).unwrap();
    re.captures_iter(html)
        .filter_map(|c| {
            let slug = c[1].to_string();
            let title = decode_entities(&c[2]);
            if title.trim().is_empty() {
                None
            } else {
                Some((norm_title(&title), slug))
            }
        })
        .collect()
}

async fn index_page(http: &reqwest::Client, page: u32) -> Vec<(String, String)> {
    let url = if page == 1 {
        format!("{BASE}/anime")
    } else {
        format!("{BASE}/anime/{page}?entities=true")
    };
    let mut headers = player_headers();
    headers.insert(
        reqwest::header::HeaderName::from_static("x-requested-with"),
        reqwest::header::HeaderValue::from_static("XMLHttpRequest"),
    );
    let Ok(resp) = http.get(&url).headers(headers).send().await else {
        return Vec::new();
    };
    let Ok(text) = resp.text().await else {
        return Vec::new();
    };
    if page == 1 {
        return parse_cards(&text);
    }
    let content = serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|v| v.get("data")?.get("content")?.as_str().map(str::to_string))
        .unwrap_or_default();
    parse_cards(&content)
}

/// Строит индекс тайтлов AnimeGO (страницы каталога) и сохраняет на диск.
pub async fn build_index(pages: u32) -> usize {
    use futures::StreamExt;
    let http = client();
    let mut map: HashMap<String, String> = load_index();
    let start = if map.is_empty() { 1 } else { 1 };
    let fs: Vec<_> = (start..=pages).map(|p| index_page(&http, p)).collect();
    let results: Vec<Vec<(String, String)>> =
        futures::stream::iter(fs).buffer_unordered(6).collect().await;
    for batch in results {
        for (title, slug) in batch {
            map.insert(title, slug);
        }
    }
    if let Some(dir) = index_path().parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string(&map) {
        let _ = std::fs::write(index_path(), json);
    }
    map.len()
}

/// Возвращает индекс; если он устарел/пуст — строит первые `fast_pages` страниц.
pub async fn ensure_index(fast_pages: u32) -> HashMap<String, String> {
    let idx = load_index();
    let fresh = index_age_secs().map(|a| a < 24 * 3600).unwrap_or(false);
    if fresh && idx.len() > 200 {
        return idx;
    }
    let _ = build_index(fast_pages).await;
    load_index()
}

pub fn index_match<'a>(idx: &'a HashMap<String, String>, title: &str) -> Option<&'a String> {
    idx.get(&norm_title(title))
}

fn verified_path() -> std::path::PathBuf {
    index_path().with_file_name("aniboom-verified.json")
}

pub fn load_verified() -> HashMap<String, bool> {
    std::fs::read_to_string(verified_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_verified(map: &HashMap<String, bool>) {
    if let Some(dir) = verified_path().parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string(map) {
        let _ = std::fs::write(verified_path(), json);
    }
}

pub fn slug_id(slug: &str) -> Option<&str> {
    slug.rsplit('-').next().filter(|s| s.chars().all(|c| c.is_ascii_digit()))
}

/// Есть ли у тайтла реальный AniBoom-плеер (а не просто карточка в каталоге AnimeGO).
pub async fn has_aniboom(animego_id: &str) -> Result<bool, String> {
    let http = client();
    let html = fetch_player(&http, &format!("{BASE}/player/{animego_id}")).await?;
    if html.contains("Слишком много запросов") {
        return Err("rate".into());
    }
    Ok(html.contains("data-provider-slug=\"aniboom\""))
}

fn map_path() -> std::path::PathBuf {
    index_path().with_file_name("aniboom-map.json")
}

pub fn load_map() -> HashMap<String, String> {
    std::fs::read_to_string(map_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn map_insert(release_id: i64, animego_id: &str) {
    let mut map = load_map();
    map.insert(release_id.to_string(), animego_id.to_string());
    if let Some(dir) = map_path().parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string(&map) {
        let _ = std::fs::write(map_path(), json);
    }
}

pub fn map_get(release_id: i64) -> Option<String> {
    load_map().get(&release_id.to_string()).cloned()
}

pub async fn verify_one(animego_id: &str) -> bool {
    let mut cache = load_verified();
    if let Some(v) = cache.get(animego_id) {
        return *v;
    }
    match has_aniboom(animego_id).await {
        Ok(ok) => {
            cache.insert(animego_id.to_string(), ok);
            save_verified(&cache);
            ok
        }
        Err(_) => false,
    }
}

/// Проверяет пачку animego-id (с кэшем) и возвращает те, где AniBoom реально есть.
/// При 429 останавливаемся, чтобы не усугублять лимит.
pub async fn verify_ids(ids: Vec<String>) -> std::collections::HashSet<String> {
    let mut cache = load_verified();
    let mut out = std::collections::HashSet::new();
    let mut todo = Vec::new();
    for id in ids {
        match cache.get(&id) {
            Some(true) => {
                out.insert(id);
            }
            Some(false) => {}
            None => todo.push(id),
        }
    }
    todo.sort();
    todo.dedup();
    todo.truncate(4);
    let mut checked = 0usize;
    let mut errs = 0usize;
    for id in todo {
        if checked > 0 {
            tokio::time::sleep(std::time::Duration::from_millis(5000)).await;
        }
        match has_aniboom(&id).await {
            Ok(ok) => {
                cache.insert(id.clone(), ok);
                if ok {
                    out.insert(id);
                }
                checked += 1;
                errs = 0;
            }
            Err(e) => {
                checked += 1;
                errs += 1;
                if e.contains("429") {
                    break;
                }
            }
        }
    }
    if checked > 0 {
        save_verified(&cache);
    }
    out
}

fn norm_tokens(s: &str) -> Vec<String> {
    let clean: String = s
        .to_lowercase()
        .chars()
        .map(|c| if c == 'ё' { 'е' } else { c })
        .collect();
    clean
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(|t| t.to_string())
        .collect()
}

/// Поиск тайтла на AnimeGO по названию; лучший результат по совпадению слов.
pub async fn find(original: &str, ru: &str) -> Result<AniboomFind, String> {
    let http = client();
    for query in [original, ru] {
        let q = query.trim();
        if q.is_empty() {
            continue;
        }
        let url = format!("{BASE}/search/anime?q={}", urlencode(q));
        let html = http
            .get(&url)
            .headers(player_headers())
            .send()
            .await
            .map_err(|e| e.to_string())?
            .text()
            .await
            .map_err(|e| e.to_string())?;

        let re = Regex::new(r#"href="/anime/([a-z0-9\-]+?)-(\d+)""#).unwrap();
        let qtokens = norm_tokens(q);
        let mut best: Option<(f64, String, String, String)> = None;
        for c in re.captures_iter(&html) {
            let slug = c[1].to_string();
            let id = c[2].to_string();
            // убрать агрегаторные ссылки
            if slug.starts_with("top-") || slug == "random" {
                continue;
            }
            let stokens = norm_tokens(&slug);
            if stokens.is_empty() {
                continue;
            }
            let mut hits = 0;
            for qt in &qtokens {
                if stokens.iter().any(|s| s == qt) {
                    hits += 1;
                }
            }
            let mut score = hits as f64 / qtokens.len().max(1) as f64;
            // если в запросе есть номер части — он должен быть и в slug
            let qnum = qtokens.iter().filter(|t| t.chars().all(|c| c.is_ascii_digit())).count() > 0;
            if qnum {
                let has_num = stokens.iter().any(|t| t.chars().all(|c| c.is_ascii_digit()));
                score += if has_num { 0.25 } else { -0.25 };
            }
            if best.as_ref().map(|b| score > b.0).unwrap_or(true) {
                best = Some((score, id, slug, q.to_string()));
            }
        }
        if let Some((score, id, slug, _)) = best {
            if score >= 0.34 {
                return Ok(AniboomFind {
                    animego_id: id,
                    slug,
                    title: q.to_string(),
                });
            }
        }
    }
    Err("на AnimeGO ничего не нашлось".into())
}

/// Озвучки AniBoom для конкретного эпизода.
pub async fn voices(animego_id: &str, episode: i64) -> Result<Vec<AniboomVoice>, String> {
    let http = client();
    // страница эпизода 1 содержит карту «номер -> data-episode»
    let ep1_html = fetch_player(&http, &format!("{BASE}/player/{animego_id}")).await?;
    let ep_keys = episode_keys(&ep1_html);
    let key = ep_keys
        .iter()
        .find(|(n, _)| *n == episode)
        .map(|(_, k)| k.clone())
        .ok_or(format!("эпизод {episode} не найден на AnimeGO"))?;

    let page = if episode == 1 {
        ep1_html
    } else {
        fetch_player(&http, &format!("{BASE}/player/videos/{key}")).await?
    };

    let re = Regex::new(
        r#"data-player="([^"]+)"[^>]*?data-provider-slug="aniboom"[^>]*?data-translation-title="([^"]*)""#,
    )
    .unwrap();
    let mut out = Vec::new();
    for c in re.captures_iter(&page) {
        let embed = decode_entities(&c[1]);
        let name = decode_entities(&c[2]);
        let embed = if embed.starts_with("//") {
            format!("https:{embed}")
        } else {
            embed
        };
        // URL уже содержит нужный episode; нормализуем параметр
        let embed = set_query_param(&embed, "episode", &episode.to_string());
        out.push(AniboomVoice {
            translation: extract_query_param(&embed, "translation").unwrap_or_default(),
            name: if name.is_empty() { "AniBoom".into() } else { name },
            embed_url: embed,
        });
    }
    if out.is_empty() {
        return Err("AniBoom-озвучки для этого эпизода нет".into());
    }
    Ok(dedup(out))
}

/// Прямой поток из embed-страницы AniBoom.
pub async fn stream(embed_url: &str) -> Result<AniboomStream, String> {
    if !embed_url.starts_with("https://aniboom.one/embed/") {
        return Err("ожидается ссылка aniboom.one/embed/...".into());
    }
    let http = client();
    let mut h = player_headers();
    h.insert(
        reqwest::header::ACCEPT_LANGUAGE,
        HeaderValue::from_static("ru-RU,ru;q=0.9"),
    );
    let html = http
        .get(embed_url)
        .headers(h)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .text()
        .await
        .map_err(|e| e.to_string())?;

    let m = Regex::new(r#"data-parameters="([^"]+)""#)
        .unwrap()
        .captures(&html)
        .ok_or("data-parameters не найден на embed-странице")?;
    let raw = decode_entities(&m[1]);
    let data: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("data-parameters: {e}"))?;

    let src = |k: &str| -> Option<String> {
        data.get(k)
            .and_then(|v| v.as_str())
            .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
            .and_then(|v| v.get("src").and_then(|s| s.as_str()).map(|s| s.replace("\\/", "/")))
    };

    let hls_url = src("hls").ok_or("HLS-поток не найден")?;
    let dash_url = src("dash");

    Ok(AniboomStream {
        hls_url,
        dash_url,
        poster: data
            .get("poster")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        quality: data.get("qualityVideo").and_then(|v| v.as_i64()),
        duration: data.get("duration").and_then(|v| v.as_i64()),
    })
}

async fn fetch_player(http: &reqwest::Client, url: &str) -> Result<String, String> {
    let mut h = player_headers();
    h.insert(
        reqwest::header::HeaderName::from_static("x-requested-with"),
        HeaderValue::from_static("XMLHttpRequest"),
    );
    let resp = http
        .get(url)
        .headers(h)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;
    let text = resp.text().await.map_err(|e| e.to_string())?;
    // /player/{id} отдаёт JSON {"data":{"content": "...html..."}}
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
        if let Some(c) = v.pointer("/data/content").and_then(|x| x.as_str()) {
            return Ok(decode_entities(c));
        }
    }
    Ok(text)
}

fn episode_keys(html: &str) -> Vec<(i64, String)> {
    let re = Regex::new(r#"data-episode-number="(\d+)"[\s\S]{0,400}?data-episode="(\d+)""#).unwrap();
    let mut out = Vec::new();
    for c in re.captures_iter(html) {
        if let (Ok(n), Ok(k)) = (c[1].parse::<i64>(), c[2].parse::<i64>()) {
            if !out.iter().any(|(x, _)| *x == n) {
                out.push((n, k.to_string()));
            }
        }
    }
    out
}

fn set_query_param(url: &str, key: &str, val: &str) -> String {
    let (base, query) = match url.split_once('?') {
        Some((b, q)) => (b.to_string(), q.to_string()),
        None => (url.to_string(), String::new()),
    };
    let mut parts: Vec<String> = query
        .split('&')
        .filter(|p| !p.is_empty() && !p.starts_with(&format!("{key}=")))
        .map(|p| p.to_string())
        .collect();
    parts.push(format!("{key}={val}"));
    format!("{base}?{}", parts.join("&"))
}

fn extract_query_param(url: &str, key: &str) -> Option<String> {
    let query = url.split_once('?')?.1;
    query.split('&').find_map(|p| {
        let (k, v) = p.split_once('=')?;
        if k == key {
            Some(v.to_string())
        } else {
            None
        }
    })
}

fn dedup(v: Vec<AniboomVoice>) -> Vec<AniboomVoice> {
    let mut seen: HashMap<String, ()> = HashMap::new();
    v.into_iter()
        .filter(|x| seen.insert(x.translation.clone(), ()).is_none())
        .collect()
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

