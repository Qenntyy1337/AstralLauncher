use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Shadow, Stroke, TextStyle, Vec2,
    Visuals,
};

pub const ACCENT: Color32 = Color32::from_rgb(79, 140, 255);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(104, 158, 255);
pub const ACCENT_SOFT: Color32 = soft(79, 140, 255, 36);
pub const CARD: Color32 = soft(14, 17, 28, 232);
pub const FIELD: Color32 = soft(9, 12, 20, 205);
pub const WIDGET: Color32 = soft(26, 32, 48, 220);
pub const HOVER: Color32 = soft(46, 56, 82, 190);
pub const BAD_SOFT: Color32 = soft(242, 109, 109, 40);
pub const TEXT: Color32 = Color32::from_rgb(233, 237, 245);
pub const TEXT_DIM: Color32 = Color32::from_rgb(154, 165, 184);
pub const TEXT_FAINT: Color32 = Color32::from_rgb(110, 119, 138);
pub const GOOD: Color32 = Color32::from_rgb(67, 209, 158);
pub const WARN: Color32 = Color32::from_rgb(240, 180, 84);
pub const BAD: Color32 = Color32::from_rgb(242, 109, 109);
pub const BASE: Color32 = Color32::from_rgb(11, 14, 22);
pub const CARD_STROKE: Stroke = Stroke {
    width: 1.0,
    color: soft(88, 102, 148, 52),
};

pub const BOLD_FAMILY: &str = "astral-bold";

const FONT_REGULAR: &[u8] = include_bytes!("../../assets/fonts/LiberationSans-Regular.ttf");
const FONT_BOLD: &[u8] = include_bytes!("../../assets/fonts/LiberationSans-Bold.ttf");
const FONT_MONO: &[u8] = include_bytes!("../../assets/fonts/DejaVuSansMono.ttf");

const fn soft(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    let red = ((r as u32 * a as u32 + 127) / 255) as u8;
    let green = ((g as u32 * a as u32 + 127) / 255) as u8;
    let blue = ((b as u32 * a as u32 + 127) / 255) as u8;
    Color32::from_rgba_premultiplied(red, green, blue, a)
}

pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOLD_FAMILY.into()))
}

pub fn install(ctx: &egui::Context) {
    install_fonts(ctx);
    install_style(ctx);
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "liberation".to_string(),
        FontData::from_static(FONT_REGULAR),
    );
    fonts.font_data.insert(
        "liberation-bold".to_string(),
        FontData::from_static(FONT_BOLD),
    );
    fonts
        .font_data
        .insert("dejavu-mono".to_string(), FontData::from_static(FONT_MONO));
    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    proportional.insert(0, "liberation".to_string());
    fonts.families.insert(
        FontFamily::Name(BOLD_FAMILY.into()),
        vec!["liberation-bold".to_string(), "liberation".to_string()],
    );
    let monospace = fonts.families.entry(FontFamily::Monospace).or_default();
    monospace.insert(0, "dejavu-mono".to_string());
    ctx.set_fonts(fonts);
}

fn install_style(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_fill = CARD;
    visuals.extreme_bg_color = FIELD;
    visuals.faint_bg_color = soft(255, 255, 255, 8);
    visuals.hyperlink_color = ACCENT;
    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke = Stroke {
        width: 1.0,
        color: Color32::WHITE,
    };
    visuals.window_stroke = CARD_STROKE;
    visuals.window_shadow = Shadow::NONE;
    visuals.popup_shadow = Shadow::NONE;
    visuals.widgets.noninteractive.bg_fill = Color32::TRANSPARENT;
    visuals.widgets.noninteractive.fg_stroke = Stroke {
        width: 1.0,
        color: TEXT_DIM,
    };
    visuals.widgets.noninteractive.bg_stroke = Stroke::NONE;
    visuals.widgets.noninteractive.rounding = egui::Rounding::same(6.0);
    visuals.widgets.inactive.bg_fill = WIDGET;
    visuals.widgets.inactive.fg_stroke = Stroke {
        width: 1.0,
        color: TEXT,
    };
    visuals.widgets.inactive.rounding = egui::Rounding::same(8.0);
    visuals.widgets.hovered.bg_fill = HOVER;
    visuals.widgets.hovered.fg_stroke = Stroke {
        width: 1.0,
        color: Color32::WHITE,
    };
    visuals.widgets.hovered.rounding = egui::Rounding::same(8.0);
    visuals.widgets.active.bg_fill = ACCENT;
    visuals.widgets.active.fg_stroke = Stroke {
        width: 1.0,
        color: Color32::WHITE,
    };
    visuals.widgets.active.rounding = egui::Rounding::same(8.0);
    visuals.widgets.open.bg_fill = ACCENT_SOFT;
    visuals.widgets.open.fg_stroke = Stroke {
        width: 1.0,
        color: TEXT,
    };
    visuals.widgets.open.rounding = egui::Rounding::same(8.0);

    let mut style = egui::Style::default();
    style.visuals = visuals;
    style.interaction.selectable_labels = true;
    style.interaction.multi_widget_text_select = true;
    style.spacing.item_spacing = Vec2::new(10.0, 10.0);
    style.spacing.button_padding = Vec2::new(14.0, 8.0);
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.bar_inner_margin = 4.0;
    style.spacing.scroll.bar_outer_margin = 2.0;
    style.text_styles = [
        (TextStyle::Heading, bold_font(30.0)),
        (TextStyle::Body, FontId::proportional(14.5)),
        (TextStyle::Button, FontId::proportional(14.5)),
        (TextStyle::Small, FontId::proportional(11.5)),
        (TextStyle::Monospace, FontId::monospace(12.5)),
    ]
    .into_iter()
    .collect();
    ctx.set_style(style);
}
