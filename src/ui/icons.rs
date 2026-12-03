use eframe::egui::{Color32, Image, Vec2};

const LOGO: &str = include_str!("../../assets/icons/logo.svg");
const GAMEPAD: &str = include_str!("../../assets/icons/gamepad.svg");
const PACKAGE: &str = include_str!("../../assets/icons/package.svg");
const SETTINGS: &str = include_str!("../../assets/icons/settings.svg");
const PLAY: &str = include_str!("../../assets/icons/play.svg");
const USER: &str = include_str!("../../assets/icons/user.svg");
const HARD_DRIVE: &str = include_str!("../../assets/icons/hard-drive.svg");
const MEMORY: &str = include_str!("../../assets/icons/memory.svg");
const MONITOR: &str = include_str!("../../assets/icons/monitor.svg");
const TERMINAL: &str = include_str!("../../assets/icons/terminal.svg");
const IMAGE: &str = include_str!("../../assets/icons/image.svg");
const FOLDER_PLUS: &str = include_str!("../../assets/icons/folder-plus.svg");
const FOLDER_OPEN: &str = include_str!("../../assets/icons/folder-open.svg");
const TRASH: &str = include_str!("../../assets/icons/trash.svg");
const DOWNLOAD: &str = include_str!("../../assets/icons/download.svg");
const LINK: &str = include_str!("../../assets/icons/link.svg");
const REFRESH: &str = include_str!("../../assets/icons/refresh.svg");
const SHIELD: &str = include_str!("../../assets/icons/shield.svg");
const ALERT: &str = include_str!("../../assets/icons/alert.svg");
const CHECK: &str = include_str!("../../assets/icons/check.svg");
const MINUS: &str = include_str!("../../assets/icons/minus.svg");
const X: &str = include_str!("../../assets/icons/x.svg");
const CPU: &str = include_str!("../../assets/icons/cpu.svg");
const PANEL_LEFT: &str = include_str!("../../assets/icons/panel-left.svg");
const PUZZLE: &str = include_str!("../../assets/icons/puzzle.svg");

fn svg(uri: &'static str, source: &'static str, size: f32, tint: Color32) -> Image<'static> {
    Image::from_bytes(uri, source.as_bytes())
        .max_size(Vec2::splat(size))
        .tint(tint)
}

pub struct Icons;

impl Icons {
    pub fn logo(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://logo.svg", LOGO, size, tint)
    }
    pub fn game(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://gamepad.svg", GAMEPAD, size, tint)
    }
    pub fn package(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://package.svg", PACKAGE, size, tint)
    }
    pub fn settings(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://settings.svg", SETTINGS, size, tint)
    }
    pub fn play(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://play.svg", PLAY, size, tint)
    }
    pub fn user(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://user.svg", USER, size, tint)
    }
    pub fn hard_drive(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://hard-drive.svg", HARD_DRIVE, size, tint)
    }
    pub fn memory(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://memory.svg", MEMORY, size, tint)
    }
    pub fn monitor(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://monitor.svg", MONITOR, size, tint)
    }
    pub fn terminal(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://terminal.svg", TERMINAL, size, tint)
    }
    pub fn image(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://image.svg", IMAGE, size, tint)
    }
    pub fn folder_plus(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://folder-plus.svg", FOLDER_PLUS, size, tint)
    }
    pub fn folder_open(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://folder-open.svg", FOLDER_OPEN, size, tint)
    }
    pub fn trash(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://trash.svg", TRASH, size, tint)
    }
    pub fn download(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://download.svg", DOWNLOAD, size, tint)
    }
    pub fn link(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://link.svg", LINK, size, tint)
    }
    pub fn refresh(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://refresh.svg", REFRESH, size, tint)
    }
    pub fn shield(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://shield.svg", SHIELD, size, tint)
    }
    pub fn alert(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://alert.svg", ALERT, size, tint)
    }
    pub fn check(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://check.svg", CHECK, size, tint)
    }
    pub fn minus(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://minus.svg", MINUS, size, tint)
    }
    pub fn x(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://x.svg", X, size, tint)
    }
    pub fn cpu(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://cpu.svg", CPU, size, tint)
    }
    pub fn panel_left(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://panel-left.svg", PANEL_LEFT, size, tint)
    }
    pub fn puzzle(size: f32, tint: Color32) -> Image<'static> {
        svg("bytes://puzzle.svg", PUZZLE, size, tint)
    }
}
