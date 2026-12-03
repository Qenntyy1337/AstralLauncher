use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::paths::{default_install_dir, Paths};

pub const GAME_VERSION: &str = "26.3";
pub const DEFAULT_FABRIC_LOADER: &str = "0.20.1";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TabSide {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProfileKind {
    Fabric,
    Vanilla,
    Custom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WallpaperChoice {
    #[serde(alias = "nebula")]
    WinterForest,
    #[serde(alias = "deep_space")]
    WinterEvening,
    #[serde(alias = "midnight_grid")]
    WinterNight,
    Custom,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub install_dir: PathBuf,
    pub tab_bar_side: TabSide,
    pub profile: ProfileKind,
    pub game_version: String,
    pub username: String,
    pub ram_gb: u32,
    pub window_width: u32,
    pub window_height: u32,
    pub jvm_args: String,
    pub java_path: String,
    pub java_feature: u32,
    pub fabric_loader: String,
    pub wallpaper: WallpaperChoice,
    pub custom_wallpaper: Option<PathBuf>,
    pub wallpaper_enabled: bool,
    pub close_after_launch: bool,
    pub download_concurrency: u32,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            install_dir: default_install_dir(),
            tab_bar_side: TabSide::Left,
            profile: ProfileKind::Fabric,
            game_version: GAME_VERSION.to_string(),
            username: "Player".to_string(),
            ram_gb: 4,
            window_width: 854,
            window_height: 480,
            jvm_args: "-XX:+UseG1GC\n-XX:G1NewSizePercent=20\n-XX:G1ReservePercent=20\n-XX:MaxGCPauseMillis=50\n-XX:G1HeapRegionSize=32M".to_string(),
            java_path: String::new(),
            java_feature: 25,
            fabric_loader: DEFAULT_FABRIC_LOADER.to_string(),
            wallpaper: WallpaperChoice::WinterForest,
            custom_wallpaper: None,
            wallpaper_enabled: true,
            close_after_launch: false,
            download_concurrency: 16,
        }
    }
}

impl Config {
    pub fn bootstrap() -> Self {
        let file = Paths::new(default_install_dir()).config_file();
        let cfg = match std::fs::read_to_string(&file) {
            Ok(text) => match serde_json::from_str::<Config>(&text) {
                Ok(cfg) => cfg,
                Err(err) => {
                    eprintln!("launcher-config.json is damaged, using defaults: {err}");
                    Config::default()
                }
            },
            Err(_) => Config::default(),
        };
        if !file.exists() {
            let _ = cfg.save(&file);
        }
        cfg
    }

    pub fn save(&self, file: &std::path::Path) -> anyhow::Result<()> {
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self)?;
        std::fs::write(file, text)?;
        Ok(())
    }
}
