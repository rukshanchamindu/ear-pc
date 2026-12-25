#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod bluetooth;
mod models;
mod protocol;
mod startup;
mod state;
mod tray;

use app::EarApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    let start_minimized = std::env::args().any(|a| a == "--minimized");
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ear (pc)")
            .with_inner_size([980.0, 700.0])
            .with_min_inner_size([760.0, 560.0])
            .with_minimize_button(true),
        ..Default::default()
    };

    eframe::run_native(
        "ear (pc)",
        native_options,
        Box::new(move |cc| {
            cc.egui_ctx.set_visuals(app::nothing_visuals());
            Ok(Box::new(EarApp::new(start_minimized)))
        }),
    )
}
