use eframe::egui::{self, Checkbox, Label, Layout, RichText, ScrollArea, TextEdit, Ui, Vec2};

use super::icons::Icons;
use super::theme;
use super::widgets;
use crate::app::App;
use crate::backend::mods::{Compat, ModInfo};

pub fn show(app: &mut App, ui: &mut Ui) {
    ui.horizontal(|row| {
        row.label(
            RichText::new("Моды")
                .font(theme::bold_font(22.0))
                .color(theme::TEXT),
        );
        row.add_space(8.0);
        row.label(
            RichText::new(format!(
                "Fabric {} · {} файлов",
                app.cfg.game_version,
                app.mods_cache.len()
            ))
            .size(13.0)
            .color(theme::TEXT_FAINT),
        );
        row.with_layout(Layout::right_to_left(egui::Align::Center), |right| {
            let add_url = widgets::icon_button(
                right,
                Icons::link(17.0, theme::TEXT),
                theme::HOVER,
                Vec2::new(34.0, 30.0),
            );
            if add_url.clicked() {
                app.show_mod_url = !app.show_mod_url;
            }
            add_url.on_hover_text("Добавить мод по ссылке");

            let add_file = widgets::icon_button(
                right,
                Icons::folder_plus(17.0, theme::TEXT),
                theme::HOVER,
                Vec2::new(34.0, 30.0),
            );
            if add_file.clicked() {
                app.pick_mod_files();
            }
            add_file.on_hover_text("Добавить .jar файлы");

            let refresh = widgets::icon_button(
                right,
                Icons::refresh(17.0, theme::TEXT),
                theme::HOVER,
                Vec2::new(34.0, 30.0),
            );
            if refresh.clicked() {
                app.rescan_mods();
                app.push_log("Список модов обновлён");
            }
            refresh.on_hover_text("Обновить список");

            let open_dir = widgets::icon_button(
                right,
                Icons::folder_open(17.0, theme::TEXT),
                theme::HOVER,
                Vec2::new(34.0, 30.0),
            );
            if open_dir.clicked() {
                app.open_mods_dir();
            }
            open_dir.on_hover_text("Открыть папку модов");
        });
    });
    ui.add_space(6.0);

    if crate::backend::mods::fabric_api_present(&app.mods_cache) {
        widgets::chip(
            ui,
            Icons::check(13.0, theme::GOOD),
            "Fabric API найден",
            theme::GOOD,
        );
    } else {
        ui.horizontal(|row| {
            widgets::chip(
                row,
                Icons::alert(13.0, theme::WARN),
                "Fabric API не найден",
                theme::WARN,
            );
            widgets::hint(row, "Большинство Fabric-модов требуют Fabric API");
        });
    }
    ui.add_space(8.0);

    if app.show_mod_url {
        widgets::card(ui, |card| {
            widgets::card_title(card, "ДОБАВИТЬ МОД ПО ССЫЛКЕ");
            card.add_space(6.0);
            card.horizontal(|row| {
                let input = row.add(
                    TextEdit::singleline(&mut app.mod_url)
                        .hint_text("https://example.com/mod.jar")
                        .desired_width(360.0),
                );
                if input.lost_focus() && row.input(|state| state.key_pressed(egui::Key::Enter)) {
                    app.download_mod_url();
                }
                let go = widgets::icon_button(
                    row,
                    Icons::download(16.0, theme::ACCENT),
                    theme::HOVER,
                    Vec2::new(34.0, 30.0),
                );
                if go.clicked() {
                    app.download_mod_url();
                }
                let close = widgets::icon_button(
                    row,
                    Icons::x(16.0, theme::TEXT_DIM),
                    theme::HOVER,
                    Vec2::new(34.0, 30.0),
                );
                if close.clicked() {
                    app.show_mod_url = false;
                }
            });
            widgets::hint(
                card,
                "Укажите прямую ссылку на .jar сборку мода, например релиз с GitHub.",
            );
        });
        ui.add_space(8.0);
    }

    ScrollArea::vertical().auto_shrink(false).show(ui, |scroll| {
        if app.mods_cache.is_empty() {
            scroll.vertical_centered_justified(|center| {
                center.add_space(48.0);
                center.add(Icons::package(42.0, theme::TEXT_FAINT));
                center.add_space(12.0);
                center.label(RichText::new("Моды не найдены").size(15.0).color(theme::TEXT_DIM));
                center.label(
                    RichText::new("Нажмите «Добавить файл» или «Добавить по ссылке». Моды хранятся в папке mods внутри папки установки.")
                        .size(12.0)
                        .color(theme::TEXT_FAINT),
                );
            });
            return;
        }
        for info in app.mods_cache.clone() {
            render_mod_row(scroll, app, info);
            scroll.add_space(8.0);
        }
        scroll.add_space(4.0);
    });
}

