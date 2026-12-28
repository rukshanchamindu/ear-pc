use egui::{Align, FontId, Frame, Layout, RichText, Rounding, Stroke, Ui};

use crate::app::{AppTab, EarApp, PendingRing};
use crate::protocol::{cmd_ring, cmd_set_anc, cmd_set_in_ear, cmd_set_latency, AncMode};
use crate::ui::assets::PartKind;
use crate::ui::theme::{
    ACCENT_GREEN, ACTIVE_WHITE, BORDER, GRID_GAP, NOTHING_RED, TEXT_MUTED,
};
use crate::ui::widgets::{
    anc_strength_to_cmd_level, battery_ring_tile, card_kicker, danger_pill_button,
    dot_strength_rail, full_card, full_pill_button, setting_row, HardwarePart,
};

pub fn render(app: &mut EarApp, ui: &mut Ui) {
    let model = app.current_model();
    let has_anc = model.map(|m| m.has_anc).unwrap_or(true);
    let has_transparency = model.map(|m| m.has_transparency).unwrap_or(true);
    let has_strength = model.map(|m| m.has_anc_strength).unwrap_or(true);
    let has_mid = model.map(|m| m.has_mid_anc).unwrap_or(true);
    let has_adaptive = model.map(|m| m.has_adaptive_anc).unwrap_or(true);
    let has_in_ear = model.map(|m| m.has_in_ear).unwrap_or(true);
    let single_ring = model
        .map(|m| m.single_body_ring || m.ear1_ring)
        .unwrap_or(false);

    // Hero Row: Battery + Noise Control (landscape PC proportions)
    if has_anc {
        ui.columns(2, |cols| {
            render_battery_card(app, &mut cols[0]);
            render_anc_card(
                app,
                &mut cols[1],
                has_transparency,
                has_strength,
                has_mid,
                has_adaptive,
            );
        });
    } else {
        render_battery_card(app, ui);
    }

    ui.add_space(GRID_GAP);

    // Utility Row: Quick Toggles + Find My Earbuds
    ui.columns(2, |cols| {
        render_quick_toggles_card(app, &mut cols[0], has_in_ear);
        render_find_card(app, &mut cols[1], single_ring);
    });
}

fn render_battery_card(app: &mut EarApp, ui: &mut Ui) {
    let base = app.state.selected_model_base.clone();
    let ctx = ui.ctx().clone();
    let stereo = app.state.battery_stereo.clone();
    let left = app.state.battery_left.clone();
    let right = app.state.battery_right.clone();
    let case = app.state.battery_case.clone();

    full_card(ui, |ui| {
        ui.horizontal(|ui| {
            card_kicker(ui, "BATTERY");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let state_note = if stereo.is_some() {
                    "Stereo"
                } else if case.is_some() {
                    "Case open"
                } else {
                    "Case closed"
                };
                ui.label(
                    RichText::new(state_note)
                        .font(FontId::monospace(10.0))
                        .color(TEXT_MUTED),
                );
            });
        });
        ui.add_space(12.0);

        if let Some(stereo_bat) = stereo.as_ref() {
            let tex = app.assets.texture(&ctx, &base, PartKind::Stereo);
            battery_ring_tile(ui, "HEADPHONES", HardwarePart::Headphone, tex, Some(stereo_bat));
        } else {
            // Preload textures before borrowing `cols`
            let _ = app.assets.texture(&ctx, &base, PartKind::Left);
            let _ = app.assets.texture(&ctx, &base, PartKind::Right);
            let _ = app.assets.texture(&ctx, &base, PartKind::Case);
            let left_tex = app.assets.texture(&ctx, &base, PartKind::Left).cloned();
            let right_tex = app.assets.texture(&ctx, &base, PartKind::Right).cloned();
            let case_tex = app.assets.texture(&ctx, &base, PartKind::Case).cloned();

            ui.columns(3, |cols| {
                battery_ring_tile(
                    &mut cols[0],
                    "LEFT",
                    HardwarePart::LeftBud,
                    left_tex.as_ref(),
                    left.as_ref(),
                );
                battery_ring_tile(
                    &mut cols[1],
                    "RIGHT",
                    HardwarePart::RightBud,
                    right_tex.as_ref(),
                    right.as_ref(),
                );
                battery_ring_tile(
                    &mut cols[2],
                    "CASE",
                    HardwarePart::Case,
                    case_tex.as_ref(),
                    case.as_ref(),
                );
            });
        }
        ui.add_space(6.0);
    });
}

