use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::{unbounded, Receiver, Sender};

use crate::models::{find_model, guess_model_from_name};
use crate::protocol::{
    build_frame, cmd_read_advanced_eq, cmd_read_anc, cmd_read_battery, cmd_read_codec,
    cmd_read_custom_eq, cmd_read_dual_enable, cmd_read_dual_list, cmd_read_eq, cmd_read_firmware,
    cmd_read_in_ear, cmd_read_latency, cmd_read_listening_mode, cmd_read_personalized_anc,
    cmd_read_spatial, cmd_set_utc_time, decode_frame, is_ack_for, is_set_command, DecodedPacket,
    Frame,
};
use crate::state::{ConnectionStatus, DiscoveredDevice};

const SET_ACK_TIMEOUT: Duration = Duration::from_secs(2);
const WATCHER_DEBOUNCE: Duration = Duration::from_millis(300);
const STATUS_CHANGE_DEBOUNCE: Duration = Duration::from_millis(100);

#[derive(Debug, Clone)]
pub enum BtCommand {
    Scan,
    Connect {
        device_id: String,
        device_name: String,
        model_base: String,
    },
    Disconnect,
    SendRaw {
        command: u16,
        payload: Vec<u8>,
    },
}

#[derive(Debug, Clone)]
pub enum BtEvent {
    Status(ConnectionStatus),
    Devices(Vec<DiscoveredDevice>),
    Packet(DecodedPacket),
    Log(String),
}

pub struct BtHandle {
    pub tx: Sender<BtCommand>,
    pub rx: Receiver<BtEvent>,
    egui_ctx: Arc<Mutex<Option<eframe::egui::Context>>>,
}

impl BtHandle {
    /// Registers the `egui::Context` so incoming Bluetooth events wake the UI
    /// without needing any polling `request_repaint_after` timers.
    pub fn set_egui_ctx(&self, ctx: eframe::egui::Context) {
        if let Ok(mut guard) = self.egui_ctx.lock() {
            *guard = Some(ctx);
        }
    }
}

pub fn spawn_bt_worker() -> BtHandle {
    let (cmd_tx, cmd_rx) = unbounded::<BtCommand>();
    let (raw_tx, raw_rx) = unbounded::<BtEvent>();
    let (evt_tx, evt_rx) = unbounded::<BtEvent>();
    let egui_ctx: Arc<Mutex<Option<eframe::egui::Context>>> = Arc::new(Mutex::new(None));
    let relay_ctx = egui_ctx.clone();

    // Blocking relay wakes egui only when a real state-changing Bluetooth event arrives.
    thread::Builder::new()
        .name("ear-bt-relay".to_string())
        .spawn(move || {
            while let Ok(evt) = raw_rx.recv() {
                let should_wake = !matches!(evt, BtEvent::Log(_));
                if evt_tx.send(evt).is_err() {
                    break;
                }
                if should_wake {
                    if let Ok(guard) = relay_ctx.lock() {
                        if let Some(ctx) = guard.as_ref() {
                            ctx.request_repaint();
                        }
                    }
                }
            }
        })
        .expect("failed to spawn Bluetooth event relay thread");

    thread::Builder::new()
        .name("ear-bt-worker".to_string())
        .spawn(move || worker_loop(cmd_rx, raw_tx))
        .expect("failed to spawn Bluetooth worker thread");

    BtHandle {
        tx: cmd_tx,
        rx: evt_rx,
        egui_ctx,
    }
}

enum ReaderMsg {
    Frame(Frame),
    Closed(Option<String>),
}

#[cfg(windows)]
enum WatcherMsg {
    DevicesChanged,
    ConnectionChanged { name: String },
}

enum ActiveTransport {
    None,
    #[cfg(windows)]
    Rfcomm {
        writer: windows::Storage::Streams::DataWriter,
        socket: windows::Networking::Sockets::StreamSocket,
        reader_rx: Receiver<ReaderMsg>,
        op_id: u8,
        inflight_set: Option<(u16, u8, Instant)>,
        set_queue: VecDeque<(u16, u8, Vec<u8>)>,
    },
}

impl ActiveTransport {
    fn next_op_id(&mut self) -> u8 {
        #[cfg(windows)]
        if let ActiveTransport::Rfcomm { op_id, .. } = self {
            *op_id = if *op_id >= 255 { 1 } else { *op_id + 1 };
            return *op_id;
        }
        1
    }

    fn close(&mut self, evt_tx: &Sender<BtEvent>) {
        match std::mem::replace(self, ActiveTransport::None) {
            ActiveTransport::None => {}
            #[cfg(windows)]
            ActiveTransport::Rfcomm { writer, socket, .. } => {
                let _ = writer.DetachStream();
                let _ = socket.Close();
                let _ = evt_tx.send(BtEvent::Log("RFCOMM socket closed".to_string()));
            }
        }
    }
}

