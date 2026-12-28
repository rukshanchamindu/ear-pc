use egui::{Align, FontId, Frame, Layout, Margin, RichText, Rounding, Sense, Stroke, Ui, Vec2};

use crate::app::EarApp;
use crate::state::ConnectionStatus;
use crate::ui::theme::{
    ACCENT_AMBER, ACCENT_GREEN, ACTIVE_WHITE, BORDER, CARD_ELEVATED, NOTHING_RED, NOTHING_RED_DIM,
    TEXT_MUTED, TEXT_ON_LIGHT, TEXT_PRIMARY,
};
use crate::ui::widgets::{badge, card_kicker, draw_dot_matrix_hero, full_card, toggle_switch};

pub fn render(app: &mut EarApp, ui: &mut Ui) {
    // Error banner if last connection attempt failed
    if let ConnectionStatus::Error(err) = &app.state.status {
        Frame::none()
            .fill(NOTHING_RED_DIM)
            .stroke(Stroke::new(1.0_f32, NOTHING_RED))
            .rounding(Rounding::same(12.0))
            .inner_margin(Margin::symmetric(14.0, 10.0))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new(format!("Connection error: {err}"))
                        .size(12.0)
                        .color(TEXT_PRIMARY),
                );
            });
        ui.add_space(12.0);
    }

    // Centered hero card
    full_card(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(6.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(78.0), Sense::hover());
            let accent = match app.state.status {
                ConnectionStatus::Connecting => ACCENT_AMBER,
                ConnectionStatus::Error(_) => NOTHING_RED,
                _ => NOTHING_RED,
            };
            draw_dot_matrix_hero(ui.painter(), rect.center(), accent);
            ui.add_space(10.0);
            ui.label(
                RichText::new(match app.state.status {
                    ConnectionStatus::Connecting => "Connecting to your device...",
                    _ => "Waiting for Nothing / CMF device",
                })
                .size(17.0)
                .strong()
                .color(TEXT_PRIMARY),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "Pair your earbuds in Windows Bluetooth settings. ear (pc) listens for connect events automatically.",
                )
                .size(12.0)
                .color(TEXT_MUTED),
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let prev = app.auto_connect;
                let mut auto = app.auto_connect;
                ui.label(RichText::new("Auto-connect").size(12.0).color(TEXT_MUTED));
                if toggle_switch(ui, &mut auto) {
                    app.auto_connect = auto;
                    app.save_settings();
                    if !prev && app.auto_connect {
                        app.trigger_scan(true);
                    }
                }
            });
            ui.add_space(4.0);
        });
    });

    ui.add_space(12.0);

    // Paired devices list
    full_card(ui, |ui| {
        ui.horizontal(|ui| {
            card_kicker(ui, "PAIRED DEVICES");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("Scan").size(11.5).color(TEXT_PRIMARY))
                            .fill(CARD_ELEVATED)
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .rounding(Rounding::same(999.0)),
                    )
                    .clicked()
                {
                    app.trigger_scan(true);
                }
            });
        });
        ui.add_space(8.0);

        if app.devices.is_empty() {
            ui.label(
                RichText::new("No Nothing / CMF RFCOMM devices found yet.")
                    .size(12.5)
                    .color(TEXT_MUTED),
            );
            ui.label(
                RichText::new("Make sure your earbuds are paired and powered on, then click Scan.")
                    .size(11.5)
                    .color(TEXT_MUTED),
            );
        } else {
            let mut to_connect = None;
            let selected = app.selected_device_idx;
            for (idx, dev) in app.devices.iter().enumerate() {
                let is_selected = selected == Some(idx);
                let stroke = if is_selected {
                    Stroke::new(1.0_f32, ACTIVE_WHITE)
                } else {
                    Stroke::new(1.0_f32, BORDER)
                };
                Frame::none()
                    .fill(CARD_ELEVATED)
                    .stroke(stroke)
                    .rounding(Rounding::same(12.0))
                    .inner_margin(Margin::symmetric(14.0, 10.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&dev.name)
                                            .size(13.5)
                                            .strong()
                                            .color(TEXT_PRIMARY),
                                    );
                                    if dev.is_connected {
                                        badge(ui, "CONNECTED", ACCENT_GREEN);
                                    }
                                });
                                let subtitle = match &dev.model_base {
                                    Some(b) => b.to_string(),
                                    None => "RFCOMM device".to_string(),
                                };
                                ui.label(
                                    RichText::new(subtitle)
                                        .font(FontId::monospace(10.5))
                                        .color(TEXT_MUTED),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Connect")
                                                .size(12.0)
                                                .color(TEXT_ON_LIGHT),
                                        )
                                        .fill(ACTIVE_WHITE)
                                        .stroke(Stroke::new(1.0_f32, ACTIVE_WHITE))
                                        .rounding(Rounding::same(999.0)),
                                    )
                                    .clicked()
                                {
                                    to_connect = Some(idx);
                                }
                            });
                        });
                    });
                ui.add_space(6.0);
            }
            if let Some(idx) = to_connect {
                app.connect_index(idx);
            }
        }
    });
}
