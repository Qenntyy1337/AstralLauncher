use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Paths {
    pub base: PathBuf,
    pub cache: PathBuf,
    pub cache_versions: PathBuf,
    pub cache_fabric: PathBuf,
    pub libraries: PathBuf,
    pub assets: PathBuf,
    pub asset_indexes: PathBuf,
    pub asset_objects: PathBuf,
    pub log_configs: PathBuf,
    pub versions: PathBuf,
    pub natives: PathBuf,
    pub runtimes: PathBuf,
    pub mods: PathBuf,
    pub logs: PathBuf,
    pub wallpapers: PathBuf,
    pub clients: PathBuf,
}

impl Paths {
    pub fn new(base: impl Into<PathBuf>) -> Self {
        let base = base.into();
        Paths {
            cache: base.join("cache"),
            cache_versions: base.join("cache").join("versions"),
            cache_fabric: base.join("cache").join("fabric"),
            libraries: base.join("libraries"),
            assets: base.join("assets"),
            asset_indexes: base.join("assets").join("indexes"),
            asset_objects: base.join("assets").join("objects"),
            log_configs: base.join("assets").join("log_configs"),
            versions: base.join("versions"),
            natives: base.join("natives"),
            runtimes: base.join("runtimes"),
            mods: base.join("mods"),
            logs: base.join("logs"),
            wallpapers: base.join("wallpapers"),
            clients: base.join("clients"),
            base,
        }
    }

    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.cache)?;
        std::fs::create_dir_all(&self.cache_versions)?;
        std::fs::create_dir_all(&self.cache_fabric)?;
        std::fs::create_dir_all(&self.libraries)?;
        std::fs::create_dir_all(&self.asset_indexes)?;
        std::fs::create_dir_all(&self.asset_objects)?;
        std::fs::create_dir_all(&self.log_configs)?;
        std::fs::create_dir_all(&self.versions)?;
        std::fs::create_dir_all(&self.natives)?;
        std::fs::create_dir_all(&self.runtimes)?;
        std::fs::create_dir_all(&self.mods)?;
        std::fs::create_dir_all(&self.logs)?;
        std::fs::create_dir_all(&self.wallpapers)?;
        std::fs::create_dir_all(&self.clients)?;
        std::fs::create_dir_all(&self.base)?;
        Ok(())
    }

    pub fn version_dir(&self, id: &str) -> PathBuf {
        self.versions.join(id)
    }

    pub fn natives_for(&self, id: &str) -> PathBuf {
        self.natives.join(id)
    }

    pub fn config_file(&self) -> PathBuf {
        self.base.join("launcher-config.json")
    }

    pub fn custom_client_jar(&self) -> PathBuf {
        self.clients.join("custom").join("client.jar")
    }
}

pub fn default_install_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("ASTRAL_LAUNCHER_HOME") {
        return PathBuf::from(dir);
    }
    if cfg!(windows) {
        PathBuf::from("C:\\AstralLauncher")
    } else if let Some(home) = std::env::var_os("HOME") {
        PathBuf::from(home).join(".astral-launcher")
    } else {
        PathBuf::from(".astral-launcher")
    }
}

pub fn open_in_explorer(path: &Path) -> std::io::Result<()> {
    if cfg!(windows) {
        std::process::Command::new("explorer").arg(path).spawn()?;
    } else {
        std::process::Command::new("xdg-open").arg(path).spawn()?;
    }
    Ok(())
}