fn render_anc_card(
    app: &mut EarApp,
    ui: &mut Ui,
    has_transparency: bool,
    has_strength: bool,
    has_mid: bool,
    has_adaptive: bool,
) {
    full_card(ui, |ui| {
        card_kicker(ui, "NOISE CONTROL");
        ui.add_space(12.0);

        let mode_count = if has_transparency { 3 } else { 2 };
        ui.columns(mode_count, |cols| {
            let mut i = 0;
            let is_on = app.state.anc_mode == AncMode::On;
            if full_pill_button(&mut cols[i], "ANC", is_on).clicked() {
                app.state.anc_mode = AncMode::On;
                let strength = app.state.anc_strength.clamp(1, 4);
                app.send_cmd(cmd_set_anc(anc_strength_to_cmd_level(strength)));
            }
            i += 1;
            if has_transparency {
                let is_tr = app.state.anc_mode == AncMode::Transparency;
                if full_pill_button(&mut cols[i], "Transparency", is_tr).clicked() {
                    app.state.anc_mode = AncMode::Transparency;
                    app.send_cmd(cmd_set_anc(2));
                }
                i += 1;
            }
            let is_off = app.state.anc_mode == AncMode::Off;
            if full_pill_button(&mut cols[i], "Off", is_off).clicked() {
                app.state.anc_mode = AncMode::Off;
                app.send_cmd(cmd_set_anc(1));
            }
        });

        ui.add_space(12.0);
        if has_strength && app.state.anc_mode == AncMode::On {
            let mut options: Vec<(&str, u8)> = vec![("HIGH", 1)];
            if has_mid {
                options.push(("MID", 2));
            }
            options.push(("LOW", 3));
            if has_adaptive {
                options.push(("ADAPTIVE", 4));
            }
            if let Some(val) = dot_strength_rail(ui, &options, app.state.anc_strength) {
                app.state.anc_strength = val;
                app.send_cmd(cmd_set_anc(anc_strength_to_cmd_level(val)));
            }
        } else {
            let desc = match app.state.anc_mode {
                AncMode::On => "Actively cancels ambient noise around you.",
                AncMode::Transparency => "Lets outside voices and surroundings pass through.",
                AncMode::Off => "Passive isolation only — saves maximum battery.",
            };
            ui.add_space(10.0);
            ui.label(RichText::new(desc).size(12.0).color(TEXT_MUTED));
            ui.add_space(16.0);
        }
    });
}

fn render_quick_toggles_card(app: &mut EarApp, ui: &mut Ui, has_in_ear: bool) {
    full_card(ui, |ui| {
        ui.horizontal(|ui| {
            card_kicker(ui, "QUICK CONTROLS");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let eq_text = if app.eq_locked {
                    "EQ Locked"
                } else {
                    "EQ Unlocked"
                };
                let eq_color = if app.eq_locked {
                    TEXT_MUTED
                } else {
                    NOTHING_RED
                };
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(eq_text)
                                .font(FontId::monospace(10.0))
                                .color(eq_color),
                        )
                        .fill(egui::Color32::TRANSPARENT)
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .rounding(Rounding::same(999.0)),
                    )
                    .clicked()
                {
                    app.active_tab = AppTab::Sound;
                }
            });
        });
        ui.add_space(8.0);

        if has_in_ear {
            if let Some(val) = setting_row(
                ui,
                "In-Ear Detection",
                "Auto pause/resume when removing buds",
                &mut app.state.in_ear_detection,
            ) {
                app.send_cmd(cmd_set_in_ear(val));
            }
        }

        if let Some(val) = setting_row(
            ui,
            "Low Latency Mode",
            "Lower audio delay for video & gaming",
            &mut app.state.low_latency,
        ) {
            app.send_cmd(cmd_set_latency(val));
        }

        ui.add_space(4.0);
        let status_line = if app.state.low_latency {
            ("Low latency active", ACCENT_GREEN)
        } else {
            ("Standard latency", TEXT_MUTED)
        };
        ui.horizontal(|ui| {
            Frame::none()
                .fill(status_line.1)
                .rounding(Rounding::same(999.0))
                .show(ui, |ui| {
                    let _ = ui.allocate_exact_size(egui::Vec2::splat(6.0), egui::Sense::hover());
                });
            ui.label(
                RichText::new(status_line.0)
                    .font(FontId::monospace(10.5))
                    .color(status_line.1),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("More >").size(11.0).color(ACTIVE_WHITE),
                        )
                        .fill(egui::Color32::TRANSPARENT)
                        .stroke(Stroke::NONE),
                    )
                    .clicked()
                {
                    app.active_tab = AppTab::Device;
                }
            });
        });
    });
}

fn render_find_card(app: &mut EarApp, ui: &mut Ui, single_ring: bool) {
    let base = app.state.selected_model_base.clone();
    full_card(ui, |ui| {
        card_kicker(ui, "FIND MY EARBUDS");
        ui.add_space(10.0);

        if single_ring {
            let ringing = app.state.ringing_single;
            let label = if ringing { "Stop Ringing" } else { "Ring Device" };
            if danger_pill_button(ui, label, ringing, true).clicked() {
                if ringing {
                    app.state.ringing_single = false;
                    app.send_cmd(cmd_ring(&base, false, true));
                } else {
                    app.pending_ring = Some(PendingRing {
                        is_left: true,
                        single_body: true,
                        label: "device",
                    });
                }
            }
        } else {
            ui.columns(2, |cols| {
                let r_left = app.state.ringing_left;
                let left_label = if r_left { "Stop Left" } else { "Ring Left" };
                if danger_pill_button(&mut cols[0], left_label, r_left, true).clicked() {
                    if r_left {
                        app.state.ringing_left = false;
                        app.send_cmd(cmd_ring(&base, false, true));
                    } else {
                        app.pending_ring = Some(PendingRing {
                            is_left: true,
                            single_body: false,
                            label: "left earbud",
                        });
                    }
                }

                let r_right = app.state.ringing_right;
                let right_label = if r_right { "Stop Right" } else { "Ring Right" };
                if danger_pill_button(&mut cols[1], right_label, r_right, true).clicked() {
                    if r_right {
                        app.state.ringing_right = false;
                        app.send_cmd(cmd_ring(&base, false, false));
                    } else {
                        app.pending_ring = Some(PendingRing {
                            is_left: false,
                            single_body: false,
                            label: "right earbud",
                        });
                    }
                }
            });
        }

        ui.add_space(10.0);
        ui.label(
            RichText::new("Plays a loud chirp — remove earbuds before ringing. Confirmation required to start.")
                .size(11.5)
                .color(TEXT_MUTED),
        );
    });
}
