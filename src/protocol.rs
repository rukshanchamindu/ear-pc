//! Nothing / CMF Bluetooth SPP framing, CRC-16, packet decoding, and command builders.
//! Ported from `ear-web/res/js/bluetooth_socket.js`.

#[allow(dead_code)]
pub const SPP_UUID: &str = "aeac4a03-dff5-498f-843a-34487cf133eb";

const FRAME_SYNC_BYTE: u8 = 0x55;
const FRAME_HEADER_LENGTH: usize = 8;
const FRAME_CRC_FLAG_MASK: u8 = 0x20;
const FRAME_MAX_PAYLOAD: usize = 4096;

/// Modbus CRC-16 (init `0xFFFF`, reflected polynomial `0xA001`).
pub fn crc16(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &byte in data {
        crc ^= byte as u16;
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xA001;
            } else {
                crc >>= 1;
            }
        }
    }
    crc
}

/// Builds a wire frame with header `[0x55, 0x60, 0x01, cmd_lo, cmd_hi, len_lo, len_hi, op_id]`,
/// followed by `payload` and little-endian CRC-16.
pub fn build_frame(command: u16, op_id: u8, payload: &[u8]) -> Vec<u8> {
    let cmd_bytes = command.to_le_bytes();
    let len_bytes = (payload.len() as u16).to_le_bytes();
    let mut frame = Vec::with_capacity(FRAME_HEADER_LENGTH + payload.len() + 2);
    frame.extend_from_slice(&[
        FRAME_SYNC_BYTE,
        0x60,
        0x01,
        cmd_bytes[0],
        cmd_bytes[1],
        len_bytes[0],
        len_bytes[1],
        op_id,
    ]);
    frame.extend_from_slice(payload);
    let crc = crc16(&frame);
    let crc_bytes = crc.to_le_bytes();
    frame.extend_from_slice(&crc_bytes);
    frame
}

/// Only `0xF0xx` commands are plain request/ack set commands (`0xFCxx` is debug/file transfer).
pub fn is_set_command(command: u16) -> bool {
    (command & 0xFF00) == 0xF000
}

/// A response has bit 15 clear (a push does not): e.g. `0xF041` is acked by `0x7041`,
/// `0xC007` by `0x4007`.
pub fn is_ack_for(received: u16, requested: u16) -> bool {
    (received & 0x8000) == 0 && (received & 0x7FFF) == (requested & 0x7FFF)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub command: u16,
    pub op_id: u8,
    pub payload: Vec<u8>,
    pub raw: Vec<u8>,
}

/// Reassembles SPP byte chunks into validated protocol frames.
#[derive(Debug, Default)]
pub struct FrameReassembler {
    buffer: Vec<u8>,
}

impl FrameReassembler {
    pub fn new() -> Self {
        Self { buffer: Vec::new() }
    }