fn worker_loop(cmd_rx: Receiver<BtCommand>, evt_tx: Sender<BtEvent>) {
    let mut transport = ActiveTransport::None;

    #[cfg(windows)]
    let (watcher_tx, watcher_rx) = unbounded::<WatcherMsg>();
    #[cfg(windows)]
    let mut monitor = match BluetoothEventMonitor::start(watcher_tx) {
        Ok(m) => {
            let _ = evt_tx.send(BtEvent::Log(
                "Windows Bluetooth DeviceWatcher active".to_string(),
            ));
            Some(m)
        }
        Err(err) => {
            let _ = evt_tx.send(BtEvent::Log(format!(
                "Bluetooth DeviceWatcher unavailable: {err}"
            )));
            None
        }
    };
    #[cfg(windows)]
    let mut debounce_deadline: Option<Instant> = None;

    loop {
        #[cfg(windows)]
        {
            let now = Instant::now();
            if let Some(deadline) = debounce_deadline {
                if now >= deadline {
                    debounce_deadline = None;
                    refresh_and_emit_devices(&mut monitor, &evt_tx);
                    continue;
                }
            }

            let debounce_wait = debounce_deadline.map(|d| d.saturating_duration_since(now));

            if let ActiveTransport::Rfcomm {
                reader_rx,
                inflight_set,
                ..
            } = &transport
            {
                let rx_handle = reader_rx.clone();
                let ack_wait = inflight_set
                    .as_ref()
                    .map(|(_, _, sent_at)| SET_ACK_TIMEOUT.saturating_sub(sent_at.elapsed()));
                let wait = match (ack_wait, debounce_wait) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (Some(a), None) => Some(a),
                    (None, Some(b)) => Some(b),
                    (None, None) => None,
                };

                if let Some(timeout) = wait {
                    crossbeam_channel::select! {
                        recv(cmd_rx) -> msg => match msg {
                            Ok(cmd) => {
                                if matches!(cmd, BtCommand::Scan) {
                                    debounce_deadline = None;
                                    manual_scan(&mut monitor, &evt_tx);
                                } else {
                                    handle_command(cmd, &mut transport, &evt_tx);
                                }
                            }
                            Err(_) => {
                                transport.close(&evt_tx);
                                break;
                            }
                        },
                        recv(watcher_rx) -> msg => {
                            handle_watcher_msg(msg, &mut debounce_deadline, &evt_tx);
                        },
                        recv(rx_handle) -> msg => {
                            if handle_reader_msg(msg, &mut transport, &evt_tx) {
                                transport.close(&evt_tx);
                            }
                        },
                        default(timeout) => {
                            if let Some(deadline) = debounce_deadline {
                                if Instant::now() >= deadline {
                                    debounce_deadline = None;
                                    refresh_and_emit_devices(&mut monitor, &evt_tx);
                                }
                            }
                            if let ActiveTransport::Rfcomm { inflight_set: Some((_, _, sent_at)), .. } = &transport {
                                if sent_at.elapsed() >= SET_ACK_TIMEOUT {
                                    on_set_timeout(&mut transport, &evt_tx);
                                }
                            }
                        }
                    }
                } else {
                    crossbeam_channel::select! {
                        recv(cmd_rx) -> msg => match msg {
                            Ok(cmd) => {
                                if matches!(cmd, BtCommand::Scan) {
                                    debounce_deadline = None;
                                    manual_scan(&mut monitor, &evt_tx);
                                } else {
                                    handle_command(cmd, &mut transport, &evt_tx);
                                }
                            }
                            Err(_) => {
                                transport.close(&evt_tx);
                                break;
                            }
                        },
                        recv(watcher_rx) -> msg => {
                            handle_watcher_msg(msg, &mut debounce_deadline, &evt_tx);
                        },
                        recv(rx_handle) -> msg => {
                            if handle_reader_msg(msg, &mut transport, &evt_tx) {
                                transport.close(&evt_tx);
                            }
                        }
                    }
                }
                continue;
            }

            // No active RFCOMM socket: still listen to commands and DeviceWatcher events
            if let Some(timeout) = debounce_wait {
                crossbeam_channel::select! {
                    recv(cmd_rx) -> msg => match msg {
                        Ok(cmd) => {
                            if matches!(cmd, BtCommand::Scan) {
                                debounce_deadline = None;
                                manual_scan(&mut monitor, &evt_tx);
                            } else {
                                handle_command(cmd, &mut transport, &evt_tx);
                            }
                        }
                        Err(_) => {
                            transport.close(&evt_tx);
                            break;
                        }
                    },
                    recv(watcher_rx) -> msg => {
                        handle_watcher_msg(msg, &mut debounce_deadline, &evt_tx);
                    },
                    default(timeout) => {
                        debounce_deadline = None;
                        refresh_and_emit_devices(&mut monitor, &evt_tx);
                    }
                }
            } else {
                crossbeam_channel::select! {
                    recv(cmd_rx) -> msg => match msg {
                        Ok(cmd) => {
                            if matches!(cmd, BtCommand::Scan) {
                                debounce_deadline = None;
                                manual_scan(&mut monitor, &evt_tx);
                            } else {
                                handle_command(cmd, &mut transport, &evt_tx);
                            }
                        }
                        Err(_) => {
                            transport.close(&evt_tx);
                            break;
                        }
                    },
                    recv(watcher_rx) -> msg => {
                        handle_watcher_msg(msg, &mut debounce_deadline, &evt_tx);
                    }
                }
            }
            continue;
        }

        #[cfg(not(windows))]
        match cmd_rx.recv() {
            Ok(cmd) => handle_command(cmd, &mut transport, &evt_tx),
            Err(_) => {
                transport.close(&evt_tx);
                break;
            }
        }
    }
}

