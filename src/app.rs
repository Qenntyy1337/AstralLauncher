use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use eframe::egui::{
    self, Color32, Rect, RichText, TextureHandle, TextureOptions, Vec2, ViewportCommand,
};

use crate::backend::config::{Config, ProfileKind, TabSide, WallpaperChoice};
use crate::backend::downloader::{Downloader, Tracker};
use crate::backend::install::{install_and_launch, JobDeps};
use crate::backend::manifest::ManifestCache;
use crate::backend::mods;
use crate::backend::paths::{open_in_explorer, Paths};
use crate::backend::{Event, Phase};
use crate::ui::{icons::Icons, mods_tab, play, settings, snow, theme};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Play,
    Mods,
    Settings,
}

const WALLPAPER_RADIUS: f32 = 26.0;
const WINDOW_INSET: f32 = 16.0;

pub struct App {
    pub cfg: Config,
    pub paths: Paths,
    pub rt: tokio::runtime::Runtime,
    pub events_rx: Receiver<Event>,
    pub events_tx: Sender<Event>,
    pub bg_dl: Option<Arc<Downloader>>,
    pub tracker: Option<Arc<Tracker>>,
    pub job_cancel: Option<Arc<AtomicBool>>,
    pub phase: Phase,
    pub status_error: Option<String>,
    pub logs: VecDeque<String>,
    pub tab: Tab,
    pub mods_cache: Vec<mods::ModInfo>,
    pub loader_version: String,
    pub wallpaper_texture: Option<TextureHandle>,
    pub wallpaper_previews: [Option<TextureHandle>; 3],
    pub wallpaper_key: String,
    pub wallpaper_failed: bool,
    pub snow: snow::Snow,
    pub dirty: bool,
    pub dirty_at: Option<Instant>,
    pub show_mod_url: bool,
    pub mod_url: String,
    pub delete_armed: Option<PathBuf>,
    pub install_dir_edit: String,
    pub install_dir_applied: String,
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext,
        cfg: Config,
        paths: Paths,
        rt: tokio::runtime::Runtime,
    ) -> Self {
        theme::install(&cc.egui_ctx);
        egui_extras::install_image_loaders(&cc.egui_ctx);
        let (events_tx, events_rx) = channel::<Event>();
        let bg_dl = Downloader::new(Arc::new(AtomicBool::new(false)))
            .ok()
            .map(Arc::new);
        let install_dir_text = cfg.install_dir.to_string_lossy().to_string();
        let profile_label = match cfg.profile {
            crate::backend::config::ProfileKind::Fabric => "Fabric",
            crate::backend::config::ProfileKind::Vanilla => "Vanilla",
            crate::backend::config::ProfileKind::Custom => "Свой клиент",
        };
        let mut app = App {
            events_rx,
            events_tx,
            bg_dl,
            tracker: None,
            job_cancel: None,
            phase: Phase::Idle,
            status_error: None,
            logs: VecDeque::new(),
            tab: Tab::Play,
            mods_cache: Vec::new(),
            loader_version: cfg.fabric_loader.clone(),
            wallpaper_texture: None,
            wallpaper_previews: [None, None, None],
            wallpaper_key: String::new(),
            wallpaper_failed: false,
            snow: snow::Snow::new(),
            dirty: false,
            dirty_at: None,
            show_mod_url: false,
            mod_url: String::new(),
            delete_armed: None,
            install_dir_edit: install_dir_text.clone(),
            install_dir_applied: install_dir_text,
            cfg,
            paths,
            rt,
        };
        app.push_log("Astral Client запущен");
        app.push_log(format!(
            "Профиль {profile_label}, версия Minecraft {}",
            app.cfg.game_version
        ));
        app.push_log(format!("Папка установки: {}", app.paths.base.display()));
        app.rescan_mods();
        app.spawn_startup_info();
        app
    }

    fn spawn_startup_info(&mut self) {
        let Some(dl) = self.bg_dl.clone() else {
            return;
        };
        let tx = self.events_tx.clone();
        let paths = self.paths.clone();
        let cfg = self.cfg.clone();
        self.rt.spawn(async move {
            let cache = ManifestCache::new(
                paths.cache.clone(),
                paths.cache_versions.clone(),
                paths.cache_fabric.clone(),
            );
            match cache.version_manifest(&dl).await {
                Ok(root) => {
                    let _ = tx.send(Event::Log(format!(
                        "Версия лаунчера: Minecraft {}. Последний релиз Mojang: {}",
                        cfg.game_version, root.latest.release
                    )));
                }
                Err(err) => {
                    let _ = tx.send(Event::Log(format!(
                        "Манифест Mojang недоступен, используется кэш: {err:#}"
                    )));
                }
            }
            match cache.latest_fabric_loader(&dl).await {
                Ok(version) => {
                    let _ = tx.send(Event::LoaderVersion(version));
                }
                Err(err) => {
                    let _ = tx.send(Event::Log(format!(
                        "Fabric Meta недоступен, используется {}: {err:#}",
                        cfg.fabric_loader
                    )));
                }
            }
        });
    }

    pub fn touch(&mut self) {
        self.dirty = true;
        self.dirty_at = Some(Instant::now());
    }

    pub fn save_config(&mut self) {
        if let Err(err) = self.cfg.save(&self.paths.config_file()) {
            self.push_log(format!("Ошибка сохранения конфигурации: {err:#}"));
        }
        self.dirty = false;
    }

    pub fn push_log(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.logs.push_back(format!("[{}] {text}", timestamp()));
        while self.logs.len() > 400 {
            self.logs.pop_front();
        }
    }

    pub fn rescan_mods(&mut self) {
        let java_version = self.cfg.java_feature.to_string();
        self.mods_cache = mods::scan(
            &self.paths.mods,
            &self.cfg.game_version,
            &self.loader_version,
            &java_version,
        );
    }

    pub fn start_job(&mut self) {
        if self.phase.busy() || self.phase == Phase::Running {
            return;
        }
        self.status_error = None;
        let cancel = Arc::new(AtomicBool::new(false));
        let tracker = Arc::new(Tracker::new("Подготовка"));
        let dl = match Downloader::new(cancel.clone()) {
            Ok(client) => Arc::new(client),
            Err(err) => {
                self.status_error = Some(format!("Не удалось создать сетевой клиент: {err:#}"));
                self.push_log(format!("[ОШИБКА] {err:#}"));
                return;
            }
        };
        let deps = JobDeps {
            cfg: self.cfg.clone(),
            paths: self.paths.clone(),
            events: self.events_tx.clone(),
            tracker: tracker.clone(),
        };
        self.job_cancel = Some(cancel);
        self.tracker = Some(tracker);
        self.phase = Phase::Preparing;
        self.push_log("Запуск установки и игры");
        self.rt.spawn(install_and_launch(deps, dl));
    }

    pub fn cancel_job(&mut self) {
        if let Some(flag) = &self.job_cancel {
            flag.store(true, Ordering::Relaxed);
            self.push_log("Отмена установки");
        }
    }

    pub fn download_mod_url(&mut self) {
        let url = self.mod_url.trim().to_string();
        if url.is_empty() {
            self.status_error = Some("Введите ссылку на .jar файл".to_string());
            return;
        }
        if !url.starts_with("http://") && !url.starts_with("https://") {
            self.status_error = Some("Ссылка должна начинаться с http:// или https://".to_string());
            return;
        }
        let Some(dl) = self.bg_dl.clone() else {
            self.status_error = Some("Сетевой клиент недоступен".to_string());
            return;
        };
        let paths = self.paths.clone();
        let tx = self.events_tx.clone();
        self.push_log(format!("Скачивание мода: {url}"));
        self.rt.spawn(async move {
            if let Err(err) = mods::download_from_url(dl, paths, tx.clone(), url).await {
                let _ = tx.send(Event::Error(format!("Не удалось скачать мод: {err:#}")));
            }
        });
        self.show_mod_url = false;
        self.mod_url.clear();
    }

    pub fn pick_mod_files(&mut self) {
        if let Some(files) = rfd::FileDialog::new()
            .set_title("Выберите моды Fabric")
            .add_filter("Fabric моды", &["jar"])
            .pick_files()
        {
            for line in mods::add_files(&self.paths.mods, &files) {
                self.push_log(line);
            }
            self.rescan_mods();
        }
    }

    pub fn pick_install_dir(&mut self) {
        if let Some(folder) = rfd::FileDialog::new()
            .set_title("Выберите папку установки")
            .pick_folder()
        {
            self.install_dir_edit = folder.to_string_lossy().to_string();
            self.apply_install_dir();
        }
    }

    pub fn apply_install_dir(&mut self) {
        let text = self.install_dir_edit.trim().to_string();
        if text.is_empty() {
            self.status_error = Some("Путь установки не может быть пустым".to_string());
            return;
        }
        self.cfg.install_dir = PathBuf::from(&text);
        self.paths = Paths::new(self.cfg.install_dir.clone());
        if let Err(err) = self.paths.ensure_dirs() {
            self.status_error = Some(format!("Не удалось создать папки установки: {err:#}"));
            return;
        }
        self.install_dir_applied = text;
        if let Err(err) = self.cfg.save(&self.paths.config_file()) {
            self.push_log(format!("Конфигурация не сохранена: {err:#}"));
        }
        self.dirty = false;
        self.push_log(format!("Папка установки: {}", self.paths.base.display()));
        self.rescan_mods();
    }

    pub fn open_install_dir(&mut self) {
        if let Err(err) = open_in_explorer(&self.paths.base) {
            self.status_error = Some(format!("Не удалось открыть папку: {err:#}"));
        }
    }

    pub fn open_mods_dir(&mut self) {
        let _ = std::fs::create_dir_all(&self.paths.mods);
        if let Err(err) = open_in_explorer(&self.paths.mods) {
            self.status_error = Some(format!("Не удалось открыть папку модов: {err:#}"));
        }
    }

    pub fn pick_custom_wallpaper(&mut self) {
        if let Some(file) = rfd::FileDialog::new()
            .set_title("Выберите изображение обоев")
            .add_filter("Изображения", &["png", "jpg", "jpeg"])
            .pick_file()
        {
            self.cfg.custom_wallpaper = Some(file);
            self.cfg.wallpaper = WallpaperChoice::Custom;
            self.wallpaper_failed = false;
            self.wallpaper_key.clear();
            self.touch();
        }
    }

    pub fn import_client(&mut self) {
        let Some(file) = rfd::FileDialog::new()
            .set_title("Выберите jar своего клиента")
            .add_filter("Java архив", &["jar"])
            .pick_file()
        else {
            return;
        };
        let paths = self.paths.clone();
        let tx = self.events_tx.clone();
        self.push_log(format!("Импорт клиента: {}", file.display()));
        self.rt.spawn(async move {
            let source = file.clone();
            let outcome =
                tokio::task::spawn_blocking(move || import_client_file(&paths, &source)).await;
            match outcome {
                Ok(Ok((message, as_mod))) => {
                    let _ = tx.send(Event::Log(message));
                    let _ = tx.send(Event::ClientImported { as_mod });
                }
                Ok(Err(err)) => {
                    let _ = tx.send(Event::Error(format!("Импорт клиента не удался: {err:#}")));
                }
                Err(err) => {
                    let _ = tx.send(Event::Error(format!("Импорт клиента не удался: {err}")));
                }
            }
        });
    }

    fn handle_event(&mut self, ctx: &egui::Context, event: Event) {
        match event {
            Event::Phase(phase) => self.phase = phase,
            Event::Log(text) => self.push_log(text),
            Event::Error(text) => {
                self.status_error = Some(text.clone());
                self.push_log(format!("[ОШИБКА] {text}"));
            }
            Event::Launched(pid) => {
                self.push_log(format!(
                    "Игра запущена (PID {pid}), лаунчер скрывается до завершения Minecraft"
                ));
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            }
            Event::ProcessExited(code) => {
                self.phase = Phase::Done;
                self.tracker = None;
                self.job_cancel = None;
                self.push_log(format!(
                    "Minecraft завершён (код {code:?}), лаунчер снова на экране"
                ));
                ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            Event::LoaderVersion(loader) => {
                if !loader.is_empty() && loader != self.cfg.fabric_loader {
                    self.cfg.fabric_loader = loader.clone();
                    self.touch();
                }
                self.loader_version = loader.clone();
                self.push_log(format!("Fabric Loader: {loader}"));
                self.rescan_mods();
            }
            Event::ModsChanged => self.rescan_mods(),
            Event::ClientImported { as_mod } => {
                if as_mod {
                    self.rescan_mods();
                } else {
                    self.cfg.profile = ProfileKind::Custom;
                    self.touch();
                    self.push_log("Профиль переключён на «Свой клиент»");
                }
            }
            Event::CloseWindow => ctx.send_viewport_cmd(ViewportCommand::Close),
        }
    }

    fn ensure_wallpaper(&mut self, ctx: &egui::Context) {
        if self.wallpaper_previews.iter().all(Option::is_none) {
            let sources: [(&str, &str); 3] = [
                (
                    "astral-preview-winter-forest",
                    include_str!("../assets/wallpapers/winter-forest.svg"),
                ),
                (
                    "astral-preview-winter-evening",
                    include_str!("../assets/wallpapers/winter-evening.svg"),
                ),
                (
                    "astral-preview-winter-night",
                    include_str!("../assets/wallpapers/winter-night.svg"),
                ),
            ];
            for (index, (name, source)) in sources.into_iter().enumerate() {
                if let Some(rgba) = render_svg_wallpaper(source, 320, 200) {
                    let size = [rgba.width() as usize, rgba.height() as usize];
                    let color_image =
                        egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                    self.wallpaper_previews[index] =
                        Some(ctx.load_texture(name, color_image, TextureOptions::LINEAR));
                }
            }
        }
        if !self.cfg.wallpaper_enabled {
            if self.wallpaper_texture.is_some() || !self.wallpaper_key.is_empty() {
                self.wallpaper_texture = None;
                self.wallpaper_key.clear();
            }
            return;
        }
        let key = match self.cfg.wallpaper {
            WallpaperChoice::WinterForest => "builtin:winter-forest".to_string(),
            WallpaperChoice::WinterEvening => "builtin:winter-evening".to_string(),
            WallpaperChoice::WinterNight => "builtin:winter-night".to_string(),
            WallpaperChoice::Custom => format!(
                "custom:{}",
                self.cfg
                    .custom_wallpaper
                    .as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_default()
            ),
        };
        let needs_rebuild = self.wallpaper_key != key
            || (self.wallpaper_texture.is_none() && !self.wallpaper_failed);
        if !needs_rebuild {
            return;
        }
        self.wallpaper_key = key;
        let rendered = match self.cfg.wallpaper {
            WallpaperChoice::WinterForest => render_rounded_svg_wallpaper(
                include_str!("../assets/wallpapers/winter-forest.svg"),
                1920,
                1080,
            ),
            WallpaperChoice::WinterEvening => render_rounded_svg_wallpaper(
                include_str!("../assets/wallpapers/winter-evening.svg"),
                1920,
                1080,
            ),
            WallpaperChoice::WinterNight => render_rounded_svg_wallpaper(
                include_str!("../assets/wallpapers/winter-night.svg"),
                1920,
                1080,
            ),
            WallpaperChoice::Custom => self
                .cfg
                .custom_wallpaper
                .as_ref()
                .and_then(|path| std::fs::read(path).ok())
                .and_then(|bytes| load_rounded_image_wallpaper(&bytes, WALLPAPER_RADIUS)),
        };
        match rendered {
            Some(color_image) => {
                self.wallpaper_texture =
                    Some(ctx.load_texture("astral-wallpaper", color_image, TextureOptions::LINEAR));
                self.wallpaper_failed = false;
            }
            None => {
                self.wallpaper_texture = None;
                if !self.wallpaper_failed {
                    self.push_log("Не удалось загрузить обои, использую зимний лес");
                    self.wallpaper_failed = true;
                }
                if let Some(fallback) = render_rounded_svg_wallpaper(
                    include_str!("../assets/wallpapers/winter-forest.svg"),
                    1920,
                    1080,
                ) {
                    self.wallpaper_texture = Some(ctx.load_texture(
                        "astral-wallpaper",
                        fallback,
                        TextureOptions::LINEAR,
                    ));
                }
            }
        }
    }

    pub fn paint_wallpaper_on(&self, ui: &mut egui::Ui) {
        let screen = ui.ctx().screen_rect();
        let painter = ui.painter_at(screen);
        painter.rect_filled(screen, egui::Rounding::same(16.0), theme::BASE);
        if !self.cfg.wallpaper_enabled {
            return;
        }
        let Some(texture) = self.wallpaper_texture.as_ref() else {
            return;
        };
        let inset = screen.shrink(WINDOW_INSET);
        if inset.width() > 4.0 && inset.height() > 4.0 {
            let (uv0, uv1) = cover_uv(texture.size_vec2(), inset.size());
            painter.image(
                texture.id(),
                inset,
                Rect::from_min_max(uv0.to_pos2(), uv1.to_pos2()),
                Color32::WHITE,
            );
        }
    }

    fn show_titlebar(&mut self, ctx: &egui::Context) {
        let game_version = self.cfg.game_version.clone();
        egui::TopBottomPanel::top("astral-titlebar")
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                self.paint_wallpaper_on(ui);
                let mut titlebar_rect = ui.available_rect_before_wrap();
                titlebar_rect.set_height(44.0);
                let drag = ui.allocate_rect(titlebar_rect, egui::Sense::click_and_drag());
                if drag.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if drag.double_clicked() {
                    let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                }
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(titlebar_rect), |inner| {
                    inner.with_layout(egui::Layout::right_to_left(egui::Align::Center), |row| {
                        row.add_space(12.0);
                        let close = widgets_public_icon_button(
                            row,
                            Icons::x(15.0, theme::TEXT),
                            theme::BAD_SOFT,
                        );
                        if close.clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                        close.on_hover_text("Закрыть");
                        let minimize = widgets_public_icon_button(
                            row,
                            Icons::minus(15.0, theme::TEXT),
                            theme::HOVER,
                        );
                        if minimize.clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                        }
                        minimize.on_hover_text("Свернуть");
                        row.add_space(10.0);
                        row.label(
                            RichText::new(format!("Minecraft {game_version}"))
                                .size(12.0)
                                .color(theme::TEXT_FAINT),
                        );
                        row.add_space(10.0);
                        row.label(
                            RichText::new("Astral Client")
                                .font(theme::bold_font(15.0))
                                .color(theme::TEXT),
                        );
                        row.add_space(8.0);
                        row.add(Icons::logo(20.0, theme::ACCENT));
                    });
                });
            });
    }

    fn show_sidebar(&mut self, ctx: &egui::Context) {
        let side = self.cfg.tab_bar_side;
        let panel = match side {
            TabSide::Left => egui::SidePanel::left("astral-nav"),
            TabSide::Right => egui::SidePanel::right("astral-nav"),
        };
        panel
            .resizable(false)
            .exact_width(92.0)
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                self.paint_wallpaper_on(ui);
                let inner_rect = ui.max_rect().shrink2(egui::Vec2::new(9.0, 10.0));
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner_rect), |ui| {
                    ui.add_space(2.0);
                    for (tab, label) in [
                        (Tab::Play, "Игра"),
                        (Tab::Mods, "Моды"),
                        (Tab::Settings, "Настройки"),
                    ] {
                        let selected = self.tab == tab;
                        let tint = if selected {
                            theme::ACCENT
                        } else {
                            theme::TEXT_DIM
                        };
                        let label_color = if selected {
                            theme::TEXT
                        } else {
                            theme::TEXT_FAINT
                        };
                        let icon = match tab {
                            Tab::Play => Icons::game(22.0, tint),
                            Tab::Mods => Icons::package(22.0, tint),
                            Tab::Settings => Icons::settings(22.0, tint),
                        };
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::new(72.0, 60.0), egui::Sense::click());
                        if selected {
                            ui.painter().rect_filled(
                                rect,
                                egui::Rounding::same(12.0),
                                theme::ACCENT_SOFT,
                            );
                            let bar_x = match side {
                                TabSide::Left => rect.left_top().x + 2.0,
                                TabSide::Right => rect.right_top().x - 5.0,
                            };
                            let bar = Rect::from_min_size(
                                egui::Pos2::new(bar_x, rect.top() + 14.0),
                                Vec2::new(3.0, 32.0),
                            );
                            ui.painter()
                                .rect_filled(bar, egui::Rounding::same(2.0), theme::ACCENT);
                        } else if response.hovered() {
                            ui.painter().rect_filled(
                                rect,
                                egui::Rounding::same(12.0),
                                Color32::from_rgba_unmultiplied(255, 255, 255, 12),
                            );
                        }
                        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect), |inner| {
                            inner.with_layout(
                                egui::Layout::top_down(egui::Align::Center),
                                |column| {
                                    column.add_space(10.0);
                                    column.add(icon);
                                    column.add_space(6.0);
                                    column
                                        .label(RichText::new(label).size(11.5).color(label_color));
                                },
                            );
                        });
                        if response.clicked() {
                            self.tab = tab;
                        }
                    }
                });
            });
    }

    fn show_content(&mut self, ctx: &egui::Context) {
        let tab = self.tab;
        egui::CentralPanel::default()
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                self.paint_wallpaper_on(ui);
                let outer = ui.max_rect();
                let inner_rect = egui::Rect::from_min_max(
                    egui::Pos2::new(outer.left() + 16.0, outer.top() + 4.0),
                    egui::Pos2::new(outer.right() - 16.0, outer.bottom() - 14.0),
                );
                ui.allocate_new_ui(
                    egui::UiBuilder::new().max_rect(inner_rect),
                    |content| match tab {
                        Tab::Play => play::show(self, content),
                        Tab::Mods => mods_tab::show(self, content),
                        Tab::Settings => settings::show(self, content),
                    },
                );
            });
    }
}

