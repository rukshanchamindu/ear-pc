use egui::{Align, FontId, Frame, Layout, Margin, RichText, Rounding, Stroke, Ui};

use crate::app::EarApp;
use crate::protocol::{
    cmd_read_dual_list, cmd_set_dual_connect, cmd_set_dual_enable, cmd_set_in_ear, cmd_set_latency,
    cmd_set_personalized_anc, cmd_start_ear_fit_test,
};
use crate::ui::theme::{
    ACCENT_AMBER, ACCENT_GREEN, BORDER, CARD_ELEVATED, GRID_GAP, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::ui::widgets::{badge, card_kicker, full_card, pill_button, setting_row, toggle_switch};

pub fn render(app: &mut EarApp, ui: &mut Ui) {
    let model = app.current_model();
    let has_in_ear = model.map(|m| m.has_in_ear).unwrap_or(true);
    let has_pers_anc = model.map(|m| m.has_personalized_anc).unwrap_or(false);
    let has_fit_test = model.map(|m| m.has_ear_fit_test).unwrap_or(false);
    let has_dual = model.map(|m| m.has_dual_connect).unwrap_or(false);

    if has_fit_test || has_dual {
        ui.columns(2, |cols| {
            render_hardware_card(app, &mut cols[0], has_in_ear, has_pers_anc);
            cols[1].vertical(|ui| {
                if has_fit_test {
                    render_ear_fit_card(app, ui);
                    if has_dual {
                        ui.add_space(GRID_GAP);
                    }
                }
                if has_dual {
                    render_dual_connect_card(app, ui);
                }
            });
        });
    } else {
        render_hardware_card(app, ui, has_in_ear, has_pers_anc);
    }
}

fn render_hardware_card(app: &mut EarApp, ui: &mut Ui, has_in_ear: bool, has_pers_anc: bool) {
    full_card(ui, |ui| {
        ui.horizontal(|ui| {
            card_kicker(ui, "HARDWARE SETTINGS");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("Refresh").size(11.0).color(TEXT_PRIMARY))
                            .fill(CARD_ELEVATED)
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .rounding(Rounding::same(999.0)),
                    )
                    .clicked()
                {
                    app.refresh_all();
                }
            });
        });
        ui.add_space(8.0);

        if has_in_ear {
            if let Some(val) = setting_row(
                ui,
                "In-Ear Detection",
                "Auto pause/resume when removing earbuds",
                &mut app.state.in_ear_detection,
            ) {
                app.send_cmd(cmd_set_in_ear(val));
            }
        }

        if let Some(val) = setting_row(
            ui,
            "Low Latency Mode",
            "Reduced audio delay for gaming",
            &mut app.state.low_latency,
        ) {
            app.send_cmd(cmd_set_latency(val));
        }

        if has_pers_anc {
            if let Some(val) = setting_row(
                ui,
                "Personalized ANC",
                "Tailors noise cancellation to your ear canal",
                &mut app.state.personalized_anc,
            ) {
                app.send_cmd(cmd_set_personalized_anc(val));
            }
        }

        ui.add_space(6.0);
        ui.separator();
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("FIRMWARE")
                    .font(FontId::monospace(10.0))
                    .color(TEXT_MUTED),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let fw = if app.state.firmware_version.is_empty() {
                    "—"
                } else {
                    app.state.firmware_version.as_str()
                };
                ui.label(
                    RichText::new(fw)
                        .font(FontId::monospace(11.5))
                        .strong()
                        .color(TEXT_PRIMARY),
                );
            });
        });
    });
}

fn render_ear_fit_card(app: &mut EarApp, ui: &mut Ui) {
    full_card(ui, |ui| {
        ui.horizontal(|ui| {
            card_kicker(ui, "EAR TIP FIT TEST");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("Run Test").size(11.5).color(TEXT_PRIMARY))
                            .fill(CARD_ELEVATED)
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .rounding(Rounding::same(999.0)),
                    )
                    .clicked()
                {
                    app.send_cmd(cmd_start_ear_fit_test());
                }
            });
        });
        ui.add_space(8.0);

        ui.columns(2, |cols| {
            fit_badge(&mut cols[0], "LEFT", app.state.ear_fit_left);
            fit_badge(&mut cols[1], "RIGHT", app.state.ear_fit_right);
        });
    });
}

fn fit_badge(ui: &mut Ui, side: &str, result: Option<u8>) {
    let (label, color) = match result {
        Some(1) => ("Good seal", ACCENT_GREEN),
        Some(2) => ("Adjust fit", ACCENT_AMBER),
        Some(_) => ("Done", TEXT_PRIMARY),
        None => ("Not tested", TEXT_MUTED),
    };
    Frame::none()
        .fill(CARD_ELEVATED)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::symmetric(12.0, 8.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new(side)
                    .font(FontId::monospace(10.0))
                    .color(TEXT_MUTED),
            );
            ui.label(RichText::new(label).size(12.5).strong().color(color));
        });
}

fn render_dual_connect_card(app: &mut EarApp, ui: &mut Ui) {
    full_card(ui, |ui| {
        ui.horizontal(|ui| {
            card_kicker(ui, "DUAL CONNECTION");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut enabled = app.state.dual_connect_enabled;
                if toggle_switch(ui, &mut enabled) {
                    app.state.dual_connect_enabled = enabled;
                    app.send_cmd(cmd_set_dual_enable(enabled));
                }
                if ui
                    .add(
                        egui::Button::new(RichText::new("Refresh").size(11.0).color(TEXT_PRIMARY))
                            .fill(CARD_ELEVATED)
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .rounding(Rounding::same(999.0)),
                    )
                    .clicked()
                {
                    app.send_cmd(cmd_read_dual_list(0));
                }
            });
        });
        ui.add_space(6.0);

        if app.state.dual_devices.is_empty() {
            ui.label(
                RichText::new("No paired host devices reported yet.")
                    .size(12.0)
                    .color(TEXT_MUTED),
            );
        } else {
            let mut action: Option<(String, bool)> = None;
            for dev in &app.state.dual_devices {
                Frame::none()
                    .fill(CARD_ELEVATED)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .rounding(Rounding::same(10.0))
                    .inner_margin(Margin::symmetric(12.0, 8.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&dev.name)
                                            .size(12.5)
                                            .strong()
                                            .color(TEXT_PRIMARY),
                                    );
                                    if dev.is_self {
                                        badge(ui, "THIS PC", ACCENT_GREEN);
                                    }
                                });
                                ui.label(
                                    RichText::new(&dev.mac)
                                        .font(FontId::monospace(10.0))
                                        .color(TEXT_MUTED),
                                );
                            });
                            if !dev.is_self {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let btn_label = if dev.is_connected {
                                        "Disconnect"
                                    } else {
                                        "Connect"
                                    };
                                    if pill_button(ui, btn_label, dev.is_connected).clicked() {
                                        action = Some((dev.mac.clone(), !dev.is_connected));
                                    }
                                });
                            }
                        });
                    });
                ui.add_space(6.0);
            }
            if let Some((mac, connect)) = action {
                app.send_cmd(cmd_set_dual_connect(&mac, connect));
            }
        }
    });
}
