//! Download manager: HLS (parallel segments) and direct files into
//! %USERPROFILE%\Videos\Anix\{release_id}\. Offline playlists are served
//! by the local proxy (`/file?path=...`).

use futures::stream::StreamExt;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::io::AsyncWriteExt;

const UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const CONCURRENCY: usize = 6;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", tag = "status")]
pub enum JobState {
    Queued,
    Running {
        done: u64,
        total: u64,
        label: String,
    },
    Done {
        path: String,
        size: u64,
    },
    Failed {
        message: String,
    },
    Canceled,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: u64,
    pub release_id: i64,
    pub release_title: String,
    pub episode_name: String,
    pub position: i64,
    pub quality: u16,
    #[serde(rename = "status")]
    pub state: JobState,
}

struct JobInner {
    meta: Job,
    cancel: Arc<AtomicBool>,
}

pub struct Downloads {
    jobs: Arc<Mutex<Vec<Arc<Mutex<JobInner>>>>>,
    next_id: AtomicU64,
    root: PathBuf,
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(UA)
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .expect("dl client")
}

fn fmt_bytes(b: u64) -> String {
    if b >= 1 << 30 {
        format!("{:.1} GB", b as f64 / (1 << 30) as f64)
    } else if b >= 1 << 20 {
        format!("{:.1} MB", b as f64 / (1 << 20) as f64)
    } else {
        format!("{:.0} KB", b as f64 / (1 << 10) as f64)
    }
}

fn base_of(url: &str) -> &str {
    url.rsplit_once('/').map(|(b, _)| b).unwrap_or(url)
}

impl Downloads {
    pub fn new() -> Self {
        let home = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".into());
        Self::from_root(PathBuf::from(home).join("Videos").join("Anix"))
    }