#[cfg(windows)]
fn handle_watcher_msg(
    msg: Result<WatcherMsg, crossbeam_channel::RecvError>,
    debounce_deadline: &mut Option<Instant>,
    evt_tx: &Sender<BtEvent>,
) {
    match msg {
        Ok(WatcherMsg::DevicesChanged) => {
            *debounce_deadline = Some(Instant::now() + WATCHER_DEBOUNCE);
        }
        Ok(WatcherMsg::ConnectionChanged { name }) => {
            let _ = evt_tx.send(BtEvent::Log(format!(
                "Bluetooth connection status changed: {name}"
            )));
            *debounce_deadline = Some(Instant::now() + STATUS_CHANGE_DEBOUNCE);
        }
        Err(_) => {}
    }
}

#[cfg(windows)]
fn refresh_and_emit_devices(
    monitor: &mut Option<BluetoothEventMonitor>,
    evt_tx: &Sender<BtEvent>,
) {
    match scan_rfcomm_devices() {
        Ok(devices) => {
            if let Some(m) = monitor.as_mut() {
                m.refresh_tracked_devices(&devices);
            }
            let _ = evt_tx.send(BtEvent::Devices(devices));
        }
        Err(err) => {
            let _ = evt_tx.send(BtEvent::Log(format!("Device refresh failed: {err}")));
        }
    }
}

#[cfg(windows)]
fn manual_scan(monitor: &mut Option<BluetoothEventMonitor>, evt_tx: &Sender<BtEvent>) {
    let _ = evt_tx.send(BtEvent::Log(
        "Scanning for SPP Bluetooth devices...".to_string(),
    ));
    match scan_rfcomm_devices() {
        Ok(devices) => {
            if let Some(m) = monitor.as_mut() {
                m.refresh_tracked_devices(&devices);
            }
            let _ = evt_tx.send(BtEvent::Log(format!("Found {} device(s)", devices.len())));
            let _ = evt_tx.send(BtEvent::Devices(devices));
        }
        Err(err) => {
            let _ = evt_tx.send(BtEvent::Log(format!("Scan failed: {err}")));
            let _ = evt_tx.send(BtEvent::Devices(Vec::new()));
        }
    }
}

fn handle_command(cmd: BtCommand, transport: &mut ActiveTransport, evt_tx: &Sender<BtEvent>) {
    match cmd {
        BtCommand::Scan => {
            let _ = evt_tx.send(BtEvent::Log("Scanning for SPP Bluetooth devices...".to_string()));
            match scan_rfcomm_devices() {
                Ok(devices) => {
                    let _ = evt_tx.send(BtEvent::Log(format!("Found {} device(s)", devices.len())));
                    let _ = evt_tx.send(BtEvent::Devices(devices));
                }
                Err(err) => {
                    let _ = evt_tx.send(BtEvent::Log(format!("Scan failed: {err}")));
                    let _ = evt_tx.send(BtEvent::Devices(Vec::new()));
                }
            }
        }
        BtCommand::Connect {
            device_id,
            device_name,
            model_base,
        } => {
            transport.close(evt_tx);
            let _ = evt_tx.send(BtEvent::Status(ConnectionStatus::Connecting));
            let _ = evt_tx.send(BtEvent::Log(format!(
                "Connecting to {device_name} ({model_base})..."
            )));
            match connect_rfcomm(&device_id, evt_tx) {
                Ok(new_transport) => {
                    *transport = new_transport;
                    let _ = evt_tx.send(BtEvent::Status(ConnectionStatus::Connected {
                        device_name,
                    }));
                    let _ = evt_tx.send(BtEvent::Log("RFCOMM connected".to_string()));
                    poll_init(&model_base, transport, evt_tx);
                }
                Err(err) => {
                    let _ = evt_tx.send(BtEvent::Log(format!("Connect failed: {err}")));
                    let _ = evt_tx.send(BtEvent::Status(ConnectionStatus::Error(err)));
                }
            }
        }
        BtCommand::Disconnect => {
            transport.close(evt_tx);
            let _ = evt_tx.send(BtEvent::Status(ConnectionStatus::Disconnected));
        }
        BtCommand::SendRaw { command, payload } => {
            send_command(command, &payload, transport, evt_tx);
        }
    }
}

