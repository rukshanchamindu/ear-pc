use std::time::{Duration, Instant};

use egui::{
    Align, Color32, FontId, Frame, Layout, Margin, Painter, Pos2, Rect, RichText, Rounding,
    ScrollArea, Sense, Stroke, Ui, Vec2, Visuals,
};

use crate::bluetooth::{spawn_bt_worker, BtCommand, BtEvent, BtHandle};
use crate::models::{
    find_model, guess_model_from_name, is_listening_mode_model, supports_bass_enhance,
    uses_three_stage_bass, DeviceModel, MODELS,
};
use crate::protocol::{
    cmd_read_advanced_eq, cmd_read_anc, cmd_read_battery, cmd_read_bass, cmd_read_codec,
    cmd_read_custom_eq, cmd_read_dual_enable, cmd_read_dual_list, cmd_read_eq, cmd_read_firmware,
    cmd_read_in_ear, cmd_read_latency, cmd_read_listening_mode, cmd_read_personalized_anc,
    cmd_read_spatial, cmd_ring, cmd_set_advanced_eq, cmd_set_anc, cmd_set_bass, cmd_set_codec,
    cmd_set_custom_eq, cmd_set_dual_connect, cmd_set_dual_enable, cmd_set_eq, cmd_set_in_ear,
    cmd_set_latency, cmd_set_listening_mode, cmd_set_personalized_anc, cmd_set_spatial,
    cmd_start_ear_fit_test, AncMode,
};
use crate::state::{BatteryLevel, ConnectionStatus, DeviceState, DiscoveredDevice};
use crate::tray::{TrayEvent, TrayHandle};

// Nothing-inspired dark palette
const BG_DARK: Color32 = Color32::from_rgb(0x0B, 0x0B, 0x0D);
const CARD_BG: Color32 = Color32::from_rgb(0x17, 0x17, 0x1A);
const CARD_ELEVATED: Color32 = Color32::from_rgb(0x1F, 0x1F, 0x24);
const BORDER: Color32 = Color32::from_rgb(0x2A, 0x2A, 0x2E);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF5, 0xF5, 0xF7);
const TEXT_MUTED: Color32 = Color32::from_rgb(0x9A, 0x9A, 0xA0);
const ACCENT_RED: Color32 = Color32::from_rgb(0xE8, 0x25, 0x25);
const ACCENT_RED_DIM: Color32 = Color32::from_rgb(0x4A, 0x14, 0x14);
const ACCENT_GREEN: Color32 = Color32::from_rgb(0x2E, 0xCC, 0x71);
const ACCENT_AMBER: Color32 = Color32::from_rgb(0xF1, 0xC4, 0x0F);

/// Returns the Nothing-inspired dark `Visuals` applied to the egui context.
pub fn nothing_visuals() -> Visuals {
    let mut v = Visuals::dark();
    v.panel_fill = BG_DARK;
    v.window_fill = CARD_BG;
    v.extreme_bg_color = Color32::from_rgb(0x10, 0x10, 0x13);
    v.faint_bg_color = CARD_ELEVATED;
    v.override_text_color = Some(TEXT_PRIMARY);
    v.selection.bg_fill = ACCENT_RED;
    v.selection.stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);

    v.widgets.noninteractive.bg_fill = CARD_BG;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    v.widgets.noninteractive.rounding = egui::Rounding::same(8.0);

    v.widgets.inactive.bg_fill = CARD_ELEVATED;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    v.widgets.inactive.rounding = egui::Rounding::same(8.0);

    v.widgets.hovered.bg_fill = Color32::from_rgb(0x28, 0x28, 0x2E);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(0x45, 0x45, 0x4D));
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    v.widgets.hovered.rounding = egui::Rounding::same(8.0);

    v.widgets.active.bg_fill = ACCENT_RED;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_RED);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    v.widgets.active.rounding = egui::Rounding::same(8.0);

    v.widgets.open.bg_fill = CARD_ELEVATED;
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, ACCENT_RED);
    v.widgets.open.rounding = egui::Rounding::same(8.0);

    v
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppTab {
    Overview,
    Sound,
    Device,
    Settings,
    Logs,
}

