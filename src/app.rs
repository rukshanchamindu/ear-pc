use std::time::{Duration, Instant};

use egui::{Align2, Color32, Frame, Margin, RichText, Rounding, ScrollArea, Stroke, Ui, Vec2};

use crate::bluetooth::{spawn_bt_worker, BtCommand, BtEvent, BtHandle};
use crate::models::{
    find_model, guess_model_from_name, is_listening_mode_model, supports_bass_enhance,
    DeviceModel, MODELS,
};
use crate::protocol::{
    cmd_read_advanced_eq, cmd_read_anc, cmd_read_battery, cmd_read_bass, cmd_read_codec,
    cmd_read_custom_eq, cmd_read_dual_enable, cmd_read_dual_list, cmd_read_eq, cmd_read_firmware,
    cmd_read_in_ear, cmd_read_latency, cmd_read_listening_mode, cmd_read_personalized_anc,
    cmd_read_spatial, cmd_ring, cmd_set_advanced_eq, cmd_set_custom_eq, cmd_set_eq,
    cmd_set_listening_mode, AncMode,
};
use crate::state::{BatteryLevel, CaseBatteryAlert, ConnectionStatus, DeviceState, DiscoveredDevice};
use crate::tray::{TrayEvent, TrayHandle};
use crate::ui::assets::DeviceAssets;
use crate::ui::theme::{
    apply_style, BG_OLED, BORDER, CARD_BG, CARD_ELEVATED, NOTHING_RED, RAIL_WIDTH, TEXT_MUTED,
    TEXT_PRIMARY,
};
use crate::ui::views;
use crate::updater::{
    spawn_check, spawn_download_and_install, ReleaseInfo, UpdateStatus,
};