fn poll_init(model_base: &str, transport: &mut ActiveTransport, evt_tx: &Sender<BtEvent>) {
    let model = find_model(model_base);
    let uses_listening = model.map(|m| m.uses_listening_mode).unwrap_or(false);
    let has_bass = model.map(|m| m.has_bass_enhance).unwrap_or(false);
    let has_dual = model.map(|m| m.has_dual_connect).unwrap_or(false);
    let has_codec = model.map(|m| m.has_codec).unwrap_or(false);
    let has_spatial = model.map(|m| m.has_spatial_audio).unwrap_or(false);
    let epoch_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as u32)
        .unwrap_or(0);

    let mut commands: Vec<(u16, Vec<u8>)> = vec![
        cmd_read_battery(),
        if uses_listening {
            cmd_read_listening_mode()
        } else {
            cmd_read_eq()
        },
        cmd_read_firmware(),
        cmd_set_utc_time(epoch_secs),
        cmd_read_in_ear(),
        cmd_read_latency(),
        cmd_read_personalized_anc(),
        cmd_read_anc(),
        cmd_read_advanced_eq(),
        cmd_read_custom_eq(),
    ];

    if has_bass {
        commands.push(crate::protocol::cmd_read_bass());
    }
    if has_dual {
        commands.push(cmd_read_dual_enable());
        commands.push(cmd_read_dual_list(0));
    }
    if has_codec {
        commands.push(cmd_read_codec());
    }
    if has_spatial {
        commands.push(cmd_read_spatial());
    }

    for (cmd, payload) in commands {
        send_command(cmd, &payload, transport, evt_tx);
    }
}

fn send_command(
    command: u16,
    payload: &[u8],
    transport: &mut ActiveTransport,
    evt_tx: &Sender<BtEvent>,
) {
    match transport {
        ActiveTransport::None => {
            let _ = evt_tx.send(BtEvent::Log(format!(
                "TX dropped (disconnected): cmd 0x{command:04X}"
            )));
        }
        #[cfg(windows)]
        ActiveTransport::Rfcomm { .. } => {
            let op_id = transport.next_op_id();
            let frame = build_frame(command, op_id, payload);
            if is_set_command(command) {
                if let ActiveTransport::Rfcomm { set_queue, .. } = transport {
                    set_queue.push_back((command, op_id, frame));
                }
                pump_set_queue(transport, evt_tx);
            } else if let ActiveTransport::Rfcomm { writer, .. } = transport {
                if let Err(err) = write_frame_bytes(writer, &frame) {
                    let _ = evt_tx.send(BtEvent::Log(format!(
                        "TX error cmd 0x{command:04X}: {err}"
                    )));
                    let _ = evt_tx.send(BtEvent::Status(ConnectionStatus::Error(err)));
                } else {
                    let _ = evt_tx.send(BtEvent::Log(format!(
                        "TX cmd 0x{command:04X} op={op_id} payload={}",
                        hex_preview(payload)
                    )));
                }
            }
        }
    }
}

#[cfg(windows)]
fn pump_set_queue(transport: &mut ActiveTransport, evt_tx: &Sender<BtEvent>) {
    if let ActiveTransport::Rfcomm {
        writer,
        inflight_set,
        set_queue,
        ..
    } = transport
    {
        if inflight_set.is_some() {
            return;
        }
        if let Some((command, op_id, frame)) = set_queue.pop_front() {
            match write_frame_bytes(writer, &frame) {
                Ok(()) => {
                    *inflight_set = Some((command, op_id, Instant::now()));
                    let _ = evt_tx.send(BtEvent::Log(format!(
                        "TX SET cmd 0x{command:04X} op={op_id} ({} bytes)",
                        frame.len()
                    )));
                }
                Err(err) => {
                    let _ = evt_tx.send(BtEvent::Log(format!(
                        "TX SET error cmd 0x{command:04X}: {err}"
                    )));
                    let _ = evt_tx.send(BtEvent::Status(ConnectionStatus::Error(err)));
                }
            }
        }
    }
}

#[cfg(windows)]
fn on_set_timeout(transport: &mut ActiveTransport, evt_tx: &Sender<BtEvent>) {
    if let ActiveTransport::Rfcomm { inflight_set, .. } = transport {
        if let Some((cmd, op_id, _)) = inflight_set.take() {
            let _ = evt_tx.send(BtEvent::Log(format!(
                "ACK timeout for SET cmd 0x{cmd:04X} op={op_id}"
            )));
        }
    }
    pump_set_queue(transport, evt_tx);
}

/// Returns `true` if the transport should be closed.
#[cfg(windows)]
fn handle_reader_msg(
    msg: Result<ReaderMsg, crossbeam_channel::RecvError>,
    transport: &mut ActiveTransport,
    evt_tx: &Sender<BtEvent>,
) -> bool {
    match msg {
        Ok(ReaderMsg::Frame(frame)) => {
            let mut acked = false;
            if let ActiveTransport::Rfcomm { inflight_set, .. } = transport {
                if let Some((req_cmd, req_op, sent_at)) = *inflight_set {
                    if is_ack_for(frame.command, req_cmd) && frame.op_id == req_op {
                        let rtt_ms = sent_at.elapsed().as_millis();
                        *inflight_set = None;
                        acked = true;
                        let _ = evt_tx.send(BtEvent::Log(format!(
                            "ACK 0x{:04X} op={} ({} ms)",
                            frame.command, frame.op_id, rtt_ms
                        )));
                    }
                }
            }
            if acked {
                pump_set_queue(transport, evt_tx);
            }

            let is_plain_ack = (frame.command & 0xF000) == 0x7000;
            if !is_plain_ack {
                let pkt = decode_frame(&frame);
                let _ = evt_tx.send(BtEvent::Log(format!(
                    "RX cmd 0x{:04X} op={} payload={}",
                    frame.command,
                    frame.op_id,
                    hex_preview(&frame.payload)
                )));
                let _ = evt_tx.send(BtEvent::Packet(pkt));
            }
            false
        }
        Ok(ReaderMsg::Closed(err)) => {
            match err {
                Some(reason) => {
                    let _ = evt_tx.send(BtEvent::Log(format!("Connection lost: {reason}")));
                    let _ = evt_tx.send(BtEvent::Status(ConnectionStatus::Error(reason)));
                }
                None => {
                    let _ = evt_tx.send(BtEvent::Log("Device disconnected".to_string()));
                    let _ = evt_tx.send(BtEvent::Status(ConnectionStatus::Disconnected));
                }
            }
            true
        }
        Err(_) => {
            let _ = evt_tx.send(BtEvent::Status(ConnectionStatus::Disconnected));
            true
        }
    }
}

