use eframe::egui::{
    self, CollapsingHeader, Color32, Label, Layout, RichText, ScrollArea, Slider, TextEdit, Ui,
    Vec2,
};

use super::icons::Icons;
use super::theme;
use super::widgets::{self, LaunchState};
use crate::app::App;
use crate::backend::config::ProfileKind;
use crate::backend::mods;
use crate::backend::Phase;

pub fn show(app: &mut App, ui: &mut Ui) {
    let game_version = app.cfg.game_version.clone();
    let loader = app.loader_version.clone();

    ui.horizontal(|row| {
        widgets::h1(row, &format!("Minecraft {game_version}"));
        row.add_space(10.0);
        row.label(
            RichText::new(match app.cfg.profile {
                ProfileKind::Fabric => format!("Fabric Loader {loader}"),
                ProfileKind::Vanilla => "Vanilla".to_string(),
                ProfileKind::Custom => "Свой клиент".to_string(),
            })
            .size(13.0)
            .color(theme::TEXT_FAINT),
        );
    });
    ui.add_space(4.0);

    egui::SidePanel::right("astral-play-right")
        .resizable(false)
        .exact_width(340.0)
        .frame(egui::Frame::none())
        .show_inside(ui, |right| {
            right_column(app, right);
        });

    egui::CentralPanel::default()
        .frame(egui::Frame::none())
        .show_inside(ui, |left| {
            left_column(app, left);
        });
}

fn left_column(app: &mut App, ui: &mut Ui) {
    ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |scroll| {
            widgets::card(scroll, |card_ui| {
                card_ui.label(
                    RichText::new(
                        "AstralLauncher — компактный лаунчер на Rust для Minecraft 26.3 и Fabric 26.3. \
                        Лаунчер сам скачивает версию игры, библиотеки, ресурсы и Java-рантайм, проверяет \
                        целостность файлов по SHA-1 и хранит всё в одной папке установки. Моды для Fabric \
                        включаются и выключаются прямо из вкладки «Моды», а прогресс загрузки виден в \
                        реальном времени.",
                    )
                    .size(13.5)
                    .color(theme::TEXT_DIM),
                );
            });
            scroll.add_space(10.0);

            widgets::card(scroll, |card_ui| {
                card_ui.horizontal(|row| {
                    row.add(Icons::memory(18.0, theme::ACCENT));
                    row.add_space(8.0);
                    widgets::card_title(row, "ПАМЯТЬ");
                    row.with_layout(Layout::right_to_left(egui::Align::Center), |right| {
                        right.label(
                            RichText::new(format!("{} GB", app.cfg.ram_gb))
                                .font(theme::bold_font(18.0))
                                .color(theme::ACCENT),
                        );
                    });
                });
                let response = card_ui.add(Slider::new(&mut app.cfg.ram_gb, 2..=32).text(""));
                if response.changed() {
                    app.touch();
                }
                card_ui.horizontal(|row| {
                    row.label(RichText::new("2 GB").size(11.0).color(theme::TEXT_FAINT));
                    row.with_layout(Layout::right_to_left(egui::Align::Center), |right| {
                        right.label(RichText::new("32 GB").size(11.0).color(theme::TEXT_FAINT));
                    });
                });
            });
            scroll.add_space(10.0);

            widgets::card(scroll, |card_ui| {
                card_ui.horizontal(|row| {
                    row.add(Icons::user(18.0, theme::ACCENT));
                    row.add_space(8.0);
                    widgets::card_title(row, "АККАУНТ");
                });
                card_ui.add_space(6.0);
                let nickname = card_ui.add(
                    TextEdit::singleline(&mut app.cfg.username)
                        .hint_text("Ник игрока")
                        .desired_width(240.0),
                );
                if nickname.changed() {
                    app.touch();
                }
                card_ui.add_space(2.0);
                widgets::hint(
                    card_ui,
                    "Офлайн-режим: UUID генерируется из ника автоматически.",
                );
            });
            scroll.add_space(10.0);

            widgets::card(scroll, |card_ui| {
                card_ui.horizontal(|row| {
                    row.add(Icons::package(18.0, theme::ACCENT));
                    row.add_space(8.0);
                    widgets::card_title(row, "СВОЙ КЛИЕНТ");
                });
                card_ui.add_space(8.0);
                let imported = app.paths.custom_client_jar().is_file();
                if imported {
                    widgets::chip(
                        card_ui,
                        Icons::check(13.0, theme::GOOD),
                        "Клиент импортирован",
                        theme::GOOD,
                    );
                } else {
                    widgets::hint(card_ui, "Клиент ещё не импортирован.");
                }
                card_ui.add_space(8.0);
                let import = card_ui.add(
                    egui::Button::image_and_text(
                        Icons::folder_plus(15.0, theme::TEXT),
                        RichText::new("Импортировать клиент (.jar)").size(13.0),
                    ),
                );
                if import.clicked() {
                    app.import_client();
                }
                card_ui.add_space(6.0);
                widgets::hint(
                    card_ui,
                    "Джарка с fabric.mod.json добавится в моды. Полный клиент-джарка заменит стандартный client.jar, и профиль переключится на «Свой клиент».",
                );
            });
        });
}