pub use crate::ui::theme::nothing_visuals;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppTab {
    Overview,
    Sound,
    Device,
    Settings,
    Logs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFilter {
    All,
    Rx,
    Tx,
    Unhandled,
    Errors,
}

#[derive(Debug, Clone, Copy)]
pub struct PendingRing {
    pub is_left: bool,
    pub single_body: bool,
    pub label: &'static str,
}

#[derive(Debug, Clone)]
pub enum PendingEq {
    Preset {
        base: String,
        preset: u8,
        label: &'static str,
    },
    AdvancedEq(bool),
    CustomBands([f32; 3]),
}

pub fn format_case_low_alert(state: &DeviceState, level: u8) -> (String, String) {
    let model = find_model(&state.selected_model_base)
        .map(|m| m.name)
        .unwrap_or("ear (pc)");
    (
        format!("{model} - Low Case Battery"),
        format!("Charging case is at {level}%."),
    )
}

pub fn format_tray_tooltip(state: &DeviceState) -> String {
    match &state.status {
        ConnectionStatus::Disconnected => "ear (pc)\nDisconnected".to_string(),
        ConnectionStatus::Connecting => "ear (pc)\nConnecting...".to_string(),
        ConnectionStatus::Error(_) => "ear (pc)\nConnection error".to_string(),
        ConnectionStatus::Connected { device_name } => {
            let model = find_model(&state.selected_model_base).or_else(|| MODELS.first());
            let title = model
                .map(|m| m.name)
                .or_else(|| {
                    let t = device_name.trim();
                    if t.is_empty() || t.eq_ignore_ascii_case("NTAPP") {
                        None
                    } else {
                        Some(t)
                    }
                })
                .unwrap_or("ear (pc)");

            let fmt_bat = |b: Option<&BatteryLevel>| -> String {
                match b {
                    Some(lvl) if lvl.charging => format!("{}%+", lvl.level),
                    Some(lvl) => format!("{}%", lvl.level),
                    None => "--".to_string(),
                }
            };

            let battery_line = if let Some(stereo) = &state.battery_stereo {
                format!("Battery: {}", fmt_bat(Some(stereo)))
            } else {
                let mut parts = Vec::with_capacity(3);
                parts.push(format!("L: {}", fmt_bat(state.battery_left.as_ref())));
                parts.push(format!("R: {}", fmt_bat(state.battery_right.as_ref())));
                if let Some(case) = state.battery_case.as_ref() {
                    parts.push(format!("C: {}", fmt_bat(Some(case))));
                }
                parts.join("  ")
            };

            let has_anc = model.map(|m| m.has_anc).unwrap_or(true);
            if has_anc {
                let anc_label = match state.anc_mode {
                    AncMode::Off => "Off",
                    AncMode::Transparency => "Transparency",
                    AncMode::On => match state.anc_strength {
                        1 => "High",
                        2 => "Mid",
                        3 => "Low",
                        4 => "Adaptive",
                        _ => "On",
                    },
                };
                format!("{title}\n{battery_line}\nANC: {anc_label}")
            } else {
                format!("{title}\n{battery_line}")
            }
        }
    }
}

pub struct EarApp {
    pub bt: BtHandle,
    pub state: DeviceState,
    pub devices: Vec<DiscoveredDevice>,
    pub selected_device_idx: Option<usize>,
    pub active_tab: AppTab,
    pub log_filter: LogFilter,
    pub auto_connect: bool,
    pub user_disconnected: bool,
    pub eq_locked: bool,
    pub logs_enabled: bool,
    pub case_low_notify: bool,
    pub case_low_threshold: u8,
    pub launch_at_startup: bool,
    pub case_alert: CaseBatteryAlert,
    pub pending_ring: Option<PendingRing>,
    pub pending_eq: Option<PendingEq>,
    pub assets: DeviceAssets,
    pub update_status: UpdateStatus,
    update_check_rx: Option<crossbeam_channel::Receiver<Result<Option<ReleaseInfo>, String>>>,
    update_install_rx: Option<crossbeam_channel::Receiver<Result<(), String>>>,
    tray: Option<TrayHandle>,
    last_tray_tooltip: String,
    launched_from_tray: bool,
    exiting_to_tray: bool,
    last_auto_connect_attempt: Option<Instant>,
    style_configured: bool,
}

impl EarApp {
    pub fn new(launched_from_tray: bool, egui_ctx: egui::Context) -> Self {
        let bt = spawn_bt_worker();
        bt.set_egui_ctx(egui_ctx.clone());
        let tray = if launched_from_tray {
            None
        } else {
            let t = TrayHandle::spawn();
            t.set_egui_ctx(egui_ctx);
            Some(t)
        };
        let saved = crate::settings_store::load();
        let launch_at_startup = crate::startup::is_enabled();
        let mut state = DeviceState::default();
        if state.selected_model_base.is_empty() {
            if let Some(first) = MODELS.first() {
                state.selected_model_base = first.base.to_string();
            }
        }
        let _ = bt.tx.send(BtCommand::Scan);
        Self {
            bt,
            state,
            devices: Vec::new(),
            selected_device_idx: None,
            active_tab: AppTab::Overview,
            log_filter: LogFilter::All,
            auto_connect: saved.auto_connect,
            user_disconnected: false,
            eq_locked: true,
            logs_enabled: saved.logs_enabled,
            case_low_notify: saved.case_low_notify,
            case_low_threshold: saved.case_low_threshold,
            launch_at_startup,
            case_alert: CaseBatteryAlert::default(),
            pending_ring: None,
            pending_eq: None,
            assets: DeviceAssets::default(),
            update_status: UpdateStatus::Idle,
            update_check_rx: None,
            update_install_rx: None,
            tray,
            last_tray_tooltip: String::new(),
            launched_from_tray,
            exiting_to_tray: false,
            last_auto_connect_attempt: None,
            style_configured: false,
        }
    }

    pub fn current_model(&self) -> Option<&'static DeviceModel> {
        find_model(&self.state.selected_model_base).or_else(|| MODELS.first())
    }

    pub fn send_cmd(&self, pair: (u16, Vec<u8>)) {
        let _ = self.bt.tx.send(BtCommand::SendRaw {
            command: pair.0,
            payload: pair.1,
        });
    }

    pub fn check_for_updates(&mut self, ctx: &egui::Context) {
        if matches!(
            self.update_status,
            UpdateStatus::Checking | UpdateStatus::Downloading | UpdateStatus::Installing
        ) {
            return;
        }
        self.update_status = UpdateStatus::Checking;
        self.update_check_rx = Some(spawn_check(ctx.clone()));
    }

    pub fn install_update(&mut self, info: ReleaseInfo, ctx: &egui::Context) {
        if matches!(
            self.update_status,
            UpdateStatus::Downloading | UpdateStatus::Installing
        ) {
            return;
        }
        self.update_status = UpdateStatus::Downloading;
        self.update_install_rx = Some(spawn_download_and_install(info, ctx.clone()));
    }

    fn drain_update_events(&mut self, ctx: &egui::Context) {
        if let Some(rx) = self.update_check_rx.as_ref() {
            if let Ok(res) = rx.try_recv() {
                self.update_check_rx = None;
                self.update_status = match res {
                    Ok(Some(info)) => UpdateStatus::Available(info),
                    Ok(None) => UpdateStatus::UpToDate,
                    Err(err) => UpdateStatus::Error(err),
                };
            }
        }
        if let Some(rx) = self.update_install_rx.as_ref() {
            if let Ok(res) = rx.try_recv() {
                self.update_install_rx = None;
                match res {
                    Ok(()) => {
                        self.update_status = UpdateStatus::Installing;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Err(err) => {
                        self.update_status = UpdateStatus::Error(err);
                    }
                }
            }
        }
    }

    pub fn save_settings(&self) {
        let _ = crate::settings_store::save(&crate::settings_store::AppSettings {
            auto_connect: self.auto_connect,
            logs_enabled: self.logs_enabled,
            case_low_notify: self.case_low_notify,
            case_low_threshold: self.case_low_threshold,
        });
    }

    pub fn trigger_scan(&mut self, reset_user_disconnect: bool) {
        if reset_user_disconnect {
            self.user_disconnected = false;
        }
        let _ = self.bt.tx.send(BtCommand::Scan);
    }

    pub fn disconnect(&mut self) {
        self.user_disconnected = true;
        let _ = self.bt.tx.send(BtCommand::Disconnect);
    }

    pub fn connect_index(&mut self, idx: usize) {
        self.selected_device_idx = Some(idx);
        self.user_disconnected = false;
        self.connect_selected();
    }

    pub fn refresh_all(&self) {
        let base = self.state.selected_model_base.as_str();
        let model = self.current_model();
        self.send_cmd(cmd_read_battery());
        self.send_cmd(cmd_read_firmware());
        if model.map(|m| m.has_anc).unwrap_or(true) {
            self.send_cmd(cmd_read_anc());
        }
        if is_listening_mode_model(base) {
            self.send_cmd(cmd_read_listening_mode());
        } else {
            self.send_cmd(cmd_read_eq());
        }
        if model.map(|m| m.has_custom_eq).unwrap_or(true) {
            self.send_cmd(cmd_read_custom_eq());
            self.send_cmd(cmd_read_advanced_eq());
        }
        if supports_bass_enhance(base) {
            self.send_cmd(cmd_read_bass());
        }
        if model.map(|m| m.has_in_ear).unwrap_or(true) {
            self.send_cmd(cmd_read_in_ear());
        }
        self.send_cmd(cmd_read_latency());
        if model.map(|m| m.has_personalized_anc).unwrap_or(false) {
            self.send_cmd(cmd_read_personalized_anc());
        }
        if model.map(|m| m.has_dual_connect).unwrap_or(false) {
            self.send_cmd(cmd_read_dual_enable());
            self.send_cmd(cmd_read_dual_list(0));
        }
        if model.map(|m| m.has_codec).unwrap_or(false) {
            self.send_cmd(cmd_read_codec());
        }
        if model.map(|m| m.has_spatial_audio).unwrap_or(false) {
            self.send_cmd(cmd_read_spatial());
        }
    }

    fn connect_selected(&mut self) {
        if let Some(idx) = self.selected_device_idx {
            if let Some(dev) = self.devices.get(idx).cloned() {
                let model_base = dev
                    .model_base
                    .clone()
                    .or_else(|| guess_model_from_name(&dev.name).map(|m| m.base.to_string()))
                    .unwrap_or_else(|| self.state.selected_model_base.clone());
                self.state.selected_model_base = model_base.clone();
                let _ = self.bt.tx.send(BtCommand::Connect {
                    device_id: dev.id,
                    device_name: dev.name,
                    model_base,
                });
            }
        }
    }

    fn drain_events(&mut self) {
        while let Ok(ev) = self.bt.rx.try_recv() {
            match ev {
                BtEvent::Status(status) => {
                    if matches!(status, ConnectionStatus::Disconnected) {
                        self.case_alert.reset();
                    }
                    self.state.status = status;
                }
                BtEvent::Devices(list) => {
                    self.devices = list;
                    if self.devices.is_empty() {
                        self.selected_device_idx = None;
                    } else if self
                        .selected_device_idx
                        .map(|i| i >= self.devices.len())
                        .unwrap_or(true)
                    {
                        self.selected_device_idx = Some(0);
                    }

                    if matches!(self.state.status, ConnectionStatus::Disconnected)
                        && self.auto_connect
                        && !self.user_disconnected
                    {
                        let cooldown_ok = self
                            .last_auto_connect_attempt
                            .map(|t| t.elapsed() > Duration::from_secs(10))
                            .unwrap_or(true);
                        if cooldown_ok {
                            let target_idx = self
                                .devices
                                .iter()
                                .position(|d| d.is_connected && d.model_base.is_some())
                                .or_else(|| self.devices.iter().position(|d| d.is_connected));
                            if let Some(idx) = target_idx {
                                if self.logs_enabled {
                                    let name = self.devices[idx].name.clone();
                                    self.state.push_log(format!("Auto-connecting to {name}..."));
                                }
                                self.selected_device_idx = Some(idx);
                                self.last_auto_connect_attempt = Some(Instant::now());
                                self.connect_selected();
                            }
                        }
                    }
                }
                BtEvent::Packet(pkt) => {
                    if !self.logs_enabled
                        && matches!(pkt, crate::protocol::DecodedPacket::Unhandled { .. })
                    {
                        continue;
                    }
                    self.state.apply_packet(pkt);
                }
                BtEvent::Log(line) => {
                    if self.logs_enabled {
                        self.state.push_log(line);
                    }
                }
            }
        }
    }

    fn sync_tray(&mut self, ctx: &egui::Context) {
        let Some(tray) = self.tray.as_ref() else {
            return;
        };
        if let Some(level) = self.case_alert.check(
            self.state.battery_case.as_ref(),
            self.case_low_notify,
            self.case_low_threshold,
        ) {
            let (title, body) = format_case_low_alert(&self.state, level);
            tray.show_notification(title, body);
        }
        let tooltip = format_tray_tooltip(&self.state);
        if tooltip != self.last_tray_tooltip {
            self.last_tray_tooltip = tooltip.clone();
            tray.update_tooltip(tooltip);
        }

        while let Some(ev) = tray.try_recv() {
            match ev {
                TrayEvent::Show => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    ctx.request_repaint();
                }
                TrayEvent::Quit => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    fn render_content(&mut self, ui: &mut Ui) {
        let connected = matches!(self.state.status, ConnectionStatus::Connected { .. });
        match self.active_tab {
            AppTab::Settings => views::settings::render(self, ui),
            AppTab::Logs if self.logs_enabled => views::logs::render(self, ui),
            _ if !connected => views::disconnected::render(self, ui),
            AppTab::Overview | AppTab::Logs => views::overview::render(self, ui),
            AppTab::Sound => views::sound::render(self, ui),
            AppTab::Device => views::device::render(self, ui),
        }
    }

    fn render_ring_confirm_modal(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.pending_ring else {
            return;
        };

        let mut confirm = false;
        let mut cancel = false;

        egui::Window::new("Find My Earbuds")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(360.0, 0.0))
            .frame(
                Frame::none()
                    .fill(CARD_BG)
                    .stroke(Stroke::new(1.0_f32, NOTHING_RED))
                    .rounding(Rounding::same(16.0))
                    .inner_margin(Margin::same(20.0)),
            )
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(format!("Ring {}?", pending.label))
                        .size(15.5)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(
                        "Please remove your earbuds before playing the sound. The chirp is loud and can hurt your ears.",
                    )
                    .size(12.5)
                    .color(TEXT_MUTED),
                );
                ui.add_space(16.0);
                ui.columns(2, |cols| {
                    if cols[0]
                        .add_sized(
                            [cols[0].available_width(), 34.0],
                            egui::Button::new(RichText::new("Cancel").color(TEXT_PRIMARY))
                                .fill(CARD_ELEVATED)
                                .stroke(Stroke::new(1.0_f32, BORDER))
                                .rounding(Rounding::same(999.0)),
                        )
                        .clicked()
                    {
                        cancel = true;
                    }
                    if cols[1]
                        .add_sized(
                            [cols[1].available_width(), 34.0],
                            egui::Button::new(
                                RichText::new("Start Ringing").strong().color(TEXT_PRIMARY),
                            )
                            .fill(NOTHING_RED)
                            .stroke(Stroke::new(1.0_f32, NOTHING_RED))
                            .rounding(Rounding::same(999.0)),
                        )
                        .clicked()
                    {
                        confirm = true;
                    }
                });
            });

        if confirm {
            let base = self.state.selected_model_base.clone();
            if pending.single_body {
                self.state.ringing_single = true;
            } else if pending.is_left {
                self.state.ringing_left = true;
            } else {
                self.state.ringing_right = true;
            }
            self.send_cmd(cmd_ring(&base, true, pending.is_left));
            self.pending_ring = None;
        } else if cancel {
            self.pending_ring = None;
        }
    }

    fn render_eq_confirm_modal(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.pending_eq.clone() else {
            return;
        };

        let (headline, detail) = match &pending {
            PendingEq::Preset { label, .. } => (
                format!("Switch EQ to {label}?"),
                "This updates the active equalizer preset on your earbuds.".to_string(),
            ),
            PendingEq::AdvancedEq(enable) => (
                if *enable {
                    "Enable Advanced EQ?".to_string()
                } else {
                    "Disable Advanced EQ?".to_string()
                },
                "This switches the equalizer processing mode on your earbuds.".to_string(),
            ),
            PendingEq::CustomBands(eq) => (
                "Apply Custom EQ?".to_string(),
                format!(
                    "Bass {:+.0} dB  |  Mid {:+.0} dB  |  Treble {:+.0} dB",
                    eq[0], eq[1], eq[2]
                ),
            ),
        };

        let mut confirm = false;
        let mut cancel = false;

        egui::Window::new("Confirm EQ Change")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(360.0, 0.0))
            .frame(
                Frame::none()
                    .fill(CARD_BG)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .rounding(Rounding::same(16.0))
                    .inner_margin(Margin::same(20.0)),
            )
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(headline)
                        .size(15.5)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.add_space(6.0);
                ui.label(RichText::new(detail).size(12.5).color(TEXT_MUTED));
                ui.add_space(16.0);
                ui.columns(2, |cols| {
                    if cols[0]
                        .add_sized(
                            [cols[0].available_width(), 34.0],
                            egui::Button::new(RichText::new("Cancel").color(TEXT_PRIMARY))
                                .fill(CARD_ELEVATED)
                                .stroke(Stroke::new(1.0_f32, BORDER))
                                .rounding(Rounding::same(999.0)),
                        )
                        .clicked()
                    {
                        cancel = true;
                    }
                    if cols[1]
                        .add_sized(
                            [cols[1].available_width(), 34.0],
                            egui::Button::new(
                                RichText::new("Apply").strong().color(Color32::from_rgb(0x0A, 0x0A, 0x0C)),
                            )
                            .fill(Color32::WHITE)
                            .stroke(Stroke::new(1.0_f32, Color32::WHITE))
                            .rounding(Rounding::same(999.0)),
                        )
                        .clicked()
                    {
                        confirm = true;
                    }
                });
            });

        if confirm {
            match pending {
                PendingEq::Preset { base, preset, .. } => {
                    self.state.eq_preset = preset;
                    if is_listening_mode_model(&base) {
                        self.send_cmd(cmd_set_listening_mode(preset));
                    } else {
                        self.send_cmd(cmd_set_eq(preset));
                    }
                }
                PendingEq::AdvancedEq(enable) => {
                    self.state.advanced_eq_enabled = enable;
                    self.send_cmd(cmd_set_advanced_eq(enable));
                }
                PendingEq::CustomBands(eq) => {
                    self.state.eq_preset = 5;
                    // protocol::cmd_set_custom_eq expects [peak(Mid), high(Treble), low(Bass)]
                    self.send_cmd(cmd_set_custom_eq([eq[1], eq[2], eq[0]]));
                }
            }
            self.pending_eq = None;
        } else if cancel {
            self.pending_eq = None;
        }
    }
}