    pub fn push(&mut self, chunk: &[u8]) -> Vec<Frame> {
        let mut frames = Vec::new();
        if chunk.is_empty() {
            return frames;
        }
        self.buffer.extend_from_slice(chunk);

        let mut offset = 0usize;
        while offset < self.buffer.len() {
            if self.buffer[offset] != FRAME_SYNC_BYTE {
                offset += 1;
                continue;
            }
            if self.buffer.len() - offset < FRAME_HEADER_LENGTH {
                break;
            }
            let payload_len =
                (self.buffer[offset + 5] as usize) | ((self.buffer[offset + 6] as usize) << 8);
            if payload_len > FRAME_MAX_PAYLOAD {
                offset += 1;
                continue;
            }
            let crc_len = if (self.buffer[offset + 1] & FRAME_CRC_FLAG_MASK) != 0 {
                2
            } else {
                0
            };
            let total = FRAME_HEADER_LENGTH + payload_len + crc_len;
            if self.buffer.len() - offset < total {
                break;
            }

            let raw = self.buffer[offset..offset + total].to_vec();
            if crc_len == 2 {
                let end = total - 2;
                let expected = crc16(&raw[..end]);
                let actual = u16::from_le_bytes([raw[end], raw[end + 1]]);
                if expected != actual {
                    offset += 1;
                    continue;
                }
            }

            let command = u16::from_le_bytes([raw[3], raw[4]]);
            let op_id = raw[7];
            let payload = raw[FRAME_HEADER_LENGTH..FRAME_HEADER_LENGTH + payload_len].to_vec();
            frames.push(Frame {
                command,
                op_id,
                payload,
                raw,
            });
            offset += total;
        }

        if offset > 0 {
            self.buffer.drain(0..offset);
        }
        frames
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatteryEntry {
    pub id: u8,
    pub level: u8,
    pub charging: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AncMode {
    Off,
    Transparency,
    On,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DualDeviceInfo {
    pub mac: String,
    pub name: String,
    pub is_self: bool,
    pub is_connected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DecodedPacket {
    Battery(Vec<BatteryEntry>),
    Anc {
        mode: Option<AncMode>,
        strength: Option<u8>,
    },
    Eq(u8),
    ListeningMode(u8),
    CustomEq([f32; 3]),
    AdvancedEqStatus(bool),
    EnhancedBass {
        enabled: bool,
        raw_level: u8,
    },
    Firmware(String),
    InEar(bool),
    Latency(bool),
    PersonalizedAnc(bool),
    FindState(Vec<(u8, bool)>),
    EarFitResult {
        left: u8,
        right: u8,
    },
    DualEnable(bool),
    DualList(Vec<DualDeviceInfo>),
    DualEvent {
        mac: String,
        connected: bool,
    },
    AudioCodec(u8),
    SpatialAudio {
        mode: u8,
        head: u8,
    },
    Unhandled {
        command: u16,
        payload: Vec<u8>,
    },
}

fn format_mac(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{:02X}", b))
        .collect::<Vec<_>>()
        .join("-")
}

fn parse_mac(mac: &str) -> Vec<u8> {
    mac.split(|c| c == '-' || c == ':')
        .filter_map(|part| u8::from_str_radix(part, 16).ok())
        .collect()
}

fn float_from_eq_bytes(bytes: &[u8]) -> f32 {
    if bytes.len() < 4 {
        return 0.0;
    }
    let mut b = [bytes[3], bytes[2], bytes[1], bytes[0]];
    if b[0] == 0 && b[1] == 0 && b[2] == 0 && (b[3] & 0x80) != 0 {
        b[3] &= 0x7F;
        -f32::from_be_bytes(b)
    } else {
        f32::from_be_bytes(b)
    }
}

fn float_to_reversed_bytes(value: f32) -> [u8; 4] {
    let b = value.to_be_bytes();
    [b[3], b[2], b[1], b[0]]
}

pub fn decode_frame(frame: &Frame) -> DecodedPacket {
    let p = &frame.payload;
    match frame.command | 0x8000 {
        0xC002 => {
            let mut entries = Vec::new();
            if !p.is_empty() && p.len() == 1 + 2 * (p[0] as usize) {
                let mut i = 1;
                while i + 1 < p.len() {
                    entries.push((p[i], p[i + 1] == 1));
                    i += 2;
                }
            }
            DecodedPacket::FindState(entries)
        }
        0xC007 | 0xE001 => {
            let mut entries = Vec::new();
            if !p.is_empty() {
                let count = p[0] as usize;
                for i in 0..count {
                    let idx = 1 + i * 2;
                    if idx + 1 >= p.len() {
                        break;
                    }
                    let id = p[idx];
                    let val = p[idx + 1];
                    entries.push(BatteryEntry {
                        id,
                        level: val & 0x7F,
                        charging: (val & 0x80) != 0,
                    });
                }
            }
            DecodedPacket::Battery(entries)
        }
        0xC00E => {
            let enabled = p.get(2).copied().unwrap_or(0) == 1;
            DecodedPacket::InEar(enabled)
        }
        0xC01E | 0xE003 => {
            let mut mode = None;
            let mut strength = None;
            let mut i = 0;
            while i + 1 < p.len() {
                let entry_type = p[i];
                let value = p[i + 1];
                if entry_type == 0x01 {
                    if (1..=4).contains(&value) {
                        mode = Some(AncMode::On);
                        strength = Some(value);
                    } else if value == 0 || value == 5 {
                        mode = Some(AncMode::Off);
                    } else if value == 7 || value == 0xFE {
                        mode = Some(AncMode::Transparency);
                    }
                } else if entry_type == 0x02 && (1..=4).contains(&value) {
                    strength = Some(value);
                }
                i += 3;
            }
            DecodedPacket::Anc { mode, strength }
        }
        0xC01F => DecodedPacket::Eq(p.first().copied().unwrap_or(0)),
        0xC050 => DecodedPacket::ListeningMode(p.first().copied().unwrap_or(0)),
        0xC020 => DecodedPacket::PersonalizedAnc(p.first().copied().unwrap_or(0) == 1),
        0xC027 => DecodedPacket::DualEnable(p.first().copied().unwrap_or(0) == 1),
        0xC028 => {
            let mut devices = Vec::new();
            if p.len() >= 3 {
                let count = p[2] as usize;
                let mut offset = 3usize;
                for _ in 0..count {
                    if offset + 8 > p.len() {
                        break;
                    }
                    let flags = p[offset];
                    let is_self = (flags & 0xF0) != 0;
                    let is_connected = (flags & 0x0F) != 0;
                    let mac = format_mac(&p[offset + 1..offset + 7]);
                    let name_len = (p[offset + 7] & 0x7F) as usize;
                    let name_end = (offset + 8 + name_len).min(p.len());
                    let name = String::from_utf8_lossy(&p[offset + 8..name_end]).into_owned();
                    devices.push(DualDeviceInfo {
                        mac,
                        name,
                        is_self,
                        is_connected,
                    });
                    offset += 8 + name_len;
                }
            }
            DecodedPacket::DualList(devices)
        }
        0xC029 => {
            let mut index = p.first().copied().unwrap_or(0);
            if index >= 3 {
                index = 0;
            }
            DecodedPacket::AudioCodec(index)
        }
        0xC041 => DecodedPacket::Latency(p.first().copied().unwrap_or(0) == 1),
        0xC042 => {
            let fw = String::from_utf8_lossy(p).into_owned();
            DecodedPacket::Firmware(fw)
        }
        0xC044 => {
            if p.len() >= 6 + 2 * 13 + 4 {
                let peak = float_from_eq_bytes(&p[6..10]);
                let high = float_from_eq_bytes(&p[19..23]);
                let low = float_from_eq_bytes(&p[32..36]);
                // JS order: [level[2], level[0], level[1]] => [low, peak, high]
                DecodedPacket::CustomEq([low, peak, high])
            } else {
                DecodedPacket::Unhandled {
                    command: frame.command,
                    payload: p.clone(),
                }
            }
        }
        0xC04C => DecodedPacket::AdvancedEqStatus(p.first().copied().unwrap_or(0) == 1),
        0xC04E => DecodedPacket::EnhancedBass {
            enabled: p.first().copied().unwrap_or(0) == 1,
            raw_level: p.get(1).copied().unwrap_or(0),
        },
        0xC04F => DecodedPacket::SpatialAudio {
            mode: p.first().copied().unwrap_or(0),
            head: p.get(1).copied().unwrap_or(0),
        },
        0xE00D => DecodedPacket::EarFitResult {
            left: p.first().copied().unwrap_or(0),
            right: p.get(1).copied().unwrap_or(0),
        },
        0xE00E => {
            if p.len() >= 8 {
                DecodedPacket::DualEvent {
                    connected: p[0] == 1,
                    mac: format_mac(&p[1..7]),
                }
            } else {
                DecodedPacket::Unhandled {
                    command: frame.command,
                    payload: p.clone(),
                }
            }
        }
        _ => DecodedPacket::Unhandled {
            command: frame.command,
            payload: p.clone(),
        },
    }
}

// ---------------------------------------------------------------------------
// Command builders (each returns `(command_id, payload)`)
// ---------------------------------------------------------------------------

pub fn cmd_read_battery() -> (u16, Vec<u8>) {
    (49159, Vec::new())
}

pub fn cmd_read_anc() -> (u16, Vec<u8>) {
    (49182, Vec::new())
}

pub fn cmd_set_anc(level: u8) -> (u16, Vec<u8>) {
    let val = match level {
        1 => 0x05,
        2 => 0x07,
        3 => 0x03,
        4 => 0x01,
        5 => 0x02,
        6 => 0x04,
        _ => 0x01,
    };
    (61455, vec![0x01, val, 0x00])
}

pub fn cmd_read_eq() -> (u16, Vec<u8>) {
    (49183, Vec::new())
}

pub fn cmd_set_eq(level: u8) -> (u16, Vec<u8>) {
    (61456, vec![level, 0x00])
}

pub fn cmd_read_listening_mode() -> (u16, Vec<u8>) {
    (49232, Vec::new())
}

pub fn cmd_set_listening_mode(level: u8) -> (u16, Vec<u8>) {
    (61469, vec![level, 0x00])
}

pub fn cmd_read_custom_eq() -> (u16, Vec<u8>) {
    (49220, Vec::new())
}

/// Builds a 3-band custom EQ set command from `[peak, high, low]` gains.
pub fn cmd_set_custom_eq(levels: [f32; 3]) -> (u16, Vec<u8>) {
    // Default filter parameters matching ear-web's 3-band custom EQ layout.
    let bands: [(u8, f32, f32, f32); 3] = [
        (1, levels[0], 575.0, 1.0),  // PEAK
        (2, levels[1], 1800.0, 0.7), // HIGH_SHELF
        (0, levels[2], 250.0, 0.7),  // LOW_SHELF
    ];
    let max_gain = bands.iter().fold(0.0f32, |acc, b| acc.max(b.1));
    let total_gain = -max_gain;

    let mut payload = Vec::with_capacity(1 + 4 + bands.len() * 16);
    payload.push(bands.len() as u8);
    payload.extend_from_slice(&float_to_reversed_bytes(total_gain));
    for (filter_type, gain, freq, q) in bands {
        payload.push(filter_type);
        payload.extend_from_slice(&float_to_reversed_bytes(gain));
        payload.extend_from_slice(&float_to_reversed_bytes(freq));
        payload.extend_from_slice(&float_to_reversed_bytes(q));
    }
    for _ in 0..bands.len() {
        payload.extend_from_slice(&[0x00, 0x00, 0x00]);
    }
    (61505, payload)
}

pub fn cmd_read_advanced_eq() -> (u16, Vec<u8>) {
    (49228, Vec::new())
}

pub fn cmd_set_advanced_eq(enabled: bool) -> (u16, Vec<u8>) {
    (61519, vec![u8::from(enabled), 0x00])
}

pub fn cmd_read_bass() -> (u16, Vec<u8>) {
    (49230, Vec::new())
}

pub fn cmd_set_bass(enabled: bool, level_byte: u8) -> (u16, Vec<u8>) {
    (61521, vec![u8::from(enabled), level_byte])
}

pub fn cmd_read_firmware() -> (u16, Vec<u8>) {
    (49218, Vec::new())
}

pub fn cmd_read_in_ear() -> (u16, Vec<u8>) {
    (49166, Vec::new())
}

pub fn cmd_set_in_ear(enabled: bool) -> (u16, Vec<u8>) {
    (61444, vec![0x01, 0x01, u8::from(enabled)])
}

pub fn cmd_read_latency() -> (u16, Vec<u8>) {
    (49217, Vec::new())
}

pub fn cmd_set_latency(enabled: bool) -> (u16, Vec<u8>) {
    (61504, vec![if enabled { 0x01 } else { 0x02 }, 0x00])
}

pub fn cmd_read_personalized_anc() -> (u16, Vec<u8>) {
    (49184, Vec::new())
}

pub fn cmd_set_personalized_anc(enabled: bool) -> (u16, Vec<u8>) {
    (61457, vec![u8::from(enabled)])
}

pub fn cmd_ring(model_base: &str, is_ring: bool, is_left: bool) -> (u16, Vec<u8>) {
    let ring = u8::from(is_ring);
    let payload = if model_base == "B181" {
        vec![ring]
    } else if matches!(model_base, "B170" | "B164" | "B175" | "B186" | "B192") {
        vec![0x06, ring]
    } else {
        vec![if is_left { 0x02 } else { 0x03 }, ring]
    };
    (61442, payload)
}

pub fn cmd_start_ear_fit_test() -> (u16, Vec<u8>) {
    (61460, vec![0x01])
}

pub fn cmd_set_utc_time(epoch_secs: u32) -> (u16, Vec<u8>) {
    (61450, epoch_secs.to_be_bytes().to_vec())
}

pub fn cmd_read_dual_enable() -> (u16, Vec<u8>) {
    (49191, Vec::new())
}

pub fn cmd_set_dual_enable(enabled: bool) -> (u16, Vec<u8>) {
    (61466, vec![u8::from(enabled)])
}

pub fn cmd_read_dual_list(offset: u8) -> (u16, Vec<u8>) {
    (49192, vec![offset])
}

pub fn cmd_set_dual_connect(mac: &str, connect: bool) -> (u16, Vec<u8>) {
    let mut payload = Vec::with_capacity(7);
    payload.push(u8::from(connect));
    payload.extend_from_slice(&parse_mac(mac));
    (61467, payload)
}

pub fn cmd_read_codec() -> (u16, Vec<u8>) {
    (49193, Vec::new())
}

pub fn cmd_set_codec(index: u8) -> (u16, Vec<u8>) {
    (61468, vec![index])
}

pub fn cmd_read_spatial() -> (u16, Vec<u8>) {
    (49231, Vec::new())
}

pub fn cmd_set_spatial(mode: u8, head: u8) -> (u16, Vec<u8>) {
    (61522, vec![mode, head])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crc16_known_vector() {
        assert_eq!(SPP_UUID.len(), 36);
        // Standard Modbus CRC-16 check value for ASCII "123456789" is 0x4B37.
        assert_eq!(crc16(b"123456789"), 0x4B37);
    }

    #[test]
    fn test_build_and_reassemble_single_and_split() {
        let f1 = build_frame(49159, 1, &[]);
        let f2 = build_frame(61455, 2, &[0x01, 0x05, 0x00]);

        let mut reassembler = FrameReassembler::new();
        // Push first frame split across two chunks.
        assert!(reassembler.push(&f1[..4]).is_empty());
        let out = reassembler.push(&f1[4..]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].command, 49159);
        assert_eq!(out[0].op_id, 1);
        assert!(out[0].payload.is_empty());

        // Push noise + both frames concatenated in one chunk.
        let mut combined = vec![0x00, 0xFF, 0x12];
        combined.extend_from_slice(&f1);
        combined.extend_from_slice(&f2);
        let out = reassembler.push(&combined);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].command, 49159);
        assert_eq!(out[1].command, 61455);
        assert_eq!(out[1].payload, vec![0x01, 0x05, 0x00]);
    }

    #[test]
    fn test_reassembler_drops_corrupt_crc_and_resyncs() {
        let mut bad = build_frame(49159, 1, &[]);
        let last = bad.len() - 1;
        bad[last] ^= 0xFF;
        let good = build_frame(49218, 2, b"1.0.1");

        let mut stream = bad;
        stream.extend_from_slice(&good);

        let mut reassembler = FrameReassembler::new();
        let out = reassembler.push(&stream);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].command, 49218);
        assert_eq!(out[0].payload, b"1.0.1");
    }