#[derive(Debug, Clone, Copy)]
struct PendingRing {
    is_left: bool,
    single_body: bool,
    label: &'static str,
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
    pub auto_connect: bool,
    pub user_disconnected: bool,
    pub eq_locked: bool,
    pub launch_at_startup: bool,
    pending_ring: Option<PendingRing>,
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
            auto_connect: true,
            user_disconnected: false,
            eq_locked: true,
            launch_at_startup,
            pending_ring: None,
            tray,
            last_tray_tooltip: String::new(),
            launched_from_tray,
            exiting_to_tray: false,
            last_auto_connect_attempt: None,
            style_configured: false,
        }
    }

    fn sync_tray(&mut self, ctx: &egui::Context) {
        let Some(tray) = self.tray.as_ref() else {
            return;
        };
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

    fn trigger_scan(&mut self, reset_user_disconnect: bool) {
        if reset_user_disconnect {
            self.user_disconnected = false;
        }
        let _ = self.bt.tx.send(BtCommand::Scan);
    }

    fn current_model(&self) -> Option<&'static DeviceModel> {
        find_model(&self.state.selected_model_base).or_else(|| MODELS.first())
    }

    fn send_cmd(&self, pair: (u16, Vec<u8>)) {
        let _ = self.bt.tx.send(BtCommand::SendRaw {
            command: pair.0,
            payload: pair.1,
        });
    }

    fn refresh_all(&self) {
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
                                let name = self.devices[idx].name.clone();
                                self.state.push_log(format!("Auto-connecting to {name}..."));
                                self.selected_device_idx = Some(idx);
                                self.last_auto_connect_attempt = Some(Instant::now());
                                self.connect_selected();
                            }
                        }
                    }
                }
                BtEvent::Packet(pkt) => {
                    self.state.apply_packet(pkt);
                }
                BtEvent::Log(line) => {
                    self.state.push_log(line);
                }
            }
        }
    }

    fn configure_style(&mut self, ctx: &egui::Context) {
        if self.style_configured {
            return;
        }
        self.style_configured = true;
        ctx.set_visuals(nothing_visuals());
        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = Vec2::new(10.0, 8.0);
        style.spacing.button_padding = Vec2::new(12.0, 6.0);
        style.spacing.interact_size.y = 28.0;
        ctx.set_style(style);
    }

    fn render_header(&mut self, ui: &mut Ui) {
        Frame::none()
            .fill(CARD_BG)
            .inner_margin(Margin::symmetric(16.0, 12.0))
            .stroke(Stroke::new(1.0_f32, BORDER))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    // Brand dot + title
                    let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                    ui.painter().circle_filled(dot_rect.center(), 4.5, ACCENT_RED);
                    ui.label(
                        RichText::new("ear (pc)")
                            .font(FontId::proportional(20.0))
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.add_space(6.0);

                    // Connection status badge
                    let (badge_text, badge_color) = match &self.state.status {
                        ConnectionStatus::Disconnected => ("DISCONNECTED", TEXT_MUTED),
                        ConnectionStatus::Connecting => ("CONNECTING...", ACCENT_AMBER),
                        ConnectionStatus::Connected { .. } => ("CONNECTED", ACCENT_GREEN),
                        ConnectionStatus::Error(_) => ("ERROR", ACCENT_RED),
                    };
                    Frame::none()
                        .fill(CARD_ELEVATED)
                        .stroke(Stroke::new(1.0_f32, badge_color.linear_multiply(0.55)))
                        .rounding(egui::Rounding::same(12.0))
                        .inner_margin(Margin::symmetric(10.0, 3.0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(badge_text)
                                    .font(FontId::proportional(10.5))
                                    .strong()
                                    .color(badge_color),
                            );
                        });

                    if let ConnectionStatus::Connected { device_name } = &self.state.status {
                        let model_name = self.current_model().map(|m| m.name);
                        let trimmed = device_name.trim();
                        let show_device_name = !trimmed.is_empty()
                            && !trimmed.eq_ignore_ascii_case("NTAPP")
                            && model_name
                                .map(|mn| !mn.eq_ignore_ascii_case(trimmed))
                                .unwrap_or(true);
                        if show_device_name {
                            ui.label(RichText::new(trimmed).size(12.5).color(TEXT_MUTED));
                        }
                        if let Some(mn) = model_name {
                            Frame::none()
                                .fill(CARD_ELEVATED)
                                .stroke(Stroke::new(1.0_f32, BORDER))
                                .rounding(Rounding::same(10.0))
                                .inner_margin(Margin::symmetric(8.0, 2.0))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(mn)
                                            .size(11.5)
                                            .strong()
                                            .color(TEXT_PRIMARY),
                                    );
                                });
                        }
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let is_connected =
                            matches!(self.state.status, ConnectionStatus::Connected { .. });

                        // Connect / Disconnect button
                        if is_connected {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Disconnect").size(12.5).color(TEXT_PRIMARY),
                                    )
                                    .fill(CARD_ELEVATED)
                                    .stroke(Stroke::new(1.0_f32, BORDER)),
                                )
                                .clicked()
                            {
                                self.user_disconnected = true;
                                let _ = self.bt.tx.send(BtCommand::Disconnect);
                            }
                        } else {
                            let can_connect = self.selected_device_idx.is_some();
                            if ui
                                .add_enabled(
                                    can_connect,
                                    egui::Button::new(
                                        RichText::new("Connect").size(12.5).color(TEXT_PRIMARY),
                                    )
                                    .fill(if can_connect { ACCENT_RED } else { CARD_ELEVATED })
                                    .stroke(Stroke::NONE),
                                )
                                .clicked()
                            {
                                self.user_disconnected = false;
                                self.connect_selected();
                            }
                        }

                        // Scan button
                        if ui
                            .button(RichText::new("Scan").size(12.5))
                            .on_hover_text("Scan paired Bluetooth RFCOMM devices")
                            .clicked()
                        {
                            self.trigger_scan(true);
                        }

                        // Auto-connect toggle
                        let prev_auto = self.auto_connect;
                        if ui
                            .checkbox(
                                &mut self.auto_connect,
                                RichText::new("Auto-connect").size(12.0).color(TEXT_MUTED),
                            )
                            .clicked()
                            && !prev_auto
                            && self.auto_connect
                        {
                            self.trigger_scan(true);
                        }
                    });
                });
            });
    }

    fn render_disconnected(&mut self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(28.0);
            ui.label(
                RichText::new("Nothing & CMF Audio Control")
                    .font(FontId::proportional(24.0))
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new("Pair your earbuds in Windows Bluetooth settings, then click Scan.")
                    .size(13.5)
                    .color(TEXT_MUTED),
            );

            if let ConnectionStatus::Error(err) = &self.state.status {
                ui.add_space(10.0);
                card_frame().stroke(Stroke::new(1.0_f32, ACCENT_RED)).show(ui, |ui| {
                    ui.set_max_width(640.0);
                    ui.label(
                        RichText::new(format!("Connection Error: {err}"))
                            .size(13.0)
                            .color(ACCENT_RED),
                    );
                });
            }

            ui.add_space(20.0);
        });

        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            card_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        card_title(ui, "DISCOVERED DEVICES");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("Scan Bluetooth").clicked() {
                                self.trigger_scan(true);
                            }
                        });
                    });
                    ui.add_space(6.0);

                    if self.devices.is_empty() {
                        ui.label(
                            RichText::new(
                                "No Bluetooth RFCOMM devices found yet. Make sure your earbuds are \
                                 powered on and paired in Windows Settings -> Bluetooth & devices, \
                                 then click Scan.",
                            )
                            .size(12.5)
                            .color(TEXT_MUTED),
                        );
                    } else {
                        let mut to_connect: Option<usize> = None;
                        for (idx, dev) in self.devices.iter().enumerate() {
                            let is_selected = self.selected_device_idx == Some(idx);
                            let bg = if is_selected {
                                Color32::from_rgb(0x23, 0x23, 0x29)
                            } else {
                                CARD_ELEVATED
                            };
                            let stroke = if is_selected {
                                Stroke::new(1.0_f32, ACCENT_RED)
                            } else {
                                Stroke::new(1.0_f32, BORDER)
                            };
                            Frame::none()
                                .fill(bg)
                                .stroke(stroke)
                                .rounding(egui::Rounding::same(8.0))
                                .inner_margin(Margin::symmetric(12.0, 10.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let resp = ui.vertical(|ui| {
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(&dev.name)
                                                        .size(13.5)
                                                        .strong()
                                                        .color(TEXT_PRIMARY),
                                                );
                                                if dev.is_connected {
                                                    Frame::none()
                                                        .fill(CARD_BG)
                                                        .stroke(Stroke::new(
                                                            1.0_f32,
                                                            ACCENT_GREEN.linear_multiply(0.6),
                                                        ))
                                                        .rounding(Rounding::same(10.0))
                                                        .inner_margin(Margin::symmetric(8.0, 2.0))
                                                        .show(ui, |ui| {
                                                            ui.label(
                                                                RichText::new("Connected")
                                                                    .size(10.5)
                                                                    .strong()
                                                                    .color(ACCENT_GREEN),
                                                            );
                                                        });
                                                }
                                            });
                                            let subtitle = match &dev.model_base {
                                                Some(b) => format!("Model: {b}  •  {}", dev.id),
                                                None => dev.id.clone(),
                                            };
                                            ui.label(
                                                RichText::new(subtitle)
                                                    .size(11.5)
                                                    .color(TEXT_MUTED),
                                            );
                                        });
                                        if resp.response.interact(Sense::click()).clicked() {
                                            self.selected_device_idx = Some(idx);
                                        }
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new("Connect")
                                                                .size(12.0)
                                                                .color(TEXT_PRIMARY),
                                                        )
                                                        .fill(ACCENT_RED),
                                                    )
                                                    .clicked()
                                                {
                                                    self.selected_device_idx = Some(idx);
                                                    to_connect = Some(idx);
                                                }
                                            },
                                        );
                                    });
                                });
                            ui.add_space(4.0);
                        }
                        if let Some(idx) = to_connect {
                            self.selected_device_idx = Some(idx);
                            self.user_disconnected = false;
                            self.connect_selected();
                        }
                    }
                });

                ui.add_space(10.0);
                card_frame().show(ui, |ui| {
                    card_title(ui, "QUICK SETUP");
                    ui.label(
                        RichText::new("1. Open Windows Settings → Bluetooth & devices and pair your Nothing / CMF earbuds.")
                            .size(12.5)
                            .color(TEXT_MUTED),
                    );
                    ui.label(
                        RichText::new("2. Click Scan above and select your earbuds from the list.")
                            .size(12.5)
                            .color(TEXT_MUTED),
                    );
                    ui.label(
                        RichText::new("3. With Auto-connect enabled, ear (pc) connects automatically when Windows pairs your earbuds.")
                            .size(12.5)
                            .color(TEXT_MUTED),
                    );
                });
            });
    }

    fn render_tab_bar(&mut self, ui: &mut Ui) {
        Frame::none()
            .fill(Color32::from_rgb(0x11, 0x11, 0x14))
            .stroke(Stroke::new(1.0_f32, BORDER))
            .inner_margin(Margin::symmetric(16.0, 6.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let tabs = [
                        (AppTab::Overview, "Overview"),
                        (AppTab::Sound, "Sound"),
                        (AppTab::Device, "Device"),
                        (AppTab::Settings, "Settings"),
                        (AppTab::Logs, "Logs"),
                    ];
                    for (tab, label) in tabs {
                        let active = self.active_tab == tab;
                        let text = if tab == AppTab::Logs && !self.state.logs.is_empty() {
                            format!("{label} ({})", self.state.logs.len())
                        } else {
                            label.to_string()
                        };
                        if pill_button(ui, &text, active).clicked() {
                            self.active_tab = tab;
                        }
                    }
                });
            });
    }

    fn render_dashboard(&mut self, ui: &mut Ui) {
        match self.active_tab {
            AppTab::Overview => self.render_overview_tab(ui),
            AppTab::Sound => self.render_sound_tab(ui),
            AppTab::Device => self.render_device_tab(ui),
            AppTab::Settings => self.render_settings_tab(ui),
            AppTab::Logs => self.render_logs_tab(ui),
        }
    }

    fn render_overview_tab(&mut self, ui: &mut Ui) {
        let model = self.current_model();
        let has_anc = model.map(|m| m.has_anc).unwrap_or(true);
        let has_transparency = model.map(|m| m.has_transparency).unwrap_or(true);
        let has_anc_strength = model.map(|m| m.has_anc_strength).unwrap_or(true);
        let has_mid_anc = model.map(|m| m.has_mid_anc).unwrap_or(true);
        let has_adaptive_anc = model.map(|m| m.has_adaptive_anc).unwrap_or(true);
        let single_ring = model
            .map(|m| m.single_body_ring || m.ear1_ring)
            .unwrap_or(false);

        // Row 1: equal-width, equal-height Battery cards
        self.render_battery_row(ui);
        ui.add_space(12.0);

        // Row 2: Noise Control + Find My Earbuds side-by-side
        if has_anc {
            ui.columns(2, |cols| {
                self.render_anc_card(
                    &mut cols[0],
                    has_transparency,
                    has_anc_strength,
                    has_mid_anc,
                    has_adaptive_anc,
                );
                self.render_find_card(&mut cols[1], single_ring);
            });
        } else {
            self.render_find_card(ui, single_ring);
        }

        ui.add_space(12.0);

        // Row 3: Quick Status summary card with jump links
        self.render_quick_status_card(ui);
    }

    fn render_quick_status_card(&mut self, ui: &mut Ui) {
        let model_name = self
            .current_model()
            .map(|m| m.name)
            .unwrap_or(self.state.selected_model_base.as_str())
            .to_string();
        let fw = if self.state.firmware_version.is_empty() {
            "—".to_string()
        } else {
            self.state.firmware_version.clone()
        };
        let latency = if self.state.low_latency { "On" } else { "Off" };
        let in_ear = if self.state.in_ear_detection { "On" } else { "Off" };
        let eq_status = if self.eq_locked { "Locked" } else { "Unlocked" };

        full_card(ui, |ui| {
            ui.horizontal(|ui| {
                card_title(ui, "QUICK STATUS");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .small_button(RichText::new("Device →").size(11.5))
                        .clicked()
                    {
                        self.active_tab = AppTab::Device;
                    }
                    if ui
                        .small_button(RichText::new("Sound →").size(11.5))
                        .clicked()
                    {
                        self.active_tab = AppTab::Sound;
                    }
                });
            });
            ui.add_space(6.0);
            ui.columns(5, |cols| {
                status_metric(&mut cols[0], "Model", &model_name, TEXT_PRIMARY);
                status_metric(&mut cols[1], "Firmware", &fw, TEXT_PRIMARY);
                status_metric(
                    &mut cols[2],
                    "Low Latency",
                    latency,
                    if self.state.low_latency { ACCENT_GREEN } else { TEXT_MUTED },
                );
                status_metric(
                    &mut cols[3],
                    "In-Ear Detect",
                    in_ear,
                    if self.state.in_ear_detection { ACCENT_GREEN } else { TEXT_MUTED },
                );
                status_metric(
                    &mut cols[4],
                    "EQ",
                    eq_status,
                    if self.eq_locked { TEXT_MUTED } else { ACCENT_AMBER },
                );
            });
        });
    }

    fn render_sound_tab(&mut self, ui: &mut Ui) {
        let model = self.current_model();
        let has_custom_eq = model.map(|m| m.has_custom_eq).unwrap_or(true);
        let has_spatial = model.map(|m| m.has_spatial_audio).unwrap_or(false);
        let has_codec = model.map(|m| m.has_codec).unwrap_or(false);
        let base = self.state.selected_model_base.clone();
        let show_bass = supports_bass_enhance(&base);
        let three_stage_bass = uses_three_stage_bass(&base);

        self.render_eq_card(ui, &base, has_custom_eq);

        if show_bass || has_codec || has_spatial {
            ui.add_space(12.0);
            if show_bass && (has_codec || has_spatial) {
                ui.columns(2, |cols| {
                    self.render_bass_card(&mut cols[0], three_stage_bass);
                    self.render_audio_card(&mut cols[1], has_codec, has_spatial);
                });
            } else if show_bass {
                self.render_bass_card(ui, three_stage_bass);
            } else {
                self.render_audio_card(ui, has_codec, has_spatial);
            }
        }
    }

    fn render_device_tab(&mut self, ui: &mut Ui) {
        let model = self.current_model();
        let has_in_ear = model.map(|m| m.has_in_ear).unwrap_or(true);
        let has_ear_fit = model.map(|m| m.has_ear_fit_test).unwrap_or(true);
        let has_pers_anc = model.map(|m| m.has_personalized_anc).unwrap_or(false);
        let has_dual = model.map(|m| m.has_dual_connect).unwrap_or(false);

        self.render_quick_settings_card(ui, has_in_ear, has_pers_anc);

        if has_ear_fit {
            ui.add_space(12.0);
            self.render_ear_fit_card(ui);
        }

        if has_dual {
            ui.add_space(12.0);
            self.render_dual_connect_card(ui);
        }
    }

    fn render_settings_tab(&mut self, ui: &mut Ui) {
        full_card(ui, |ui| {
            card_title(ui, "APPLICATION SETTINGS");
            ui.add_space(6.0);

            if let Some(val) = setting_row(
                ui,
                "Auto-connect",
                "Automatically connect to paired Nothing/CMF devices via Windows Bluetooth events.",
                &mut self.auto_connect,
            ) {
                if val {
                    self.trigger_scan(true);
                }
            }

            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);

            if let Some(val) = setting_row(
                ui,
                "Launch at Windows startup",
                "Starts ear (pc) hidden in the system tray when you sign in to Windows.",
                &mut self.launch_at_startup,
            ) {
                match crate::startup::set_enabled(val) {
                    Ok(()) => {
                        let status = if val { "enabled" } else { "disabled" };
                        self.state.push_log(format!("Windows startup {status}"));
                    }
                    Err(e) => {
                        self.launch_at_startup = !val;
                        self.state
                            .push_log(format!("Failed to update startup setting: {e}"));
                    }
                }
            }

            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);

            setting_row(
                ui,
                "Lock EQ controls",
                "Prevents accidental edits to equalizer presets and custom bands.",
                &mut self.eq_locked,
            );
        });

        ui.add_space(12.0);

        full_card(ui, |ui| {
            card_title(ui, "ABOUT");
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Version").size(12.0).color(TEXT_MUTED));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(env!("CARGO_PKG_VERSION"))
                            .size(12.0)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                });
            });
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Protocol").size(12.0).color(TEXT_MUTED));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new("radiance-project/ear-web")
                            .size(12.0)
                            .color(TEXT_PRIMARY),
                    );
                });
            });
            if let Ok(exe) = std::env::current_exe() {
                ui.add_space(2.0);
                ui.label(
                    RichText::new(format!("Binary: {}", exe.display()))
                        .size(11.0)
                        .color(TEXT_MUTED),
                );
            }
        });
    }

    fn render_battery_row(&self, ui: &mut Ui) {
        if let Some(stereo) = &self.state.battery_stereo {
            battery_card(ui, "HEADPHONES", Some(stereo));
        } else {
            ui.columns(3, |cols| {
                battery_card(&mut cols[0], "LEFT", self.state.battery_left.as_ref());
                battery_card(&mut cols[1], "RIGHT", self.state.battery_right.as_ref());
                battery_card(&mut cols[2], "CASE", self.state.battery_case.as_ref());
            });
        }
    }

    fn render_anc_card(
        &mut self,
        ui: &mut Ui,
        has_transparency: bool,
        has_strength: bool,
        has_mid: bool,
        has_adaptive: bool,
    ) {
        full_card(ui, |ui| {
            card_title(ui, "NOISE CONTROL");
            ui.add_space(6.0);

            let mode_count = if has_transparency { 3 } else { 2 };
            ui.columns(mode_count, |cols| {
                let mut i = 0;
                let is_on = self.state.anc_mode == AncMode::On;
                if full_pill_button(&mut cols[i], "ANC", is_on).clicked() {
                    self.state.anc_mode = AncMode::On;
                    let strength = self.state.anc_strength.clamp(1, 4);
                    self.send_cmd(cmd_set_anc(anc_strength_to_cmd_level(strength)));
                }
                i += 1;
                if has_transparency {
                    let is_tr = self.state.anc_mode == AncMode::Transparency;
                    if full_pill_button(&mut cols[i], "Transparency", is_tr).clicked() {
                        self.state.anc_mode = AncMode::Transparency;
                        self.send_cmd(cmd_set_anc(2));
                    }
                    i += 1;
                }
                let is_off = self.state.anc_mode == AncMode::Off;
                if full_pill_button(&mut cols[i], "Off", is_off).clicked() {
                    self.state.anc_mode = AncMode::Off;
                    self.send_cmd(cmd_set_anc(1));
                }
            });

            if has_strength && self.state.anc_mode == AncMode::On {
                ui.add_space(10.0);
                ui.label(RichText::new("Strength").size(12.0).color(TEXT_MUTED));
                ui.add_space(2.0);
                let mut options: Vec<(&str, u8)> = vec![("High", 1)];
                if has_mid {
                    options.push(("Mid", 2));
                }
                options.push(("Low", 3));
                if has_adaptive {
                    options.push(("Adaptive", 4));
                }
                ui.horizontal_wrapped(|ui| {
                    for (label, val) in options {
                        let active = self.state.anc_strength == val;
                        if pill_button(ui, label, active).clicked() {
                            self.state.anc_strength = val;
                            self.send_cmd(cmd_set_anc(anc_strength_to_cmd_level(val)));
                        }
                    }
                });
            }

            ui.add_space(6.0);
            let desc = match self.state.anc_mode {
                AncMode::On => "Actively cancels ambient noise around you.",
                AncMode::Transparency => "Lets outside voices and sounds pass through.",
                AncMode::Off => "Standard passive isolation with ANC disabled.",
            };
            ui.label(RichText::new(desc).size(11.5).color(TEXT_MUTED));
        });
    }

    fn render_eq_card(&mut self, ui: &mut Ui, base: &str, has_custom_eq: bool) {
        let locked = self.eq_locked;
        full_card(ui, |ui| {
            ui.horizontal(|ui| {
                card_title(ui, "EQUALIZER");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let lock_label = if locked { "🔒 Locked" } else { "🔓 Unlocked" };
                    let lock_fill = if locked { CARD_ELEVATED } else { ACCENT_RED_DIM };
                    let lock_stroke = if locked {
                        Stroke::new(1.0_f32, BORDER)
                    } else {
                        Stroke::new(1.0_f32, ACCENT_RED)
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(lock_label).size(11.0).color(if locked {
                                    TEXT_MUTED
                                } else {
                                    TEXT_PRIMARY
                                }),
                            )
                            .fill(lock_fill)
                            .stroke(lock_stroke)
                            .rounding(Rounding::same(12.0)),
                        )
                        .clicked()
                    {
                        self.eq_locked = !self.eq_locked;
                    }

                    if has_custom_eq {
                        ui.add_enabled_ui(!locked, |ui| {
                            let mut adv = self.state.advanced_eq_enabled;
                            if toggle_chip(ui, "Advanced EQ", &mut adv) {
                                self.state.advanced_eq_enabled = adv;
                                self.send_cmd(cmd_set_advanced_eq(adv));
                            }
                        });
                    }
                });
            });
            if locked {
                ui.label(
                    RichText::new("Unlock to edit EQ presets and bands.")
                        .size(11.0)
                        .color(TEXT_MUTED),
                );
            }
            ui.add_space(4.0);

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
                        let active = self.state.eq_preset == val;
                        if pill_button(ui, label, active).clicked() {
                            self.state.eq_preset = val;
                            if is_listening_mode_model(base) {
                                self.send_cmd(cmd_set_listening_mode(val));
                            } else {
                                self.send_cmd(cmd_set_eq(val));
                            }
                        }
                    }
                });

                if has_custom_eq {
                    ui.add_space(8.0);
                    // Simple curve preview
                    let (rect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width().max(120.0), 74.0),
                        Sense::hover(),
                    );
                    draw_eq_curve(ui.painter(), rect, self.state.custom_eq);

                    ui.add_space(6.0);
                    let mut changed = false;
                    let labels = ["Bass", "Mid", "Treble"];
                    for (i, label) in labels.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.allocate_ui(Vec2::new(52.0, 20.0), |ui| {
                                ui.label(RichText::new(*label).size(12.0).color(TEXT_MUTED));
                            });
                            let resp = ui.add(
                                egui::Slider::new(&mut self.state.custom_eq[i], -6.0..=6.0)
                                    .step_by(1.0)
                                    .show_value(false),
                            );
                            ui.label(
                                RichText::new(format!("{:+.0} dB", self.state.custom_eq[i]))
                                    .size(11.5)
                                    .color(TEXT_PRIMARY),
                            );
                            if resp.drag_stopped() || (resp.changed() && !resp.dragged()) {
                                changed = true;
                            }
                        });
                    }
                    if changed {
                        self.state.eq_preset = 5;
                        let eq = self.state.custom_eq;
                        // protocol::cmd_set_custom_eq expects [peak(Mid), high(Treble), low(Bass)]
                        self.send_cmd(cmd_set_custom_eq([eq[1], eq[2], eq[0]]));
                    }
                }
            });
        });
    }

    fn render_bass_card(&mut self, ui: &mut Ui, three_stage: bool) {
        let max_level: u8 = if three_stage { 3 } else { 5 };
        full_card(ui, |ui| {
            ui.horizontal(|ui| {
                card_title(ui, "ULTRA BASS");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut enabled = self.state.bass_enhance_enabled;
                    if toggle_switch(ui, &mut enabled) {
                        self.state.bass_enhance_enabled = enabled;
                        let level = self.state.bass_level.clamp(1, max_level);
                        self.state.bass_level = level;
                        let level_byte = if three_stage {
                            match level {
                                1 => 0,
                                2 => 5,
                                _ => 10,
                            }
                        } else {
                            level * 2
                        };
                        self.send_cmd(cmd_set_bass(enabled, level_byte));
                    }
                });
            });

            if self.state.bass_enhance_enabled {
                ui.add_space(6.0);
                let mut lvl = self.state.bass_level.clamp(1, max_level);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Level").size(12.0).color(TEXT_MUTED));
                    let resp = ui.add(
                        egui::Slider::new(&mut lvl, 1..=max_level).show_value(false),
                    );
                    ui.label(
                        RichText::new(format!("{lvl}/{max_level}"))
                            .size(12.0)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    if resp.changed() {
                        self.state.bass_level = lvl;
                    }
                    if resp.drag_stopped() || (resp.changed() && !resp.dragged()) {
                        let level_byte = if three_stage {
                            match lvl {
                                1 => 0,
                                2 => 5,
                                _ => 10,
                            }
                        } else {
                            lvl * 2
                        };
                        self.send_cmd(cmd_set_bass(true, level_byte));
                    }
                });
            } else {
                ui.label(
                    RichText::new("Boosts low-frequency response dynamically.")
                        .size(12.0)
                        .color(TEXT_MUTED),
                );
            }
        });
    }

    fn render_quick_settings_card(&mut self, ui: &mut Ui, has_in_ear: bool, has_pers_anc: bool) {
        full_card(ui, |ui| {
            ui.horizontal(|ui| {
                card_title(ui, "QUICK SETTINGS");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .small_button(RichText::new("Refresh").size(11.5))
                        .clicked()
                    {
                        self.refresh_all();
                    }
                });
            });
            ui.add_space(4.0);

            if has_in_ear {
                if let Some(val) = setting_row(
                    ui,
                    "In-Ear Detection",
                    "Auto pause/resume when removing earbuds",
                    &mut self.state.in_ear_detection,
                ) {
                    self.send_cmd(cmd_set_in_ear(val));
                }
            }

            if let Some(val) = setting_row(
                ui,
                "Low Latency Mode",
                "Reduced audio delay for gaming",
                &mut self.state.low_latency,
            ) {
                self.send_cmd(cmd_set_latency(val));
            }

            if has_pers_anc {
                if let Some(val) = setting_row(
                    ui,
                    "Personalized ANC",
                    "Tailors noise cancellation to your ear canal",
                    &mut self.state.personalized_anc,
                ) {
                    self.send_cmd(cmd_set_personalized_anc(val));
                }
            }

            ui.add_space(4.0);
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(RichText::new("Firmware").size(12.0).color(TEXT_MUTED));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let fw = if self.state.firmware_version.is_empty() {
                        "—"
                    } else {
                        self.state.firmware_version.as_str()
                    };
                    ui.label(RichText::new(fw).size(12.0).strong().color(TEXT_PRIMARY));
                });
            });
        });
    }

    fn render_find_card(&mut self, ui: &mut Ui, single_ring: bool) {
        let base = self.state.selected_model_base.clone();
        full_card(ui, |ui| {
            card_title(ui, "FIND MY EARBUDS");
            ui.add_space(6.0);
            if single_ring {
                let ringing = self.state.ringing_single;
                let label = if ringing { "Stop Ringing" } else { "Ring Device" };
                if full_pill_button(ui, label, ringing).clicked() {
                    if ringing {
                        self.state.ringing_single = false;
                        self.send_cmd(cmd_ring(&base, false, true));
                    } else {
                        self.pending_ring = Some(PendingRing {
                            is_left: true,
                            single_body: true,
                            label: "device",
                        });
                    }
                }
            } else {
                ui.columns(2, |cols| {
                    let r_left = self.state.ringing_left;
                    let left_label = if r_left { "Stop Left" } else { "Ring Left" };
                    if full_pill_button(&mut cols[0], left_label, r_left).clicked() {
                        if r_left {
                            self.state.ringing_left = false;
                            self.send_cmd(cmd_ring(&base, false, true));
                        } else {
                            self.pending_ring = Some(PendingRing {
                                is_left: true,
                                single_body: false,
                                label: "left earbud",
                            });
                        }
                    }

                    let r_right = self.state.ringing_right;
                    let right_label = if r_right { "Stop Right" } else { "Ring Right" };
                    if full_pill_button(&mut cols[1], right_label, r_right).clicked() {
                        if r_right {
                            self.state.ringing_right = false;
                            self.send_cmd(cmd_ring(&base, false, false));
                        } else {
                            self.pending_ring = Some(PendingRing {
                                is_left: false,
                                single_body: false,
                                label: "right earbud",
                            });
                        }
                    }
                });
            }
            ui.add_space(8.0);
            ui.label(
                RichText::new("Plays a loud chirp — remove earbuds first.")
                    .size(11.5)
                    .color(TEXT_MUTED),
            );
        });
    }

    fn render_ring_confirm_modal(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.pending_ring else {
            return;
        };

        let mut close_modal = false;
        let mut confirm = false;

        egui::Window::new("Find My Earbuds")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0_f32, 0.0_f32])
            .frame(
                Frame::none()
                    .fill(CARD_BG)
                    .stroke(Stroke::new(1.0_f32, ACCENT_RED))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(Margin::same(18.0)),
            )
            .show(ctx, |ui| {
                ui.set_max_width(360.0);
                ui.label(
                    RichText::new(format!("Ring {}?", pending.label))
                        .font(FontId::proportional(15.0))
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
                ui.add_space(14.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Start Ringing")
                                    .size(12.5)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            )
                            .fill(ACCENT_RED)
                            .stroke(Stroke::new(1.0_f32, ACCENT_RED))
                            .rounding(Rounding::same(16.0)),
                        )
                        .clicked()
                    {
                        confirm = true;
                        close_modal = true;
                    }
                    if pill_button(ui, "Cancel", false).clicked() {
                        close_modal = true;
                    }
                });
            });

        if confirm {
            let base = self.state.selected_model_base.clone();
            if pending.single_body {
                self.state.ringing_single = true;
                self.send_cmd(cmd_ring(&base, true, true));
            } else if pending.is_left {
                self.state.ringing_left = true;
                self.send_cmd(cmd_ring(&base, true, true));
            } else {
                self.state.ringing_right = true;
                self.send_cmd(cmd_ring(&base, true, false));
            }
        }
        if close_modal {
            self.pending_ring = None;
        }
    }

    fn render_audio_card(&mut self, ui: &mut Ui, has_codec: bool, has_spatial: bool) {
        full_card(ui, |ui| {
            card_title(ui, "AUDIO & SPATIAL");
            ui.add_space(4.0);

            if has_codec {
                ui.label(RichText::new("Audio Codec").size(12.0).color(TEXT_MUTED));
                ui.horizontal(|ui| {
                    for &(label, idx) in &[("AAC", 0u8), ("LHDC", 1u8), ("LDAC", 2u8)] {
                        let active = self.state.audio_codec == idx;
                        if pill_button(ui, label, active).clicked() {
                            self.state.audio_codec = idx;
                            self.send_cmd(cmd_set_codec(idx));
                        }
                    }
                });
                if has_spatial {
                    ui.add_space(6.0);
                }
            }

            if has_spatial {
                ui.label(RichText::new("Spatial Audio").size(12.0).color(TEXT_MUTED));
                let options: &[(&str, u8, bool)] = &[
                    ("Off", 0, false),
                    ("Head Tracked", 1, true),
                    ("Fixed", 1, false),
                    ("Concert", 2, false),
                    ("Theatre", 3, false),
                    ("Game", 4, false),
                ];
                ui.horizontal_wrapped(|ui| {
                    for &(label, mode, head) in options {
                        let active = self.state.spatial_mode == mode
                            && self.state.spatial_head_tracked == head;
                        if pill_button(ui, label, active).clicked() {
                            self.state.spatial_mode = mode;
                            self.state.spatial_head_tracked = head;
                            self.send_cmd(cmd_set_spatial(mode, if head { 1 } else { 0 }));
                        }
                    }
                });
            }
        });
    }

    fn render_dual_connect_card(&mut self, ui: &mut Ui) {
        full_card(ui, |ui| {
            ui.horizontal(|ui| {
                card_title(ui, "DUAL CONNECTION");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut enabled = self.state.dual_connect_enabled;
                    if toggle_switch(ui, &mut enabled) {
                        self.state.dual_connect_enabled = enabled;
                        self.send_cmd(cmd_set_dual_enable(enabled));
                    }
                });
            });

            if self.state.dual_devices.is_empty() {
                ui.label(
                    RichText::new("No paired devices reported.")
                        .size(12.0)
                        .color(TEXT_MUTED),
                );
            } else {
                ui.add_space(4.0);
                let mut action: Option<(String, bool)> = None;
                for dev in &self.state.dual_devices {
                    Frame::none()
                        .fill(CARD_ELEVATED)
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .rounding(egui::Rounding::same(6.0))
                        .inner_margin(Margin::symmetric(10.0, 6.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    let title = if dev.is_self {
                                        format!("{} (This PC)", dev.name)
                                    } else {
                                        dev.name.clone()
                                    };
                                    ui.label(
                                        RichText::new(title).size(12.5).color(TEXT_PRIMARY),
                                    );
                                    ui.label(
                                        RichText::new(&dev.mac).size(10.5).color(TEXT_MUTED),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let btn_label = if dev.is_connected {
                                        "Disconnect"
                                    } else {
                                        "Connect"
                                    };
                                    if ui.small_button(btn_label).clicked() {
                                        action = Some((dev.mac.clone(), !dev.is_connected));
                                    }
                                });
                            });
                        });
                }
                if let Some((mac, connect)) = action {
                    self.send_cmd(cmd_set_dual_connect(&mac, connect));
                }
            }
        });
    }

    fn render_ear_fit_card(&mut self, ui: &mut Ui) {
        full_card(ui, |ui| {
            ui.horizontal(|ui| {
                card_title(ui, "EAR TIP FIT TEST");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Start Test").size(12.0).color(TEXT_PRIMARY),
                            )
                            .fill(ACCENT_RED_DIM)
                            .stroke(Stroke::new(1.0_f32, ACCENT_RED)),
                        )
                        .clicked()
                    {
                        self.state.ear_fit_left = None;
                        self.state.ear_fit_right = None;
                        self.send_cmd(cmd_start_ear_fit_test());
                    }
                });
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                fit_badge(ui, "Left", self.state.ear_fit_left);
                ui.add_space(12.0);
                fit_badge(ui, "Right", self.state.ear_fit_right);
            });
        });
    }

    fn render_logs_tab(&mut self, ui: &mut Ui) {
        full_card(ui, |ui| {
            ui.horizontal(|ui| {
                card_title(ui, &format!("PROTOCOL LOG ({})", self.state.logs.len()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("Clear").clicked() {
                        self.state.logs.clear();
                    }
                });
            });
            ui.add_space(6.0);
            Frame::none()
                .fill(Color32::from_rgb(0x0E, 0x0E, 0x10))
                .stroke(Stroke::new(1.0_f32, BORDER))
                .rounding(Rounding::same(8.0))
                .inner_margin(Margin::same(10.0))
                .show(ui, |ui| {
                    ScrollArea::vertical()
                        .max_height(460.0)
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if self.state.logs.is_empty() {
                                ui.label(
                                    RichText::new("No protocol traffic yet.")
                                        .size(11.5)
                                        .monospace()
                                        .color(TEXT_MUTED),
                                );
                            } else {
                                for line in &self.state.logs {
                                    let color = if line.contains("TX") {
                                        ACCENT_AMBER
                                    } else if line.contains("RX") {
                                        ACCENT_GREEN
                                    } else if line.contains("ERR") || line.contains("Error") {
                                        ACCENT_RED
                                    } else {
                                        TEXT_MUTED
                                    };
                                    ui.label(
                                        RichText::new(line)
                                            .size(11.5)
                                            .monospace()
                                            .color(color),
                                    );
                                }
                            }
                        });
                });
        });
    }
}

