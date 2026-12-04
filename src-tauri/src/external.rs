//! Внешние плееры: поиск mpv / VLC / PotPlayer и запуск текущего потока.
//! URL передаётся отдельным аргументом, без shell — инъекция невозможна.

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Serialize)]
pub struct ExternalPlayer {
    pub id: String,
    pub label: String,
    pub path: String,
}

fn env_path(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from)
}

fn path_dirs() -> Vec<PathBuf> {
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default()
}

fn candidates(id: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let pf = env_path("ProgramFiles");
    let pf86 = env_path("ProgramFiles(x86)");
    let local = env_path("LOCALAPPDATA");
    match id {
        "mpv" => {
            for dir in path_dirs() {
                out.push(dir.join("mpv.exe"));
            }
            if let Some(p) = &local {
                out.push(p.join("Programs").join("mpv").join("mpv.exe"));
                out.push(p.join("mpv").join("mpv.exe"));
            }
            if let Some(p) = &pf {
                out.push(p.join("mpv").join("mpv.exe"));
            }
        }
        "vlc" => {
            if let Some(p) = &pf {
                out.push(p.join("VideoLAN").join("VLC").join("vlc.exe"));
            }
            if let Some(p) = &pf86 {
                out.push(p.join("VideoLAN").join("VLC").join("vlc.exe"));
            }
            if let Some(p) = &local {
                out.push(p.join("Programs").join("VideoLAN").join("VLC").join("vlc.exe"));
                out.push(p.join("Programs").join("VLC").join("vlc.exe"));
            }
        }
        "potplayer" => {
            if let Some(p) = &pf {
                out.push(p.join("DAUM").join("PotPlayer").join("PotPlayerMini64.exe"));
                out.push(p.join("DAUM").join("PotPlayer").join("PotPlayerMini.exe"));
            }
            if let Some(p) = &pf86 {
                out.push(p.join("DAUM").join("PotPlayer").join("PotPlayerMini.exe"));
            }
            if let Some(p) = &local {
                out.push(
                    p.join("Programs")
                        .join("DAUM")
                        .join("PotPlayer")
                        .join("PotPlayerMini64.exe"),
                );
                out.push(
                    p.join("Programs")
                        .join("DAUM")
                        .join("PotPlayer")
                        .join("PotPlayerMini.exe"),
                );
            }
        }
        _ => {}
    }
    out
}

fn find(id: &str) -> Option<PathBuf> {
    candidates(id).into_iter().find(|p| p.is_file())
}

pub fn detect() -> Vec<ExternalPlayer> {
    [
        ("mpv", "mpv"),
        ("vlc", "VLC"),
        ("potplayer", "PotPlayer"),
    ]
    .into_iter()
    .filter_map(|(id, label)| {
        find(id).map(|p| ExternalPlayer {
            id: id.to_string(),
            label: label.to_string(),
            path: p.to_string_lossy().into_owned(),
        })
    })
    .collect()
}

fn hms(sec: f64) -> String {
    let s = sec.max(0.0) as u64;
    format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
}

#[tauri::command]
pub fn api_external_players() -> Vec<ExternalPlayer> {
    detect()
}

#[tauri::command]
pub fn api_external_open(
    player: String,
    url: String,
    start: Option<f64>,
    referer: Option<String>,
    user_agent: Option<String>,
) -> Result<(), String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("внешний плеер поддерживает только http(s)-потоки".into());
    }
    if url.contains(['\n', '\r']) {
        return Err("некорректный URL".into());
    }
    let path = find(&player).ok_or_else(|| format!("{player} не найден"))?;
    let start = start.unwrap_or(0.0).max(0.0);
    let mut cmd = Command::new(&path);
    match player.as_str() {
        "mpv" => {
            if start > 0.5 {
                cmd.arg(format!("--start={start:.3}"));
            }
            if let Some(r) = referer.filter(|r| !r.is_empty()) {
                cmd.arg(format!("--referrer={r}"));
            }
            if let Some(ua) = user_agent.filter(|u| !u.is_empty()) {
                cmd.arg(format!("--user-agent={ua}"));
            }
            cmd.arg("--force-window=yes");
            cmd.arg("--");
        }
        "vlc" => {
            if start > 0.5 {
                cmd.arg(format!("--start-time={start:.0}"));
            }
            if let Some(r) = referer.filter(|r| !r.is_empty()) {
                cmd.arg(format!("--http-referrer={r}"));
            }
            if let Some(ua) = user_agent.filter(|u| !u.is_empty()) {
                cmd.arg(format!("--http-user-agent={ua}"));
            }
            cmd.arg("--no-video-title-show");
        }
        "potplayer" => {
            if start > 0.5 {
                cmd.arg(format!("/seek={}", hms(start)));
            }
        }
        _ => return Err("неизвестный плеер".into()),
    }
    cmd.arg(url);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("не удалось запустить {}: {e}", path.display()))
}

#[allow(dead_code)]
fn exists(p: &Path) -> bool {
    p.is_file()
}
