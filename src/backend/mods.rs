use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::Arc;

use anyhow::{bail, Result};
use serde_json::Value;

use super::downloader::Downloader;
use super::paths::Paths;
use super::Event;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Compat {
    Ok,
    Unknown,
    Incompatible(String),
}

#[derive(Clone, Debug)]
pub struct ModInfo {
    pub path: PathBuf,
    pub file_name: String,
    pub enabled: bool,
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub compat: Compat,
    pub fabric_api: bool,
}

pub fn scan(
    dir: &Path,
    mc_version: &str,
    loader_version: &str,
    java_version: &str,
) -> Vec<ModInfo> {
    let mut list: Vec<ModInfo> = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return list;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let file_name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        let lower = file_name.to_lowercase();
        if !lower.ends_with(".jar") && !lower.ends_with(".jar.disabled") {
            continue;
        }
        let enabled = !lower.ends_with(".disabled");
        let parsed =
            read_fabric_mod_json(&path).and_then(|text| serde_json::from_str::<Value>(&text).ok());
        let (id, name, version, description, depends, ok) = match parsed {
            Some(value) => extract_fields(&value),
            None => (
                String::new(),
                stem_of(&file_name),
                String::new(),
                String::new(),
                Vec::new(),
                false,
            ),
        };
        let compat = if ok {
            evaluate_compat(&depends, mc_version, loader_version, java_version)
        } else {
            Compat::Unknown
        };
        let fabric_api = ok && (id == "fabric-api" || id == "fabric");
        list.push(ModInfo {
            path,
            file_name,
            enabled,
            id,
            name,
            version,
            description,
            compat,
            fabric_api,
        });
    }
    list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    list
}

pub fn fabric_api_present(mods: &[ModInfo]) -> bool {
    mods.iter().any(|info| info.fabric_api && info.enabled)
}

pub fn contains_fabric_manifest(path: &Path) -> bool {
    read_fabric_mod_json(path).is_some()
}

pub fn toggle_enabled(path: &Path) -> Result<PathBuf> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .ok_or_else(|| anyhow::anyhow!("Некорректный путь мода"))?;
    let new_name = if let Some(stripped) = name.strip_suffix(".disabled") {
        stripped.to_string()
    } else {
        format!("{name}.disabled")
    };
    let new_path = path.with_file_name(new_name);
    fs::rename(path, &new_path)?;
    Ok(new_path)
}

pub fn delete(path: &Path) -> Result<()> {
    fs::remove_file(path)?;
    Ok(())
}

pub fn add_files(mods_dir: &Path, files: &[PathBuf]) -> Vec<String> {
    let mut summary = Vec::new();
    for file in files {
        let Some(name) = file
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
        else {
            continue;
        };
        let dest = mods_dir.join(&name);
        if dest.exists() {
            summary.push(format!("{name}: уже существует, пропущен"));
            continue;
        }
        match fs::copy(file, &dest) {
            Ok(_) => summary.push(format!("{name}: добавлен")),
            Err(err) => summary.push(format!("{name}: ошибка копирования {err}")),
        }
    }
    summary
}

pub async fn download_from_url(
    dl: Arc<Downloader>,
    paths: Paths,
    events: Sender<Event>,
    url: String,
) -> Result<String> {
    let bytes = dl.get_bytes(&url).await?;
    let raw = url.split('?').next().unwrap_or(&url);
    let mut name = raw.rsplit('/').next().unwrap_or_default().to_string();
    if name.is_empty() {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0);
        name = format!("astral-mod-{secs}.jar");
    }
    if !name.to_lowercase().ends_with(".jar") {
        name.push_str(".jar");
    }
    fs::create_dir_all(&paths.mods)?;
    let dest = paths.mods.join(&name);
    if dest.exists() {
        bail!("Файл {name} уже есть в папке модов");
    }
    fs::write(&dest, &bytes)?;
    let _ = events.send(Event::Log(format!("Мод {name} скачан по ссылке")));
    let _ = events.send(Event::ModsChanged);
    Ok(name)
}

