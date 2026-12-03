//! Resolve Kodik embed page → direct stream (tokenless algorithm,
//! reference: https://github.com/YaNesyTortiK/AnimeParsers, no code reuse).

use base64::Engine;
use regex::Regex;
use serde::Serialize;
use serde_json::Value;

const UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KodikResolved {
    pub hls_url: Option<String>,
    pub mp4_url: Option<String>,
    pub quality: u16,
    pub skip: Option<SkipMarks>,
}

fn client() -> reqwest::Client {
    let mut b = reqwest::Client::builder()
        .user_agent(UA)
        .timeout(std::time::Duration::from_secs(20));
    if let Some(p) = crate::anixart::active_proxy() {
        if let Ok(px) = reqwest::Proxy::all(&p) {
            b = b.proxy(px);
        }
    }
    b.build().expect("kodik client")
}

/// rot-N letters, then base64 → URL; ищем вариант, дающий mp4/hls ссылку.
fn convert(encoded: &str) -> Option<String> {
    let b64 = base64::engine::general_purpose::STANDARD;
    for rot in 0..26u8 {
        let shifted: String = encoded
            .chars()
            .map(|c| {
                if c.is_ascii_alphabetic() {
                    let (base, idx) = if c.is_ascii_uppercase() {
                        (b'A', c as u8 - b'A')
                    } else {
                        (b'a', c as u8 - b'a')
                    };
                    let ni = (idx + rot as u8) % 26;
                    (base + ni) as char
                } else {
                    c
                }
            })
            .collect();
        let mut s = shifted;
        let pad = (4 - (s.len() % 4)) % 4;
        s.push_str(&"=".repeat(pad));
        if let Ok(decoded) = b64.decode(s.as_bytes()) {
            if let Ok(text) = String::from_utf8(decoded) {
                if text.contains("mp4:hls:manifest") || text.ends_with(".mp4") {
                    return Some(text);
                }
            }
        }
    }
    None
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkipRange {
    pub start: f64,
    pub end: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkipMarks {
    pub opening: Option<SkipRange>,
    pub ending: Option<SkipRange>,
}

fn parse_clock(s: &str) -> Option<f64> {
    let parts: Vec<&str> = s.trim().split(':').collect();
    let mut sec = 0f64;
    for p in parts {
        let v: f64 = p.parse().ok()?;
        sec = sec * 60.0 + v;
    }
    Some(sec)
}

/// Из embed-страницы Kodik: parseSkipButton("00:30-01:25,21:40-22:45", ...)
fn extract_skip(page: &str) -> Option<SkipMarks> {
    let re = Regex::new(r#"parseSkipButton\(\s*"([^"]*)""#).unwrap();
    let raw = re.captures(page)?.get(1)?.as_str().trim().to_string();
    if raw.is_empty() {
        return None;
    }
    let mut ranges: Vec<(f64, f64)> = Vec::new();
    for part in raw.split(',') {
        let mut bits = part.splitn(2, '-');
        let a = parse_clock(bits.next()?)?;
        let b = parse_clock(bits.next()?)?;
        if b - a >= 2.0 {
            ranges.push((a, b));
        }
    }
    if ranges.is_empty() {
        return None;
    }
    // первый близ начала — опенинг; последний у конца — эндинг
    let opening = ranges
        .first()
        .filter(|(a, _)| *a < 300.0)
        .map(|(a, b)| SkipRange { start: *a, end: *b });
    let ending = ranges
        .last()
        .filter(|(a, b)| *a > opening.as_ref().map(|o| o.end).unwrap_or(0.0))
        .map(|(a, b)| SkipRange { start: *a, end: *b });
    if opening.is_none() && ending.is_none() {
        return None;
    }
    Some(SkipMarks { opening, ending })
}

/// Парсер пути Kodik: /seria|video|movie|anime/{id}/{hash}/
pub fn parse_media_from_url(url: &str) -> Option<(String, String, String)> {
    let re = Regex::new(r"/(seria|video|movie|anime)/(\d+)/([0-9a-f]+)/i?").unwrap();
    let c = re.captures(url)?;
    Some((c[1].to_string(), c[2].to_string(), c[3].to_string()))
}

/// Качества у Kodik-медиа через /ftor (без расшифровки ссылок).
pub async fn qualities(embed_url: &str, vtype: &str, vid: &str, hash: &str) -> Result<Vec<u16>, String> {
    let mut b = reqwest::Client::builder()
        .user_agent(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        )
        .timeout(std::time::Duration::from_secs(12));
    if let Some(p) = crate::anixart::active_proxy() {
        if let Ok(px) = reqwest::Proxy::all(&p) {
            b = b.proxy(px);
        }
    }
    let http = b
        .build()
        .map_err(|e| e.to_string())?;
    let url = format!(
        "https://kodikplayer.com/ftor?type={}&hash={}&id={}",
        urlencode(vtype),
        urlencode(hash),
        urlencode(vid)
    );
    let resp = http
        .get(&url)
        .header(reqwest::header::REFERER, embed_url)
        .header(reqwest::header::ACCEPT, "application/json")
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;
    let payload: Value = resp.json().await.map_err(|e| e.to_string())?;
    let links = payload.get("links").and_then(|x| x.as_object()).ok_or("links")?;
    let mut out: Vec<u16> = Vec::new();
    for (q, _) in links {
        if let Ok(n) = q.trim_end_matches('p').parse::<u16>() {
            out.push(n);
        }
    }
    out.sort_unstable_by(|a, b| b.cmp(a));
    Ok(out)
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

fn rgp<'a>(re: &Regex, text: &'a str) -> Option<&'a str> {
    re.captures(text).map(|c| c.get(1).unwrap().as_str())
}

/// rot-18 букв (код AnixApp kodik-direct.js), затем base64 → URL
fn decrypt_src(src: &str) -> Option<String> {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD;
    let mut dec = String::with_capacity(src.len());
    for c in src.chars() {
        if c.is_ascii_alphabetic() {
            let code = c as u8;
            let upper = code <= b'Z';
            let shifted = code + 18;
            let base = if upper { b'Z' } else { b'z' };
            let wrapped = if base >= shifted { shifted } else { shifted - 26 };
            dec.push(wrapped as char);
        } else {
            dec.push(c);
        }
    }
    let bytes = b64.decode(dec.as_bytes()).ok()?;
    String::from_utf8(bytes).ok()
}

/// Прямые CDN-хосты Kodik (не трогаем)
fn is_plain_src(s: &str) -> bool {
    s.starts_with("//") || s.starts_with("http")
}

/// Для .mp4 на их CDN — HLS-манифест рядом
fn prefer_playable(url: &str) -> String {
    let abs = if url.starts_with("http") {
        url.to_string()
    } else {
        format!("https:{url}")
    };
    if abs.contains(":hls:") {
        return abs;
    }
    if (abs.contains("solodcdn") || abs.contains("kodik-storage") || abs.contains("zerocdn"))
        && abs.ends_with(".mp4")
    {
        return format!("{abs}:hls:manifest.m3u8");
    }
    abs
}

/// Полная цепочка: embed страница → ftor → ссылки.
pub async fn resolve(embed_url: &str) -> Result<KodikResolved, String> {
    if !embed_url.contains("kodik") {
        return Err("ожидается ссылка kodik".into());
    }
    let http = client();
    let page = http
        .get(embed_url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .text()
        .await
        .map_err(|e| e.to_string())?;

    if page.contains("promo-error") {
        return Err("Kodik: видео запрещено к просмотру в данной стране".into());
    }
    let skip = extract_skip(&page);

    // type/id/hash: из URL пути (надёжнее), фолбэк — из HTML
    let path_re = Regex::new(r"/(seria|video|movie|anime)/(\d+)/([0-9a-f]+)/i?").unwrap();
    let (video_type, video_id, hash) = if let Some(c) = path_re.captures(embed_url) {
        (c[1].to_string(), c[2].to_string(), c[3].to_string())
    } else {
        let h = rgp(&Regex::new(r#"\w+\.hash\s*=\s*'([^']+)'"#).unwrap(), &page)
            .ok_or("hash не найден")?
            .to_string();
        let v = rgp(&Regex::new(r#"\w+\.id\s*=\s*'([^']+)'"#).unwrap(), &page)
            .ok_or("id не найден")?
            .to_string();
        let t = rgp(&Regex::new(r#"\w+\.type\s*=\s*'([^']+)'"#).unwrap(), &page)
            .ok_or("type не найден")?
            .to_string();
        (t, v, h)
    };

    // современный эндпоинт Kodik
    let ftor_url = format!(
        "https://kodikplayer.com/ftor?type={}&hash={}&id={}",
        urlencode(&video_type),
        urlencode(&hash),
        urlencode(&video_id)
    );
    let resp = http
        .get(&ftor_url)
        .header(reqwest::header::REFERER, embed_url)
        .header(reqwest::header::ACCEPT, "application/json")
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;
    let payload: Value = resp.json().await.map_err(|e| e.to_string())?;
    let links = payload.get("links").and_then(|x| x.as_object()).ok_or("links не найдены")?;

    // максимальное доступное качество (расшифровка src)
    let mut best: Option<(u16, String)> = None;
    for (q, arr) in links {
        let qn: u16 = match q.trim_end_matches('p').parse() {
            Ok(v) => v,
            Err(_) => continue,
        };
        if let Some(src) = arr
            .as_array()
            .and_then(|a| a.first())
            .and_then(|x| x.get("src"))
            .and_then(|x| x.as_str())
        {
            if best.as_ref().map(|b| qn > b.0).unwrap_or(true) {
                let decoded = if is_plain_src(src) {
                    Some(src.to_string())
                } else {
                    decrypt_src(src)
                };
                if let Some(d) = decoded {
                    best = Some((qn, d));
                }
            }
        }
    }
    let (quality, src) = best.ok_or("потоки не найдены")?;

    let mut hls = None;
    let mut mp4 = None;
    let playable = prefer_playable(&src);
    if playable.contains(":hls:") || playable.ends_with(".m3u8") {
        hls = Some(playable);
    } else {
        mp4 = Some(playable);
    }

    Ok(KodikResolved {
        hls_url: hls,
        mp4_url: mp4,
        quality,
        skip,
    })
}