fn hex_preview(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "[]".to_string();
    }
    let max = bytes.len().min(16);
    let mut out = String::with_capacity(max * 3 + 4);
    for (i, b) in bytes[..max].iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.push_str(&format!("{b:02X}"));
    }
    if bytes.len() > max {
        out.push_str(" ...");
    }
    out
}

// ============================================================================
// Windows RFCOMM implementation
// ============================================================================

#[cfg(windows)]
fn spp_guid() -> windows::core::GUID {
    // aeac4a03-dff5-498f-843a-34487cf133eb
    windows::core::GUID::from_values(
        0xaeac4a03,
        0xdff5,
        0x498f,
        [0x84, 0x3a, 0x34, 0x48, 0x7c, 0xf1, 0x33, 0xeb],
    )
}

#[cfg(windows)]
fn scan_rfcomm_devices() -> Result<Vec<DiscoveredDevice>, String> {
    use windows::Devices::Bluetooth::Rfcomm::{RfcommDeviceService, RfcommServiceId};
    use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice};
    use windows::Devices::Enumeration::DeviceInformation;

    let service_id = RfcommServiceId::FromUuid(spp_guid())
        .map_err(|e| format!("RfcommServiceId::FromUuid failed: {e}"))?;
    let selector = RfcommDeviceService::GetDeviceSelector(&service_id)
        .map_err(|e| format!("GetDeviceSelector failed: {e}"))?;

    let collection = DeviceInformation::FindAllAsyncAqsFilter(&selector)
        .map_err(|e| format!("FindAllAsyncAqsFilter failed: {e}"))?
        .get()
        .map_err(|e| format!("FindAllAsyncAqsFilter wait failed: {e}"))?;

    let count = collection
        .Size()
        .map_err(|e| format!("collection.Size failed: {e}"))?;

    let mut devices = Vec::with_capacity(count as usize);
    for i in 0..count {
        let info = collection
            .GetAt(i)
            .map_err(|e| format!("GetAt({i}) failed: {e}"))?;
        let id = info.Id().map(|s| s.to_string()).unwrap_or_default();
        let service_name = info.Name().map(|s| s.to_string()).unwrap_or_default();
        let (bt_name, is_connected) = query_rfcomm_device_info(&id);
        let name = match bt_name {
            Some(friendly) if !friendly.trim().is_empty() => friendly,
            _ if !service_name.trim().is_empty()
                && !service_name.eq_ignore_ascii_case("NTAPP") =>
            {
                service_name
            }
            _ => "Unknown Bluetooth Device".to_string(),
        };
        let model_base = guess_model_from_name(&name).map(|m| m.base.to_string());
        devices.push(DiscoveredDevice {
            id,
            name,
            model_base,
            is_connected,
        });
    }

    // Fallback pass: check currently connected Bluetooth devices in case Windows
    // hasn't published the refreshed NTAPP RFCOMM record to the AQS filter yet.
    if let Ok(conn_selector) =
        BluetoothDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected)
    {
        if let Ok(conn_op) = DeviceInformation::FindAllAsyncAqsFilter(&conn_selector) {
            if let Ok(conn_collection) = conn_op.get() {
                let conn_count = conn_collection.Size().unwrap_or(0);
                for i in 0..conn_count {
                    let Ok(info) = conn_collection.GetAt(i) else {
                        continue;
                    };
                    let Ok(bt_id) = info.Id() else {
                        continue;
                    };
                    let name = info.Name().map(|s| s.to_string()).unwrap_or_default();
                    let Some(model) = guess_model_from_name(&name) else {
                        continue;
                    };
                    if devices
                        .iter()
                        .any(|d| d.name.eq_ignore_ascii_case(&name))
                    {
                        continue;
                    }
                    let bt_id_str = bt_id.to_string();
                    if devices.iter().any(|d| d.id == bt_id_str) {
                        continue;
                    }
                    devices.push(DiscoveredDevice {
                        id: bt_id_str,
                        name,
                        model_base: Some(model.base.to_string()),
                        is_connected: true,
                    });
                }
            }
        }
    }

    devices.sort_by(|a, b| {
        (!a.is_connected, a.model_base.is_none(), a.name.to_lowercase()).cmp(&(
            !b.is_connected,
            b.model_base.is_none(),
            b.name.to_lowercase(),
        ))
    });

    Ok(devices)
}