fn read_fabric_mod_json(path: &Path) -> Option<String> {
    let file = fs::File::open(path).ok()?;
    let mut archive = zip::ZipArchive::new(file).ok()?;
    let mut entry = archive.by_name("fabric.mod.json").ok()?;
    let mut text = String::new();
    entry.read_to_string(&mut text).ok()?;
    Some(text)
}

fn stem_of(file_name: &str) -> String {
    let without_disabled = file_name.strip_suffix(".disabled").unwrap_or(file_name);
    without_disabled
        .strip_suffix(".jar")
        .unwrap_or(without_disabled)
        .to_string()
}

fn extract_fields(
    value: &Value,
) -> (
    String,
    String,
    String,
    String,
    Vec<(String, Vec<String>)>,
    bool,
) {
    let id = value
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let version = value
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let name_json = value
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let description = value
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let mut depends: Vec<(String, Vec<String>)> = Vec::new();
    if let Some(map) = value.get("depends").and_then(Value::as_object) {
        for (key, constraint) in map {
            let mut constraints = Vec::new();
            match constraint {
                Value::String(text) => constraints.push(text.clone()),
                Value::Array(items) => {
                    for item in items {
                        if let Some(text) = item.as_str() {
                            constraints.push(text.to_string());
                        }
                    }
                }
                _ => {}
            }
            depends.push((key.clone(), constraints));
        }
    }
    let name = if name_json.is_empty() {
        if id.is_empty() {
            "Без названия".to_string()
        } else {
            id.clone()
        }
    } else {
        name_json
    };
    (id, name, version, description, depends, true)
}