fn widgets_public_icon_button(
    ui: &mut egui::Ui,
    image: egui::Image,
    hover_fill: Color32,
) -> eframe::egui::Response {
    crate::ui::widgets::icon_button(ui, image, hover_fill, Vec2::new(34.0, 28.0))
}

fn import_client_file(paths: &Paths, source: &Path) -> Result<(String, bool)> {
    let file_name = source
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .context("у файла нет имени")?;
    if mods::contains_fabric_manifest(source) {
        let mut message = format!("Джарка {file_name} распознана как Fabric-мод");
        let single = [source.to_path_buf()];
        for line in mods::add_files(&paths.mods, &single) {
            message.push_str("; ");
            message.push_str(&line);
        }
        Ok((message, true))
    } else {
        let dest = paths.custom_client_jar();
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("создание папки {}", parent.display()))?;
        }
        std::fs::copy(source, &dest)
            .with_context(|| format!("копирование {file_name} в {}", dest.display()))?;
        let size_mb =
            std::fs::metadata(&dest).map(|meta| meta.len()).unwrap_or(0) as f64 / 1_048_576.0;
        Ok((
            format!(
                "Полный клиент {file_name} ({size_mb:.1} МБ) скопирован в {}",
                dest.display()
            ),
            false,
        ))
    }
}

