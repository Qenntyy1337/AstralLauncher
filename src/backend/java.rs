use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{bail, Context, Result};
use serde::Deserialize;

use super::downloader::{Checksum, Downloader, Tracker};
use super::paths::Paths;

#[derive(Deserialize)]
struct AdoptiumPackage {
    link: String,
    checksum: Option<String>,
    size: Option<u64>,
}

#[derive(Deserialize)]
struct AdoptiumBinary {
    package: AdoptiumPackage,
}

#[derive(Deserialize)]
struct AdoptiumAsset {
    binary: AdoptiumBinary,
}

pub fn java_executable_name() -> &'static str {
    if cfg!(windows) {
        "java.exe"
    } else {
        "java"
    }
}

pub fn find_java_binary(root: &Path) -> Option<PathBuf> {
    let exe = java_executable_name();
    let mut queue = std::collections::VecDeque::new();
    queue.push_back(root.to_path_buf());
    let mut visited_dirs = 0usize;
    while let Some(dir) = queue.pop_front() {
        visited_dirs += 1;
        if visited_dirs > 64 {
            break;
        }
        let candidate = dir.join("bin").join(exe);
        if candidate.is_file() {
            return Some(candidate);
        }
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    queue.push_back(path);
                }
            }
        }
    }
    None
}

pub async fn ensure_java(
    dl: Arc<Downloader>,
    paths: &Paths,
    java_path: &str,
    feature: u32,
    tracker: Arc<Tracker>,
) -> Result<PathBuf> {
    let trimmed = java_path.trim();
    if !trimmed.is_empty() {
        let candidate = PathBuf::from(trimmed);
        if candidate.is_file() {
            return Ok(candidate);
        }
        let in_dir = candidate.join("bin").join(java_executable_name());
        if in_dir.is_file() {
            return Ok(in_dir);
        }
        bail!("Java не найдена по указанному пути: {trimmed}");
    }

    let bundled_root = paths.runtimes.join(format!("jre-{feature}"));
    if let Some(found) = find_java_binary(&bundled_root) {
        make_executable(&found);
        return Ok(found);
    }

    tracker.set_phase(format!("Загрузка Java {feature}"));
    let os = if cfg!(windows) { "windows" } else { "linux" };
    let url = format!(
        "{}/{feature}/hotspot?architecture=x64&image_type=jre&os={os}",
        super::x9::_0xf6()
    );
    let assets: Vec<AdoptiumAsset> = dl.get_json(&url).await.context("Adoptium API")?;
    let asset = assets
        .first()
        .ok_or_else(|| anyhow::anyhow!("Adoptium не вернул JRE для Java {feature}"))?;
    let package = &asset.binary.package;
    let archive = paths.runtimes.join(format!("jre-{feature}.zip"));
    tracker.total_bytes.store(
        package.size.unwrap_or(0),
        std::sync::atomic::Ordering::Relaxed,
    );
    tracker
        .done_bytes
        .store(0, std::sync::atomic::Ordering::Relaxed);
    dl.stream_to_file(
        &package.link,
        &archive,
        package
            .checksum
            .as_deref()
            .map(|c| Checksum::Sha256(c.to_string()))
            .as_ref(),
        Some(&tracker),
    )
    .await?;

    tracker.set_phase("Распаковка Java");
    let dest = bundled_root.clone();
    let archive_for_extract = archive.clone();
    tokio::task::spawn_blocking(move || extract_zip(&archive_for_extract, &dest))
        .await
        .map_err(|e| anyhow::anyhow!("join error: {e}"))??;
    let _ = std::fs::remove_file(&archive);

    let found = find_java_binary(&bundled_root)
        .ok_or_else(|| anyhow::anyhow!("java не найден в распакованном рантайме Java {feature}"))?;
    make_executable(&found);
    Ok(found)
}

fn make_executable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755));
    }
    #[cfg(not(unix))]
    let _ = path;
}

fn extract_zip(archive_path: &Path, dest: &Path) -> Result<()> {
    let file = std::fs::File::open(archive_path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let Some(safe_name) = entry.enclosed_name() else {
            continue;
        };
        let out_path = dest.join(safe_name);
        if entry.is_dir() {
            std::fs::create_dir_all(&out_path)?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out_file = std::fs::File::create(&out_path)?;
        std::io::copy(&mut entry, &mut out_file)?;
    }
    Ok(())
}