fn right_column(app: &mut App, ui: &mut Ui) {
    ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |scroll| {
            widgets::card(scroll, |card_ui| {
                widgets::card_title(card_ui, "ПРОФИЛЬ");
                card_ui.add_space(6.0);
                let mut changed = false;
                let game_version = app.cfg.game_version.clone();
                egui::ComboBox::from_id_salt("astral-profile")
                    .selected_text(match app.cfg.profile {
                        ProfileKind::Fabric => format!("Fabric {game_version}"),
                        ProfileKind::Vanilla => format!("Vanilla {game_version}"),
                        ProfileKind::Custom => "Свой клиент".to_string(),
                    })
                    .width(card_ui.available_width() - 8.0)
                    .show_ui(card_ui, |combo| {
                        changed |= combo
                            .selectable_value(
                                &mut app.cfg.profile,
                                ProfileKind::Fabric,
                                format!("Fabric {game_version}"),
                            )
                            .changed();
                        changed |= combo
                            .selectable_value(
                                &mut app.cfg.profile,
                                ProfileKind::Vanilla,
                                format!("Vanilla {game_version}"),
                            )
                            .changed();
                        changed |= combo
                            .selectable_value(
                                &mut app.cfg.profile,
                                ProfileKind::Custom,
                                "Свой клиент (полный jar)",
                            )
                            .changed();
                    });
                let versions = app.release_versions.clone();
                egui::ComboBox::from_id_salt("astral-game-version")
                    .selected_text(game_version.clone())
                    .width(card_ui.available_width() - 8.0)
                    .show_ui(card_ui, |combo| {
                        for version in &versions {
                            changed |= combo
                                .selectable_value(&mut app.cfg.game_version, version.clone(), version.clone())
                                .changed();
                        }
                    });
                if changed {
                    app.touch();
                    if !app.phase.busy() {
                        app.phase = Phase::Idle;
                    }
                    app.push_log(format!("Выбрана версия: {}", app.cfg.game_version));
                }
                card_ui.add_space(6.0);
                if mods::fabric_api_present(&app.mods_cache) {
                    widgets::chip(
                        card_ui,
                        Icons::check(13.0, theme::GOOD),
                        "Fabric API найден",
                        theme::GOOD,
                    );
                } else {
                    widgets::chip(
                        card_ui,
                        Icons::alert(13.0, theme::WARN),
                        "Fabric API не найден",
                        theme::WARN,
                    );
                }
                card_ui.add_space(2.0);
                widgets::hint(
                    card_ui,
                    match app.cfg.profile {
                        ProfileKind::Fabric => {
                            "Fabric Loader запускает игру через KnotClient и подключает моды из папки mods."
                        }
                        ProfileKind::Vanilla => "Запуск ванильной версии без модов.",
                        ProfileKind::Custom => {
                            "Игра запускается с импортированным jar вместо стандартного клиента Minecraft."
                        }
                    },
                );
            });
            scroll.add_space(10.0);

            widgets::card(scroll, |card_ui| {
                widgets::card_title(card_ui, "СТАТУС");
                card_ui.add_space(6.0);
                let phase = app.phase;
                match phase {
                    Phase::Idle | Phase::Done | Phase::Failed | Phase::Cancelled => {
                        let response = widgets::launch_button(
                            card_ui,
                            "ЗАПУСК",
                            Icons::play(17.0, Color32::WHITE),
                            LaunchState::Ready,
                        );
                        if response.clicked() {
                            app.start_job();
                        }
                    }
                    Phase::Running => {
                        let _ = widgets::launch_button(
                            card_ui,
                            "ИГРА ЗАПУЩЕНА",
                            Icons::play(17.0, Color32::WHITE),
                            LaunchState::Running,
                        );
                    }
                    Phase::Preparing
                    | Phase::Downloading
                    | Phase::Extracting
                    | Phase::Java
                    | Phase::Launching => {
                        let _ = widgets::launch_button(
                            card_ui,
                            "УСТАНОВКА И ЗАПУСК",
                            Icons::play(17.0, Color32::WHITE),
                            LaunchState::Busy,
                        );
                        if let Some(tracker) = app.tracker.clone() {
                            let snapshot = tracker.snapshot();
                            widgets::progress_view(card_ui, &snapshot, true);
                        }
                        card_ui.add_space(6.0);
                        let cancel = card_ui.add(
                            egui::Button::new(RichText::new("Отменить").size(12.5).color(theme::BAD))
                                .fill(theme::BAD_SOFT)
                                .min_size(Vec2::new(0.0, 26.0)),
                        );
                        if cancel.clicked() {
                            app.cancel_job();
                        }
                    }
                }
                if let Some(error) = app.status_error.clone() {
                    card_ui.add_space(6.0);
                    card_ui.horizontal(|row| {
                        row.add(Icons::alert(14.0, theme::BAD));
                        row.add_space(6.0);
                    });
                    card_ui.label(RichText::new(error).size(12.0).color(theme::BAD));
                }
            });
            scroll.add_space(10.0);

            widgets::card(scroll, |log_ui| {
                CollapsingHeader::new(RichText::new("Журнал").size(13.0))
                    .default_open(true)
                    .show(log_ui, |body| {
                        ScrollArea::vertical()
                            .max_height(150.0)
                            .stick_to_bottom(true)
                            .show(body, |lines| {
                                for line in &app.logs {
                                    lines.add(log_label(line));
                                }
                            });
                    });
            });
        });
}

fn log_label(line: &str) -> Label {
    let color = if line.contains("[ОШИБКА]") {
        theme::BAD
    } else if line.contains("[Minecraft]") {
        theme::TEXT_FAINT
    } else {
        theme::TEXT_DIM
    };
    Label::new(RichText::new(line).monospace().size(11.0).color(color))
}
