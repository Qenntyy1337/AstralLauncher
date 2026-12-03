use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::Arc;

use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;

use super::config::{Config, ProfileKind};
use super::downloader::{run_tasks, Checksum, DownloadTask, Downloader, Tracker};
use super::java;
use super::launch::{build_launch_args, current_os_name, spawn_game, BuildArgsInput, LaunchSpec};
use super::manifest::{
    artifact_url, fabric_maven_base, maven_artifact_path, piston_resources_base, rules_allowed,
    FabricProfile, ManifestCache,
};
use super::paths::Paths;
use super::{Event, Phase};

pub struct JobDeps {
    pub cfg: Config,
    pub paths: Paths,
    pub events: Sender<Event>,
    pub tracker: Arc<Tracker>,
}

fn log(deps: &JobDeps, text: impl Into<String>) {
    let _ = deps.events.send(Event::Log(text.into()));
}

fn phase(deps: &JobDeps, value: Phase) {
    let _ = deps.events.send(Event::Phase(value));
}

pub async fn install_and_launch(deps: JobDeps, dl: Arc<Downloader>) {
    let result = run_install(&deps, &dl).await;
    if let Err(err) = result {
        if dl.cancelled() {
            phase(&deps, Phase::Cancelled);
            log(&deps, "Установка отменена пользователем");
        } else {
            let _ = deps.events.send(Event::Error(format!("{err:#}")));
            phase(&deps, Phase::Failed);
        }
    }
}

