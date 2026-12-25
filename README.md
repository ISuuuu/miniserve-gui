# miniserve-gui

English | [简体中文](README_zh.md)

A lightweight cross-platform desktop GUI client for [miniserve](https://github.com/svenstaro/miniserve), built with pure Rust and [gpui-kit](https://github.com/longbridge/gpui-kit).

![Screenshot](screenshot.png)

## Features

- ✅ **Pure Rust Native UI** - GPU-accelerated rendering via `gpui-kit`, no WebView or Node.js runtime
- ✅ **Automatic Engine Management** - Automatically detect, download, and update the latest `miniserve` binary
- ✅ **Visual Configuration** - Configure common `miniserve` CLI options through an intuitive interface
- ✅ **One-Click Service Control** - Start, restart, or stop the HTTP file server with real-time status and logs
- ✅ **QR Code Sharing** - Instantly generate QR codes for LAN URLs so mobile devices can scan and access files
- ✅ **Persistent Configuration** - Automatically save settings (including path history, language, theme, and silent start) to `config.json`
- ✅ **Multi-Language Support** - Automatically uses English on non-Chinese locales (`LANG`/`LC_*`), with manual switching (English / Simplified Chinese) in Settings
- ✅ **System Tray & Autostart** - Minimize to tray, single-instance wake-up, launch at login, and optional silent start
- ✅ **Auto-Update** - Proxy fallback, minisign signature verification, and seamless updates for Windows Installer, Windows Portable, and Linux AppImage

## Download

Download the latest release from [Releases](https://github.com/ISuuuu/miniserve-gui/releases):

| Platform    | Installer                   | Portable                          |
| ----------- | --------------------------- | --------------------------------- |
| **Windows** | `-setup.exe` (NSIS)         | `_portable_x64.zip` (Auto-update) |
| **Linux**   | `.deb` (System Package)     | `.AppImage` (Universal Portable)  |

## Supported Options

| Category | Flag               | Description                                                     |
| -------- | ------------------ | --------------------------------------------------------------- |
| Basic    | `PATH`             | Directory path to serve (with history popover)                  |
|          | `-p, --port`       | Port to listen on (default `8080`, allows `1–65535`)            |
|          | `-i, --interfaces` | Interface to bind (`::` dual-stack or `127.0.0.1`)              |
| Security | `-a, --auth`       | `username:password` HTTP authentication                         |
|          | `-u, --upload`     | Allow visitors to upload files                                  |
|          | `-u -U`            | Allow creating directories                                      |
| Display  | `--color-scheme`   | Theme (`squirrel`, `archlinux`, `ayu-dark`, `zenburn`, `monokai`) |
|          | `--title`          | Custom page title                                               |
| Advanced | `-H, --hidden`     | Show hidden files (dotfiles)                                    |
|          | `--random-route`   | Generate a random route suffix                                  |
|          | `--readme`         | Automatically render `README.md` in directories                 |
|          | `-z`               | Enable ZIP archive download for directories                     |
|          | `--enable-webdav`  | Enable WebDAV protocol support                                  |

## Tech Stack

- **GUI**: [gpui-kit](https://github.com/longbridge/gpui-kit) (GPU-accelerated native Rust UI, no WebView / Node.js runtime)
- **System Tray**: `tray-icon` (native Win32 on Windows; GTK-free `ksni` D-Bus on Linux)
- **Core**: Pure Rust (`tokio`, `reqwest`, `qrcode`, `image`, `minisign-verify`, `sysproxy`)
- **Engine**: [miniserve](https://github.com/svenstaro/miniserve)

## Project Structure

```text
├── Cargo.toml                    # Workspace manifest
├── crates/
│   ├── miniserve-core/           # Pure Rust core library (no GUI deps)
│   │   └── src/
│   │       ├── config.rs         # ServerConfig persistence & legacy compat
│   │       ├── state.rs          # AppState, AppEvent, status types
│   │       ├── engine.rs         # miniserve binary check & download
│   │       ├── server.rs         # Subprocess lifecycle & batched logs
│   │       ├── http.rs           # Proxy resolution & fallback download
│   │       ├── autostart.rs      # Windows Run / Linux XDG autostart
│   │       ├── job_object.rs     # Windows Job Object cleanup
│   │       ├── portable_updater.rs # Portable zip update & helper CLI
│   │       ├── updater.rs        # Manifest fetch, minisign verify, install
│   │       ├── qr.rs             # In-memory QR image generation
│   │       ├── i18n.rs           # Simplified Chinese / English strings
│   │       └── utils.rs          # Paths, validation, IP & CLI args
│   ├── miniserve-app/            # Desktop binary (`miniserve-gui`)
│   │   ├── build.rs              # Windows icon & metadata embedding
│   │   └── src/
│   │       ├── main.rs           # Helper guard, single-instance, entry
│   │       ├── app.rs            # Root view & async event loop
│   │       ├── assets.rs         # Statically embedded icons
│   │       ├── single_instance.rs # Lock + Named Pipe / Unix socket wake
│   │       ├── tray.rs           # System tray & dynamic menu locale
│   │       ├── window_ctrl.rs    # Show / hide / activate helpers
│   │       └── ui/               # Header, config, status, log, modals
│   └── release-tool/             # Pure Rust signing & version sync CLI
├── packaging/
│   ├── icons/                    # App icons (32x32, 128x128, ico, png)
│   ├── windows/nsis/installer.nsi
│   └── linux/                    # .desktop, metainfo, deb/AppImage scripts
└── .github/workflows/
    ├── release.yml               # Release build, sign, and latest.json
    └── build-linux.yml           # Manual Linux package workflow
```

## Development

### Prerequisites

- Rust (stable toolchain)
- **Linux additional dev packages** (Ubuntu/Debian):

```bash
sudo apt-get install -y \
  libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libwayland-dev \
  libvulkan-dev libfontconfig1-dev libdbus-1-dev pkg-config
```

### Run

```bash
cargo run -p miniserve-app
```

### Test & Checks

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

### Release Build

```bash
cargo build --release -p miniserve-app
```

The single-file binary is output to `target/release/miniserve-gui(.exe)`.

## Upgrading from Tauri Versions

- Existing `config.json` and downloaded `miniserve` engine binaries are fully compatible and preserved at the same paths.
- Legacy Tauri releases (Windows NSIS Installer, Windows Portable, Linux AppImage) can update in-place directly to the `gpui-kit` release via the existing updater protocol.
- **Note**: The 3 preferences previously stored in WebView `localStorage` (**language**, **light/dark theme**, and **silent start**) cannot be read after removing WebView, so they reset to defaults on the first upgrade and are now persisted inside `config.json`. If you had both **Launch at Login** and **Silent Start** enabled in a legacy version, please re-enable **Silent Start** in Settings after upgrading.
- **Linux Runtime Note**: Because the new UI uses `gpui-kit` GPU rendering, running the Linux `.AppImage` or `.deb` requires `libvulkan1` (with a working Vulkan driver; VMs without hardware GPUs can install Mesa lavapipe / `mesa-vulkan-drivers`) plus `libxkbcommon-x11-0`, `libxcb1`, `libwayland-client0`, `libfontconfig1`, and `libdbus-1-3`.

## File Locations

Engine binary:

- **Windows (Installer)**: `%LOCALAPPDATA%/miniserve-gui/bin/miniserve.exe`
- **Windows (Portable)**: `<exe_dir>/data/bin/miniserve.exe`
- **Linux/macOS**: `~/.local/share/miniserve-gui/bin/miniserve`

Configuration JSON:

- **Windows (Installer)**: `%APPDATA%/miniserve-gui/config.json`
- **Windows (Portable)**: `<exe_dir>/data/config.json`
- **Linux/macOS**: `~/.config/miniserve-gui/config.json`

## License

MIT
