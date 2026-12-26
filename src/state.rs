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
                // Mirror ear-web's readBattery: any part omitted from the packet
                // (e.g. closed charging case or offline bud) is now disconnected.
                self.battery_left = None;
                self.battery_right = None;
                self.battery_case = None;
                self.battery_stereo = None;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::BatteryEntry;

    #[test]
    fn test_battery_clears_stale_case_and_offline_bud() {
        let mut s = DeviceState::default();
        // Open case with both buds and case present
        s.apply_packet(DecodedPacket::Battery(vec![
            BatteryEntry { id: 0x02, level: 95, charging: false },
            BatteryEntry { id: 0x03, level: 90, charging: true },
            BatteryEntry { id: 0x04, level: 80, charging: false },
        ]));
        assert_eq!(s.battery_left.as_ref().map(|b| b.level), Some(95));
        assert_eq!(s.battery_right.as_ref().map(|b| (b.level, b.charging)), Some((90, true)));
        assert_eq!(s.battery_case.as_ref().map(|b| b.level), Some(80));

        // Close case: firmware omits 0x04 (and right bud goes offline)
        s.apply_packet(DecodedPacket::Battery(vec![
            BatteryEntry { id: 0x02, level: 94, charging: false },
        ]));
        assert_eq!(s.battery_left.as_ref().map(|b| (b.level, b.charging)), Some((94, false)));
        assert!(s.battery_right.is_none());
        assert!(s.battery_case.is_none());
        assert!(s.battery_stereo.is_none());
    }

    #[test]
    fn test_battery_stereo_and_empty_packet_clear_previous_slots() {
        let mut s = DeviceState::default();
        s.apply_packet(DecodedPacket::Battery(vec![
            BatteryEntry { id: 0x02, level: 70, charging: false },
            BatteryEntry { id: 0x04, level: 50, charging: true },
        ]));
        s.apply_packet(DecodedPacket::Battery(vec![
            BatteryEntry { id: 0x06, level: 85, charging: false },
        ]));
        assert!(s.battery_left.is_none());
        assert!(s.battery_right.is_none());
        assert!(s.battery_case.is_none());
        assert_eq!(s.battery_stereo.as_ref().map(|b| b.level), Some(85));

        s.apply_packet(DecodedPacket::Battery(vec![]));
        assert!(s.battery_stereo.is_none());
    }

    #[test]
    fn test_anc_ignores_out_of_range_strength() {
        let mut s = DeviceState::default();
        s.apply_packet(DecodedPacket::Anc {
            mode: Some(AncMode::On),
            strength: Some(2),
        });
        assert_eq!(s.anc_mode, AncMode::On);
        assert_eq!(s.anc_strength, 2);

        s.apply_packet(DecodedPacket::Anc {
            mode: None,
            strength: Some(0),
        });
        assert_eq!(s.anc_strength, 2);

        s.apply_packet(DecodedPacket::Anc {
            mode: Some(AncMode::Transparency),
            strength: Some(99),
        });
        assert_eq!(s.anc_mode, AncMode::Transparency);
        assert_eq!(s.anc_strength, 2);
    }

    #[test]
    fn test_unhandled_packet_logs_hex_and_caps_at_200() {
        let mut s = DeviceState::default();
        s.apply_packet(DecodedPacket::Unhandled {
            command: 0xE002,
            payload: vec![0x03, 0x02, 0x82, 0x03, 0x01, 0x04, 0x01],
        });
        assert_eq!(s.logs.len(), 1);
        assert!(s.logs[0].contains("0xE002"));
        assert!(s.logs[0].contains("03 02 82 03 01 04 01"));

        for i in 0..250 {
            s.push_log(format!("entry {i}"));
        }
        assert_eq!(s.logs.len(), 200);
        assert_eq!(s.logs.last().map(String::as_str), Some("entry 249"));
    }
}