    fn from_root(root: PathBuf) -> Self {
        let mut jobs = Vec::new();
        let mut next_id = 1;
        if let Ok(releases) = std::fs::read_dir(&root) {
            for entry in releases.flatten() {
                let Ok(downloads) = std::fs::read_dir(entry.path()) else {
                    continue;
                };
                for download in downloads.flatten() {
                    let name = download.file_name();
                    let Some(id) = name.to_str()
                        .and_then(|s| s.strip_prefix("job-"))
                        .and_then(|s| s.parse::<u64>().ok())
                    else {
                        continue;
                    };
                    next_id = next_id.max(id.saturating_add(1));
                    let dir = download.path();
                    let job = std::fs::read(dir.join("job.json"))
                        .ok()
                        .and_then(|bytes| serde_json::from_slice::<Job>(&bytes).ok());
                    let Some(job) = job else {
                        continue;
                    };
                    let JobState::Done { path, .. } = &job.state else {
                        continue;
                    };
                    let media = Path::new(path);
                    if job.id == id && entry.file_name() == job.release_id.to_string().as_str()
                        && media.parent() == Some(dir.as_path()) && media.is_file()
                    {
                        jobs.push(Arc::new(Mutex::new(JobInner {
                            meta: job,
                            cancel: Arc::new(AtomicBool::new(false)),
                        })));
                    }
                }
            }
        }
        jobs.sort_by_key(|j| j.lock().unwrap().meta.id);
        Self {
            jobs: Arc::new(Mutex::new(jobs)),
            next_id: AtomicU64::new(next_id),
            root,
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn list(&self) -> Vec<Job> {
        self.jobs
            .lock()
            .unwrap()
            .iter()
            .map(|j| j.lock().unwrap().meta.clone())
            .collect()
    }

    fn set_state(&self, id: u64, state: JobState) {
        for j in self.jobs.lock().unwrap().iter() {
            let mut j = j.lock().unwrap();
            if j.meta.id == id {
                j.meta.state = state;
                return;
            }
        }
    }

    fn canceled(&self, id: u64) -> bool {
        for j in self.jobs.lock().unwrap().iter() {
            let j = j.lock().unwrap();
            if j.meta.id == id {
                return j.cancel.load(Ordering::Relaxed);
            }
        }
        true
    }
    pub fn cancel(&self, id: u64) {
        for j in self.jobs.lock().unwrap().iter() {
            let j = j.lock().unwrap();
            if j.meta.id == id {
                j.cancel.store(true, Ordering::Relaxed);
                return;
            }
        }
    }

    pub fn job_dir(&self, release_id: i64, id: u64) -> PathBuf {
        self.root.join(release_id.to_string()).join(format!("job-{id}"))
    }

    pub fn remove(&self, id: u64, delete_files: bool) -> Result<(), String> {
        let mut jobs = self.jobs.lock().unwrap();
        if let Some(pos) = jobs.iter().position(|j| j.lock().unwrap().meta.id == id) {
            {
                let job = jobs[pos].lock().unwrap();
                if matches!(job.meta.state, JobState::Queued | JobState::Running { .. }) {
                    return Err("Сначала отмените загрузку".into());
                }
                let dir = self.job_dir(job.meta.release_id, id);
                let result = if delete_files {
                    std::fs::remove_dir_all(dir)
                } else {
                    std::fs::remove_file(dir.join("job.json"))
                };
                if let Err(e) = result {
                    if e.kind() != std::io::ErrorKind::NotFound {
                        return Err(e.to_string());
                    }
                }
            }
            jobs.remove(pos);
        }
        Ok(())
    }

    pub async fn start(
        self: &Arc<Self>,
        release_id: i64,
        release_title: String,
        episode_name: String,
        position: i64,
        url: String,
        iframe: bool,
        provider: Option<String>,
    ) -> Result<u64, String> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let inner = Arc::new(Mutex::new(JobInner {
            meta: Job {
                id,
                release_id,
                release_title,
                episode_name,
                position,
                quality: 0,
                state: JobState::Queued,
            },
            cancel: Arc::new(AtomicBool::new(false)),
        }));
        self.jobs.lock().unwrap().push(Arc::clone(&inner));

        let this = Arc::clone(self);
        let dir = self.job_dir(release_id, id);
        tokio::spawn(async move {
            let res = if provider.as_deref() == Some("aniboom") {
                this.set_state(id, JobState::Running { done: 0, total: 0, label: "AniBoom…".into() });
                hls_run(this.clone(), id, &dir, position, url).await
            } else if iframe {
                match crate::kodik::resolve(&url).await {
                    Ok(r) => {
                        this.set_state(id, JobState::Running { done: 0, total: 0, label: "резолв Kodik…".into() });
                        if let Some(hls) = r.hls_url {
                            hls_run(this.clone(), id, &dir, position, hls).await
                        } else if let Some(mp4) = r.mp4_url {
                            direct_run(this.clone(), id, &dir, position, mp4).await
                        } else {
                            Err("поток не найден".into())
                        }
                    }
                    Err(e) => Err(e),
                }
            } else if url.contains(".m3u8") {
                hls_run(this.clone(), id, &dir, position, url).await
            } else {
                direct_run(this.clone(), id, &dir, position, url).await
            };
            let mut job = inner.lock().unwrap();
            if job.cancel.load(Ordering::Relaxed) {
                let _ = std::fs::remove_dir_all(&dir);
                job.meta.state = JobState::Canceled;
            } else {
                job.meta.state = match res {
                    Ok(state) => state,
                    Err(message) => JobState::Failed { message },
                };
                if matches!(job.meta.state, JobState::Done { .. }) {
                    let manifest = dir.join("job.json");
                    let temporary = dir.join("job.json.tmp");
                    let saved = serde_json::to_vec(&job.meta)
                        .map_err(|e| e.to_string())
                        .and_then(|bytes| std::fs::write(&temporary, bytes).map_err(|e| e.to_string()))
                        .and_then(|()| std::fs::rename(temporary, manifest).map_err(|e| e.to_string()));
                    if let Err(message) = saved {
                        job.meta.state = JobState::Failed { message };
                    }
                }
            }
        });

        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_completed_jobs_and_removes_only_the_selected_episode() {
        let root = std::env::temp_dir().join(format!(
            "anix-download-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        let downloads = Downloads::from_root(root.clone());
        for id in [1, 2] {
            let dir = downloads.job_dir(44, id);
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join(format!("ep{id}.mp4"));
            std::fs::write(&path, [0]).unwrap();
            let job = Job {
                id,
                release_id: 44,
                release_title: "Title".into(),
                episode_name: format!("Episode {id}"),
                position: id as i64,
                quality: 0,
                state: JobState::Done { path: path.to_string_lossy().into_owned(), size: 1 },
            };
            let json = serde_json::to_value(&job).unwrap();
            assert_eq!(json["status"]["status"], "done");
            std::fs::write(dir.join("job.json"), serde_json::to_vec(&job).unwrap()).unwrap();
        }

        let restored = Downloads::from_root(root.clone());
        assert_eq!(restored.list().len(), 2);
        assert_eq!(restored.next_id.load(Ordering::Relaxed), 3);
        restored.remove(1, true).unwrap();
        assert!(!restored.job_dir(44, 1).exists());
        assert!(restored.job_dir(44, 2).join("ep2.mp4").is_file());
        assert_eq!(Downloads::from_root(root.clone()).list()[0].id, 2);
        std::fs::remove_dir_all(root).unwrap();
    }
}

async fn direct_run(
    dl: Arc<Downloads>,
    id: u64,
    dir: &Path,
    position: i64,
    url: String,
) -> Result<JobState, String> {
    tokio::fs::create_dir_all(&dir).await.map_err(|e| e.to_string())?;
    let path = dir.join(format!("ep{position}.mp4"));
    let resp = client()
        .get(url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;
    let total = resp.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(&path).await.map_err(|e| e.to_string())?;
    let mut stream = resp.bytes_stream();
    let mut done: u64 = 0;
    while let Some(chunk) = stream.next().await {
        if dl.canceled(id) {
            return Ok(JobState::Canceled);
        }
        let chunk = chunk.map_err(|e| e.to_string())?;
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        done += chunk.len() as u64;
        dl.set_state(id, JobState::Running { done, total, label: fmt_bytes(done) });
    }
    file.flush().await.map_err(|e| e.to_string())?;
    Ok(JobState::Done {
        path: path.to_string_lossy().into_owned(),
        size: done,
    })
}

async fn hls_run(
    dl: Arc<Downloads>,
    id: u64,
    dir: &Path,
    position: i64,
    manifest_url: String,
) -> Result<JobState, String> {
    tokio::fs::create_dir_all(&dir).await.map_err(|e| e.to_string())?;
    let http = client();

    let fetch_text = |url: String| {
        let http = http.clone();
        async move {
            http.get(url)
                .send()
                .await
                .map_err(|e| e.to_string())?
                .error_for_status()
                .map_err(|e| e.to_string())?
                .text()
                .await
                .map_err(|e| e.to_string())
        }
    };

    let mut text = fetch_text(manifest_url.clone()).await?;
    let mut base = base_of(&manifest_url).to_string();

    // master playlist → первый (лучший) вариант
    if !text.contains("#EXTINF") {
        let variant = text
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .next()
            .ok_or("варианты не найдены")?;
        let vurl = if variant.starts_with("http") {
            variant.to_string()
        } else {
            format!("{base}/{variant}")
        };
        base = base_of(&vurl).to_string();
        text = fetch_text(vurl).await?;
    }

    let seg_re = Regex::new(r"^[^#]").unwrap();
    let segments: Vec<String> = text
        .lines()
        .filter(|l| seg_re.is_match(l) && !l.trim().is_empty())
        .map(|l| {
            if l.starts_with("http") {
                l.to_string()
            } else {
                format!("{base}/{l}")
            }
        })
        .collect();
    if segments.is_empty() {
        return Err("сегменты не найдены".into());
    }

    let indexed: Vec<(usize, String)> = segments.into_iter().enumerate().collect();
    let seg_count = indexed.len();
    let total = seg_count as u64;
    let prefix = format!("ep{position}_seg-");
    let done_c = Arc::new(AtomicU64::new(0));

    let results = futures::stream::iter(indexed.into_iter().map(|(i, segment)| {
        let http = http.clone();
        let path = dir.join(format!("{prefix}{i:05}.ts"));
        let done_c = Arc::clone(&done_c);
        let dl = Arc::clone(&dl);
        async move {
            if dl.canceled(id) {
                return Err("отменено".to_string());
            }
            let resp = http.get(&segment).send().await.map_err(|e| e.to_string())?;
            if !resp.status().is_success() {
                return Err(format!("сегмент {i}: http {}", resp.status()));
            }
            let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
            tokio::fs::write(&path, &bytes).await.map_err(|e| e.to_string())?;
            let n = done_c.fetch_add(1, Ordering::Relaxed) + 1;
            dl.set_state(
                id,
                JobState::Running {
                    done: n,
                    total,
                    label: format!("{n}/{total} сегм."),
                },
            );
            Ok(())
        }
    }))
    .buffer_unordered(CONCURRENCY)
    .collect::<Vec<Result<(), String>>>()
    .await;

    if dl.canceled(id) {
        return Ok(JobState::Canceled);
    }
    for r in results {
        r.map_err(|e| format!("{e}"))?;
    }

    // локальный плейлист с относительными сегментами
    let mut local = String::from("#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:8\n#EXT-X-PLAYLIST-TYPE:VOD\n");
    let durations: Vec<String> = text
        .lines()
        .filter(|l| l.starts_with("#EXTINF"))
        .map(|l| l.to_string())
        .collect();
    for i in 0..seg_count {
        let d = durations.get(i).cloned().unwrap_or_else(|| "#EXTINF:6.000,".into());
        local.push_str(&d);
        local.push('\n');
        local.push_str(&format!("{prefix}{i:05}.ts\n"));
    }
    local.push_str("#EXT-X-ENDLIST\n");
    let playlist = dir.join(format!("ep{position}.m3u8"));
    tokio::fs::write(&playlist, local).await.map_err(|e| e.to_string())?;

    Ok(JobState::Done {
        path: playlist.to_string_lossy().into_owned(),
        size: total,
    })
}
