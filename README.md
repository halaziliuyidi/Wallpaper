<div align="center">

# AuraWall

**English** | [简体中文](./README.zh-CN.md)

A pure, lightweight, high-performance **multi-monitor live & static wallpaper engine** for **Windows 10 / 11**, featuring a **modern light settings workspace**, **zero external decoder DLL dependencies**, **per-display audio & volume control**, and **smart per-monitor window occlusion auto-pause**.

![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011-0078D4?style=flat-square)
![Version](https://img.shields.io/badge/Version-1.0.0-2563EB?style=flat-square)
![Stack](https://img.shields.io/badge/Stack-Rust%20%2B%20Tauri%202%20%2B%20Direct3D%2011-0F172A?style=flat-square)

</div>

---

## Key Features

### 1. Independent Multi-Monitor Wallpapers
- **Real Physical Topology Canvas**: Automatically detects all connected displays with **Per-Monitor V2 DPI awareness** and EDID hardware identification, rendering an interactive scale preview of your multi-monitor layout.
- **Per-Screen Customization**: Assign completely different videos, animated GIFs, or static images to each monitor — or sync one wallpaper across all displays in a single click.
- **Hot-Plug & Explorer Self-Healing**: Listens for `WM_DISPLAYCHANGE` and `TaskbarCreated` broadcasts to seamlessly adapt when monitors are plugged/unplugged or when `explorer.exe` restarts.

### 2. Pure Native Rendering Pipeline (Zero External DLLs)
- **Hardware-Accelerated Video (`MP4 / WebM / MKV / MOV / AVI / WMV`)**: Powered directly by Windows **Media Foundation (`IMFMediaEngine` + `IMFDXGIDeviceManager`)** and **Direct3D 11 Flip-Model SwapChains (`DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL`)** — no 100 MB `libmpv.dll` or external codecs required.
- **Zero-Overhead Static Images (`PNG / JPG / JPEG / WebP / BMP`)**: Pre-composes images 1:1 to each monitor's exact physical resolution according to its individual scaling mode (`Fill` / `Fit` / `Stretch` / `Center`) and applies them via the native Windows `IDesktopWallpaper` COM interface (**0% runtime CPU / GPU**).
- **Animated GIF Support (`GIF`)**: Dedicated frame-timed Direct3D 11 swapchain renderer with live fit-mode switching.
- **Windows 11 24H2 / 25H2+ & Classic WorkerW Dual Compatibility**: Automatically detects Windows 11 Build 26100+/26200+ raised layered desktop (`WS_EX_NOREDIRECTIONBITMAP` on `Progman`) as well as classic Windows 10/11 `WorkerW`, keeping wallpapers cleanly layered behind desktop icons without black screens.

### 3. Per-Monitor Audio Switch & Live Volume Control
- **Independent Background Music Toggle**: Enable or mute video audio independently for each screen.
- **Real-Time Volume Slider (`0% – 100%`)**: Smoothly adjust audio output level per monitor with instant hardware response, paired with a global mute shortcut in the sidebar and system tray.

### 4. Smart Per-Monitor Occlusion & Power Auto-Pause
- **20×12 Union Grid Occlusion Detector**: Evaluates visible top-level application windows per display (accurately filtering out `DWMWA_CLOAKED` virtual-desktop or suspended UWP windows).
- **0% Resource Usage When Covered**: Whether a single maximized app/game or two side-by-side split windows cover a monitor beyond your configured threshold (default `85%`), AuraWall independently pauses video decoding and audio on **that specific monitor** while leaving uncovered monitors playing smoothly.
- **Lock Screen & Battery Saver Integration**: Optional automatic pausing when the workstation is locked (`Win + L`) or when a laptop switches to battery power.

### 5. Modern Light UI, Smart Onboarding & System Settings
- **Clean Light-Mode Workspace**: Crafted with React 19 and Tailwind CSS 4 for a crisp, distraction-free configuration experience, including drag-and-drop file assignment and automatic video poster thumbnails.
- **First-Run & Unconfigured Auto-Popup**: Automatically opens and focuses the settings workspace on first launch or whenever no valid wallpaper is configured; supports silent tray startup once configured.
- **Dedicated System Settings Module**:
  - Launch automatically at Windows sign-in (`HKCU\...\Run` registry integration with `--autostart`).
  - Start silently minimized to the system tray when wallpapers are already configured.
  - Configurable window close action (`Minimize to System Tray` vs `Quit Application`).
  - Global occlusion toggle, sensitivity presets (`75%` / `85%` / `95%`), frame rate cap (`30 / 60 / 120 FPS`), desktop restoration on exit, and one-click image/thumbnail cache cleanup.

---

## Supported Media & Scaling Modes

| Category | Formats | Rendering Backend | Audio Control | Occlusion Auto-Pause |
| :--- | :--- | :--- | :---: | :---: |
| **Video** | `.mp4`, `.webm`, `.mkv`, `.mov`, `.avi`, `.m4v`, `.wmv` | `IMFMediaEngine` + `D3D11 Flip SwapChain` | Yes (`On/Off` + `0–100%`) | Yes (`0% CPU/GPU`) |
| **Animated GIF** | `.gif` | `GifDecoder` + `D3D11 Flip SwapChain` | N/A | Yes (`0% CPU/GPU`) |
| **Static Image** | `.png`, `.jpg`, `.jpeg`, `.webp`, `.bmp` | `image` 1:1 Compose + `IDesktopWallpaper` COM | N/A | Native OS Static (`0%`) |

**Scaling Modes (Per Display)**:
- **Fill (Recommended)**: Uniformly scales and center-crops to fill the entire screen without distortion.
- **Fit**: Preserves full aspect ratio inside the screen with clean black letterboxing.
- **Stretch**: Stretches media to match exact display bounds.
- **Center**: Displays media at original pixel dimensions centered on screen.

---

## System Requirements

- **OS**: Windows 10 (64-bit, 1903+) or Windows 11 (including 22H2, 23H2, 24H2, and 25H2 Build 26200+)
- **Runtime**: Microsoft Edge WebView2 Runtime (pre-installed on Windows 10/11)
- **Graphics**: Any DirectX 10 / 11 compatible GPU

---

## Getting Started

### End Users (Release Binary / Installer)
1. Download the latest `v1.0.0` installer (`AuraWall_1.0.0_x64-setup.exe` or `.msi`) or portable package from **Releases**.
2. Launch **AuraWall** — on first run, the settings window opens automatically.
3. Click any monitor on the stage, choose a local **video** or **image** (or drag and drop a file directly onto the window), and customize scaling, background music, volume, and occlusion pause behavior.

### Build from Source

#### Prerequisites
- [Rust](https://rustup.rs/) (1.85+ stable, `x86_64-pc-windows-msvc`)
- [Node.js](https://nodejs.org/) (20+) & `pnpm`

```powershell
# 1. Install frontend dependencies
pnpm install

# 2. Run in development mode with live reload
pnpm tauri dev

# 3. Run Rust unit tests
cd src-tauri
cargo test
cd ..

# 4. Build production release binary & Windows installers
pnpm tauri build
```

---

## Project Architecture

```text
Wallpaper/
├── src/                                 # Modern Light UI (React 19 + TypeScript + Tailwind CSS 4)
│   ├── App.tsx                          # Main shell, drag-and-drop, onboarding banner & tray sync
│   ├── api.ts                           # Typed Tauri IPC command wrappers
│   ├── types.ts                         # Shared frontend/backend data models
│   └── components/
│       ├── MonitorStage.tsx             # Scale-accurate interactive multi-monitor canvas
│       ├── MonitorConfigPanel.tsx       # Per-display file, fit mode, audio/volume & occlusion panel
│       ├── LibraryView.tsx              # Wallpaper media library with thumbnails & quick apply
│       ├── SystemSettingsView.tsx       # Autostart, tray behavior, power/occlusion & FPS settings
│       └── Switch.tsx                   # Accessible light-mode toggle switch
└── src-tauri/                           # High-Performance Native Rust Engine
    └── src/
        ├── main.rs                      # Per-Monitor V2 DPI initialization
        ├── lib.rs                       # Single-instance guard, startup popup policy & system tray
        ├── config.rs                    # Persistent JSON config & library management
        ├── autostart.rs                 # Windows HKCU Run registry integration
        ├── commands.rs                  # Async non-blocking Tauri commands
        └── engine/
            ├── mod.rs                   # Multi-monitor session coordinator & 350ms state watchdog
            ├── monitors.rs              # Win32 physical monitor & EDID PnP enumeration
            ├── desktop_layer.rs         # Win11 24H2/25H2 Raised Progman + Classic WorkerW attacher
            ├── image_wallpaper.rs       # 1:1 image composition, MF frame thumbnailer & IDesktopWallpaper
            ├── video_player.rs          # D3D11 Flip SwapChain + IMFMediaEngine & GIF render threads
            └── occlusion.rs             # 20x12 bitmask union window occlusion & lock/battery detector
```

### Local Data Paths
- **Configuration**: `%APPDATA%\AuraWall\config.json`
- **Composed Image & Thumbnail Cache**: `%LOCALAPPDATA%\AuraWall\` (can be cleared anytime from **System Settings**)
