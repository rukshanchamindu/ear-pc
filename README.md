# ear (pc) [unofficial]

A lightweight native Rust desktop companion app for **Nothing** and **CMF** audio devices on Windows, ported from [`radiance-project/ear-web`](https://github.com/radiance-project/ear-web).

Communicates directly over Windows Bluetooth Classic **RFCOMM / SPP** (`aeac4a03-dff5-498f-843a-34487cf133eb`) with zero browser, Electron, or WebView overhead (~3.7 MB standalone release binary, ~6.6 MB RAM when minimized to the system tray).

## Features

- **Automatic Bluetooth Discovery & Auto-Connect**
  - Event-driven Windows WinRT `DeviceWatcher` + `ConnectionStatusChanged` listeners (no periodic polling).
  - Uncached RFCOMM lookup (`BluetoothCacheMode::Uncached`) and connected-device fallback watcher to recover from stale Windows SDP/RFCOMM records without toggling Bluetooth.
  - Automatic retry with backoff (`1s` → `2s` → `4s`) on transient connect failures.
  - Reads the real Bluetooth friendly name (`BluetoothDevice::Name()`) rather than the raw `NTAPP` RFCOMM service name.
- **Sectioned Dark UI (Nothing-inspired `eframe`/`egui`)**
  - **Overview** — Equal-height Left / Right / Case (or Stereo) battery cards, Noise Control (`ANC` / `Transparency` / `Off` + strength stages), Find My Earbuds (with loud-chirp safety confirmation dialog), and Quick Status summary.
  - **Sound** — EQ presets, 3-band custom EQ sliders with curve preview, Advanced EQ toggle, **EQ Lock** (locked by default to prevent accidental edits), Bass Enhance, Spatial Audio, and Audio Codec.
  - **Device** — Earbud-only settings: In-Ear Detection, Low Latency Mode, Personalized ANC, Firmware version readout, Ear Tip Fit Test, and Dual Connection management.
  - **Settings** — App-only settings: **Auto-connect**, **Launch at Windows startup** (starts hidden in the system tray via `--minimized`), **Lock EQ controls**, and About info.
  - **Logs** — Live TX / RX / ERR protocol log viewer including hex payloads for unhandled packets.
- **Windows System Tray Integration**
  - Native Win32 `Shell_NotifyIconW` tray icon with live hover tooltip showing the detected model name, battery levels (`L` / `R` / `C` or `Battery:` with `+` when charging), and current ANC mode.
  - Minimize (`–`) hides cleanly to the system tray (no taskbar button) and trims physical RAM to ~6.6 MB.
  - Left-click / double-click (or right-click → **Open ear (pc)**) restores and focuses the window.
  - Right-click → **Quit** or clicking `X` exits cleanly.
- **Low-Overhead Release Build**
  - Configured with `windows_subsystem = "windows"` (no CMD console window in release builds), `opt-level = "s"`, `lto = true`, and `strip = true`.

## Compatibility

Supports Nothing and CMF models ported from `ear-web`:

- Nothing ear (1) (`B181`)
- Nothing Ear (Stick) (`B157`)
- Nothing Ear (2) (`B155`)
- Nothing Ear (`B171`)
- Nothing Ear (a) (`B162`)
- Nothing Ear (open) (`B174`)
- Nothing Ear (3) (`B173`)
- Nothing Ear (3a) (`B190`)
- Nothing Headphone (1) (`B170`)
- Nothing Headphone (1) Pro (`B192`)
- Nothing Headphone (a) (`B186`)
- CMF Buds (`B168`)
- CMF Buds Pro (`B163`)
- CMF Buds Pro 2 (`B172` / `B195`)
- CMF Buds 2 (`B179` / `B197`)
- CMF Buds 2 Plus (`B184`)
- CMF Buds 2a (`B185`)
- CMF Neckband Pro (`B164`)
- CMF Headphone Pro (`B175`)
- CMF Clip Pro (`B189`)

## Usage

1. Pair your Nothing or CMF audio device in **Windows Bluetooth settings**.
2. Run `ear-pc.exe` from the [Releases](https://github.com/rukshanchamindu/ear-pc/releases) page (or build it from source below).
3. The app automatically detects and connects when your device is available.
4. Optional: Open the **Settings** tab and enable **Launch at Windows startup** to start hidden in the system tray at sign-in (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run` with `--minimized`).

### Command-line flag

- `--minimized` — starts hidden directly in the system tray.

## Build from Source

Requires Rust (stable) on Windows.

```powershell
# Run unit tests
cargo test

# Build optimized standalone release binary (~3.7 MB, no CMD window)
cargo build --release
```

The compiled executable is placed at:

```text
target\release\ear-pc.exe
```

## Troubleshooting

- **Device occasionally not detected:** Windows sometimes delays or caches the separate `NTAPP` RFCOMM/SPP record after wake/reconnect. `ear-pc` automatically performs uncached SDP lookups and retries with backoff; you can also click **Scan** in the top bar. If your phone's Nothing X app is open on a multipoint connection, closing it briefly can release the RFCOMM channel.
- **No console output in release mode:** Release builds use `windows_subsystem = "windows"` to hide the CMD window. Use the **Logs** tab for runtime diagnostics, or run `cargo run` for a debug build with console output.

## Credits and Acknowledgements

This project is a native Rust desktop port of [`radiance-project/ear-web`](https://github.com/radiance-project/ear-web).

- **RapidZapper** for the original idea, backend work, and protocol reverse-engineering in `ear-web` / `ear-pc`
- **[Bendix](https://www.mrbrickstar.de/)** for the original `ear-web` frontend work
- **[DerrenGoneDigital](https://twitter.com/DerrenDigital)** for the original `ear-web` logo
- All contributors to [`radiance-project/ear-web`](https://github.com/radiance-project/ear-web)

## LEGAL

This application and code is published under the GNU General Public License v3.0. See [LICENSE](LICENSE).

Nothing Technology Limited or any of its affiliates, subsidiaries, or related entities (collectively, "Nothing Technology") is a valid licensee and can use this app for any purpose, including commercial purposes, without compensation to the developers of this app. Nothing Technology is not required to comply with the terms of the GNU General Public License v3.0.

This app is developed based on the open-source work of RapidZapper, Bendix, and the `radiance-project/ear-web` community, and is not affiliated with, sponsored by, or endorsed by Nothing Technology. The developers of this app take no responsibility for the accuracy or completeness of the content and materials provided in this app. Any trademarks, product names, graphics, logos, images, and audio/visual materials referencing Nothing or CMF products are proprietary to Nothing Technology Limited, 80 Cheapside, London EC2V 6EE and are protected by copyright, trademark, and other intellectual property laws. Nothing Technology reserves all rights.