fn render_mod_row(ui: &mut Ui, app: &mut App, info: ModInfo) {
    let armed = app.delete_armed.as_deref() == Some(info.path.as_path());
    widgets::card(ui, |card| {
        card.horizontal(|row| {
            row.vertical(|texts| {
                texts.horizontal(|top| {
                    top.add(Label::new(
                        RichText::new(info.name.clone())
                            .font(theme::bold_font(14.5))
                            .color(theme::TEXT),
                    ));
                    if !info.version.is_empty() {
                        top.add_space(6.0);
                        top.label(
                            RichText::new(format!("v{}", info.version))
                                .size(12.0)
                                .color(theme::TEXT_DIM),
                        );
                    }
                    if info.fabric_api {
                        top.add_space(6.0);
                        top.add(Icons::puzzle(13.0, theme::ACCENT));
                    }
                });
                texts.label(
                    RichText::new(describe(&info))
                        .size(11.5)
                        .color(theme::TEXT_FAINT),
                );
                match &info.compat {
                    Compat::Incompatible(reason) => {
                        texts.label(
                            RichText::new(format!("Не совместим: {reason}"))
                                .size(11.5)
                                .color(theme::BAD),
                        );
                    }
                    Compat::Unknown => {
                        texts.label(
                            RichText::new("fabric.mod.json не найден — мод может не загрузиться")
                                .size(11.5)
                                .color(theme::WARN),
                        );
                    }
                    Compat::Ok => {}
                }
            });

            row.with_layout(Layout::right_to_left(egui::Align::Center), |right| {
                let mut enabled = info.enabled;
                let toggle = right.add(Checkbox::without_text(&mut enabled));
                if toggle.changed() {
                    match crate::backend::mods::toggle_enabled(&info.path) {
                        Ok(_) => {
                            app.push_log(format!(
                                "Мод «{}»: {}",
                                info.name,
                                if enabled {
                                    "включён"
                                } else {
                                    "выключен"
                                }
                            ));
                        }
                        Err(err) => {
                            app.status_error = Some(format!("Не удалось переключить мод: {err:#}"));
                        }
                    }
                    app.rescan_mods();
                }
                toggle.on_hover_text("Включён / выключен");

                let trash = widgets::icon_button(
                    right,
                    Icons::trash(15.0, if armed { theme::BAD } else { theme::TEXT_DIM }),
                    theme::BAD_SOFT,
                    Vec2::new(30.0, 28.0),
                );
                if trash.clicked() {
                    if armed {
                        match crate::backend::mods::delete(&info.path) {
                            Ok(_) => {
                                app.push_log(format!("Мод «{}» удалён", info.name));
                                app.delete_armed = None;
                            }
                            Err(err) => {
                                app.status_error = Some(format!("Не удалось удалить мод: {err:#}"));
                            }
                        }
                        app.rescan_mods();
                    } else {
                        app.delete_armed = Some(info.path.clone());
                    }
                }
                trash.on_hover_text(if armed {
                    "Нажмите ещё раз для удаления"
                } else {
                    "Удалить мод"
                });

                if armed {
                    right.label(RichText::new("Удалить?").size(12.0).color(theme::BAD));
                }

                if info.compat == Compat::Ok {
                    widgets::chip(
                        right,
                        Icons::shield(13.0, theme::GOOD),
                        "Совместим",
                        theme::GOOD,
                    );
                }
            });
        });
    });
}

fn describe(info: &ModInfo) -> String {
    let mut parts = Vec::new();
    if !info.id.is_empty() {
        parts.push(format!("id: {}", info.id));
    }
    if !info.description.is_empty() {
        let mut text = info.description.replace('\n', " ");
        if text.len() > 120 {
            text.truncate(117);
            text.push_str("...");
        }
        parts.push(text);
    }
    if parts.is_empty() {
        info.file_name.clone()
    } else {
        parts.join(" · ")
    }
}