async fn run_install(deps: &JobDeps, dl: &Arc<Downloader>) -> Result<()> {
    let paths = &deps.paths;
    let cfg = &deps.cfg;
    paths.ensure_dirs().context("создание папок установки")?;
    phase(deps, Phase::Preparing);
    deps.tracker.set_phase(Phase::Preparing.label());
    log(
        deps,
        format!(
            "Подготовка Minecraft {} в {}",
            cfg.game_version,
            paths.base.display()
        ),
    );

    let cache = ManifestCache::new(
        paths.cache.clone(),
        paths.cache_versions.clone(),
        paths.cache_fabric.clone(),
    );
    log(deps, "Получение манифеста версий Mojang");
    let manifest = cache.version_manifest(dl).await?;
    let wanted = cfg.game_version.clone();
    let mut entry = manifest.find(&wanted);
    if entry.is_none() {
        let fallback = manifest.latest.release.clone();
        log(
            deps,
            format!(
                "Версия {wanted} не найдена в манифесте Mojang, использую последний релиз {fallback}"
            ),
        );
        entry = manifest.find(&fallback);
    }
    let entry = entry.ok_or_else(|| anyhow!("Версия {wanted} не найдена в манифесте Mojang"))?;
    log(
        deps,
        format!("Найдена версия {} (тип {})", entry.id, entry.kind),
    );
    let vanilla = cache
        .vanilla_version(dl, &entry.id, &entry.url)
        .await
        .context("манифест версии")?;

    let mut version_id = vanilla.id.clone();
    let mut main_class = vanilla
        .main_class
        .clone()
        .ok_or_else(|| anyhow!("В манифесте версии нет mainClass"))?;
    let mut fabric_profile: Option<FabricProfile> = None;
    let mut custom_jar: Option<PathBuf> = None;
    match cfg.profile {
        ProfileKind::Fabric => {
            log(
                deps,
                format!(
                    "Получение профиля Fabric Loader {} для {}",
                    cfg.fabric_loader, entry.id
                ),
            );
            let profile = cache
                .fabric_profile(dl, &entry.id, &cfg.fabric_loader)
                .await
                .context("профиль Fabric")?;
            version_id = profile.id.clone();
            main_class = profile.main_class.clone();
            let inherits = profile.inherits_from.clone();
            fabric_profile = Some(profile);
            log(
                deps,
                format!(
                    "Fabric подключён: id {version_id}, mainClass {main_class}, наследует {inherits}"
                ),
            );
        }
        ProfileKind::Vanilla => {
            log(deps, "Выбран профиль Vanilla");
        }
        ProfileKind::Custom => {
            let jar = paths.custom_client_jar();
            if !jar.is_file() {
                bail!(
                    "Свой клиент не импортирован: выберите jar на вкладке «Игра» в карточке «Свой клиент»"
                );
            }
            log(
                deps,
                format!(
                    "Свой клиент: {} (стандартный client.jar не используется)",
                    jar.display()
                ),
            );
            custom_jar = Some(jar);
        }
    }

    if let Some(java_info) = vanilla.java_version.as_ref() {
        log(
            deps,
            format!(
                "Манифест требует Java {}: компонент {}",
                java_info.major_version, java_info.component
            ),
        );
    }

    let (classpath, natives_jars) = plan_and_download(
        deps,
        dl,
        &vanilla,
        fabric_profile.as_ref(),
        &version_id,
        custom_jar.as_deref(),
    )
    .await?;

    phase(deps, Phase::Extracting);
    deps.tracker.set_phase("Распаковка natives");
    if !natives_jars.is_empty() {
        let natives_dir = paths.natives_for(&version_id);
        std::fs::create_dir_all(&natives_dir)?;
        for (jar, excludes) in natives_jars {
            if jar.is_file() {
                extract_natives(&jar, &natives_dir, &excludes)?;
            }
        }
        log(deps, "Natives распакованы");
    } else {
        log(deps, "Natives для платформы не требуются");
    }

    phase(deps, Phase::Java);
    deps.tracker.set_phase("Проверка Java");
    let required_java = vanilla
        .java_version
        .as_ref()
        .map(|info| info.major_version)
        .unwrap_or(cfg.java_feature);
    let java = java::ensure_java(
        dl.clone(),
        paths,
        &cfg.java_path,
        required_java,
        deps.tracker.clone(),
    )
    .await?;
    log(deps, format!("Используется Java: {}", java.display()));

    phase(deps, Phase::Launching);
    deps.tracker.set_phase("Запуск игры");
    let natives_dir = paths.natives_for(&version_id);
    let log_config_path = vanilla
        .logging
        .as_ref()
        .and_then(|logging| logging.client.as_ref())
        .map(|client| paths.log_configs.join(&client.file.id));
    let input = BuildArgsInput {
        vanilla: &vanilla,
        main_class: &main_class,
        version_id: &version_id,
        username: &cfg.username,
        ram_mb: cfg.ram_gb * 1024,
        window_width: cfg.window_width,
        window_height: cfg.window_height,
        jvm_extra: &cfg.jvm_args,
        paths,
        classpath: &classpath,
        natives_dir: &natives_dir,
        log_config: log_config_path.as_deref(),
        log_argument: vanilla
            .logging
            .as_ref()
            .and_then(|logging| logging.client.as_ref())
            .map(|client| client.argument.as_str()),
    };
    let args = build_launch_args(&input)?;
    let spec = LaunchSpec {
        java,
        args,
        working_dir: paths.base.clone(),
    };
    log(deps, "Запуск процесса Minecraft");
    let pid = spawn_game(&spec, deps.events.clone())?;
    log(deps, format!("Minecraft запущен, PID {pid}"));
    let _ = deps.events.send(Event::Launched(pid));
    phase(deps, Phase::Running);
    if cfg.close_after_launch {
        let _ = deps.events.send(Event::CloseWindow);
    }
    Ok(())
}

