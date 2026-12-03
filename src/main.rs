mod app;
mod backend;
mod ui;

use eframe::egui;

fn main() -> Result<(), eframe::Error> {
    let cfg = backend::config::Config::bootstrap();
    let paths = backend::paths::Paths::new(cfg.install_dir.clone());
    if let Err(err) = paths.ensure_dirs() {
        eprintln!("Не удалось создать папки установки: {err}");
    }
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(err) => {
            eprintln!("Не удалось создать фоновый рантайм: {err}");
            return Ok(());
        }
    };
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("AstralLauncher")
            .with_inner_size([1080.0, 680.0])
            .with_min_inner_size([940.0, 600.0])
            .with_transparent(true)
            .with_decorations(false)
            .with_icon(load_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "AstralLauncher",
        native_options,
        Box::new(move |cc| {
            Ok(Box::new(app::App::new(cc, cfg, paths, runtime)) as Box<dyn eframe::App>)
        }),
    )
}

fn load_icon() -> egui::IconData {
    const BYTES: &[u8] = include_bytes!("../assets/icons/app-icon.png");
    match image::load_from_memory(BYTES) {
        Ok(decoded) => {
            let rgba = decoded.to_rgba8();
            egui::IconData {
                width: rgba.width(),
                height: rgba.height(),
                rgba: rgba.into_raw(),
            }
        }
        Err(_) => egui::IconData {
            width: 1,
            height: 1,
            rgba: vec![0, 0, 0, 0],
        },
    }
}