    #[test]
    fn test_ack_and_set_command_helpers() {
        assert!(is_set_command(0xF00F));
        assert!(!is_set_command(0xC007));
        assert!(!is_set_command(0xFC01));

        assert!(is_ack_for(0x7041, 0xF041));
        assert!(is_ack_for(0x4007, 0xC007));
        assert!(!is_ack_for(0xF041, 0xF041));
        assert!(!is_ack_for(0x7042, 0xF041));
    }

    #[test]
    fn test_decode_battery_anc_firmware() {
        let bat_frame = Frame {
            command: 0x4007,
            op_id: 1,
            payload: vec![2, 0x02, 0x80 | 85, 0x03, 90],
            raw: vec![],
        };
        assert_eq!(
            decode_frame(&bat_frame),
            DecodedPacket::Battery(vec![
                BatteryEntry {
                    id: 0x02,
                    level: 85,
                    charging: true
                },
                BatteryEntry {
                    id: 0x03,
                    level: 90,
                    charging: false
                },
            ])
        );

        let anc_frame = Frame {
            command: 0xE003,
            op_id: 0,
            payload: vec![0x01, 0x02, 0x00],
            raw: vec![],
        };
        assert_eq!(
            decode_frame(&anc_frame),
            DecodedPacket::Anc {
                mode: Some(AncMode::On),
                strength: Some(2),
            }
        );

        let fw_frame = Frame {
            command: 0x4042,
            op_id: 3,
            payload: b"1.2.3.4".to_vec(),
            raw: vec![],
        };
        assert_eq!(
            decode_frame(&fw_frame),
            DecodedPacket::Firmware("1.2.3.4".to_string())
        );
    }

