use egui::{
    Align, Color32, FontId, Frame, Layout, Margin, RichText, Rounding, Sense, Stroke, Ui, Vec2,
};

use crate::app::{AppTab, EarApp};
use crate::state::ConnectionStatus;
use crate::ui::theme::{
    ACCENT_AMBER, ACCENT_GREEN, ACTIVE_WHITE, BORDER, CARD_ELEVATED, NOTHING_RED, RAIL_BG,
    TEXT_MUTED, TEXT_ON_LIGHT, TEXT_PRIMARY,
};
use crate::ui::widgets::{connection_accent, status_dot};

pub fn render_left_rail(app: &mut EarApp, ui: &mut Ui) {
    let connected = matches!(app.state.status, ConnectionStatus::Connected { .. });

    Frame::none()
        .fill(RAIL_BG)
        .inner_margin(Margin {
            left: 14.0,
            right: 14.0,
            top: 18.0,
            bottom: 14.0,
        })
        .show(ui, |ui| {
            ui.set_min_height(ui.available_height());

            // Brand wordmark
            ui.horizontal(|ui| {
                status_dot(ui, connection_accent(connected), 8.0);
                ui.add_space(2.0);
                ui.label(
                    RichText::new("EAR (PC)")
                        .font(FontId::monospace(14.5))
                        .strong()
                        .color(TEXT_PRIMARY),
                );
            });

            ui.add_space(3.0);
            let (status_text, status_color) = match &app.state.status {
                ConnectionStatus::Connected { .. } => ("Connected", ACCENT_GREEN),
                ConnectionStatus::Connecting => ("Connecting...", ACCENT_AMBER),
                ConnectionStatus::Disconnected => ("Disconnected", TEXT_MUTED),
                ConnectionStatus::Error(_) => ("Error", NOTHING_RED),
            };
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                ui.label(
                    RichText::new(status_text)
                        .font(FontId::monospace(10.5))
                        .color(status_color),
                );
            });

            ui.add_space(18.0);
            ui.separator();
            ui.add_space(10.0);

            // Primary navigation
            let primary_tabs = [
                (AppTab::Overview, "Overview"),
                (AppTab::Sound, "Sound"),
                (AppTab::Device, "Device"),
                (AppTab::Settings, "Settings"),
            ];
            for (tab, label) in primary_tabs {
                let active = app.active_tab == tab;
                let enabled = connected || matches!(tab, AppTab::Settings);
                if rail_nav_item(ui, label, None, active, enabled).clicked() && enabled {
                    app.active_tab = tab;
                }
                ui.add_space(2.0);
            }

            // Push footer + Logs link to the bottom of the rail
            ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                // Model footer chip
                if connected {
                    if let Some(model) = app.current_model() {
                        Frame::none()
                            .fill(Color32::from_rgb(0x11, 0x11, 0x14))
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .rounding(Rounding::same(10.0))
                            .inner_margin(Margin::symmetric(10.0, 8.0))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.label(
                                    RichText::new(model.name)
                                        .size(11.5)
                                        .strong()
                                        .color(TEXT_PRIMARY),
                                );
                                ui.label(
                                    RichText::new(model.base)
                                        .font(FontId::monospace(10.0))
                                        .color(TEXT_MUTED),
                                );
                            });
                    }
                    ui.add_space(8.0);
                }

                // Logs link tucked subtly near the bottom (only when enabled in Settings)
                if app.logs_enabled {
                    let log_count = app.state.logs.len();
                    let badge_text = if log_count > 0 {
                        Some(log_count.to_string())
                    } else {
                        None
                    };
                    if rail_nav_item(
                        ui,
                        "Logs",
                        badge_text.as_deref(),
                        app.active_tab == AppTab::Logs,
                        true,
                    )
                    .clicked()
                    {
                        app.active_tab = AppTab::Logs;
                    }

                    ui.add_space(4.0);
                    ui.separator();
                }
            });
        });
}

fn rail_nav_item(
    ui: &mut Ui,
    label: &str,
    count_badge: Option<&str>,
    active: bool,
    enabled: bool,
) -> egui::Response {
    let width = ui.available_width();
    let height = 34.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());

    let fill = if active {
        ACTIVE_WHITE
    } else if enabled && resp.hovered() {
        CARD_ELEVATED
    } else {
        Color32::TRANSPARENT
    };

    if fill != Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect, Rounding::same(999.0), fill);
    }

    let text_color = if active {
        TEXT_ON_LIGHT
    } else if !enabled {
        Color32::from_rgb(0x45, 0x45, 0x4E)
    } else {
        TEXT_PRIMARY
    };

    ui.painter().text(
        egui::Pos2::new(rect.left() + 14.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        text_color,
    );

    if let Some(badge) = count_badge {
        let badge_color = if active { TEXT_ON_LIGHT } else { TEXT_MUTED };
        ui.painter().text(
            egui::Pos2::new(rect.right() - 12.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            badge,
            FontId::monospace(10.0),
            badge_color,
        );
    }

    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Single clean context header inside the content area (no duplicate badges).
pub fn render_content_header(app: &mut EarApp, ui: &mut Ui) {
    let connected = matches!(app.state.status, ConnectionStatus::Connected { .. });

    Frame::none()
        .fill(Color32::TRANSPARENT)
        .inner_margin(Margin {
            left: 20.0,
            right: 20.0,
            top: 14.0,
            bottom: 10.0,
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                // Title on left
                let title = match &app.state.status {
                    ConnectionStatus::Connected { device_name } => {
                        let model_name = app.current_model().map(|m| m.name);
                        let trimmed = device_name.trim();
                        if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("NTAPP") {
                            model_name.unwrap_or(trimmed).to_string()
                        } else {
                            model_name.unwrap_or("Nothing / CMF Device").to_string()
                        }
                    }
                    ConnectionStatus::Connecting => "Connecting...".to_string(),
                    ConnectionStatus::Disconnected => match app.active_tab {
                        AppTab::Settings => "Settings".to_string(),
                        AppTab::Logs => "Logs".to_string(),
                        _ => "Devices".to_string(),
                    },
                    ConnectionStatus::Error(_) => "Connection Error".to_string(),
                };
                ui.label(
                    RichText::new(title)
                        .size(20.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );

                if connected && !app.state.firmware_version.is_empty() {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!("FW {}", app.state.firmware_version))
                            .font(FontId::monospace(10.5))
                            .color(TEXT_MUTED),
                    );
                }

                // Controls on right
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if connected {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Disconnect").size(12.0).color(TEXT_PRIMARY),
                                )
                                .fill(CARD_ELEVATED)
                                .stroke(Stroke::new(1.0_f32, BORDER))
                                .rounding(Rounding::same(999.0)),
                            )
                            .clicked()
                        {
                            app.disconnect();
                        }

                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Refresh").size(12.0).color(TEXT_PRIMARY),
                                )
                                .fill(CARD_ELEVATED)
                                .stroke(Stroke::new(1.0_f32, BORDER))
                                .rounding(Rounding::same(999.0)),
                            )
                            .clicked()
                        {
                            app.refresh_all();
                        }
                    } else if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Scan").size(12.0).color(TEXT_ON_LIGHT),
                            )
                            .fill(ACTIVE_WHITE)
                            .stroke(Stroke::new(1.0_f32, ACTIVE_WHITE))
                            .rounding(Rounding::same(999.0)),
                        )
                        .clicked()
                    {
                        app.trigger_scan(true);
                    }
                });
            });
        });
}