#[cfg(windows)]
struct WatcherSubscription {
    watcher: windows::Devices::Enumeration::DeviceWatcher,
    added_token: windows::Foundation::EventRegistrationToken,
    updated_token: windows::Foundation::EventRegistrationToken,
    removed_token: windows::Foundation::EventRegistrationToken,
}

#[cfg(windows)]
impl WatcherSubscription {
    fn start(selector: &windows::core::HSTRING, tx: Sender<WatcherMsg>) -> Result<Self, String> {
        use windows::Devices::Enumeration::DeviceInformation;
        use windows::Foundation::TypedEventHandler;

        let watcher = DeviceInformation::CreateWatcherAqsFilter(selector)
            .map_err(|e| format!("CreateWatcherAqsFilter failed: {e}"))?;

        let tx_added = tx.clone();
        let added_token = watcher
            .Added(&TypedEventHandler::new(move |_, _| {
                let _ = tx_added.send(WatcherMsg::DevicesChanged);
                Ok(())
            }))
            .map_err(|e| format!("watcher.Added failed: {e}"))?;

        let updated_token = watcher
            .Updated(&TypedEventHandler::new(move |_, _| {
                // Ignore noisy property/RSSI updates; Added, Removed, and
                // ConnectionStatusChanged already cover connect/disconnect events.
                Ok(())
            }))
            .map_err(|e| format!("watcher.Updated failed: {e}"))?;

        let tx_removed = tx.clone();
        let removed_token = watcher
            .Removed(&TypedEventHandler::new(move |_, _| {
                let _ = tx_removed.send(WatcherMsg::DevicesChanged);
                Ok(())
            }))
            .map_err(|e| format!("watcher.Removed failed: {e}"))?;

        watcher
            .Start()
            .map_err(|e| format!("watcher.Start failed: {e}"))?;

        Ok(Self {
            watcher,
            added_token,
            updated_token,
            removed_token,
        })
    }
}

#[cfg(windows)]
impl Drop for WatcherSubscription {
    fn drop(&mut self) {
        use windows::Devices::Enumeration::DeviceWatcherStatus;

        let _ = self.watcher.RemoveAdded(self.added_token);
        let _ = self.watcher.RemoveUpdated(self.updated_token);
        let _ = self.watcher.RemoveRemoved(self.removed_token);
        if let Ok(status) = self.watcher.Status() {
            if matches!(
                status,
                DeviceWatcherStatus::Started | DeviceWatcherStatus::EnumerationCompleted
            ) {
                let _ = self.watcher.Stop();
            }
        }
    }
}

#[cfg(windows)]
struct BluetoothEventMonitor {
    rfcomm_watcher: WatcherSubscription,
    connected_watcher: Option<WatcherSubscription>,
    tracked_devices: HashMap<
        String,
        (
            windows::Devices::Bluetooth::BluetoothDevice,
            windows::Foundation::EventRegistrationToken,
        ),
    >,
    tx: Sender<WatcherMsg>,
}

#[cfg(windows)]
impl BluetoothEventMonitor {
    fn start(tx: Sender<WatcherMsg>) -> Result<Self, String> {
        use windows::Devices::Bluetooth::Rfcomm::{RfcommDeviceService, RfcommServiceId};
        use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice};

        let service_id = RfcommServiceId::FromUuid(spp_guid())
            .map_err(|e| format!("RfcommServiceId::FromUuid failed: {e}"))?;
        let rfcomm_selector = RfcommDeviceService::GetDeviceSelector(&service_id)
            .map_err(|e| format!("GetDeviceSelector failed: {e}"))?;
        let rfcomm_watcher = WatcherSubscription::start(&rfcomm_selector, tx.clone())?;

        let connected_watcher = BluetoothDevice::GetDeviceSelectorFromConnectionStatus(
            BluetoothConnectionStatus::Connected,
        )
        .ok()
        .and_then(|sel| WatcherSubscription::start(&sel, tx.clone()).ok());

        Ok(Self {
            rfcomm_watcher,
            connected_watcher,
            tracked_devices: HashMap::new(),
            tx,
        })
    }

    fn refresh_tracked_devices(&mut self, devices: &[DiscoveredDevice]) {
        use windows::core::HSTRING;
        use windows::Devices::Bluetooth::Rfcomm::RfcommDeviceService;
        use windows::Devices::Bluetooth::BluetoothDevice;
        use windows::Foundation::TypedEventHandler;

        // Drop devices no longer present
        self.tracked_devices.retain(|id, (bt_dev, token)| {
            let keep = devices.iter().any(|d| &d.id == id);
            if !keep {
                let _ = bt_dev.RemoveConnectionStatusChanged(*token);
            }
            keep
        });

        // Subscribe to newly discovered devices
        for dev in devices {
            if dev.id.is_empty() || self.tracked_devices.contains_key(&dev.id) {
                continue;
            }
            let h_id = HSTRING::from(&dev.id);
            let bt_dev = RfcommDeviceService::FromIdAsync(&h_id)
                .ok()
                .and_then(|op| op.get().ok())
                .and_then(|svc| svc.Device().ok())
                .or_else(|| {
                    BluetoothDevice::FromIdAsync(&h_id)
                        .ok()
                        .and_then(|op| op.get().ok())
                });
            let Some(bt_dev) = bt_dev else {
                continue;
            };
            let tx_status = self.tx.clone();
            let name = dev.name.clone();
            let Ok(token) = bt_dev.ConnectionStatusChanged(&TypedEventHandler::new(move |_, _| {
                let _ = tx_status.send(WatcherMsg::ConnectionChanged { name: name.clone() });
                Ok(())
            })) else {
                continue;
            };
            self.tracked_devices.insert(dev.id.clone(), (bt_dev, token));
        }
    }
}

