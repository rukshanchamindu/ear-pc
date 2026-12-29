#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod bluetooth;
mod models;
mod protocol;
mod settings_store;
mod startup;
mod state;
mod tray;
mod ui;
mod updater;

use std::process::{Child, Command};
use std::time::{Duration, Instant};

use app::EarApp;
use bluetooth::{spawn_bt_worker, BtCommand, BtEvent};
use eframe::egui;
use state::{CaseBatteryAlert, ConnectionStatus, DeviceState};
use tray::{TrayEvent, TrayHandle};

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let tray_mode = args.iter().any(|a| a == "--minimized" || a == "--tray");
    let launched_from_tray = args.iter().any(|a| a == "--ui");

    if tray_mode {
        run_tray_host();
        return Ok(());
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("ear (pc)")
        .with_inner_size([980.0, 700.0])
        .with_min_inner_size([760.0, 560.0])
        .with_minimize_button(true);
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "ear (pc)",
        native_options,
        Box::new(move |cc| {
            cc.egui_ctx.set_visuals(app::nothing_visuals());
            Ok(Box::new(EarApp::new(
                launched_from_tray,
                cc.egui_ctx.clone(),
            )))
        }),
    )
}

fn load_window_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/ear-pc-icon.png");
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?;
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    Some(egui::IconData {
        rgba: rgba.into_raw(),
        width,
        height,
    })
}

/// Pure Win32 tray host with NO `eframe`, NO `winit`, and NO OpenGL context.
/// Blocks on OS waits (`crossbeam_channel::select!`) for ~0.00% CPU and minimal RAM
/// while keeping Bluetooth auto-connect and the live battery/ANC tray tooltip active.
fn run_tray_host() {
    let bt = spawn_bt_worker();
    let tray = TrayHandle::spawn();
    tray::trim_memory();

    let mut state = DeviceState::default();
    let mut last_tooltip = String::new();
    let mut last_auto_connect_attempt: Option<Instant> = None;
    let mut ui_child: Option<Child> = None;

    let mut settings = settings_store::load();
    let mut case_alert = CaseBatteryAlert::default();
    let _ = bt.tx.send(BtCommand::Scan);

    loop {
        // Reclaim Bluetooth ownership automatically once the UI window closes/minimizes.
        let mut ui_running = false;
        if let Some(child) = ui_child.as_mut() {
            match child.try_wait() {
                Ok(None) => ui_running = true,
                Ok(Some(_)) | Err(_) => {
                    ui_child = None;
                    settings = settings_store::load();
                    case_alert.reset();
                    state.status = ConnectionStatus::Disconnected;
                    last_auto_connect_attempt = None;
                    let _ = bt.tx.send(BtCommand::Scan);
                }
            }
        }

        let wait_timeout = if ui_running {
            Some(Duration::from_millis(500))
        } else {
            None
        };

        let on_tray = |msg: Result<TrayEvent, crossbeam_channel::RecvError>,
                       ui_child: &mut Option<Child>,
                       bt: &bluetooth::BtHandle,
                       state: &mut DeviceState|
         -> bool {
            match msg {
                Ok(TrayEvent::Show) => {
                    let already_running = match ui_child.as_mut() {
                        Some(child) => matches!(child.try_wait(), Ok(None)),
                        None => false,
                    };
                    if !already_running {
                        // Release the exclusive RFCOMM socket before the UI connects.
                        let _ = bt.tx.send(BtCommand::Disconnect);
                        state.status = ConnectionStatus::Disconnected;
                        std::thread::sleep(Duration::from_millis(250));
                        if let Ok(exe) = std::env::current_exe() {
                            *ui_child = Command::new(exe).arg("--ui").spawn().ok();
                        }
                    }
                    true
                }
                Ok(TrayEvent::Quit) | Err(_) => {
                    if let Some(mut child) = ui_child.take() {
                        let _ = child.kill();
                        let _ = child.wait();
                    }
                    false
                }
            }
        };

        let on_bt = |msg: Result<BtEvent, crossbeam_channel::RecvError>,
                     ui_active: bool,
                     bt: &bluetooth::BtHandle,
                     tray: &TrayHandle,
                     state: &mut DeviceState,
                     case_alert: &mut CaseBatteryAlert,
                     last_tooltip: &mut String,
                     last_auto_connect_attempt: &mut Option<Instant>|
         -> bool {
            match msg {
                Ok(BtEvent::Status(status)) => {
                    if matches!(status, ConnectionStatus::Disconnected) {
                        case_alert.reset();
                    }
                    state.status = status;
                }
                Ok(BtEvent::Devices(list)) => {
                    if !ui_active
                        && settings.auto_connect
                        && matches!(state.status, ConnectionStatus::Disconnected)
                    {
                        let cooldown_ok = last_auto_connect_attempt
                            .map(|t| t.elapsed() > Duration::from_secs(10))
                            .unwrap_or(true);
                        if cooldown_ok {
                            let target = list
                                .iter()
                                .find(|d| d.is_connected && d.model_base.is_some())
                                .or_else(|| list.iter().find(|d| d.is_connected));
                            if let Some(dev) = target {
                                let model_base = dev
                                    .model_base
                                    .clone()
                                    .unwrap_or_else(|| "B171".to_string());
                                state.selected_model_base = model_base.clone();
                                *last_auto_connect_attempt = Some(Instant::now());
                                let _ = bt.tx.send(BtCommand::Connect {
                                    device_id: dev.id.clone(),
                                    device_name: dev.name.clone(),
                                    model_base,
                                });
                            }
                        }
                    }
                }
                Ok(BtEvent::Packet(pkt)) => {
                    state.apply_packet(pkt);
                }
                Ok(BtEvent::Log(_)) => {}
                Err(_) => return false,
            }

            if !ui_active {
                if let Some(level) = case_alert.check(
                    state.battery_case.as_ref(),
                    settings.case_low_notify,
                    settings.case_low_threshold,
                ) {
                    let (title, body) = app::format_case_low_alert(state, level);
                    tray.show_notification(title, body);
                }
                let tip = app::format_tray_tooltip(state);
                if tip != *last_tooltip {
                    *last_tooltip = tip.clone();
                    tray.update_tooltip(tip);
                }
            }
            true
        };

        if let Some(timeout) = wait_timeout {
            crossbeam_channel::select! {
                recv(tray.receiver()) -> msg => {
                    if !on_tray(msg, &mut ui_child, &bt, &mut state) {
                        break;
                    }
                }
                recv(bt.rx) -> msg => {
                    if !on_bt(msg, true, &bt, &tray, &mut state, &mut case_alert, &mut last_tooltip, &mut last_auto_connect_attempt) {
                        break;
                    }
                }
                default(timeout) => {}
            }
        } else {
            crossbeam_channel::select! {
                recv(tray.receiver()) -> msg => {
                    if !on_tray(msg, &mut ui_child, &bt, &mut state) {
                        break;
                    }
                }
                recv(bt.rx) -> msg => {
                    if !on_bt(msg, false, &bt, &tray, &mut state, &mut case_alert, &mut last_tooltip, &mut last_auto_connect_attempt) {
                        break;
                    }
                }
            }
        }
    }
}