    #[test]
    fn test_decode_dual_list_and_event() {
        let mut payload = vec![0, 0, 1, 0x11, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF, 2];
        payload.extend_from_slice(b"PC");
        let list_frame = Frame {
            command: 0x4028,
            op_id: 4,
            payload,
            raw: vec![],
        };
        assert_eq!(
            decode_frame(&list_frame),
            DecodedPacket::DualList(vec![DualDeviceInfo {
                mac: "AA-BB-CC-DD-EE-FF".to_string(),
                name: "PC".to_string(),
                is_self: true,
                is_connected: true,
            }])
        );

        let event_frame = Frame {
            command: 0xE00E,
            op_id: 0,
            payload: vec![1, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x00],
            raw: vec![],
        };
        assert_eq!(
            decode_frame(&event_frame),
            DecodedPacket::DualEvent {
                mac: "11-22-33-44-55-66".to_string(),
                connected: true,
            }
        );
    }

    #[test]
    fn test_decode_custom_eq_and_unhandled() {
        let mut payload = vec![0u8; 36];
        payload[6..10].copy_from_slice(&float_to_reversed_bytes(1.5)); // peak
        payload[19..23].copy_from_slice(&float_to_reversed_bytes(-2.0)); // high
        payload[32..36].copy_from_slice(&float_to_reversed_bytes(3.0)); // low
        let eq_frame = Frame {
            command: 0x4044,
            op_id: 5,
            payload,
            raw: vec![],
        };
        assert_eq!(
            decode_frame(&eq_frame),
            DecodedPacket::CustomEq([3.0, 1.5, -2.0])
        );

        let unknown = Frame {
            command: 0x4FFF,
            op_id: 0,
            payload: vec![0xDE, 0xAD],
            raw: vec![],
        };
        assert_eq!(
            decode_frame(&unknown),
            DecodedPacket::Unhandled {
                command: 0x4FFF,
                payload: vec![0xDE, 0xAD],
            }
        );
    }
}