async fn plan_and_download(
    deps: &JobDeps,
    dl: &Arc<Downloader>,
    vanilla: &super::manifest::VanillaVersion,
    fabric: Option<&FabricProfile>,
    version_id: &str,
    custom_jar: Option<&Path>,
) -> Result<(Vec<PathBuf>, Vec<(PathBuf, Vec<String>)>)> {
    let paths = &deps.paths;
    let cfg = &deps.cfg;
    let os = current_os_name();
    let features: HashMap<&str, bool> = HashMap::from([
        ("is_demo_user", false),
        (
            "has_custom_resolution",
            cfg.window_width > 0 && cfg.window_height > 0,
        ),
    ]);

    let mut tasks: Vec<DownloadTask> = Vec::new();
    let mut classpath: Vec<PathBuf> = Vec::new();
    let mut natives_jars: Vec<(PathBuf, Vec<String>)> = Vec::new();

    match custom_jar {
        Some(jar) => {
            if !jar.is_file() {
                bail!("Файл своего клиента не найден: {}", jar.display());
            }
            classpath.push(jar.to_path_buf());
            log(
                deps,
                format!("Класспат начинается с клиента: {}", jar.display()),
            );
        }
        None => {
            let client = vanilla
                .downloads
                .as_ref()
                .and_then(|downloads| downloads.client.clone())
                .ok_or_else(|| anyhow!("В манифесте версии нет ссылки на клиент"))?;
            let client_jar = paths
                .version_dir(&vanilla.id)
                .join(format!("{}.jar", vanilla.id));
            tasks.push(DownloadTask {
                url: client.url.clone(),
                dest: client_jar.clone(),
                checksum: client.sha1.clone().map(Checksum::Sha1),
                size: client.size.unwrap_or(0),
                label: "Клиент Minecraft".into(),
            });
            classpath.push(client_jar);
        }
    }

    for lib in &vanilla.libraries {
        if !rules_allowed(lib.rules.as_deref().unwrap_or(&[]), os, &features) {
            continue;
        }
        let Some(downloads) = lib.downloads.as_ref() else {
            continue;
        };
        if let Some(artifact) = downloads.artifact.as_ref() {
            let relative = match &artifact.path {
                Some(path) => path.clone(),
                None => match lib
                    .name
                    .as_deref()
                    .and_then(|n| maven_artifact_path(n).ok())
                {
                    Some(path) => path,
                    None => continue,
                },
            };
            let dest = paths.libraries.join(&relative);
            tasks.push(DownloadTask {
                url: artifact.url.clone(),
                dest: dest.clone(),
                checksum: artifact.sha1.clone().map(Checksum::Sha1),
                size: artifact.size.unwrap_or(0),
                label: format!("Библиотека {}", lib.name.clone().unwrap_or_default()),
            });
            classpath.push(dest);
        }
        if let Some(classifier) = lib.natives.as_ref().and_then(|map| map.get(os)) {
            if let Some(native_artifact) = downloads
                .classifiers
                .as_ref()
                .and_then(|map| map.get(classifier))
            {
                let relative = match &native_artifact.path {
                    Some(path) => path.clone(),
                    None => match lib.name.as_deref() {
                        Some(name) => maven_artifact_path(&format!("{name}:{classifier}"))?,
                        None => continue,
                    },
                };
                let dest = paths.libraries.join(&relative);
                tasks.push(DownloadTask {
                    url: native_artifact.url.clone(),
                    dest: dest.clone(),
                    checksum: native_artifact.sha1.clone().map(Checksum::Sha1),
                    size: native_artifact.size.unwrap_or(0),
                    label: format!("Natives {classifier}"),
                });
                let excludes = lib
                    .extract
                    .as_ref()
                    .map(|rules| rules.exclude.clone())
                    .unwrap_or_default();
                natives_jars.push((dest, excludes));
            }
        }
    }

    if let Some(profile) = fabric {
        for lib in &profile.libraries {
            let base = lib.url.clone().unwrap_or_else(fabric_maven_base);
            let url = artifact_url(&base, &lib.name)?;
            let relative = maven_artifact_path(&lib.name)?;
            let dest = paths.libraries.join(&relative);
            tasks.push(DownloadTask {
                url,
                dest: dest.clone(),
                checksum: None,
                size: 0,
                label: format!("Fabric {}", lib.name),
            });
            classpath.push(dest);
        }
    }

    if let Some(client_logging) = vanilla
        .logging
        .as_ref()
        .and_then(|logging| logging.client.as_ref())
    {
        let dest = paths.log_configs.join(&client_logging.file.id);
        tasks.push(DownloadTask {
            url: client_logging.file.url.clone(),
            dest,
            checksum: client_logging.file.sha1.clone().map(Checksum::Sha1),
            size: 0,
            label: "Конфигурация логов".into(),
        });
    }

    let index_ref = vanilla.asset_index.clone();
    if let Some(index) = &index_ref {
        log(
            deps,
            format!(
                "Индекс ресурсов {} (примерно {:.1} МБ ресурсов)",
                index.id,
                index.total_size as f64 / 1_048_576.0
            ),
        );
        let index_path = paths.asset_indexes.join(format!("{}.json", index.id));
        tasks.push(DownloadTask {
            url: index.url.clone(),
            dest: index_path,
            checksum: None,
            size: 0,
            label: "Индекс ресурсов".into(),
        });
    }

    phase(deps, Phase::Downloading);
    deps.tracker.set_phase("Загрузка файлов клиента");
    log(
        deps,
        format!(
            "Этап 1: клиент, библиотеки и индекс ({} файлов)",
            tasks.len()
        ),
    );
    run_tasks(
        dl.clone(),
        tasks,
        cfg.download_concurrency.max(1) as usize,
        deps.tracker.clone(),
    )
    .await?;

    if let Some(index) = &index_ref {
        let index_path = paths.asset_indexes.join(format!("{}.json", index.id));
        if !index_path.is_file() {
            bail!("Индекс ресурсов не был скачан");
        }
        deps.tracker.set_phase("Загрузка ресурсов игры");
        let objects = parse_asset_objects(&index_path)?;
        let total_size: u64 = objects.iter().map(|(_, _, size)| *size).sum();
        log(
            deps,
            format!(
                "Этап 2: {} игровых ресурсов ({:.1} МБ)",
                objects.len(),
                total_size as f64 / 1_048_576.0
            ),
        );
        let mut asset_tasks = Vec::with_capacity(objects.len());
        for (name, hash, size) in objects {
            let folder = &hash[0..2];
            let url = format!("{}/{folder}/{hash}", piston_resources_base());
            let dest = paths.asset_objects.join(folder).join(&hash);
            asset_tasks.push(DownloadTask {
                url,
                dest,
                checksum: Some(Checksum::Sha1(hash)),
                size,
                label: format!("Ресурс {name}"),
            });
        }
        run_tasks(
            dl.clone(),
            asset_tasks,
            cfg.download_concurrency.max(1) as usize,
            deps.tracker.clone(),
        )
        .await?;
    } else {
        log(deps, "Индекс ресурсов отсутствует, пропускаю этап 2");
    }

    let _ = version_id;
    Ok((classpath, natives_jars))
}

