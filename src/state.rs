use crate::models::uses_three_stage_bass;
use crate::protocol::{AncMode, DecodedPacket, DualDeviceInfo};

const MAX_LOG_ENTRIES: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectionStatus {
    Disconnected,
    Connecting,
    Connected { device_name: String },
    Error(String),
}

impl Default for ConnectionStatus {
    fn default() -> Self {
        Self::Disconnected
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredDevice {
    pub id: String,
    pub name: String,
    pub model_base: Option<String>,
    pub is_connected: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatteryLevel {
    pub level: u8,
    pub charging: bool,
}

#[derive(Debug, Clone)]
pub struct DeviceState {
    pub status: ConnectionStatus,
    pub selected_model_base: String,
    pub firmware_version: String,
    pub battery_left: Option<BatteryLevel>,
    pub battery_right: Option<BatteryLevel>,
    pub battery_case: Option<BatteryLevel>,
    pub battery_stereo: Option<BatteryLevel>,
    pub anc_mode: AncMode,
    /// 1 = High, 2 = Mid, 3 = Low, 4 = Adaptive
    pub anc_strength: u8,
    pub eq_preset: u8,
    pub custom_eq: [f32; 3],
    pub advanced_eq_enabled: bool,
    pub bass_enhance_enabled: bool,
    pub bass_level: u8,
    pub in_ear_detection: bool,
    pub low_latency: bool,
    pub personalized_anc: bool,
    pub ringing_left: bool,
    pub ringing_right: bool,
    pub ringing_single: bool,
    pub ear_fit_left: Option<u8>,
    pub ear_fit_right: Option<u8>,
    pub dual_connect_enabled: bool,
    pub dual_devices: Vec<DualDeviceInfo>,
    pub audio_codec: u8,
    pub spatial_mode: u8,
    pub spatial_head_tracked: bool,
    pub logs: Vec<String>,
}

impl Default for DeviceState {
    fn default() -> Self {
        Self {
            status: ConnectionStatus::Disconnected,
            selected_model_base: "B171".to_string(),
            firmware_version: String::new(),
            battery_left: None,
            battery_right: None,
            battery_case: None,
            battery_stereo: None,
            anc_mode: AncMode::Off,
            anc_strength: 1,
            eq_preset: 0,
            custom_eq: [0.0, 0.0, 0.0],
            advanced_eq_enabled: false,
            bass_enhance_enabled: false,
            bass_level: 0,
            in_ear_detection: false,
            low_latency: false,
            personalized_anc: false,
            ringing_left: false,
            ringing_right: false,
            ringing_single: false,
            ear_fit_left: None,
            ear_fit_right: None,
            dual_connect_enabled: false,
            dual_devices: Vec::new(),
            audio_codec: 0,
            spatial_mode: 0,
            spatial_head_tracked: false,
            logs: Vec::new(),
        }
    }
}

impl DeviceState {
    pub fn push_log(&mut self, msg: String) {
        if self.logs.len() >= MAX_LOG_ENTRIES {
            let overflow = self.logs.len() + 1 - MAX_LOG_ENTRIES;
            self.logs.drain(0..overflow);
        }
        self.logs.push(msg);
    }

    pub fn apply_packet(&mut self, pkt: DecodedPacket) {
        match pkt {
            DecodedPacket::Battery(entries) => {
                for entry in entries {
                    let level = BatteryLevel {
                        level: entry.level,
                        charging: entry.charging,
                    };
                    match entry.id {
                        0x02 => self.battery_left = Some(level),
                        0x03 => self.battery_right = Some(level),
                        0x04 => self.battery_case = Some(level),
                        0x06 => self.battery_stereo = Some(level),
                        _ => {}
                    }
                }
            }
            DecodedPacket::Anc { mode, strength } => {
                if let Some(m) = mode {
                    self.anc_mode = m;
                }
                if let Some(s) = strength {
                    if (1..=4).contains(&s) {
                        self.anc_strength = s;
                    }
                }
            }
            DecodedPacket::Eq(preset) | DecodedPacket::ListeningMode(preset) => {
                self.eq_preset = preset;
            }
            DecodedPacket::CustomEq(levels) => {
                self.custom_eq = levels;
            }
            DecodedPacket::AdvancedEqStatus(enabled) => {
                self.advanced_eq_enabled = enabled;
            }
            DecodedPacket::EnhancedBass { enabled, raw_level } => {
                self.bass_enhance_enabled = enabled;
                self.bass_level = if uses_three_stage_bass(&self.selected_model_base) {
                    match raw_level {
                        5 => 1,
                        10 => 2,
                        _ => 0,
                    }
                } else {
                    raw_level / 2
                };
            }
            DecodedPacket::Firmware(fw) => {
                self.firmware_version = fw;
            }
            DecodedPacket::InEar(enabled) => {
                self.in_ear_detection = enabled;
            }
            DecodedPacket::Latency(enabled) => {
                self.low_latency = enabled;
            }
            DecodedPacket::PersonalizedAnc(enabled) => {
                self.personalized_anc = enabled;
            }
            DecodedPacket::FindState(entries) => {
                for (pos, ringing) in entries {
                    match pos {
                        2 => self.ringing_left = ringing,
                        3 => self.ringing_right = ringing,
                        6 => self.ringing_single = ringing,
                        _ => {}
                    }
                }
            }
            DecodedPacket::EarFitResult { left, right } => {
                self.ear_fit_left = Some(left);
                self.ear_fit_right = Some(right);
            }
            DecodedPacket::DualEnable(enabled) => {
                self.dual_connect_enabled = enabled;
            }
            DecodedPacket::DualList(devices) => {
                self.dual_devices = devices;
            }
            DecodedPacket::DualEvent { mac, connected } => {
                if let Some(dev) = self
                    .dual_devices
                    .iter_mut()
                    .find(|d| d.mac.eq_ignore_ascii_case(&mac))
                {
                    dev.is_connected = connected;
                }
            }
            DecodedPacket::AudioCodec(codec) => {
                self.audio_codec = codec;
            }
            DecodedPacket::SpatialAudio { mode, head } => {
                self.spatial_mode = mode;
                self.spatial_head_tracked = head != 0;
            }
            DecodedPacket::Unhandled { command, payload } => {
                let hex = payload
                    .iter()
                    .take(32)
                    .map(|b| format!("{b:02X}"))
                    .collect::<Vec<_>>()
                    .join(" ");
                let suffix = if payload.len() > 32 { " ..." } else { "" };
                self.push_log(format!(
                    "Unhandled cmd 0x{command:04X} ({} bytes): {hex}{suffix}",
                    payload.len()
                ));
            }
        }
    }
}
