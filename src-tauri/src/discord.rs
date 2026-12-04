//! Discord Rich Presence через локальный IPC.
//! Клиент Discord должен быть запущен; при его отсутствии ошибки игнорируются.

use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};
use serde::Deserialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const CLIENT_ID: &str = "1378386112597796864";
const LOGO_URL: &str =
    "https://raw.githubusercontent.com/champion3k/anixart-rust/main/src-tauri/icons/128x128.png";
const RELEASES_URL: &str = "https://github.com/champion3k/anixart-rust/releases/latest";

#[derive(Debug, Clone, Deserialize)]
pub struct Presence {
    pub title: String,
    pub episode: String,
    pub position: f64,
    pub duration: f64,
    pub poster: Option<String>,
    pub paused: bool,
    pub url: Option<String>,
}

enum Cmd {
    Set(Presence),
    Browsing(String),
    Clear,
    Enabled(bool),
}

enum Last {
    Watch(Presence),
    Browse(String),
}

static TX: OnceLock<Sender<Cmd>> = OnceLock::new();
static CONNECTED: AtomicBool = AtomicBool::new(false);

pub fn init() {
    let (tx, rx) = channel::<Cmd>();
    if TX.set(tx).is_err() {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("discord-rpc".into())
        .spawn(move || run(rx));
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn fmt_time(sec: f64) -> String {
    let s = sec.max(0.0) as u64;
    let h = s / 3600;
    let m = (s % 3600) / 60;
    if h > 0 {
        format!("{h}:{m:02}:{:02}", s % 60)
    } else {
        format!("{m}:{:02}", s % 60)
    }
}

fn build_activity<'a>(p: &'a Presence, state: &'a str) -> activity::Activity<'a> {
    let mut a = activity::Activity::new()
        .details(&p.title)
        .state(state)
        .activity_type(activity::ActivityType::Watching);

    if !p.paused && p.duration > p.position + 1.0 {
        let now = now_secs();
        a = a.timestamps(
            activity::Timestamps::new()
                .start(now - p.position as i64)
                .end(now + (p.duration - p.position) as i64),
        );
    }

    let image = p
        .poster
        .as_deref()
        .filter(|u| u.starts_with("http"))
        .unwrap_or(LOGO_URL);
    a = a.assets(
        activity::Assets::new()
            .large_image(image)
            .large_text(&p.title),
    );

    if let Some(url) = p.url.as_deref().filter(|u| u.starts_with("http")) {
        a = a.buttons(vec![
            activity::Button::new("Открыть на Anixart", url),
            activity::Button::new("Скачать Anix", RELEASES_URL),
        ]);
    } else {
        a = a.buttons(vec![activity::Button::new("Скачать Anix", RELEASES_URL)]);
    }

    a
}

fn ensure(client: &mut Option<DiscordIpcClient>) -> bool {
    if client.is_some() {
        return true;
    }
    match DiscordIpcClient::new(CLIENT_ID) {
        Ok(mut c) => match c.connect() {
            Ok(()) => {
                *client = Some(c);
                true
            }
            Err(_) => false,
        },
        Err(_) => false,
    }
}

fn apply(client: &mut Option<DiscordIpcClient>, p: &Presence) {
    if !ensure(client) {
        CONNECTED.store(false, Ordering::Relaxed);
        return;
    }
    let state = if p.paused {
        format!("{} · пауза", p.episode)
    } else {
        format!("{} · {}", p.episode, fmt_time(p.position))
    };
    let ok = client
        .as_mut()
        .map(|c| c.set_activity(build_activity(p, &state)).is_ok())
        .unwrap_or(false);
    CONNECTED.store(ok, Ordering::Relaxed);
    if !ok {
        if let Some(mut c) = client.take() {
            let _ = c.close();
        }
    }
}

fn apply_browse(client: &mut Option<DiscordIpcClient>, page: &str) {
    if !ensure(client) {
        CONNECTED.store(false, Ordering::Relaxed);
        return;
    }
    let activity = activity::Activity::new()
        .details("Anix")
        .state(page)
        .activity_type(activity::ActivityType::Watching)
        .timestamps(activity::Timestamps::new().start(now_secs()))
        .assets(
            activity::Assets::new()
                .large_image(LOGO_URL)
                .large_text("Anix"),
        )
        .buttons(vec![activity::Button::new("Скачать Anix", RELEASES_URL)]);
    let ok = client
        .as_mut()
        .map(|c| c.set_activity(activity).is_ok())
        .unwrap_or(false);
    CONNECTED.store(ok, Ordering::Relaxed);
    if !ok {
        if let Some(mut c) = client.take() {
            let _ = c.close();
        }
    }
}

fn clear(client: &mut Option<DiscordIpcClient>) {
    CONNECTED.store(false, Ordering::Relaxed);
    if let Some(mut c) = client.take() {
        let _ = c.clear_activity();
        let _ = c.close();
    }
}

fn run(rx: Receiver<Cmd>) {
    let mut client: Option<DiscordIpcClient> = None;
    let mut enabled = true;
    let mut last: Option<Last> = None;

    loop {
        let cmd = match rx.recv_timeout(Duration::from_secs(30)) {
            Ok(c) => Some(c),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        };
        match cmd {
            Some(Cmd::Set(p)) => {
                if enabled {
                    last = Some(Last::Watch(p.clone()));
                    apply(&mut client, &p);
                }
            }
            Some(Cmd::Browsing(page)) => {
                if enabled {
                    last = Some(Last::Browse(page.clone()));
                    apply_browse(&mut client, &page);
                }
            }
            Some(Cmd::Clear) => {
                last = None;
                clear(&mut client);
            }
            Some(Cmd::Enabled(on)) => {
                enabled = on;
                if on {
                    match &last {
                        Some(Last::Watch(p)) => apply(&mut client, p),
                        Some(Last::Browse(page)) => apply_browse(&mut client, page),
                        None => {}
                    }
                } else {
                    last = None;
                    clear(&mut client);
                }
            }
            None => {
                // Discord мог перезапуститься — периодически переподключаемся.
                if enabled && client.is_none() {
                    match &last {
                        Some(Last::Watch(p)) => apply(&mut client, p),
                        Some(Last::Browse(page)) => apply_browse(&mut client, page),
                        None => {}
                    }
                }
            }
        }
    }
    clear(&mut client);
}

#[tauri::command]
pub fn api_discord_set(payload: Presence) {
    if let Some(tx) = TX.get() {
        let _ = tx.send(Cmd::Set(payload));
    }
}

#[tauri::command]
pub fn api_discord_browsing(page: String) {
    if let Some(tx) = TX.get() {
        let _ = tx.send(Cmd::Browsing(page));
    }
}

#[tauri::command]
pub fn api_discord_status() -> bool {
    CONNECTED.load(Ordering::Relaxed)
}

#[tauri::command]
pub fn api_discord_clear() {
    if let Some(tx) = TX.get() {
        let _ = tx.send(Cmd::Clear);
    }
}

#[tauri::command]
pub fn api_discord_enabled(enabled: bool) {
    if let Some(tx) = TX.get() {
        let _ = tx.send(Cmd::Enabled(enabled));
    }
}