fn timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let day_secs = secs % 86_400;
    format!(
        "{:02}:{:02}:{:02}",
        day_secs / 3600,
        (day_secs % 3600) / 60,
        day_secs % 60
    )
}

fn cover_uv(image_size: Vec2, target: Vec2) -> (Vec2, Vec2) {
    let image_ratio = image_size.x / image_size.y.max(1.0);
    let target_ratio = target.x / target.y.max(1.0);
    if image_ratio > target_ratio {
        let keep = target_ratio / image_ratio;
        let crop = (1.0 - keep) / 2.0;
        (Vec2::new(crop, 0.0), Vec2::new(1.0 - crop, 1.0))
    } else {
        let keep = image_ratio / target_ratio;
        let crop = (1.0 - keep) / 2.0;
        (Vec2::new(0.0, crop), Vec2::new(1.0, 1.0 - crop))
    }
}

fn round_corners(image: &mut image::RgbaImage, radius: f32) {
    let width = image.width() as f32;
    let height = image.height() as f32;
    let radius = radius.min(width / 2.0).min(height / 2.0);
    let rx = radius.ceil() as u32;
    let corners = [
        (0.0f32, 0.0f32, 0u32, rx, 0u32, rx),
        (width, 0.0, width as u32 - rx, width as u32, 0, rx),
        (0.0, height, 0, rx, height as u32 - rx, height as u32),
        (
            width,
            height,
            width as u32 - rx,
            width as u32,
            height as u32 - rx,
            height as u32,
        ),
    ];
    for (cx, cy, x0, x1, y0, y1) in corners {
        for y in y0..y1.min(image.height()) {
            for x in x0..x1.min(image.width()) {
                let dx = cx - x as f32;
                let dy = cy - y as f32;
                let distance = (dx * dx + dy * dy).sqrt();
                let coverage = ((radius - distance) * 2.0).clamp(0.0, 1.0);
                if coverage <= 0.0 {
                    image.get_pixel_mut(x, y).0[3] = 0;
                } else if coverage < 1.0 {
                    let pixel = image.get_pixel_mut(x, y);
                    pixel.0[3] = (pixel.0[3] as f32 * coverage) as u8;
                }
            }
        }
    }
}

