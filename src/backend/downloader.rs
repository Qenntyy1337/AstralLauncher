use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use futures_util::{StreamExt, TryStreamExt};
use sha1::Digest;
use tokio::io::AsyncWriteExt;

pub const ERR_CANCELLED: &str = "Загрузка отменена пользователем";

#[derive(Clone, Debug)]
pub enum Checksum {
    Sha1(String),
    Sha256(String),
}

impl Checksum {
    pub fn matches_hex(&self, actual: &str) -> bool {
        match self {
            Checksum::Sha1(expected) | Checksum::Sha256(expected) => {
                actual.eq_ignore_ascii_case(expected)
            }
        }
    }
}

enum DigestKind {
    Sha1(sha1::Sha1),
    Sha256(sha2::Sha256),
}

impl DigestKind {
    fn new(expected: &Checksum) -> Self {
        match expected {
            Checksum::Sha1(_) => DigestKind::Sha1(sha1::Sha1::new()),
            Checksum::Sha256(_) => DigestKind::Sha256(sha2::Sha256::new()),
        }
    }

    fn update(&mut self, data: &[u8]) {
        match self {
            DigestKind::Sha1(hasher) => hasher.update(data),
            DigestKind::Sha256(hasher) => hasher.update(data),
        }
    }

    fn hex(&self) -> String {
        match self {
            DigestKind::Sha1(hasher) => hex::encode(hasher.clone().finalize()),
            DigestKind::Sha256(hasher) => hex::encode(hasher.clone().finalize()),
        }
    }
}

pub struct Downloader {
    client: reqwest::Client,
    cancel: Arc<AtomicBool>,
}

impl Downloader {
    pub fn new(cancel: Arc<AtomicBool>) -> Result<Self> {
        let client = reqwest::Client::builder()
            .user_agent("AstralLauncher/1.0 (fabric-26.3)")
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(600))
            .pool_idle_timeout(Duration::from_secs(30))
            .tcp_nodelay(true)
            .build()
            .context("network client")?;
        Ok(Downloader { client, cancel })
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub async fn get_bytes(&self, url: &str) -> Result<Vec<u8>> {
        let response = self.client.get(url).send().await?;
        let response = response.error_for_status()?;
        let bytes = response.bytes().await?;
        Ok(bytes.to_vec())
    }

    pub async fn get_json<T: serde::de::DeserializeOwned>(&self, url: &str) -> Result<T> {
        let bytes = self.get_bytes(url).await?;
        serde_json::from_slice(&bytes).with_context(|| format!("JSON parse: {url}"))
    }

    pub async fn stream_to_file(
        &self,
        url: &str,
        dest: &Path,
        expected: Option<&Checksum>,
        tracker: Option<&Tracker>,
    ) -> Result<()> {
        if let Some(parent) = dest.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let tmp = part_path(dest);
        let response = self.client.get(url).send().await?;
        let response = response.error_for_status()?;
        let mut file = tokio::fs::File::create(&tmp).await?;
        let mut hasher = expected.map(DigestKind::new);
        let mut written: u64 = 0;
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            if self.cancelled() {
                let _ = tokio::fs::remove_file(&tmp).await;
                if let Some(t) = tracker {
                    t.sub_bytes(written);
                }
                bail!(ERR_CANCELLED);
            }
            let chunk = chunk?;
            if let Some(hasher) = hasher.as_mut() {
                hasher.update(&chunk);
            }
            file.write_all(&chunk).await?;
            written += chunk.len() as u64;
            if let Some(t) = tracker {
                t.add_bytes(chunk.len() as u64);
            }
        }
        file.flush().await?;
        drop(file);
        if let Some(hasher) = hasher.as_ref() {
            let actual = hasher.hex();
            if !expected.map(|c| c.matches_hex(&actual)).unwrap_or(true) {
                let _ = tokio::fs::remove_file(&tmp).await;
                if let Some(t) = tracker {
                    t.sub_bytes(written);
                }
                bail!("Несовпадение контрольной суммы для {url}");
            }
        }
        tokio::fs::rename(&tmp, dest).await?;
        Ok(())
    }
}

fn part_path(dest: &Path) -> PathBuf {
    let mut name = dest
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(".part");
    dest.with_file_name(name)
}

pub fn matches_checksum(path: &Path, expected: &Checksum) -> bool {
    let Ok(data) = std::fs::read(path) else {
        return false;
    };
    let mut hasher = DigestKind::new(expected);
    hasher.update(&data);
    expected.matches_hex(&hasher.hex())
}

pub struct Tracker {
    pub total_bytes: AtomicU64,
    pub done_bytes: AtomicU64,
    pub files_total: AtomicU32,
    pub files_done: AtomicU32,
    current_file: Mutex<String>,
    phase: Mutex<String>,
}

#[derive(Clone, Debug)]
pub struct TrackerSnapshot {
    pub total_bytes: u64,
    pub done_bytes: u64,
    pub files_total: u32,
    pub files_done: u32,
    pub current_file: String,
    pub phase: String,
}

