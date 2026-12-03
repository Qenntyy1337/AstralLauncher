use eframe::egui::{
    self, Checkbox, DragValue, Label, RichText, ScrollArea, Slider, TextEdit, Ui, Vec2,
};

use super::icons::Icons;
use super::theme;
use super::widgets;
use crate::app::App;
use crate::backend::config::{TabSide, WallpaperChoice};

pub fn show(app: &mut App, ui: &mut Ui) {
    ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |scroll| {
            let width = scroll.available_width();

            widgets::section(scroll, "Интерфейс");
            scroll.add_space(4.0);
            widgets::card(scroll, |card| {
                card.horizontal(|row| {
                    row.add(Icons::panel_left(18.0, theme::ACCENT));
                    row.add_space(8.0);
                    widgets::card_title(row, "ПАНЕЛЬ ВКЛАДОК");
                    row.add_space(12.0);
                    let left = row.radio_value(&mut app.cfg.tab_bar_side, TabSide::Left, "Слева");
                    let right = row.radio_value(&mut app.cfg.tab_bar_side, TabSide::Right, "Справа");
                    if left.changed() || right.changed() {
                        app.touch();
                    }
                });
                widgets::hint(
                    card,
                    "Панель навигации размещается слева или справа от основного содержимого.",
                );
                card.add_space(8.0);

                let wallpaper_toggle = card.add(Checkbox::new(
                    &mut app.cfg.wallpaper_enabled,
                    "Показывать обои на главном экране",
                ));
                if wallpaper_toggle.changed() {
                    app.touch();
                }
                card.add_space(6.0);
                wallpaper_picker(card, app);
            });
            scroll.add_space(12.0);

            widgets::section(scroll, "Запуск");
            scroll.add_space(4.0);
            widgets::card(scroll, |card| {
                card.horizontal(|row| {
                    row.add(Icons::memory(18.0, theme::ACCENT));
                    row.add_space(8.0);
                    widgets::card_title(row, "ВЫДЕЛЕНИЕ ПАМЯТИ");
                    row.add_space(12.0);
                    row.label(
                        RichText::new(format!("{} GB", app.cfg.ram_gb))
                            .font(theme::bold_font(15.0))
                            .color(theme::ACCENT),
                    );
                });
                let ram = card.add(Slider::new(&mut app.cfg.ram_gb, 2..=32).text(""));
                if ram.changed() {
                    app.touch();
                }
                card.add_space(6.0);

                card.horizontal(|row| {
                    row.add(Icons::monitor(18.0, theme::ACCENT));
                    row.add_space(8.0);
                    widgets::card_title(row, "РАЗРЕШЕНИЕ ОКНА ИГРЫ");
                    row.add_space(12.0);
                    let width_value = row.add(
                        DragValue::new(&mut app.cfg.window_width)
                            .range(320..=7680)
                            .speed(20)
                            .suffix(" px"),
                    );
                    row.label(RichText::new("ширина").size(12.0).color(theme::TEXT_FAINT));
                    row.add_space(10.0);
                    let height_value = row.add(
                        DragValue::new(&mut app.cfg.window_height)
                            .range(240..=4320)
                            .speed(20)
                            .suffix(" px"),
                    );
                    row.label(RichText::new("высота").size(12.0).color(theme::TEXT_FAINT));
                    if width_value.changed() || height_value.changed() {
                        app.touch();
                    }
                });
                card.add_space(6.0);

                card.horizontal(|row| {
                    row.add(Icons::terminal(18.0, theme::ACCENT));
                    row.add_space(8.0);
                    widgets::card_title(row, "ПАРАМЕТРЫ JVM");
                });
                let jvm = card.add(
                    TextEdit::multiline(&mut app.cfg.jvm_args)
                        .hint_text("Каждая строка — отдельный флаг JVM")
                        .desired_rows(4)
                        .font(egui::TextStyle::Monospace),
                );
                if jvm.changed() {
                    app.touch();
                }
                widgets::hint(
                    card,
                    "Поддерживаются подстановки ${classpath}, ${natives_directory}, ${game_directory} и другие стандартные переменные.",
                );
                card.add_space(6.0);

                card.horizontal(|row| {
                    row.add(Icons::cpu(18.0, theme::ACCENT));
                    row.add_space(8.0);
                    widgets::card_title(row, "JAVA");
                    row.add_space(12.0);
                    let feature = row.add(DragValue::new(&mut app.cfg.java_feature).range(17..=30));
                    row.label(
                        RichText::new("резервная версия, если манифест не указал свою")
                            .size(12.0)
                            .color(theme::TEXT_FAINT),
                    );
                    if feature.changed() {
                        app.touch();
                    }
                });
                let java_path = card.add(
                    TextEdit::singleline(&mut app.cfg.java_path)
                        .hint_text("Путь к java.exe (пусто = автозагрузка Temurin JRE)")
                        .desired_width(width * 0.9),
                );
                if java_path.changed() {
                    app.touch();
                }
                card.add_space(6.0);

                card.horizontal(|row| {
                    row.add(Icons::download(18.0, theme::ACCENT));
                    row.add_space(8.0);
                    widgets::card_title(row, "ПАРАЛЛЕЛЬНЫЕ ЗАГРУЗКИ");
                    row.add_space(12.0);
                    let concurrency = row.add(DragValue::new(&mut app.cfg.download_concurrency).range(4..=32));
                    if concurrency.changed() {
                        app.touch();
                    }
                });

                let close_after = card.add(Checkbox::new(
                    &mut app.cfg.close_after_launch,
                    "Закрывать лаунчер после запуска игры",
                ));
                if close_after.changed() {
                    app.touch();
                }
            });
            scroll.add_space(12.0);

            widgets::section(scroll, "Файлы");
            scroll.add_space(4.0);
            widgets::card(scroll, |card| {
                card.horizontal(|row| {
                    row.add(Icons::hard_drive(18.0, theme::ACCENT));
                    row.add_space(8.0);
                    widgets::card_title(row, "ПУТЬ УСТАНОВКИ");
                });
                card.add_space(6.0);
                card.add(
                    TextEdit::singleline(&mut app.install_dir_edit)
                        .desired_width(width * 0.9)
                        .font(egui::TextStyle::Monospace),
                );
                card.horizontal(|row| {
                    let apply = row.add(
                        egui::Button::new(RichText::new("Применить").size(13.0)),
                    );
                    if apply.clicked() {
                        app.apply_install_dir();
                    }
                    let browse = row.add(
                        egui::Button::new(RichText::new("Обзор...").size(13.0)),
                    );
                    if browse.clicked() {
                        app.pick_install_dir();
                    }
                    let open = row.add(egui::Button::image_and_text(
                        crate::ui::icons::Icons::folder_open(14.0, theme::TEXT),
                        RichText::new("Открыть папку").size(13.0),
                    ));
                    if open.clicked() {
                        app.open_install_dir();
                    }
                });
                widgets::hint(
                    card,
                    "Версии Minecraft, Fabric, библиотеки, рантаймы Java, моды и кэш хранятся в этой папке. По умолчанию: C:\\AstralLauncher.",
                );
            });
            scroll.add_space(12.0);
            widgets::hint(scroll, "Конфигурация сохраняется автоматически в launcher-config.json.");
            scroll.add_space(6.0);
        });
}

