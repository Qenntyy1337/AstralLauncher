use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use super::config::DEFAULT_FABRIC_LOADER;
use super::downloader::Downloader;

pub fn piston_manifest_url() -> String {
    super::x9::_0xf1()
}

pub fn piston_resources_base() -> String {
    super::x9::_0xf2()
}

pub fn fabric_meta_base() -> String {
    super::x9::_0xf3()
}

pub fn fabric_maven_base() -> String {
    super::x9::_0xf4()
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct LatestVersions {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ManifestEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ManifestRoot {
    pub latest: LatestVersions,
    pub versions: Vec<ManifestEntry>,
}

impl ManifestRoot {
    pub fn find(&self, id: &str) -> Option<ManifestEntry> {
        self.versions.iter().find(|v| v.id == id).cloned()
    }

    pub fn stable_release_ids(&self, limit: usize) -> Vec<String> {
        self.versions
            .iter()
            .filter(|v| v.kind == "release")
            .take(limit)
            .map(|v| v.id.clone())
            .collect()
    }
}

#[derive(Debug, Deserialize, Clone)]
pub struct OsRule {
    pub name: Option<String>,
    pub arch: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Rule {
    pub action: RuleAction,
    pub os: Option<OsRule>,
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleAction {
    Allow,
    Disallow,
}

pub fn arch_matches(wanted: &str) -> bool {
    match wanted {
        "x86" => std::env::consts::ARCH == "x86",
        "x86_64" => std::env::consts::ARCH == "x86_64",
        "arm64" => std::env::consts::ARCH == "aarch64",
        other => other == std::env::consts::ARCH,
    }
}

pub fn rule_matches(rule: &Rule, os_name: &str, features: &HashMap<&str, bool>) -> bool {
    if let Some(os) = &rule.os {
        if let Some(name) = &os.name {
            let normalized = match name.as_str() {
                "osx" => "macos",
                other => other,
            };
            if normalized != os_name {
                return false;
            }
        }
        if let Some(arch) = &os.arch {
            if !arch_matches(arch) {
                return false;
            }
        }
    }
    if let Some(wanted) = &rule.features {
        for (key, value) in wanted {
            if features.get(key.as_str()).copied().unwrap_or(false) != *value {
                return false;
            }
        }
    }
    true
}

pub fn rules_allowed(rules: &[Rule], os_name: &str, features: &HashMap<&str, bool>) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for rule in rules {
        if rule_matches(rule, os_name, features) {
            allowed = rule.action == RuleAction::Allow;
        }
    }
    allowed
}

#[derive(Debug, Deserialize, Clone)]
#[serde(untagged)]
pub enum ArgValue {
    One(String),
    Many(Vec<String>),
}

impl ArgValue {
    pub fn to_strings(&self) -> Vec<String> {
        match self {
            ArgValue::One(text) => vec![text.clone()],
            ArgValue::Many(list) => list.clone(),
        }
    }
}

#[derive(Debug, Deserialize, Clone)]
#[serde(untagged)]
pub enum ArgEntry {
    Text(String),
    Ruled { rules: Vec<Rule>, value: ArgValue },
}

#[derive(Debug, Deserialize, Clone, Default)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<ArgEntry>,
    #[serde(default)]
    pub jvm: Vec<ArgEntry>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Artifact {
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub path: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ClientDownloads {
    pub client: Option<Artifact>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct LibraryDownloads {
    pub artifact: Option<Artifact>,
    pub classifiers: Option<HashMap<String, Artifact>>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ExtractRules {
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Library {
    pub name: Option<String>,
    pub downloads: Option<LibraryDownloads>,
    pub rules: Option<Vec<Rule>>,
    pub natives: Option<HashMap<String, String>>,
    pub extract: Option<ExtractRules>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct AssetIndexRef {
    pub id: String,
    pub url: String,
    #[serde(default)]
    pub total_size: u64,
}

#[derive(Debug, Deserialize, Clone)]
pub struct LogFile {
    pub id: String,
    pub url: String,
    pub sha1: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct LogConfig {
    pub argument: String,
    pub file: LogFile,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Logging {
    pub client: Option<LogConfig>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct JavaVersion {
    pub major_version: u32,
    pub component: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct VanillaVersion {
    pub id: String,
    #[serde(rename = "mainClass")]
    pub main_class: Option<String>,
    pub arguments: Option<Arguments>,
    #[serde(rename = "minecraftArguments")]
    pub minecraft_arguments: Option<String>,
    pub assets: Option<String>,
    #[serde(rename = "assetIndex")]
    pub asset_index: Option<AssetIndexRef>,
    pub downloads: Option<ClientDownloads>,
    #[serde(default)]
    pub libraries: Vec<Library>,
    pub logging: Option<Logging>,
    #[serde(rename = "javaVersion")]
    pub java_version: Option<JavaVersion>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct FabricLibrary {
    pub name: String,
    pub url: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct FabricProfile {
    pub id: String,
    #[serde(rename = "inheritsFrom")]
    pub inherits_from: String,
    #[serde(rename = "mainClass")]
    pub main_class: String,
    #[serde(default)]
    pub libraries: Vec<FabricLibrary>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct FabricLoaderEntry {
    pub version: String,
    pub stable: bool,
}

pub fn maven_artifact_path(coordinates: &str) -> Result<String> {
    let parts: Vec<&str> = coordinates.split(':').collect();
    if parts.len() < 3 {
        anyhow::bail!("invalid maven coordinates: {coordinates}");
    }
    let group = parts[0].replace('.', "/");
    let artifact = parts[1];
    let version = parts[2];
    let file = match parts.get(3) {
        Some(classifier) => format!("{artifact}-{version}-{classifier}.jar"),
        None => format!("{artifact}-{version}.jar"),
    };
    Ok(format!("{group}/{artifact}/{version}/{file}"))
}

pub fn artifact_url(base: &str, coordinates: &str) -> Result<String> {
    let base = base.trim_end_matches('/');
    let path = maven_artifact_path(coordinates)?;
    Ok(format!("{base}/{path}"))
}

pub struct ManifestCache {
    pub cache: std::path::PathBuf,
    pub cache_versions: std::path::PathBuf,
    pub cache_fabric: std::path::PathBuf,
}

impl ManifestCache {
    pub fn new(
        cache: std::path::PathBuf,
        cache_versions: std::path::PathBuf,
        cache_fabric: std::path::PathBuf,
    ) -> Self {
        ManifestCache {
            cache,
            cache_versions,
            cache_fabric,
        }
    }

    pub async fn version_manifest(&self, dl: &Downloader) -> Result<ManifestRoot> {
        let dest = self.cache.join("version-manifest.json");
        let bytes = fetch_cached_json_bytes(
            dl,
            &piston_manifest_url(),
            &dest,
            Some(Duration::from_secs(6 * 3600)),
        )
        .await?;
        serde_json::from_slice(&bytes).context("version manifest parse")
    }

    pub async fn vanilla_version(
        &self,
        dl: &Downloader,
        id: &str,
        url: &str,
    ) -> Result<VanillaVersion> {
        let dest = self.cache_versions.join(format!("{id}.json"));
        let bytes =
            fetch_cached_json_bytes(dl, url, &dest, Some(Duration::from_secs(3600))).await?;
        serde_json::from_slice(&bytes).context("vanilla version parse")
    }

    pub async fn fabric_profile(
        &self,
        dl: &Downloader,
        game: &str,
        loader: &str,
    ) -> Result<FabricProfile> {
        let dest = self.cache_fabric.join(format!("{game}-{loader}.json"));
        let url = format!(
            "{}/v2/versions/loader/{game}/{loader}/profile/json",
            fabric_meta_base()
        );
        let bytes =
            fetch_cached_json_bytes(dl, &url, &dest, Some(Duration::from_secs(3600))).await?;
        serde_json::from_slice(&bytes).context("fabric profile parse")
    }

    pub async fn latest_fabric_loader(&self, dl: &Downloader) -> Result<String> {
        let url = format!("{}/v2/versions/loader", fabric_meta_base());
        let list: Vec<FabricLoaderEntry> = dl.get_json(&url).await.context("fabric loader list")?;
        let stable = list.iter().find(|e| e.stable).map(|e| e.version.clone());
        Ok(stable.unwrap_or_else(|| DEFAULT_FABRIC_LOADER.to_string()))
    }
}

async fn fetch_cached_json_bytes(
    dl: &Downloader,
    url: &str,
    dest: &Path,
    max_age: Option<Duration>,
) -> Result<Vec<u8>> {
    if let Some(meta) = std::fs::metadata(dest).ok().filter(|_| dest.is_file()) {
        let fresh = meta
            .modified()
            .ok()
            .and_then(|t| t.elapsed().ok())
            .and_then(|age| max_age.map(|limit| age < limit))
            .unwrap_or(max_age.is_none());
        if fresh {
            return std::fs::read(dest).context("cache read");
        }
    }
    match dl.get_bytes(url).await {
        Ok(bytes) => {
            if let Some(parent) = dest.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(dest, &bytes);
            Ok(bytes)
        }
        Err(net_err) => {
            if let Ok(stale) = std::fs::read(dest) {
                Ok(stale)
            } else {
                Err(net_err).context("cache miss and network error")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maven_path_without_classifier() {
        let path = maven_artifact_path("org.ow2.asm:asm:9.10.1").unwrap();
        assert_eq!(path, "org/ow2/asm/asm/9.10.1/asm-9.10.1.jar");
    }

    #[test]
    fn maven_path_with_classifier() {
        let path = maven_artifact_path("org.ow2.asm:asm:9.10.1:natives").unwrap();
        assert_eq!(path, "org/ow2/asm/asm/9.10.1/asm-9.10.1-natives.jar");
    }

    #[test]
    fn artifact_url_joins_base() {
        let url = artifact_url(
            "https://maven.fabricmc.net/",
            "net.fabricmc:fabric-loader:0.20.1",
        )
        .unwrap();
        assert_eq!(
            url,
            "https://maven.fabricmc.net/net/fabricmc/fabric-loader/0.20.1/fabric-loader-0.20.1.jar"
        );
    }

    #[test]
    fn rules_last_match_wins() {
        let windows_only = [Rule {
            action: RuleAction::Allow,
            os: Some(OsRule {
                name: Some("windows".into()),
                arch: None,
            }),
            features: None,
        }];
        assert!(rules_allowed(&windows_only, "windows", &HashMap::new()));
        assert!(!rules_allowed(&windows_only, "linux", &HashMap::new()));
        let with_disallow = [
            windows_only[0].clone(),
            Rule {
                action: RuleAction::Disallow,
                os: None,
                features: None,
            },
        ];
        assert!(!rules_allowed(&with_disallow, "windows", &HashMap::new()));
    }

    #[test]
    fn feature_rules_are_evaluated() {
        let rules = [Rule {
            action: RuleAction::Allow,
            os: None,
            features: Some(HashMap::from([("has_custom_resolution".to_string(), true)])),
        }];
        let mut features = HashMap::new();
        features.insert("has_custom_resolution", true);
        assert!(rules_allowed(&rules, "windows", &features));
        features.insert("has_custom_resolution", false);
        assert!(!rules_allowed(&rules, "windows", &features));
    }
}
