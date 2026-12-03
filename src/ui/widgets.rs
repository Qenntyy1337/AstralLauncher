use eframe::egui::{
    self, Color32, Frame, Layout, Margin, Pos2, ProgressBar, Response, RichText, Rounding, Sense,
    Spinner, Ui, Vec2,
};

use super::theme;
use crate::backend::downloader::TrackerSnapshot;

pub fn card<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::none()
        .fill(theme::CARD)
        .stroke(theme::CARD_STROKE)
        .rounding(Rounding::same(14.0))
        .inner_margin(Margin::same(16.0))
        .show(ui, add_contents)
        .inner
}

pub fn card_title(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(theme::bold_font(13.0))
            .color(theme::TEXT_FAINT),
    );
}

pub fn h1(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(theme::bold_font(28.0))
            .color(theme::TEXT),
    );
}

pub fn section(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(theme::bold_font(17.0))
            .color(theme::TEXT),
    );
}

pub fn hint(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(12.0).color(theme::TEXT_FAINT));
}

pub fn icon_button(ui: &mut Ui, image: egui::Image, hover_fill: Color32, size: Vec2) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, Rounding::same(8.0), hover_fill);
    }
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect), |inner| {
        inner.centered_and_justified(|center| {
            center.add(image);
        });
    });
    response
}

pub enum LaunchState {
    Ready,
    Busy,
    Running,
}

pub fn launch_button(ui: &mut Ui, label: &str, icon: egui::Image, state: LaunchState) -> Response {
    let width = ui.available_width();
    let height = 50.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let base = match state {
        LaunchState::Ready => theme::ACCENT,
        LaunchState::Busy => Color32::from_rgba_unmultiplied(42, 50, 68, 220),
        LaunchState::Running => Color32::from_rgba_unmultiplied(56, 68, 94, 220),
    };
    let fill = if matches!(state, LaunchState::Ready) && response.hovered() {
        theme::ACCENT_HOVER
    } else {
        base
    };
    ui.painter().rect_filled(rect, Rounding::same(14.0), fill);
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_string(), theme::bold_font(16.5), Color32::WHITE);
    let icon_size = 17.0;
    let total = galley.size().x + icon_size + 10.0;
    let start_x = rect.center().x - total / 2.0;
    let icon_rect = egui::Rect::from_center_size(
        Pos2::new(start_x + icon_size / 2.0, rect.center().y),
        Vec2::splat(icon_size),
    );
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(icon_rect), |inner| {
        inner.centered_and_justified(|center| {
            center.add(icon);
        });
    });
    ui.painter().galley(
        Pos2::new(
            start_x + icon_size + 10.0,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        Color32::WHITE,
    );
    if !matches!(state, LaunchState::Ready) {
        ui.painter()
            .rect_filled(rect, Rounding::same(14.0), Color32::from_black_alpha(46));
    }
    response
}

pub fn chip(ui: &mut Ui, icon: egui::Image, text: &str, color: Color32) {
    Frame::none()
        .fill(Color32::from_rgba_unmultiplied(
            color.r(),
            color.g(),
            color.b(),
            30,
        ))
        .rounding(Rounding::same(13.0))
        .inner_margin(Margin::symmetric(10.0, 5.0))
        .show(ui, |inner| {
            inner.horizontal(|row| {
                row.add(icon);
                row.add_space(6.0);
                row.label(RichText::new(text).size(12.5).color(color));
            });
        });
}

pub fn progress_view(ui: &mut Ui, snapshot: &TrackerSnapshot, busy: bool) {
    ui.horizontal(|row| {
        row.label(
            RichText::new(snapshot.phase.clone())
                .size(13.0)
                .color(theme::TEXT),
        );
        if busy && snapshot.total_bytes == 0 {
            row.add(Spinner::new().size(14.0));
        }
    });
    if snapshot.total_bytes > 0 {
        let fraction = (snapshot.done_bytes as f32 / snapshot.total_bytes as f32).clamp(0.0, 1.0);
        let bar = ProgressBar::new(fraction)
            .desired_height(6.0)
            .fill(theme::ACCENT);
        ui.add(bar);
        ui.horizontal(|row| {
            row.label(
                RichText::new(format!(
                    "{:.1} / {:.1} МБ",
                    snapshot.done_bytes as f64 / 1_048_576.0,
                    snapshot.total_bytes as f64 / 1_048_576.0
                ))
                .size(11.5)
                .color(theme::TEXT_DIM),
            );
            row.with_layout(Layout::right_to_left(egui::Align::Center), |right| {
                right.label(
                    RichText::new(format!(
                        "{} / {} файлов",
                        snapshot.files_done, snapshot.files_total
                    ))
                    .size(11.5)
                    .color(theme::TEXT_FAINT),
                );
            });
        });
        if !snapshot.current_file.is_empty() {
            hint(ui, &snapshot.current_file);
        }
    }
}