fn render_svg_wallpaper(source: &str, width: u32, height: u32) -> Option<image::RgbaImage> {
    use resvg::usvg::TreeParsing;
    let options = resvg::usvg::Options::default();
    let usvg_tree = resvg::usvg::Tree::from_str(source, &options).ok()?;
    let tree = resvg::Tree::from_usvg(&usvg_tree);
    let svg_width = tree.size.width();
    let svg_height = tree.size.height();
    if svg_width <= 0.0 || svg_height <= 0.0 {
        return None;
    }
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)?;
    let scale = resvg::tiny_skia::Transform::from_scale(
        width as f32 / svg_width,
        height as f32 / svg_height,
    );
    tree.render(scale, &mut pixmap.as_mut());
    image::RgbaImage::from_raw(width, height, pixmap.take())
}

fn render_rounded_svg_wallpaper(source: &str, width: u32, height: u32) -> Option<egui::ColorImage> {
    let mut rgba = render_svg_wallpaper(source, width, height)?;
    round_corners(&mut rgba, WALLPAPER_RADIUS);
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(
        size,
        rgba.as_raw(),
    ))
}

fn load_rounded_image_wallpaper(bytes: &[u8], radius: f32) -> Option<egui::ColorImage> {
    let decoded = image::load_from_memory(bytes).ok()?;
    let mut rgba = decoded.to_rgba8();
    round_corners(&mut rgba, radius);
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(
        size,
        rgba.as_raw(),
    ))
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(event) = self.events_rx.try_recv() {
            self.handle_event(ctx, event);
        }
        if self.dirty {
            if let Some(at) = self.dirty_at {
                if at.elapsed() >= Duration::from_millis(900) {
                    self.save_config();
                }
            }
        }
        self.ensure_wallpaper(ctx);
        self.show_titlebar(ctx);
        self.show_sidebar(ctx);
        self.show_content(ctx);
        self.snow.update(ctx);
        self.snow.paint(ctx);
        ctx.request_repaint_after(Duration::from_millis(16));
    }
}