impl eframe::App for EarApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.configure_style(ctx);
        self.drain_events();
        self.sync_tray(ctx);

        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if minimized && !self.exiting_to_tray {
            self.exiting_to_tray = true;
            // Hand off to the zero-OpenGL tray host and exit this UI process cleanly
            // so zero GPU/winit threads linger in the background.
            if !self.launched_from_tray {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe).arg("--minimized").spawn();
                }
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        // Top header bar
        egui::TopBottomPanel::top("header_panel")
            .frame(Frame::none())
            .show(ctx, |ui| {
                self.render_header(ui);
            });

        // Section navigation bar (only when connected)
        if matches!(self.state.status, ConnectionStatus::Connected { .. }) {
            egui::TopBottomPanel::top("tab_panel")
                .frame(Frame::none())
                .show(ctx, |ui| {
                    self.render_tab_bar(ui);
                });
        }

        // Central content area with dedicated right margin so cards never clip into the scrollbar
        egui::CentralPanel::default()
            .frame(Frame::none().fill(BG_DARK))
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        Frame::none()
                            .inner_margin(Margin {
                                left: 16.0,
                                right: 24.0,
                                top: 14.0,
                                bottom: 14.0,
                            })
                            .show(ui, |ui| {
                                if matches!(self.state.status, ConnectionStatus::Connected { .. }) {
                                    self.render_dashboard(ui);
                                } else {
                                    self.render_disconnected(ui);
                                }
                            });
                    });
            });

        self.render_ring_confirm_modal(ctx);
    }
}