fn wallpaper_picker(ui: &mut Ui, app: &mut App) {
    widgets::card_title(ui, "ОБОИ");
    ui.add_space(6.0);
    ui.horizontal(|row| {
        for (index, (choice, label)) in [
            (WallpaperChoice::WinterForest, "Зимний лес"),
            (WallpaperChoice::WinterEvening, "Зимний вечер"),
            (WallpaperChoice::WinterNight, "Зимняя ночь"),
        ]
        .into_iter()
        .enumerate()
        {
            let selected = app.cfg.wallpaper == choice;
            let (rect, response) =
                row.allocate_exact_size(Vec2::new(132.0, 76.0), egui::Sense::click());
            row.painter()
                .rect_filled(rect, egui::Rounding::same(10.0), theme::FIELD);
            if selected {
                row.painter().rect_stroke(
                    rect,
                    egui::Rounding::same(10.0),
                    egui::Stroke::new(2.0_f32, theme::ACCENT),
                );
            } else if response.hovered() {
                row.painter().rect_stroke(
                    rect,
                    egui::Rounding::same(10.0),
                    egui::Stroke::new(1.5_f32, theme::TEXT_DIM),
                );
            }
            if let Some(texture) = app
                .wallpaper_previews
                .get(index)
                .and_then(|slot| slot.as_ref())
            {
                let image = egui::Image::from_texture(egui::load::SizedTexture::new(
                    texture.id(),
                    rect.size(),
                ));
                row.allocate_new_ui(egui::UiBuilder::new().max_rect(rect), |inner| {
                    inner.centered_and_justified(|center| {
                        center.add(image);
                    });
                });
            } else {
                row.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(12.0),
                    theme::TEXT_FAINT,
                );
            }
            let caption_rect = egui::Rect::from_min_size(
                rect.left_bottom() + Vec2::new(0.0, -18.0),
                Vec2::new(rect.width(), 18.0),
            );
            row.painter().text(
                caption_rect.center(),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(10.5),
                if selected {
                    theme::ACCENT
                } else {
                    theme::TEXT_FAINT
                },
            );
            if response.clicked() {
                app.cfg.wallpaper = choice;
                app.touch();
            }
        }
    });
    ui.add_space(6.0);
    ui.horizontal(|row| {
        let pick = row.add(egui::Button::image_and_text(
            crate::ui::icons::Icons::image(14.0, theme::TEXT),
            RichText::new("Свои обои из файла").size(13.0),
        ));
        if pick.clicked() {
            app.pick_custom_wallpaper();
        }
        if let Some(path) = app.cfg.custom_wallpaper.clone() {
            row.add(Label::new(
                RichText::new(
                    path.file_name()
                        .map(|name| name.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.display().to_string()),
                )
                .size(12.0)
                .color(theme::TEXT_DIM),
            ));
            let reset = row.add(egui::Button::new(RichText::new("Сбросить").size(12.5)));
            if reset.clicked() {
                app.cfg.wallpaper = WallpaperChoice::WinterForest;
                app.touch();
            }
        }
    });
}
