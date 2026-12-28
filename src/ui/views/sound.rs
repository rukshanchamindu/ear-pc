use egui::{Align, FontId, Layout, RichText, Rounding, Sense, Stroke, Ui, Vec2};

use crate::app::{EarApp, PendingEq};
use crate::models::{supports_bass_enhance, uses_three_stage_bass};
use crate::protocol::{cmd_set_bass, cmd_set_codec, cmd_set_spatial};
use crate::ui::theme::{
    BORDER, CARD_ELEVATED, GRID_GAP, NOTHING_RED, NOTHING_RED_DIM, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::ui::widgets::{
    card_kicker, dot_strength_rail, draw_eq_curve, full_card, pill_button, toggle_chip,
    toggle_switch,
};

pub fn render(app: &mut EarApp, ui: &mut Ui) {
    let base = app.state.selected_model_base.clone();
    let model = app.current_model();
    let has_custom_eq = model.map(|m| m.has_custom_eq).unwrap_or(true);
    let has_bass = supports_bass_enhance(&base);
    let three_stage = uses_three_stage_bass(&base);
    let has_codec = model.map(|m| m.has_codec).unwrap_or(false);
    let has_spatial = model.map(|m| m.has_spatial_audio).unwrap_or(false);

    render_eq_card(app, ui, &base, has_custom_eq);

    if has_bass || has_codec || has_spatial {
        ui.add_space(GRID_GAP);
        if has_bass && (has_codec || has_spatial) {
            ui.columns(2, |cols| {
                render_bass_card(app, &mut cols[0], three_stage);
                render_audio_card(app, &mut cols[1], has_codec, has_spatial);
            });
        } else if has_bass {
            render_bass_card(app, ui, three_stage);
        } else {
            render_audio_card(app, ui, has_codec, has_spatial);
        }
    }
}

fn render_eq_card(app: &mut EarApp, ui: &mut Ui, base: &str, has_custom_eq: bool) {
    let locked = app.eq_locked;
    full_card(ui, |ui| {
        ui.horizontal(|ui| {
            card_kicker(ui, "EQUALIZER");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let lock_label = if locked { "Locked" } else { "Unlocked" };
                let lock_fill = if locked {
                    CARD_ELEVATED
                } else {
                    NOTHING_RED_DIM
                };
                let lock_stroke = if locked {
                    Stroke::new(1.0_f32, BORDER)
                } else {
                    Stroke::new(1.0_f32, NOTHING_RED)
                };
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(lock_label)
                                .font(FontId::monospace(10.5))
                                .color(if locked { TEXT_MUTED } else { TEXT_PRIMARY }),
                        )
                        .fill(lock_fill)
                        .stroke(lock_stroke)
                        .rounding(Rounding::same(999.0)),
                    )
                    .clicked()
                {
                    app.eq_locked = !app.eq_locked;
                }

                if has_custom_eq {
                    ui.add_enabled_ui(!locked, |ui| {
                        let mut adv = app.state.advanced_eq_enabled;
                        if toggle_chip(ui, "Advanced EQ", &mut adv) {
                            app.pending_eq = Some(PendingEq::AdvancedEq(adv));
                        }
                    });
                }
            });
        });

        if locked {
            ui.add_space(2.0);
            ui.label(
                RichText::new("EQ controls are locked to prevent accidental edits.")
                    .size(11.5)
                    .color(TEXT_MUTED),
            );
        }

        ui.add_space(10.0);
        ui.add_enabled_ui(!locked, |ui| {
            let presets: &[(&str, u8)] = &[
                ("Balanced", 0),
                ("More Bass", 3),
                ("More Treble", 2),
                ("Voice", 1),
                ("Custom", 5),
            ];
            ui.horizontal_wrapped(|ui| {
                for &(label, val) in presets {
                    if val == 5 && !has_custom_eq {
                        continue;
                    }
                    let active = app.state.eq_preset == val;
                    if pill_button(ui, label, active).clicked() && !active {
                        app.pending_eq = Some(PendingEq::Preset {
                            base: base.to_string(),
                            preset: val,
                            label,
                        });
                    }
                }
            });

            if has_custom_eq {
                ui.add_space(14.0);
                let mut changed = false;
                // 2-column desktop layout: sliders left, live dot-grid curve right
                ui.columns(2, |cols| {
                    cols[0].vertical(|ui| {
                        let labels = ["BASS", "MID", "TREBLE"];
                        for (i, label) in labels.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.allocate_ui(Vec2::new(56.0, 22.0), |ui| {
                                    ui.label(
                                        RichText::new(*label)
                                            .font(FontId::monospace(10.5))
                                            .color(TEXT_MUTED),
                                    );
                                });
                                let resp = ui.add(
                                    egui::Slider::new(&mut app.state.custom_eq[i], -6.0..=6.0)
                                        .step_by(1.0)
                                        .show_value(false),
                                );
                                ui.label(
                                    RichText::new(format!("{:+.0} dB", app.state.custom_eq[i]))
                                        .font(FontId::monospace(11.0))
                                        .color(TEXT_PRIMARY),
                                );
                                if resp.drag_stopped() || (resp.changed() && !resp.dragged()) {
                                    changed = true;
                                }
                            });
                            ui.add_space(4.0);
                        }
                    });

                    cols[1].vertical(|ui| {
                        let (rect, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width().max(120.0), 96.0),
                            Sense::hover(),
                        );
                        draw_eq_curve(ui.painter(), rect, app.state.custom_eq, locked);
                    });
                });

                if changed {
                    app.pending_eq = Some(PendingEq::CustomBands(app.state.custom_eq));
                }
            }
        });
    });
}