fn card_frame() -> Frame {
    Frame::none()
        .fill(CARD_BG)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(egui::Rounding::same(12.0))
        .inner_margin(Margin::same(14.0))
}

fn card_title(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(FontId::proportional(11.0))
            .strong()
            .color(TEXT_MUTED),
    );
}

fn pill_button(ui: &mut Ui, label: &str, active: bool) -> egui::Response {
    let fill = if active { ACCENT_RED } else { CARD_ELEVATED };
    let stroke = if active {
        Stroke::new(1.0_f32, ACCENT_RED)
    } else {
        Stroke::new(1.0_f32, BORDER)
    };
    let text = RichText::new(label)
        .size(12.0)
        .color(TEXT_PRIMARY);
    ui.add(
        egui::Button::new(text)
            .fill(fill)
            .stroke(stroke)
            .rounding(egui::Rounding::same(16.0)),
    )
}

fn toggle_chip(ui: &mut Ui, label: &str, value: &mut bool) -> bool {
    let resp = pill_button(ui, label, *value);
    if resp.clicked() {
        *value = !*value;
        true
    } else {
        false
    }
}

fn toggle_switch(ui: &mut Ui, on: &mut bool) -> bool {
    let desired = Vec2::new(40.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let clicked = resp.clicked();
    if clicked {
        *on = !*on;
    }
    let bg = if *on { ACCENT_RED } else { Color32::from_rgb(0x32, 0x32, 0x38) };
    ui.painter().rect_filled(rect, Rounding::same(11.0), bg);
    let knob_x = if *on {
        rect.right() - 11.0
    } else {
        rect.left() + 11.0
    };
    ui.painter()
        .circle_filled(Pos2::new(knob_x, rect.center().y), 8.0, TEXT_PRIMARY);
    clicked
}

fn setting_row(ui: &mut Ui, title: &str, subtitle: &str, value: &mut bool) -> Option<bool> {
    let mut changed = None;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(title).size(13.0).color(TEXT_PRIMARY));
            ui.label(RichText::new(subtitle).size(11.0).color(TEXT_MUTED));
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if toggle_switch(ui, value) {
                changed = Some(*value);
            }
        });
    });
    changed
}