impl eframe::App for EarApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.style_configured {
            apply_style(ctx);
            self.style_configured = true;
        }

        self.drain_events();
        self.drain_update_events(ctx);
        self.sync_tray(ctx);

        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if minimized && !self.exiting_to_tray {
            self.exiting_to_tray = true;
            // Hand off to the pure Win32 tray host and exit this UI process cleanly
            // so zero GPU/OpenGL threads linger in the background.
            if !self.launched_from_tray {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe).arg("--minimized").spawn();
                }
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        // Fixed left navigation rail (PC-first layout)
        egui::SidePanel::left("nav_rail")
            .resizable(false)
            .exact_width(RAIL_WIDTH)
            .frame(
                Frame::none()
                    .fill(Color32::from_rgb(0x08, 0x08, 0x0A))
                    .stroke(Stroke::new(1.0_f32, BORDER)),
            )
            .show(ctx, |ui| {
                views::rail::render_left_rail(self, ui);
            });

        // Main OLED content area
        egui::CentralPanel::default()
            .frame(Frame::none().fill(BG_OLED))
            .show(ctx, |ui| {
                views::rail::render_content_header(self, ui);
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        Frame::none()
                            .inner_margin(Margin {
                                left: 20.0,
                                right: 24.0,
                                top: 2.0,
                                bottom: 18.0,
                            })
                            .show(ui, |ui| {
                                self.render_content(ui);
                            });
                    });
            });

        self.render_ring_confirm_modal(ctx);
        self.render_eq_confirm_modal(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tray_tooltip_disconnected_and_connecting() {
        let mut s = DeviceState::default();
        assert_eq!(format_tray_tooltip(&s), "ear (pc)\nDisconnected");
        s.status = ConnectionStatus::Connecting;
        assert_eq!(format_tray_tooltip(&s), "ear (pc)\nConnecting...");
        s.status = ConnectionStatus::Error("timeout".to_string());
        assert_eq!(format_tray_tooltip(&s), "ear (pc)\nConnection error");
    }

    #[test]
    fn test_tray_tooltip_hides_closed_case_and_shows_charging() {
        let mut s = DeviceState::default();
        s.status = ConnectionStatus::Connected {
            device_name: "NTAPP".to_string(),
        };
        s.selected_model_base = "B184".to_string(); // CMF Buds 2 Plus
        s.anc_mode = AncMode::On;
        s.anc_strength = 1; // High
        s.battery_left = Some(BatteryLevel { level: 100, charging: true });
        s.battery_right = Some(BatteryLevel { level: 95, charging: false });
        s.battery_case = Some(BatteryLevel { level: 80, charging: false });

        let open_case = format_tray_tooltip(&s);
        assert!(open_case.starts_with("CMF Buds 2 Plus\n"), "got: {open_case}");
        assert!(!open_case.contains("NTAPP"));
        assert!(open_case.contains("L: 100%+"));
        assert!(open_case.contains("R: 95%"));
        assert!(open_case.contains("C: 80%"));
        assert!(open_case.ends_with("ANC: High"));

        // Case closed: omitted from battery packet -> hidden from tooltip
        s.battery_case = None;
        let closed_case = format_tray_tooltip(&s);
        let bat_line = closed_case.lines().nth(1).unwrap_or("");
        assert!(!bat_line.contains("C:"), "got battery line: {bat_line}");
        assert!(bat_line.contains("L: 100%+"));
        assert!(bat_line.contains("R: 95%"));
    }

    #[test]
    fn test_tray_tooltip_stereo_and_no_anc_model() {
        let mut s = DeviceState::default();
        s.status = ConnectionStatus::Connected {
            device_name: "Nothing Headphone (1)".to_string(),
        };
        s.selected_model_base = "B170".to_string();
        s.battery_stereo = Some(BatteryLevel { level: 85, charging: false });
        s.anc_mode = AncMode::Transparency;
        let hp = format_tray_tooltip(&s);
        assert!(hp.contains("Battery: 85%"));
        assert!(!hp.contains("L:"));
        assert!(hp.ends_with("ANC: Transparency"));

        // Ear (Stick) has no ANC
        s.selected_model_base = "B157".to_string();
        s.battery_stereo = None;
        s.battery_left = Some(BatteryLevel { level: 60, charging: false });
        let stick = format_tray_tooltip(&s);
        assert!(!stick.contains("ANC:"));
        assert!(stick.contains("Ear (Stick)"));
    }
}