fn render_bass_card(app: &mut EarApp, ui: &mut Ui, three_stage: bool) {
    let max_level: u8 = if three_stage { 3 } else { 5 };
    full_card(ui, |ui| {
        ui.horizontal(|ui| {
            card_kicker(ui, "ULTRA BASS");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut enabled = app.state.bass_enhance_enabled;
                if toggle_switch(ui, &mut enabled) {
                    app.state.bass_enhance_enabled = enabled;
                    let level = app.state.bass_level.clamp(1, max_level);
                    app.state.bass_level = level;
                    let level_byte = encode_bass_level(level, three_stage);
                    app.send_cmd(cmd_set_bass(enabled, level_byte));
                }
            });
        });
        ui.add_space(10.0);

        if app.state.bass_enhance_enabled {
            let options: &[(&str, u8)] = if three_stage {
                &[("LOW", 1), ("MID", 2), ("HIGH", 3)]
            } else {
                &[("1", 1), ("2", 2), ("3", 3), ("4", 4), ("5", 5)]
            };
            let current = app.state.bass_level.clamp(1, max_level);
            if let Some(lvl) = dot_strength_rail(ui, options, current) {
                app.state.bass_level = lvl;
                app.send_cmd(cmd_set_bass(true, encode_bass_level(lvl, three_stage)));
            }
        } else {
            ui.label(
                RichText::new("Dynamically boosts low-frequency punch.")
                    .size(12.0)
                    .color(TEXT_MUTED),
            );
            ui.add_space(18.0);
        }
    });
}

fn encode_bass_level(level: u8, three_stage: bool) -> u8 {
    if three_stage {
        match level {
            1 => 0,
            2 => 5,
            _ => 10,
        }
    } else {
        level * 2
    }
}

fn render_audio_card(app: &mut EarApp, ui: &mut Ui, has_codec: bool, has_spatial: bool) {
    full_card(ui, |ui| {
        card_kicker(ui, "AUDIO & SPATIAL");
        ui.add_space(10.0);

        if has_codec {
            ui.label(
                RichText::new("AUDIO CODEC")
                    .font(FontId::monospace(10.0))
                    .color(TEXT_MUTED),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for &(label, idx) in &[("AAC", 0u8), ("LHDC", 1u8), ("LDAC", 2u8)] {
                    let active = app.state.audio_codec == idx;
                    if pill_button(ui, label, active).clicked() {
                        app.state.audio_codec = idx;
                        app.send_cmd(cmd_set_codec(idx));
                    }
                }
            });
            ui.add_space(10.0);
        }

        if has_spatial {
            ui.label(
                RichText::new("SPATIAL AUDIO")
                    .font(FontId::monospace(10.0))
                    .color(TEXT_MUTED),
            );
            ui.add_space(4.0);
            let modes: &[(&str, u8, u8)] = &[
                ("Off", 0, 0),
                ("Head Tracked", 1, 1),
                ("Fixed", 1, 0),
                ("Concert", 2, 0),
                ("Theatre", 3, 0),
                ("Game", 4, 0),
            ];
            ui.horizontal_wrapped(|ui| {
                for &(label, mode, head) in modes {
                    let head_bool = head != 0;
                    let active = app.state.spatial_mode == mode
                        && app.state.spatial_head_tracked == head_bool;
                    if pill_button(ui, label, active).clicked() {
                        app.state.spatial_mode = mode;
                        app.state.spatial_head_tracked = head_bool;
                        app.send_cmd(cmd_set_spatial(mode, head));
                    }
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encode_bass_level_standard_and_three_stage() {
        // Three-stage wire bytes: [0, 5, 10]
        assert_eq!(encode_bass_level(1, true), 0);
        assert_eq!(encode_bass_level(2, true), 5);
        assert_eq!(encode_bass_level(3, true), 10);
        // Standard 5-stage wire bytes: level * 2
        assert_eq!(encode_bass_level(1, false), 2);
        assert_eq!(encode_bass_level(3, false), 6);
        assert_eq!(encode_bass_level(5, false), 10);
    }
}