fn full_card(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    card_frame().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        add_contents(ui);
    });
}

fn full_pill_button(ui: &mut Ui, label: &str, active: bool) -> egui::Response {
    let fill = if active { ACCENT_RED } else { CARD_ELEVATED };
    let stroke = if active {
        Stroke::new(1.0_f32, ACCENT_RED)
    } else {
        Stroke::new(1.0_f32, BORDER)
    };
    let text = RichText::new(label).size(12.5).color(TEXT_PRIMARY);
    ui.add_sized(
        [ui.available_width(), 32.0],
        egui::Button::new(text)
            .fill(fill)
            .stroke(stroke)
            .rounding(Rounding::same(16.0)),
    )
}

fn status_metric(ui: &mut Ui, label: &str, value: &str, value_color: Color32) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).size(11.0).color(TEXT_MUTED));
        ui.label(RichText::new(value).size(13.0).strong().color(value_color));
    });
}

fn battery_card(ui: &mut Ui, label: &str, battery: Option<&BatteryLevel>) {
    full_card(ui, |ui| {
        ui.horizontal(|ui| {
            card_title(ui, label);
            if let Some(b) = battery {
                if b.charging {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new("⚡").size(12.0).color(ACCENT_AMBER));
                    });
                }
            }
        });

        let (pct_text, status_text, status_color, fraction, bar_color) = match battery {
            Some(b) => {
                let frac = (b.level.min(100) as f32) / 100.0;
                let (st, sc, bc) = if b.charging {
                    ("Charging", ACCENT_GREEN, ACCENT_AMBER)
                } else if b.level <= 20 {
                    ("Low battery", ACCENT_RED, ACCENT_RED)
                } else {
                    ("Ready", TEXT_MUTED, ACCENT_GREEN)
                };
                (format!("{}%", b.level), st, sc, frac, bc)
            }
            None => ("—".to_string(), "Offline", TEXT_MUTED, 0.0, BORDER),
        };

        ui.label(
            RichText::new(pct_text)
                .font(FontId::proportional(24.0))
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.label(RichText::new(status_text).size(11.0).color(status_color));
        ui.add_space(4.0);

        // Full-width progress bar
        let (bar_rect, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width().max(40.0), 6.0),
            Sense::hover(),
        );
        ui.painter()
            .rect_filled(bar_rect, Rounding::same(3.0), CARD_ELEVATED);
        if fraction > 0.0 {
            let filled = Rect::from_min_size(
                bar_rect.min,
                Vec2::new(bar_rect.width() * fraction, bar_rect.height()),
            );
            ui.painter()
                .rect_filled(filled, Rounding::same(3.0), bar_color);
        }
    });
}

