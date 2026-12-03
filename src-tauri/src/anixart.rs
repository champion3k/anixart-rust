// Anixart API client: mirror failover, auth, catalog.
// Protocol reference: https://github.com/Maks1mio/anixapi (read-only reference, no code reuse).

use futures::future::join_all;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::RwLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use thiserror::Error;
use tokio::sync::Mutex as TMutex;

pub const USER_AGENT: &str =
    "AnixartApp/10.5-26101718 (Android 9; SDK 28; x86_64; ROG ASUS AI2201_B; ru)";

pub const MIRRORS: &[&str] = &[
    "https://api-s.anixsekai.com",
    "https://api-s2.anixsekai.com",
    "https://api.anixsekai.com",
    "https://api.anixart.app",
];

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("network: {0}")]
    Network(String),
    #[error("http {0}")]
    Http(u16),
    #[error("превышен лимит запросов — подождите {0} с")]
    RateLimited(u64),
    #[error("Доступ ограничен (403). Похоже, ваш IP временно заблокирован Anixart — подождите 10–30 минут или смените сеть/VPN.")]
    Blocked,
    #[error("api code {0}")]
    Api(i64),
    #[error("decode: {0}")]
    Parse(String),
    #[error("empty response")]
    Empty,
}

fn parse<T: DeserializeOwned>(v: Value) -> Result<T, ApiError> {
    serde_json::from_value(v).map_err(|e| ApiError::Parse(e.to_string()))
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Named {
    pub id: i64,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Release {
    pub id: i64,
    pub title_ru: Option<String>,
    pub title_original: Option<String>,
    pub title_alt: Option<String>,
    pub image: Option<String>,
    pub poster: Option<String>,
    pub poster_animation: Option<String>,
    pub grade: Option<f64>,
    pub year: Option<String>,
    pub genres: Option<String>,
    pub description: Option<String>,
    pub episodes_total: Option<i64>,
    pub episodes_released: Option<i64>,
    pub is_adult: Option<bool>,
    pub age_rating: Option<i64>,
    pub rating: Option<i64>,
    pub favorites_count: Option<i64>,
    pub vote_count: Option<i64>,
    pub comments_count: Option<i64>,
    pub duration: Option<i64>,
    pub release_date: Option<String>,
    pub category: Option<Named>,
    pub status: Option<Named>,
    pub screenshots: Vec<String>,
    pub screenshot_images: Vec<String>,
    pub screenshot_animations: Vec<Option<String>>,
    pub is_play_disabled: bool,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct Pageable {
    code: i64,
    content: Vec<Release>,
}

#[derive(Debug, Serialize)]
pub struct Rail {
    pub title: String,
    pub items: Vec<Release>,
}

#[derive(Debug, Serialize)]
pub struct DayRail {
    pub day: String,
    pub items: Vec<Release>,
}

#[derive(Debug, Serialize)]
pub struct Home {
    pub hero: Option<Release>,
    pub rails: Vec<Rail>,
}

#[derive(Debug, Serialize)]
pub struct Banner {
    pub genre: String,
    pub release: Release,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct EpisodeType {
    pub id: i64,
    pub name: Option<String>,
    pub is_sub: bool,
    pub workers: Option<String>,
    pub episodes_count: i64,
    pub icon: Option<String>,
    pub pinned: bool,
    pub quality: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct EpisodeSource {
    pub id: i64,
    pub name: Option<String>,
    pub episodes_count: i64,
    #[serde(rename = "type")]
    pub kind: Option<Named>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Episode {
    #[serde(rename = "releaseId")]
    pub release_id: i64,
    #[serde(rename = "sourceId")]
    pub source_id: i64,
    pub position: i64,
    pub name: Option<String>,
    pub url: Option<String>,
    pub iframe: bool,
    pub quality: i64,
    pub is_filler: bool,
    pub is_watched: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerEntry {
    pub type_id: i64,
    pub type_name: Option<String>,
    pub is_sub: bool,
    pub workers: Option<String>,
    pub source_id: i64,
    pub source_name: Option<String>,
    pub episodes_count: i64,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct TypesResponse {
    code: i64,
    types: Vec<EpisodeType>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct SourcesResponse {
    code: i64,
    sources: Vec<EpisodeSource>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct EpisodesResponse {
    code: i64,
    episodes: Vec<Episode>,
}

#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    /// клиент с внешним прокси (только для API Anixart)
    proxied: std::sync::Arc<RwLock<Option<(String, reqwest::Client)>>>,
    base: std::sync::Arc<RwLock<usize>>,
    token: std::sync::Arc<RwLock<Option<String>>>,
    /// глобальный троттлинг: не чаще MIN_GAP между запросами
    gate: std::sync::Arc<TMutex<Instant>>,
    shared: std::sync::Arc<()>,
}

const MIN_GAP: Duration = Duration::from_millis(160);
const MAX_RETRY_WAIT: u64 = 8;

static ACTIVE_PROXY: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);

/// Активный прокси (для Kodik/картинок — чтобы гео-блок не мешал).
pub fn active_proxy() -> Option<String> {
    ACTIVE_PROXY.read().unwrap().clone()
}

fn set_active_proxy(u: Option<String>) {
    *ACTIVE_PROXY.write().unwrap() = u;
}

fn proxy_file() -> Option<std::path::PathBuf> {
    std::env::var("APPDATA")
        .ok()
        .map(|p| std::path::PathBuf::from(p).join("Anix").join("proxy.txt"))
}

fn saved_proxy() -> Option<String> {
    let s = std::fs::read_to_string(proxy_file()?).ok()?;
    let s = s.trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn make_http(proxy: Option<&str>) -> reqwest::Client {
    let mut b = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(15))
        .connect_timeout(Duration::from_secs(6))
        .pool_idle_timeout(Duration::from_secs(90));
    if let Some(p) = proxy {
        if let Ok(px) = reqwest::Proxy::all(p) {
            b = b.proxy(px);
        }
    }
    b.build().expect("reqwest client")
}

impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}

impl Client {
    pub fn new() -> Self {
        let http = make_http(None);
        let proxied = saved_proxy().map(|u| {
            let c = make_http(Some(&u));
            (u, c)
        });
        if let Some((u, _)) = &proxied {
            set_active_proxy(Some(u.clone()));
        }
        Self {
            http,
            proxied: std::sync::Arc::new(RwLock::new(proxied)),
            base: std::sync::Arc::new(RwLock::new(0)),
            token: std::sync::Arc::new(RwLock::new(None)),
            gate: std::sync::Arc::new(TMutex::new(Instant::now() - Duration::from_secs(60))),
            shared: std::sync::Arc::new(()),
        }
    }

    /// активный HTTP-клиент: с прокси для API Anixart, если он задан
    fn http(&self) -> reqwest::Client {
        if let Some((_, c)) = self.proxied.read().unwrap().as_ref() {
            return c.clone();
        }
        self.http.clone()
    }

    pub fn set_proxy(&self, url: Option<String>) -> Result<(), String> {
        let next = match url {
            Some(u) => {
                let u = u.trim().to_string();
                if !(u.starts_with("http://")
                    || u.starts_with("https://")
                    || u.starts_with("socks5://")
                    || u.starts_with("socks5h://"))
                {
                    return Err("URL прокси: http(s):// или socks5(h)://".into());
                }
                reqwest::Proxy::all(&u).map_err(|e| e.to_string())?;
                let c = make_http(Some(&u));
                Some((u, c))
            }
            None => None,
        };
        if let Some((u, _)) = &next {
            if let Some(f) = proxy_file() {
                if let Some(dir) = f.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let _ = std::fs::write(f, u);
            }
        } else if let Some(f) = proxy_file() {
            let _ = std::fs::remove_file(f);
        }
        *self.proxied.write().unwrap() = next.clone();
        set_active_proxy(next.map(|(u, _)| u));
        Ok(())
    }

    /// Дешёвый клон для параллельных задач (общий throttle/статус зеркал).
    pub fn shared(&self) -> Client {
        Client {
            http: self.http.clone(),
            proxied: self.proxied.clone(),
            base: self.base.clone(),
            token: self.token.clone(),
            gate: self.gate.clone(),
            shared: self.shared.clone(),
        }
    }

    pub fn set_token(&self, token: Option<String>) {
        *self.token.write().unwrap() = token;
    }

    pub fn has_token(&self) -> bool {
        self.token.read().unwrap().is_some()
    }

    async fn throttle(&self) {
        let mut last = self.gate.lock().await;
        let elapsed = last.elapsed();
        if elapsed < MIN_GAP {
            tokio::time::sleep(MIN_GAP - elapsed).await;
        }
        *last = Instant::now();
    }

    pub async fn call(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<Value>,
        query: Option<Vec<(String, String)>>,
    ) -> Result<Value, ApiError> {
        let start = *self.base.read().unwrap();
        let len = MIRRORS.len();
        let mut i = 0usize;
        let mut retried_429 = false;
        let mut last = ApiError::Empty;
        while i < len {
            let idx = (start + i) % len;
            self.throttle().await;
            let url = format!("{}{}", MIRRORS[idx], path);
            let mut rb = self.http().request(method.clone(), &url);
            if let Some(q) = &query {
                for (k, v) in q {
                    rb = rb.query(&[(k, v)]);
                }
            }
            if let Some(t) = self.token.read().unwrap().clone() {
                rb = rb.query(&[("token", t)]);
            }
            if let Some(b) = &body {
                rb = rb.json(b);
            }
            match rb.send().await {
                Ok(resp) => {
                    let status = resp.status().as_u16();
                    if status == 429 {
                        // рейт-лимит: failover только усложнит — ждём и повторяем этот же хост
                        if retried_429 {
                            return Err(ApiError::RateLimited(3));
                        }
                        retried_429 = true;
                        let wait = resp
                            .headers()
                            .get("retry-after")
                            .and_then(|v| v.to_str().ok())
                            .and_then(|v| v.trim().parse::<u64>().ok())
                            .unwrap_or(2)
                            .clamp(1, MAX_RETRY_WAIT);
                        tokio::time::sleep(Duration::from_secs(wait)).await;
                        continue; // тот же idx
                    }
                    // прочие сбои зеркала: пробуем следующее
                    // (403 у некоторых зеркал — WAF/гео; нормальные ошибки приходят JSON-кодом)
                    if status == 408 || status == 403 || status >= 500 {
                        last = if status == 403 { ApiError::Blocked } else { ApiError::Http(status) };
                        i += 1;
                        continue;
                    }
                    if status >= 400 {
                        return Err(ApiError::Http(status));
                    }
                    let text = resp
                        .text()
                        .await
                        .map_err(|e| ApiError::Network(e.to_string()))?;
                    if text.trim().is_empty() {
                        last = ApiError::Empty;
                        i += 1;
                        continue;
                    }
                    let v: Value = serde_json::from_str(&text)
                        .map_err(|e| ApiError::Parse(format!("json: {e}")))?;
                    *self.base.write().unwrap() = idx; // sticky mirror
                    return Ok(v);
                }
                Err(e) => {
                    last = ApiError::Network(e.to_string());
                    i += 1;
                    continue;
                }
            }
        }
        Err(last)
    }

    pub async fn random_release(&self) -> Result<Release, ApiError> {
        let v = self
            .call(reqwest::Method::GET, "/release/random", None, None)
            .await?;
        let r: Value = v;
        r.get("release")
            .cloned()
            .map(parse)
            .transpose()?
            .ok_or(ApiError::Empty)
    }

    pub async fn release(&self, id: i64) -> Result<Release, ApiError> {
        let v = self
            .call(
                reqwest::Method::GET,
                &format!("/release/{id}?extended_mode=true"),
                None,
                None,
            )
            .await?;
        v.get("release")
            .cloned()
            .map(parse)
            .transpose()?
            .ok_or(ApiError::Empty)
    }

    pub async fn filter(&self, page: i64, body: Value) -> Result<Vec<Release>, ApiError> {
        let v = self
            .call(
                reqwest::Method::POST,
                &format!("/filter/{page}"),
                Some(body),
                None,
            )
            .await?;
        Ok(parse::<Pageable>(v)?.content)
    }

    pub async fn schedule(&self) -> Result<Vec<DayRail>, ApiError> {
        const DAYS: [&str; 7] = [
            "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday",
        ];
        const DAYS_RU: [&str; 7] = [
            "Понедельник",
            "Вторник",
            "Среда",
            "Четверг",
            "Пятница",
            "Суббота",
            "Воскресенье",
        ];
        let v = self
            .call(reqwest::Method::GET, "/schedule", None, None)
            .await?;
        let mut out = Vec::new();
        for (i, key) in DAYS.iter().enumerate() {
            if let Some(arr) = v.get(*key).and_then(|x| x.as_array()) {
                let items: Vec<Release> = arr
                    .iter()
                    .filter_map(|x| parse(x.clone()).ok())
                    .collect();
                out.push(DayRail {
                    day: DAYS_RU[i].to_string(),
                    items,
                });
            }
        }
        Ok(out)
    }

    pub async fn sign_in(&self, login: &str, password: &str) -> Result<Value, ApiError> {
        let start = *self.base.read().unwrap();
        let len = MIRRORS.len();
        let mut i = 0usize;
        let mut retried_429 = false;
        let mut last = ApiError::Empty;
        while i < len {
            let idx = (start + i) % len;
            self.throttle().await;
            let url = format!("{}/auth/signIn", MIRRORS[idx]);
            let form = [("login", login), ("password", password)];
            match self.http().post(&url).form(&form).send().await {
                Ok(resp) => {
                    let status = resp.status().as_u16();
                    if status == 429 {
                        if retried_429 {
                            return Err(ApiError::RateLimited(3));
                        }
                        retried_429 = true;
                        let wait = resp
                            .headers()
                            .get("retry-after")
                            .and_then(|v| v.to_str().ok())
                            .and_then(|v| v.trim().parse::<u64>().ok())
                            .unwrap_or(2)
                            .clamp(1, MAX_RETRY_WAIT);
                        tokio::time::sleep(Duration::from_secs(wait)).await;
                        continue;
                    }
                    if status == 408 || status == 403 || status >= 500 {
                        last = if status == 403 { ApiError::Blocked } else { ApiError::Http(status) };
                        i += 1;
                        continue;
                    }
                    if status >= 400 {
                        return Err(ApiError::Http(status));
                    }
                    let text = resp
                        .text()
                        .await
                        .map_err(|e| ApiError::Network(e.to_string()))?;
                    if text.trim().is_empty() {
                        last = ApiError::Empty;
                        i += 1;
                        continue;
                    }
                    let v: Value = serde_json::from_str(&text)
                        .map_err(|e| ApiError::Parse(format!("json: {e}")))?;
                    *self.base.write().unwrap() = idx;
                    return Ok(v);
                }
                Err(e) => {
                    last = ApiError::Network(e.to_string());
                    i += 1;
                    continue;
                }
            }
        }
        Err(last)
    }

    /// POST с произвольным телом (form-urlencoded / multipart): профиль, настройки.
    async fn post_body<F>(&self, path: &str, make: F) -> Result<Value, ApiError>
    where
        F: Fn(reqwest::RequestBuilder) -> reqwest::RequestBuilder,
    {
        let start = *self.base.read().unwrap();
        let len = MIRRORS.len();
        let mut last = ApiError::Empty;
        for i in 0..len {
            let idx = (start + i) % len;
            self.throttle().await;
            let url = format!("{}{}", MIRRORS[idx], path);
            let mut rb = self.http().post(&url);
            if let Some(t) = self.token.read().unwrap().clone() {
                rb = rb.query(&[("token", t)]);
            }
            rb = make(rb);
            match rb.send().await {
                Ok(resp) => {
                    let status = resp.status().as_u16();
                    if status == 403 || status == 408 || status >= 500 {
                        last = if status == 403 {
                            ApiError::Blocked
                        } else {
                            ApiError::Http(status)
                        };
                        continue;
                    }
                    if status >= 400 {
                        return Err(ApiError::Http(status));
                    }
                    let text = resp
                        .text()
                        .await
                        .map_err(|e| ApiError::Network(e.to_string()))?;
                    if text.trim().is_empty() {
                        last = ApiError::Empty;
                        continue;
                    }
                    let v: Value = serde_json::from_str(&text)
                        .map_err(|e| ApiError::Parse(format!("json: {e}")))?;
                    *self.base.write().unwrap() = idx;
                    return Ok(v);
                }
                Err(e) => {
                    last = ApiError::Network(e.to_string());
                }
            }
        }
        Err(last)
    }

    /// POST application/x-www-form-urlencoded
    pub async fn call_form(
        &self,
        path: &str,
        form: Vec<(String, String)>,
    ) -> Result<Value, ApiError> {
        self.post_body(path, |rb| rb.form(&form)).await
    }

    /// POST multipart/form-data с полем image (аватар)
    pub async fn call_image(
        &self,
        path: &str,
        bytes: Vec<u8>,
        filename: &str,
    ) -> Result<Value, ApiError> {
        let boundary = "----anixboundary7f3a";
        let mut body = Vec::new();
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"image\"; filename=\"{filename}\"\r\nContent-Type: image/jpeg\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(&bytes);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let ct = format!("multipart/form-data; boundary={boundary}");
        self.post_body(path, |rb| {
            rb.header(reqwest::header::CONTENT_TYPE, ct.clone())
                .body(body.clone())
        })
        .await
    }

    /// Загрузка картинки (постер/аватар) через активный прокси API.
    pub async fn image(&self, url: &str) -> Result<(String, Vec<u8>), ApiError> {
        let resp = self
            .http()
            .get(url)
            .header(reqwest::header::REFERER, "https://anixart.tv/")
            .send()
            .await
            .map_err(|e| ApiError::Network(e.to_string()))?;
        if !resp.status().is_success() {
            return Err(ApiError::Http(resp.status().as_u16()));
        }
        let ct = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("image/jpeg")
            .to_string();
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| ApiError::Network(e.to_string()))?;
        if bytes.len() > 12 * 1024 * 1024 {
            return Err(ApiError::Parse("image too large".into()));
        }
        Ok((ct, bytes.to_vec()))
    }

    pub async fn episode_types(&self, release_id: i64) -> Result<Vec<EpisodeType>, ApiError> {
        let v = self
            .call(
                reqwest::Method::GET,
                &format!("/episode/{release_id}"),
                None,
                None,
            )
            .await?;
        Ok(parse::<TypesResponse>(v)?.types)
    }

    pub async fn episode_sources(
        &self,
        release_id: i64,
        type_id: i64,
    ) -> Result<Vec<EpisodeSource>, ApiError> {
        let v = self
            .call(
                reqwest::Method::GET,
                &format!("/episode/{release_id}/{type_id}"),
                None,
                None,
            )
            .await?;
        Ok(parse::<SourcesResponse>(v)?.sources)
    }

    pub async fn episodes(
        &self,
        release_id: i64,
        type_id: i64,
        source_id: i64,
    ) -> Result<Vec<Episode>, ApiError> {
        let v = self
            .call(
                reqwest::Method::GET,
                &format!("/episode/{release_id}/{type_id}/{source_id}"),
                None,
                None,
            )
            .await?;
        Ok(parse::<EpisodesResponse>(v)?.episodes)
    }

    /// Все комбинации «источник + озвучка» релиза — для меню смены плеера.
    pub async fn player_map(&self, release_id: i64) -> Result<Vec<PlayerEntry>, ApiError> {
        let types = self.episode_types(release_id).await?;
        let fs = types.iter().take(15).map(|t| {
            let tid = t.id;
            let tname = t.name.clone();
            let sub = t.is_sub;
            let workers = t.workers.clone();
            let tec = t.episodes_count;
            async move {
                let sources = self.episode_sources(release_id, tid).await.unwrap_or_default();
                (tid, tname, sub, workers, tec, sources)
            }
        });
        let mut out = Vec::new();
        for (tid, tname, sub, workers, tec, sources) in join_all(fs).await {
            for s in sources {
                out.push(PlayerEntry {
                    type_id: tid,
                    type_name: tname.clone(),
                    is_sub: sub,
                    workers: workers.clone(),
                    source_id: s.id,
                    source_name: s.name.clone(),
                    episodes_count: if s.episodes_count > 0 { s.episodes_count } else { tec },
                });
            }
        }
        Ok(out)
    }

    pub async fn banner(&self, genre: &str) -> Result<Banner, ApiError> {
        // популярные релизы жанра (в списке кадров нет — кадры только в /release/{id})
        let mut candidates: Vec<Release> = Vec::new();
        for p in [1, 2] {
            candidates.extend(
                self.filter(p, json!({"genres": [genre], "sort": 3}))
                    .await
                    .unwrap_or_default(),
            );
        }
        if candidates.is_empty() {
            return Err(ApiError::Empty);
        }
        candidates.truncate(8);

        // детали параллельно, оставляем тайтлы с кадрами
        let detail_fs = candidates.iter().map(|r| async move { self.release(r.id).await.ok() });
        let details: Vec<Release> = join_all(detail_fs)
            .await
            .into_iter()
            .flatten()
            .collect();
        let shot_count = |r: &Release| r.screenshots.len() + r.screenshot_images.len();
        let good: Vec<Release> = details
            .iter()
            .filter(|r| shot_count(r) >= 3)
            .cloned()
            .collect();
        let pool: Vec<Release> = if good.is_empty() {
            details
                .into_iter()
                .filter(|r| shot_count(r) >= 1)
                .collect()
        } else {
            good
        };
        if pool.is_empty() {
            return Err(ApiError::Empty);
        }

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as usize)
            .unwrap_or(0);
        let idx = nanos % pool.len();
        Ok(Banner {
            genre: genre.to_string(),
            release: pool[idx].clone(),
        })
    }

    pub async fn home(&self) -> Result<Home, ApiError> {
        let rail_specs: [(&str, Value); 6] = [
            ("Сейчас выходит", json!({"status_id": 2, "sort": 0})),
            ("Популярное", json!({"sort": 3})),
            ("С высоким рейтингом", json!({"sort": 1})),
            ("Фильмы", json!({"category_id": 2, "sort": 3})),
            ("OVA и спешлы", json!({"category_id": 3, "sort": 3})),
            ("Завершённые", json!({"status_id": 1, "sort": 3})),
        ];

        // Шапка — только новинки (свежие обновления среди выходящих).
        // Выбор стабилен в течение дня: не меняется при перезагрузке страницы.
        let hero_f = async {
            if let Ok(mut list) = self.filter(1, json!({ "status_id": 2, "sort": 0 })).await {
                list.sort_by_key(|r| r.id);
                if !list.is_empty() {
                    let seed = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis() as usize)
                        .unwrap_or(0);
                    let r = &list[seed % list.len()];
                    return self.release(r.id).await.ok();
                }
            }
            None
        };
        let rail_fs = rail_specs.iter().map(|(title, body)| {
            let body = body.clone();
            async move {
                let items = self.filter(1, body).await.unwrap_or_default();
                Rail {
                    title: (*title).to_string(),
                    items,
                }
            }
        });

        let (hero, rails) = tokio::join!(hero_f, join_all(rail_fs));
        Ok(Home {
            hero,
            rails: rails.into_iter().collect(),
        })
    }
}