fn parse_asset_objects(index_path: &Path) -> Result<Vec<(String, String, u64)>> {
    let text = std::fs::read_to_string(index_path)?;
    let value: Value = serde_json::from_str(&text)?;
    let objects = value
        .get("objects")
        .and_then(Value::as_object)
        .ok_or_else(|| anyhow!("Индекс ресурсов не содержит objects"))?;
    let mut list = Vec::with_capacity(objects.len());
    for (name, object) in objects {
        let hash = object
            .get("hash")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let size = object.get("size").and_then(Value::as_u64).unwrap_or(0);
        if hash.len() >= 2 {
            list.push((name.clone(), hash, size));
        }
    }
    Ok(list)
}

fn extract_natives(jar: &Path, dest: &Path, excludes: &[String]) -> Result<()> {
    let file = std::fs::File::open(jar)?;
    let mut archive = zip::ZipArchive::new(file)?;
    let mut extracted = 0usize;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let Some(safe_name) = entry.enclosed_name() else {
            continue;
        };
        let name = safe_name.to_string_lossy();
        if name.ends_with('/') {
            continue;
        }
        if excludes
            .iter()
            .any(|prefix| name.starts_with(prefix.as_str()))
        {
            continue;
        }
        let out_path = dest.join(&*safe_name);
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out_file = std::fs::File::create(&out_path)?;
        std::io::copy(&mut entry, &mut out_file)?;
        extracted += 1;
    }
    if extracted == 0 {
        bail!("Natives jar пуст: {}", jar.display());
    }
    Ok(())
}