fn anc_strength_to_cmd_level(strength: u8) -> u8 {
    // protocol::cmd_set_anc: 1=>Off, 2=>Transparency, 3=>Low, 4=>High, 5=>Mid, 6=>Adaptive
    match strength {
        1 => 4, // High
        2 => 5, // Mid
        3 => 3, // Low
        4 => 6, // Adaptive
        _ => 4,
    }
}

fn fit_badge(ui: &mut Ui, side: &str, result: Option<u8>) {
    let (label, color) = match result {
        Some(1) => (format!("{side}: Good seal"), ACCENT_GREEN),
        Some(2) => (format!("{side}: Adjust fit"), ACCENT_AMBER),
        Some(v) => (format!("{side}: Code {v}"), TEXT_MUTED),
        None => (format!("{side}: —"), TEXT_MUTED),
    };
    Frame::none()
        .fill(CARD_ELEVATED)
        .stroke(Stroke::new(1.0_f32, color.linear_multiply(0.5)))
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(Margin::symmetric(10.0, 5.0))
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(12.0).color(color));
        });
}

fn draw_eq_curve(painter: &Painter, rect: Rect, eq: [f32; 3]) {
    painter.rect_filled(rect, Rounding::same(8.0), Color32::from_rgb(0x11, 0x11, 0x14));
    painter.rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0_f32, BORDER));

    let mid_y = rect.center().y;
    painter.line_segment(
        [Pos2::new(rect.left() + 8.0, mid_y), Pos2::new(rect.right() - 8.0, mid_y)],
        Stroke::new(1.0_f32, Color32::from_rgb(0x2E, 0x2E, 0x34)),
    );

    let pad_x = 18.0;
    let pad_y = 12.0;
    let w = (rect.width() - pad_x * 2.0).max(1.0);
    let h = (rect.height() - pad_y * 2.0).max(1.0);

    let map_y = |db: f32| -> f32 {
        let clamped = db.clamp(-6.0, 6.0);
        mid_y - (clamped / 6.0) * (h * 0.5)
    };

    let p0 = Pos2::new(rect.left() + pad_x, map_y(eq[0]));
    let p1 = Pos2::new(rect.left() + pad_x + w * 0.5, map_y(eq[1]));
    let p2 = Pos2::new(rect.left() + pad_x + w, map_y(eq[2]));

    let segments = 24;
    let mut pts = Vec::with_capacity(segments + 1);
    for i in 0..=segments {
        let t = (i as f32) / (segments as f32);
        let omt = 1.0 - t;
        // Quadratic Bezier curve through the 3 EQ bands
        let x = omt * omt * p0.x + 2.0 * omt * t * p1.x + t * t * p2.x;
        let y = omt * omt * p0.y + 2.0 * omt * t * p1.y + t * t * p2.y;
        pts.push(Pos2::new(x, y));
    }

    for win in pts.windows(2) {
        painter.line_segment([win[0], win[1]], Stroke::new(2.2_f32, ACCENT_RED));
    }

    for p in [p0, p1, p2] {
        painter.circle_filled(p, 4.0, TEXT_PRIMARY);
        painter.circle_stroke(p, 4.0, Stroke::new(1.5_f32, ACCENT_RED));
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
