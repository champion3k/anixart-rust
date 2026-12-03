//! HD-кадры с Shikimori: у Anixart скриншоты только 600x450,
//! Shikimori отдаёт оригиналы (1280x720+). Матч по названию.

use regex::Regex;
use serde_json::Value;

const SHIKI: &str = "https://shikimori.one";

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent("AnixDesktop/0.1 (Windows; +https://github.com/vladt)")
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .expect("shiki client")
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

fn tokens(s: &str) -> Vec<String> {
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

pub async fn hd_screenshots(original: &str, ru: &str) -> Result<Vec<String>, String> {
    let http = client();
    for q in [original, ru] {
        let q = q.trim();
        if q.len() < 3 {
            continue;
        }
        if let Some(list) = try_search(&http, q).await {
            return Ok(list);
        }
    }
    Err("HD-кадры не найдены".into())
}

async fn try_search(http: &reqwest::Client, q: &str) -> Option<Vec<String>> {
    let url = format!("{SHIKI}/api/animes?search={}&limit=5", urlencode(q));
    let resp = http.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let list: Value = resp.json().await.ok()?;
    let arr = list.as_array()?;
    let qtok = tokens(q);
    let mut best: Option<(f64, i64)> = None;
    for item in arr {
        let id = item.get("id").and_then(|x| x.as_i64())?;
        let name = format!(
            "{} {}",
            item.get("name").and_then(|x| x.as_str()).unwrap_or(""),
            item.get("russian").and_then(|x| x.as_str()).unwrap_or("")
        );
        let t = tokens(&name);
        if t.is_empty() {
            continue;
        }
        let hits = qtok
            .iter()
            .filter(|qt| t.iter().any(|s| s == *qt))
            .count();
        let score = hits as f64 / qtok.len().max(1) as f64;
        if best.as_ref().map(|b| score > b.0).unwrap_or(true) {
            best = Some((score, id));
        }
    }
    let (_, id) = best?;
    if best.unwrap().0 < 0.34 {
        return None;
    }

    let shots: Value = http
        .get(format!("{SHIKI}/api/animes/{id}/screenshots"))
        .send()
        .await
        .ok()?
        .json()
        .await
        .ok()?;
    let arr = shots.as_array()?;
    let mut out = Vec::new();
    let re_bad = Regex::new(r"(?i)\.(svg|gif)$").unwrap();
    for s in arr {
        if let Some(u) = s.get("original").and_then(|x| x.as_str()) {
            if re_bad.is_match(u) {
                continue;
            }
            let full = if u.starts_with("http") {
                u.to_string()
            } else {
                format!("{SHIKI}{u}")
            };
            out.push(full);
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}