fn evaluate_compat(
    depends: &[(String, Vec<String>)],
    mc_version: &str,
    loader_version: &str,
    java_version: &str,
) -> Compat {
    let mut problems: Vec<String> = Vec::new();
    for (key, constraints) in depends {
        let target = match key.as_str() {
            "minecraft" => mc_version,
            "fabricloader" => loader_version,
            "java" => java_version,
            _ => continue,
        };
        for constraint in constraints {
            if !version_satisfies(target, constraint) {
                problems.push(format!("{key} {constraint}"));
            }
        }
    }
    if problems.is_empty() {
        Compat::Ok
    } else {
        Compat::Incompatible(problems.join(", "))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Constraint {
    Ge,
    Gt,
    Le,
    Lt,
    Eq,
    Caret,
    Tilde,
}

pub fn version_satisfies(version: &str, constraint: &str) -> bool {
    for part in constraint.split_whitespace() {
        if !matches_single(version, part) {
            return false;
        }
    }
    true
}

fn matches_single(version: &str, constraint: &str) -> bool {
    let text = constraint.trim();
    if text.is_empty() || text == "*" {
        return true;
    }
    let (kind, rest) = if let Some(rest) = text.strip_prefix(">=") {
        (Constraint::Ge, rest)
    } else if let Some(rest) = text.strip_prefix("<=") {
        (Constraint::Le, rest)
    } else if let Some(rest) = text.strip_prefix("==") {
        (Constraint::Eq, rest)
    } else if let Some(rest) = text.strip_prefix('>') {
        (Constraint::Gt, rest)
    } else if let Some(rest) = text.strip_prefix('<') {
        (Constraint::Lt, rest)
    } else if let Some(rest) = text.strip_prefix('^') {
        (Constraint::Caret, rest)
    } else if let Some(rest) = text.strip_prefix('~') {
        (Constraint::Tilde, rest)
    } else if let Some(rest) = text.strip_prefix('=') {
        (Constraint::Eq, rest)
    } else {
        (Constraint::Eq, text)
    };
    let order = compare_versions(version, rest);
    match kind {
        Constraint::Ge => order != std::cmp::Ordering::Less,
        Constraint::Gt => order == std::cmp::Ordering::Greater,
        Constraint::Le => order != std::cmp::Ordering::Greater,
        Constraint::Lt => order == std::cmp::Ordering::Less,
        Constraint::Eq => order == std::cmp::Ordering::Equal,
        Constraint::Caret => {
            order != std::cmp::Ordering::Less && major_of(version) == major_of(rest)
        }
        Constraint::Tilde => {
            order != std::cmp::Ordering::Less && first_two(version) == first_two(rest)
        }
    }
}

pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let mut it_a = split_segments(a);
    let mut it_b = split_segments(b);
    loop {
        match (it_a.next(), it_b.next()) {
            (None, None) => return Ordering::Equal,
            (Some(x), None) => {
                if segment_is_zero(x) {
                    continue;
                }
                return Ordering::Greater;
            }
            (None, Some(y)) => {
                if segment_is_zero(y) {
                    continue;
                }
                return Ordering::Less;
            }
            (Some(x), Some(y)) => {
                let (xn, xs) = split_number(x);
                let (yn, ys) = split_number(y);
                match xn.cmp(&yn) {
                    Ordering::Equal => match xs.cmp(ys) {
                        Ordering::Equal => continue,
                        other => return other,
                    },
                    other => return other,
                }
            }
        }
    }
}

fn split_segments(value: &str) -> impl Iterator<Item = &str> {
    value.split(|c: char| c == '.' || c == '-' || c == '+' || c == '_' || c == ' ')
}

fn segment_is_zero(segment: &str) -> bool {
    let (number, suffix) = split_number(segment);
    number == 0 && suffix.is_empty()
}

fn split_number(segment: &str) -> (u64, &str) {
    let digits = segment
        .char_indices()
        .take_while(|(_, c)| c.is_ascii_digit())
        .count();
    if digits == 0 {
        return (0, segment);
    }
    let number = segment[..digits].parse().unwrap_or(0);
    (number, &segment[digits..])
}

fn major_of(version: &str) -> u64 {
    split_number(version).0
}

fn first_two(version: &str) -> (u64, u64) {
    let mut iter = split_segments(version);
    let major = iter.next().map(split_number).map(|(n, _)| n).unwrap_or(0);
    let minor = iter.next().map(split_number).map(|(n, _)| n).unwrap_or(0);
    (major, minor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loader_constraints() {
        assert!(version_satisfies("0.20.1", ">=0.15.0"));
        assert!(version_satisfies("0.20.1", "*"));
        assert!(!version_satisfies("0.14.0", ">=0.15.0"));
        assert!(compare_versions("0.20.1", "0.15.0") == std::cmp::Ordering::Greater);
    }

    #[test]
    fn minecraft_constraints() {
        assert!(version_satisfies("26.3", ">=1.21"));
        assert!(version_satisfies("26.3", ">=1.16.5"));
        assert!(!version_satisfies("26.3", "=1.21.10"));
        assert!(!version_satisfies("1.21.10", ">=26.3"));
    }

    #[test]
    fn tilde_and_caret() {
        assert!(version_satisfies("1.21.10", "~1.21"));
        assert!(!version_satisfies("1.22.0", "~1.21"));
        assert!(version_satisfies("1.21.10", "^1.21"));
        assert!(!version_satisfies("2.0.0", "^1.21"));
    }

    #[test]
    fn java_constraints() {
        assert!(!version_satisfies("17", ">=21"));
        assert!(version_satisfies("21", ">=17"));
        assert!(version_satisfies("25", ">=17"));
    }

    #[test]
    fn toggle_renames_files() {
        let dir = std::env::temp_dir().join(format!("astral-mods-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let file = dir.join("sample-mod.jar");
        fs::write(&file, b"jar").unwrap();
        let disabled = toggle_enabled(&file).unwrap();
        assert!(disabled
            .to_string_lossy()
            .ends_with("sample-mod.jar.disabled"));
        assert!(fs::metadata(&disabled).is_ok());
        let restored = toggle_enabled(&disabled).unwrap();
        assert!(restored.ends_with("sample-mod.jar"));
        let _ = fs::remove_dir_all(&dir);
    }
}