impl Tracker {
    pub fn new(phase: &str) -> Self {
        Tracker {
            total_bytes: AtomicU64::new(0),
            done_bytes: AtomicU64::new(0),
            files_total: AtomicU32::new(0),
            files_done: AtomicU32::new(0),
            current_file: Mutex::new(String::new()),
            phase: Mutex::new(phase.to_string()),
        }
    }

    fn lock<'a, T>(mutex: &'a Mutex<T>) -> MutexGuard<'a, T> {
        match mutex.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    pub fn set_phase(&self, text: impl Into<String>) {
        *Self::lock(&self.phase) = text.into();
    }

    pub fn set_current(&self, text: impl Into<String>) {
        *Self::lock(&self.current_file) = text.into();
    }

    pub fn add_bytes(&self, value: u64) {
        self.done_bytes.fetch_add(value, Ordering::Relaxed);
    }

    pub fn sub_bytes(&self, value: u64) {
        let current = self.done_bytes.load(Ordering::Relaxed);
        self.done_bytes
            .fetch_sub(value.min(current), Ordering::Relaxed);
    }

    pub fn inc_files(&self) {
        self.files_done.fetch_add(1, Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> TrackerSnapshot {
        TrackerSnapshot {
            total_bytes: self.total_bytes.load(Ordering::Relaxed),
            done_bytes: self.done_bytes.load(Ordering::Relaxed),
            files_total: self.files_total.load(Ordering::Relaxed),
            files_done: self.files_done.load(Ordering::Relaxed),
            current_file: Self::lock(&self.current_file).clone(),
            phase: Self::lock(&self.phase).clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct DownloadTask {
    pub url: String,
    pub dest: PathBuf,
    pub checksum: Option<Checksum>,
    pub size: u64,
    pub label: String,
}

pub async fn run_tasks(
    dl: Arc<Downloader>,
    tasks: Vec<DownloadTask>,
    concurrency: usize,
    tracker: Arc<Tracker>,
) -> Result<()> {
    let total: u64 = tasks.iter().map(|t| t.size).sum();
    tracker.total_bytes.store(total, Ordering::Relaxed);
    tracker.done_bytes.store(0, Ordering::Relaxed);
    tracker.files_total.store(tasks.len() as u32, Ordering::Relaxed);
    tracker.files_done.store(0, Ordering::Relaxed);
    let stream = futures_util::stream::iter(tasks.into_iter().map(|task| {
        let dl = dl.clone();
        let tracker = tracker.clone();
        async move { fetch_task(&dl, &task, &tracker).await }
    }))
    .buffer_unordered(concurrency.max(1))
    .try_for_each(|_| std::future::ready(Ok(())));
    stream.await
}

async fn fetch_task(dl: &Downloader, task: &DownloadTask, tracker: &Tracker) -> Result<()> {
    if dl.cancelled() {
        bail!(ERR_CANCELLED);
    }
    tracker.set_current(task.label.clone());
    if task_exists_ok(task) {
        tracker.add_bytes(task.size);
        tracker.inc_files();
        return Ok(());
    }
    for attempt in 0u32..3 {
        match dl
            .stream_to_file(&task.url, &task.dest, task.checksum.as_ref(), Some(tracker))
            .await
        {
            Ok(()) => {
                tracker.inc_files();
                return Ok(());
            }
            Err(err) => {
                if dl.cancelled() || attempt == 2 {
                    return Err(err);
                }
                let backoff = Duration::from_millis(400 * (attempt as u64 + 1));
                tokio::time::sleep(backoff).await;
            }
        }
    }
    bail!("Не удалось скачать {}", task.url)
}

fn task_exists_ok(task: &DownloadTask) -> bool {
    if let Some(checksum) = task.checksum.as_ref() {
        return matches_checksum(&task.dest, checksum);
    }
    if task.size > 0 {
        return std::fs::metadata(&task.dest)
            .map(|meta| meta.len() == task.size)
            .unwrap_or(false);
    }
    task.dest.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn part_path_adds_suffix() {
        let path = Path::new("/tmp/dir/client.jar");
        assert_eq!(part_path(path), PathBuf::from("/tmp/dir/client.jar.part"));
        let plain = Path::new("/tmp/dir/client");
        assert_eq!(part_path(plain), PathBuf::from("/tmp/dir/client.part"));
    }

    #[test]
    fn sha1_and_sha256_checks() {
        let dir = std::env::temp_dir().join("astral-test-checksum");
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("sample.bin");
        std::fs::write(&file, b"hello").unwrap();

        let mut hasher = DigestKind::Sha1(sha1::Sha1::new());
        hasher.update(b"hello");
        let sha1_hex = hasher.hex();
        assert!(matches_checksum(&file, &Checksum::Sha1(sha1_hex.clone())));
        assert!(!matches_checksum(
            &file,
            &Checksum::Sha1("0".repeat(40))
        ));

        let mut hasher = DigestKind::Sha256(sha2::Sha256::new());
        hasher.update(b"hello");
        let sha256_hex = hasher.hex();
        assert!(matches_checksum(&file, &Checksum::Sha256(sha256_hex)));
        assert!(!matches_checksum(
            &file,
            &Checksum::Sha256("0".repeat(64))
        ));
        let _ = std::fs::remove_file(&file);
    }
}
