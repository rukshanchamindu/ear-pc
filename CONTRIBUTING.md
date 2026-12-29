# Contributing to `ear (pc)`

Thanks for contributing to `ear (pc)` — an unofficial native Rust desktop companion app for Nothing and CMF audio devices on Windows.

## Prerequisites

- **Windows 10 / 11** (Bluetooth RFCOMM, WinRT `DeviceWatcher`, Win32 tray host, and startup registry are Windows-specific; non-Windows compiles with stubs for protocol/UI work)
- **Rust (stable)** via [rustup](https://rustup.rs/)
- **Inno Setup 6** *(optional — only needed to build the local setup installer)*:
  ```powershell
  winget install --id JRSoftware.InnoSetup -e
  ```

## Project Layout

```text
ear-pc/
├── assets/
│   ├── devices/             # Optimized 128x128 transparent PNG model renders
│   ├── ear-pc.ico           # Multi-size app/installer icon
│   └── ear-pc-icon.png      # Embedded window/taskbar icon
├── installer/
│   └── ear-pc.iss           # Per-user Inno Setup script
├── src/
│   ├── main.rs              # Entry point: pure Win32 tray host (--minimized) or UI (--ui)
│   ├── app.rs               # EarApp state, event drain, tray handoff, confirmation modals
│   ├── bluetooth.rs         # Windows RFCOMM transport, uncached lookup, DeviceWatcher
│   ├── models.rs            # Device registry, capabilities, prefix-free model aliases
│   ├── protocol.rs          # Framing (0x55 0x60 0x01), CRC-16, encoders/decoders
│   ├── settings_store.rs    # Persistent %APPDATA%\ear-pc\settings.ini
│   ├── startup.rs           # HKCU Run registry entry (--minimized)
│   ├── state.rs             # Shared DeviceState + packet application
│   ├── tray.rs              # Native Win32 Shell_NotifyIconW tray icon
│   ├── updater.rs           # GitHub Releases version checker & SHA-256 updater
│   └── ui/
│       ├── assets.rs        # Lazy per-model PNG texture loader
│       ├── theme.rs         # Nothing-inspired OLED palette & egui visuals
│       ├── widgets.rs       # Reusable Painter widgets (ring gauges, dot rails, EQ curve)
│       └── views/           # Rail, disconnected, overview, sound, device, settings, logs
└── .github/
    └── workflows/
        ├── ci.yml           # Runs cargo test --locked on push/PR
        └── release.yml      # Button-driven bump, test, build & Windows release
```

## Local Development

```powershell
# Run all unit tests
cargo test

# Build optimized standalone release binary (~4.4 MB, no CMD window)
cargo build --release

# Run debug build (keeps console output)
cargo run
```

To build the Windows installer locally (requires Inno Setup 6):

```powershell
& "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" "/DAppVersion=0.2.0" "installer\ear-pc.iss"
```

*(Note: `/dist/` and `/target/` are gitignored.)*

## Conventions

- **Zero compiler warnings:** use explicit `f32` suffixes where needed (e.g. `1.0_f32`) and remove dead code/unused imports.
- **No unnecessary dependencies:** keep the binary lean and avoid adding crates when Windows built-ins or `std` suffice.
- **ASCII-only UI strings:** `egui`'s default embedded font does not include arrows or bullets like `→`, `…`, or `•`. Use `>`, `...`, and `|` instead.
- **Keep tray host lightweight:** `--minimized` / `--tray` must never initialize `eframe`, `winit`, or OpenGL so idle CPU stays at **~0%** and RAM stays low (~6 MB private).
- **Add unit tests** for protocol parsing, state transitions, model detection, settings parsing, and encoding helpers.
- **Respect the GPL-3.0 license:** see [LICENSE](LICENSE) and [README.md](README.md).

## Workflows & Releases

- **CI (`.github/workflows/ci.yml`):** runs `cargo test --locked` on every push to `main` and every pull request.
- **Release (`.github/workflows/release.yml`):** click **Actions -> Release -> Run workflow**, choose `patch`, `minor`, `major`, or `custom`, and GitHub will:
  1. Run `cargo test --locked` on Windows.
  2. Bump `Cargo.toml`, `Cargo.lock`, and `installer/ear-pc.iss`, commit, and tag `vX.Y.Z`.
  3. Build and publish `ear-pc-vX.Y.Z-portable-x86_64.exe` and `ear-pc-vX.Y.Z-setup-x86_64.exe` (+ `.sha256`).

Do **not** manually edit versions in `Cargo.toml`, `Cargo.lock`, or `installer/ear-pc.iss` unless needed for a manual tag release.

## Submitting a Pull Request

1. Create a focused branch from `main`.
2. Ensure `cargo test` passes with **0 warnings**.
3. Use a Conventional Commit title for your PR.
4. Fill out the PR checklist so reviews are quick and clear.
