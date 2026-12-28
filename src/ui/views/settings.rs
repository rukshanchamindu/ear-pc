use egui::{Align, FontId, Layout, RichText, Ui};

use crate::app::{AppTab, EarApp};
use crate::ui::theme::{GRID_GAP, TEXT_MUTED, TEXT_PRIMARY};
use crate::ui::widgets::{card_kicker, full_card, setting_row};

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