#[cfg(windows)]
impl Drop for BluetoothEventMonitor {
    fn drop(&mut self) {
        let _ = &self.rfcomm_watcher;
        let _ = &self.connected_watcher;
        for (_, (bt_dev, token)) in self.tracked_devices.drain() {
            let _ = bt_dev.RemoveConnectionStatusChanged(token);
        }
    }
}

#[cfg(windows)]
fn query_rfcomm_device_info(device_id: &str) -> (Option<String>, bool) {
    use windows::core::HSTRING;
    use windows::Devices::Bluetooth::BluetoothConnectionStatus;
    use windows::Devices::Bluetooth::Rfcomm::RfcommDeviceService;

    if device_id.is_empty() {
        return (None, false);
    }
    let h_id = HSTRING::from(device_id);
    let Ok(op) = RfcommDeviceService::FromIdAsync(&h_id) else {
        return (None, false);
    };
    let Ok(service) = op.get() else {
        return (None, false);
    };
    let Ok(bt_dev) = service.Device() else {
        return (None, false);
    };
    let friendly_name = bt_dev.Name().ok().map(|s| s.to_string());
    let is_connected = matches!(
        bt_dev.ConnectionStatus(),
        Ok(BluetoothConnectionStatus::Connected)
    );
    (friendly_name, is_connected)
}

#[cfg(windows)]
fn open_uncached_rfcomm_service(
    device_id: &str,
) -> Result<windows::Devices::Bluetooth::Rfcomm::RfcommDeviceService, String> {
    use windows::core::HSTRING;
    use windows::Devices::Bluetooth::Rfcomm::{RfcommDeviceService, RfcommServiceId};
    use windows::Devices::Bluetooth::{BluetoothCacheMode, BluetoothDevice};

    let h_id = HSTRING::from(device_id);
    let service_id = RfcommServiceId::FromUuid(spp_guid())
        .map_err(|e| format!("RfcommServiceId::FromUuid failed: {e}"))?;

    // Try opening the RFCOMM service directly first, then refresh uncached via parent BluetoothDevice.
    let cached_service = RfcommDeviceService::FromIdAsync(&h_id)
        .ok()
        .and_then(|op| op.get().ok());

    let bt_dev = cached_service
        .as_ref()
        .and_then(|svc| svc.Device().ok())
        .or_else(|| {
            BluetoothDevice::FromIdAsync(&h_id)
                .ok()
                .and_then(|op| op.get().ok())
        });

    if let Some(dev) = bt_dev {
        if let Ok(op) = dev.GetRfcommServicesForIdWithCacheModeAsync(
            &service_id,
            BluetoothCacheMode::Uncached,
        ) {
            if let Ok(result) = op.get() {
                if let Ok(services) = result.Services() {
                    if let Ok(fresh_svc) = services.GetAt(0) {
                        return Ok(fresh_svc);
                    }
                }
            }
        }
    }

    if let Some(svc) = cached_service {
        return Ok(svc);
    }

    Err("Failed to open RFCOMM service (is device paired & awake?)".to_string())
}

#[cfg(windows)]
fn connect_rfcomm(device_id: &str, evt_tx: &Sender<BtEvent>) -> Result<ActiveTransport, String> {
    const RETRY_DELAYS: [Duration; 3] = [
        Duration::from_secs(1),
        Duration::from_secs(2),
        Duration::from_secs(4),
    ];

    let mut last_err = String::new();
    for attempt in 1..=3 {
        match connect_rfcomm_once(device_id, evt_tx) {
            Ok(transport) => return Ok(transport),
            Err(err) => {
                if attempt < 3 {
                    let delay = RETRY_DELAYS[attempt - 1];
                    let _ = evt_tx.send(BtEvent::Log(format!(
                        "RFCOMM connect attempt {attempt}/3 failed ({err}), retrying in {}s...",
                        delay.as_secs()
                    )));
                    thread::sleep(delay);
                } else {
                    let _ = evt_tx.send(BtEvent::Log(format!(
                        "RFCOMM connect attempt {attempt}/3 failed ({err})"
                    )));
                }
                last_err = err;
            }
        }
    }

    Err(last_err)
}

