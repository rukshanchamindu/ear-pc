use egui::{Align, FontId, Layout, RichText, Ui};

use crate::app::{AppTab, EarApp};
use crate::ui::theme::{
    ACCENT_GREEN, ACTIVE_WHITE, BORDER, CARD_ELEVATED, GRID_GAP, NOTHING_RED, TEXT_MUTED,
    TEXT_ON_LIGHT, TEXT_PRIMARY,
};
use crate::ui::widgets::{card_kicker, full_card, setting_row};
use crate::updater::{CURRENT_VERSION, UpdateStatus};

pub fn render(app: &mut EarApp, ui: &mut Ui) {
    // Cap readable width on large/ultrawide PC monitors.
    let max_w = ui.available_width().min(680.0);
    ui.allocate_ui(egui::Vec2::new(max_w, 0.0), |ui| {
        full_card(ui, |ui| {
            card_kicker(ui, "APPLICATION");
            ui.add_space(8.0);

            let prev_auto = app.auto_connect;
            if setting_row(
                ui,
                "Auto-connect",
                "Automatically connect to paired Nothing / CMF devices via Windows Bluetooth events.",
                &mut app.auto_connect,
            )
            .is_some()
            {
                app.save_settings();
                if !prev_auto && app.auto_connect {
                    app.trigger_scan(true);
                }
            }

            ui.separator();
            ui.add_space(4.0);

            if let Some(val) = setting_row(
                ui,
                "Launch at Windows startup",
                "Starts ear (pc) in the pure Win32 tray host (~0% CPU, ~6 MB RAM) when you sign in.",
                &mut app.launch_at_startup,
            ) {
                match crate::startup::set_enabled(val) {
                    Ok(()) => {
                        if app.logs_enabled {
                            app.state.push_log(if val {
                                "Windows startup enabled (--minimized)".to_string()
                            } else {
                                "Windows startup disabled".to_string()
                            });
                        }
                    }
                    Err(err) => {
                        app.launch_at_startup = !val;
                        if app.logs_enabled {
                            app.state
                                .push_log(format!("Failed to update startup setting: {err}"));
                        }
                    }
                }
            }

            ui.separator();
            ui.add_space(4.0);

            if let Some(enabled) = setting_row(
                ui,
                "Enable protocol logs",
                "Shows the Logs section and records live RX/TX packets for troubleshooting.",
                &mut app.logs_enabled,
            ) {
                app.save_settings();
                if !enabled {
                    app.state.logs.clear();
                    if app.active_tab == AppTab::Logs {
                        app.active_tab = AppTab::Overview;
                    }
                }
            }

            ui.separator();
            ui.add_space(4.0);

            if setting_row(
                ui,
                "Low case battery alert",
                "Sends one Windows notification when the charging case drops below your threshold.",
                &mut app.case_low_notify,
            )
            .is_some()
            {
                app.case_alert.reset();
                app.save_settings();
            }

            if app.case_low_notify {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("THRESHOLD")
                            .font(FontId::monospace(10.0))
                            .color(TEXT_MUTED),
                    );
                    let resp = ui.add(
                        egui::Slider::new(
                            &mut app.case_low_threshold,
                            crate::settings_store::MIN_CASE_LOW_THRESHOLD
                                ..=crate::settings_store::MAX_CASE_LOW_THRESHOLD,
                        )
                        .step_by(5.0)
                        .show_value(false),
                    );
                    ui.label(
                        RichText::new(format!("{}%", app.case_low_threshold))
                            .font(FontId::monospace(11.5))
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    if resp.drag_stopped() || (resp.changed() && !resp.dragged()) {
                        app.case_alert.reset();
                        app.save_settings();
                    }
                });
            }
        });

        ui.add_space(GRID_GAP);

        full_card(ui, |ui| {
            ui.horizontal(|ui| {
                card_kicker(ui, "UPDATES");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let busy = matches!(
                        app.update_status,
                        UpdateStatus::Checking
                            | UpdateStatus::Downloading
                            | UpdateStatus::Installing
                    );
                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(
                                RichText::new("Check for Updates")
                                    .size(11.5)
                                    .color(TEXT_PRIMARY),
                            )
                            .fill(CARD_ELEVATED)
                            .stroke(egui::Stroke::new(1.0_f32, BORDER))
                            .rounding(egui::Rounding::same(999.0)),
                        )
                        .clicked()
                    {
                        app.check_for_updates(ui.ctx());
                    }
                });
            });
            ui.add_space(8.0);

            kv_row(ui, "Current version", &format!("v{CURRENT_VERSION}"));

            let status_snapshot = app.update_status.clone();
            match status_snapshot {
                UpdateStatus::Idle => {
                    ui.label(
                        RichText::new("Checks GitHub Releases on demand (no background polling).")
                            .size(11.5)
                            .color(TEXT_MUTED),
                    );
                }
                UpdateStatus::Checking => {
                    ui.label(
                        RichText::new("Checking GitHub Releases...")
                            .size(12.0)
                            .color(TEXT_MUTED),
                    );
                }
                UpdateStatus::UpToDate => {
                    ui.label(
                        RichText::new(format!("You are up to date (v{CURRENT_VERSION})."))
                            .size(12.0)
                            .color(ACCENT_GREEN),
                    );
                }
                UpdateStatus::Available(info) => {
                    ui.label(
                        RichText::new(format!("Update available: {}", info.tag))
                            .size(12.5)
                            .strong()
                            .color(ACCENT_GREEN),
                    );
                    let mode_note = if info.is_installer {
                        "Downloads installer, verifies SHA-256, and upgrades cleanly."
                    } else {
                        "Downloads portable binary, verifies SHA-256, swaps, and relaunches."
                    };
                    ui.label(RichText::new(mode_note).size(11.0).color(TEXT_MUTED));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Download & Install")
                                        .size(12.0)
                                        .strong()
                                        .color(TEXT_ON_LIGHT),
                                )
                                .fill(ACTIVE_WHITE)
                                .stroke(egui::Stroke::new(1.0_f32, ACTIVE_WHITE))
                                .rounding(egui::Rounding::same(999.0)),
                            )
                            .clicked()
                        {
                            app.install_update(info.clone(), ui.ctx());
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Release Notes")
                                        .size(12.0)
                                        .color(TEXT_PRIMARY),
                                )
                                .fill(CARD_ELEVATED)
                                .stroke(egui::Stroke::new(1.0_f32, BORDER))
                                .rounding(egui::Rounding::same(999.0)),
                            )
                            .clicked()
                        {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(&info.html_url));
                        }
                    });
                }
                UpdateStatus::Downloading => {
                    ui.label(
                        RichText::new("Downloading and verifying SHA-256 checksum...")
                            .size(12.0)
                            .color(TEXT_MUTED),
                    );
                }
                UpdateStatus::Installing => {
                    ui.label(
                        RichText::new("Launching updater and restarting...")
                            .size(12.0)
                            .color(ACCENT_GREEN),
                    );
                }
                UpdateStatus::Error(err) => {
                    ui.label(
                        RichText::new(format!("Update check failed: {err}"))
                            .size(11.5)
                            .color(NOTHING_RED),
                    );
                }
            }
        });

        ui.add_space(GRID_GAP);

        full_card(ui, |ui| {
            card_kicker(ui, "ABOUT");
            ui.add_space(8.0);

            kv_row(ui, "Version", env!("CARGO_PKG_VERSION"));
            kv_row(ui, "License", "GPL-3.0");
            if let Some(path) = crate::settings_store::settings_path() {
                kv_row(ui, "Config file", &path.display().to_string());
            }
            if let Ok(exe) = std::env::current_exe() {
                kv_row(ui, "Executable", &exe.display().to_string());
            }
        });
    });
}

fn kv_row(ui: &mut Ui, key: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(key)
                .font(FontId::monospace(10.5))
                .color(TEXT_MUTED),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .font(FontId::monospace(11.0))
                    .color(TEXT_PRIMARY),
            );
        });
    });
    ui.add_space(4.0);
}