#[cfg(windows)]
fn connect_rfcomm_once(
    device_id: &str,
    evt_tx: &Sender<BtEvent>,
) -> Result<ActiveTransport, String> {
    use windows::Networking::Sockets::{SocketProtectionLevel, StreamSocket};
    use windows::Storage::Streams::{DataReader, DataWriter, InputStreamOptions};

    let service = open_uncached_rfcomm_service(device_id)?;

    let host_name = service
        .ConnectionHostName()
        .map_err(|e| format!("ConnectionHostName failed: {e}"))?;
    let service_name = service
        .ConnectionServiceName()
        .map_err(|e| format!("ConnectionServiceName failed: {e}"))?;

    let socket = StreamSocket::new().map_err(|e| format!("StreamSocket::new failed: {e}"))?;
    if let Err(err) = socket
        .ConnectWithProtectionLevelAsync(
            &host_name,
            &service_name,
            SocketProtectionLevel::BluetoothEncryptionAllowNullAuthentication,
        )
        .map_err(|e| format!("ConnectAsync failed: {e}"))?
        .get()
    {
        let _ = socket.Close();
        return Err(format!("RFCOMM connect failed: {err}"));
    }

    let input_stream = socket
        .InputStream()
        .map_err(|e| format!("InputStream failed: {e}"))?;
    let output_stream = socket
        .OutputStream()
        .map_err(|e| format!("OutputStream failed: {e}"))?;

    let reader = DataReader::CreateDataReader(&input_stream)
        .map_err(|e| format!("CreateDataReader failed: {e}"))?;
    reader
        .SetInputStreamOptions(InputStreamOptions::Partial)
        .map_err(|e| format!("SetInputStreamOptions failed: {e}"))?;

    let writer = DataWriter::CreateDataWriter(&output_stream)
        .map_err(|e| format!("CreateDataWriter failed: {e}"))?;

    let (reader_tx, reader_rx) = unbounded::<ReaderMsg>();
    let _ = evt_tx.send(BtEvent::Log(format!(
        "Connected RFCOMM host={} service={}",
        host_name.RawName().unwrap_or_default(),
        service_name
    )));

    thread::Builder::new()
        .name("ear-bt-reader".to_string())
        .spawn(move || rfcomm_reader_loop(reader, reader_tx))
        .map_err(|e| format!("Failed to spawn reader thread: {e}"))?;

    Ok(ActiveTransport::Rfcomm {
        writer,
        socket,
        reader_rx,
        op_id: 0,
        inflight_set: None,
        set_queue: VecDeque::new(),
    })
}

#[cfg(windows)]
fn write_frame_bytes(
    writer: &windows::Storage::Streams::DataWriter,
    frame: &[u8],
) -> Result<(), String> {
    writer
        .WriteBytes(frame)
        .map_err(|e| format!("WriteBytes failed: {e}"))?;
    writer
        .StoreAsync()
        .map_err(|e| format!("StoreAsync failed: {e}"))?
        .get()
        .map_err(|e| format!("StoreAsync wait failed: {e}"))?;
    writer
        .FlushAsync()
        .map_err(|e| format!("FlushAsync failed: {e}"))?
        .get()
        .map_err(|e| format!("FlushAsync wait failed: {e}"))?;
    Ok(())
}

#[cfg(windows)]
fn rfcomm_reader_loop(reader: windows::Storage::Streams::DataReader, tx: Sender<ReaderMsg>) {
    use crate::protocol::FrameReassembler;

    let mut reassembler = FrameReassembler::new();
    let mut buf = vec![0u8; 1024];

    loop {
        let loaded = match reader.LoadAsync(buf.len() as u32) {
            Ok(op) => match op.get() {
                Ok(n) => n as usize,
                Err(e) => {
                    let _ = tx.send(ReaderMsg::Closed(Some(format!("Read error: {e}"))));
                    break;
                }
            },
            Err(e) => {
                let _ = tx.send(ReaderMsg::Closed(Some(format!("LoadAsync error: {e}"))));
                break;
            }
        };

        if loaded == 0 {
            let _ = tx.send(ReaderMsg::Closed(None));
            break;
        }

        if loaded > buf.len() {
            buf.resize(loaded, 0);
        }
        if let Err(e) = reader.ReadBytes(&mut buf[..loaded]) {
            let _ = tx.send(ReaderMsg::Closed(Some(format!("ReadBytes error: {e}"))));
            break;
        }

        for frame in reassembler.push(&buf[..loaded]) {
            if tx.send(ReaderMsg::Frame(frame)).is_err() {
                let _ = reader.DetachStream();
                return;
            }
        }
    }

    let _ = reader.DetachStream();
}

// ============================================================================
// Non-Windows stubs
// ============================================================================

#[cfg(not(windows))]
fn scan_rfcomm_devices() -> Result<Vec<DiscoveredDevice>, String> {
    let _ = guess_model_from_name;
    Err("Windows RFCOMM scanning is only supported on Windows.".to_string())
}

#[cfg(not(windows))]
fn connect_rfcomm(_device_id: &str, _evt_tx: &Sender<BtEvent>) -> Result<ActiveTransport, String> {
    Err("Windows RFCOMM connections are only supported on Windows.".to_string())
}
