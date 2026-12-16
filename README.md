<div align="center">

# DesktopOrganizer

**An ultra-lightweight, pure-Rust glassmorphic desktop organizer & smart widget suite for Windows 11.**  
Built with **Pure Rust + Win32 + Direct2D + DirectComposition + DirectWrite + WinRT** — zero Electron, zero WebView2, ultra-low RAM (~15–25 MB).

[![Windows 11](https://img.shields.io/badge/Windows-11-0078D4?style=flat-square&logo=windows11&logoColor=white)](https://github.com/JustMeGoro/DesktopOrganizer/releases/latest)
[![Pure Rust](https://img.shields.io/badge/Pure_Rust-Direct2D_+_DirectComposition-CE422B?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Multi-Monitor](https://img.shields.io/badge/Multi--Monitor-Per--Monitor_DPI_v2-38bdf8?style=flat-square)](https://github.com/JustMeGoro/DesktopOrganizer/releases/latest)
[![Release](https://img.shields.io/github/v/release/JustMeGoro/DesktopOrganizer?style=flat-square&color=38bdf8)](https://github.com/JustMeGoro/DesktopOrganizer/releases/latest)

[**Download `installation.exe` (Latest Release)**](https://github.com/JustMeGoro/DesktopOrganizer/releases/latest) · [Features](#-features) · [Usage & Setup Guide](#-usage--configuration-guide) · [How It Works](#-how-it-works-under-the-hood) · [Build from Source](#-building-from-source)

<br />

<img src="docs/screenshots/desktop-overview.jpg" alt="DesktopOrganizer full desktop layout and Settings Control Center" width="100%" />

</div>

---

## Overview

**DesktopOrganizer** turns your Windows 11 desktop into a clean, organized, glassmorphic workspace inspired by Stardock Fences and mobile widget grids — without Electron's bloat.

Panels sit natively at the desktop layer (staying pinned through `Win+D` and `Win+M`), snap smoothly to a configurable smartphone-style grid with automatic collision avoidance, and come packaged in a **2.1 MB** single-file Windows installer.

### Widget Highlights

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/widget-clock-weather.png" alt="Clock and Weather widget" width="100%" /><br />
      <b>Clock & Live Weather</b> — responsive glass cards, editable city, automatic day/night icons
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/widget-media-player.jpg" alt="Now Playing Spotify widget" width="100%" /><br />
      <b>Now Playing (SMTC)</b> — live Spotify/YouTube controls, animated equalizer & 1-click source jump
    </td>
  </tr>
  <tr>
    <td colspan="2" align="center">
      <img src="docs/screenshots/widget-school-schedule.jpg" alt="Interactive Wide School Schedule widget" width="88%" /><br />
      <b>Interactive Timetable</b> — wide weekly grid or compact vertical view, live active-lesson indicator, or custom uploaded schedule image
    </td>
  </tr>
</table>

---

## ✨ Features

### 14 Built-in Widgets & Containers

| Panel | Description |
| :--- | :--- |
| **Icon Container** | Drag-and-drop file/app containers with live native Windows icons and auto-categorized desktop sorting |
| **Folder Portal** | Live-watched portal to any local folder (Desktop, Downloads, Documents, Projects) using `notify` filesystem watchers |
| **Quick Actions Dock** | Responsive scrollbar-free grid (`8×1`, `4×2`, `2×4`, `1×8`) for Explorer, Terminal, **Desktop Peek**, Recycle Bin, Empty Bin, Windows Settings, Lock PC, and App Settings |
| **Clock & Weather** | Live clock + date paired with real-time Open-Meteo weather, adaptive glass weather badge (scales cleanly to any aspect ratio), and clickable city picker |
| **Calendar & Tasks** | Interactive monthly/weekly calendar, local to-do items, and live **Google Calendar `.ics`** feed sync |
| **System Monitor** | Real-time CPU, RAM, Disk partitions, and toggleable Battery, CPU Temperature, GPU Usage, Network (↓/↑), and System Uptime — toggleable directly from the widget's gear menu or Settings |
| **Battery** | Standalone battery percentage, charging state, and estimated remaining time via Win32 Power API |
| **Now Playing (Media)** | System-wide Windows Media Control (WinRT SMTC) for Spotify, YouTube, Chrome, Edge, VLC — play/pause, next/previous, and click the source pill to focus the playing app |
| **Favorites Dock** | App launcher with auto-discovered Windows Start Menu apps and **iOS-style expandable 2×2 folders** (e.g., Office, School, Creative) |
| **School Schedule** | Full weekly timetable with current/next lesson countdown, wide & vertical modes, or custom timetable image upload |
| **Sticky Notes & Reminders** | Undated checklists plus free-form quick notes saved automatically |
| **Clipboard History** | Automatic text clipboard history (up to 25 items + pinned snippets) with 1-click copy |
| **Pomodoro Timer** | Focus / break presets with live circular progress ring |
| **Recent Items** | Quick access to recently opened files and apps launched from DesktopOrganizer |

### Smart Window & Desktop Management
- **Multi-Monitor Support (Per-Monitor DPI v2)**: Runs an independent hardware-accelerated DirectComposition desktop canvas on every connected monitor with independent DPI scaling and grid metrics. Switch any widget or container between monitors in one click from its header gear icon (`M1` / `M2` badges shown in Settings, plus a 1-click *Reset all to Monitor 1* recovery button). Disconnected monitor layouts are safely preserved until the display reconnects.
- **Per-Panel Settings Popover & Inline Renaming**: Every panel header features a compact gear button to switch monitors, toggle panel-specific options (e.g., System Monitor metrics, grid/list view, folder/city/schedule settings), or rename the panel inline. Automatically closes when clicking outside or switching apps.
- **Configurable Global Hotkey**: Press `Ctrl+Alt+P` (customizable in **Settings → Profiles & Desktop**) from anywhere to trigger **Desktop Peek** instantly.
- **Layout Backup (Export / Import)**: Export your complete desktop layout, profiles, and styling to a `.json` file and restore it anytime on any PC.
- **Desktop Peek ("Plocha")**: One click (or global hotkey) smoothly slides every panel off the nearest monitor edge at 60 FPS and reveals your native Windows desktop icons (without touching your wallpaper). Click the floating top-right return pill to slide everything back.
- **Smartphone-Style Desktop Grid**: Configurable columns, rows, gap, and outer margin. Dragging or resizing shows a subtle click-through grid preview and smoothly squeezes/shifts neighboring panels so windows **never overlap**.
- **Reactive Auto-Hide Taskbar Dodge**: Detects Windows 11 auto-hide taskbar popups with zero-redraw DirectComposition GPU animations, smoothly shrinking bottom panels out of the way and gliding them back when the taskbar hides.
- **Layout Profiles & Lock Mode**: Save complete desktop setups (e.g., *School*, *Work*, *Gaming*), overwrite or switch between them, and lock the desktop to prevent accidental drags or resizes.
- **Custom Glassmorphic Visual Studio**:
  - Smooth perceptual background transparency from **0% (solid opaque)** to **100% (crystal-clear glass)** with real-time drag preview.
  - Built-in themes plus a **Custom Color Studio** supporting **Solid** and **Multi-Angle Gradient** (`0°–360°`) backgrounds, live HSL sliders, native Windows full-spectrum color picker, custom accent colors, and automatic contrast text detection.
  - Crisp anti-aliased rounded corners (`4px–22px`) and vector Lucide icons rendered directly via Direct2D.

---

## 📦 Installation

### Option 1: One-Click Windows Installer (Recommended)
1. Go to the [**Latest GitHub Release**](https://github.com/JustMeGoro/DesktopOrganizer/releases/latest) and download **`installation.exe`** (~2.1 MB).
2. Run `installation.exe` — it installs cleanly for your user account (`%LOCALAPPDATA%\DesktopOrganizer`) with **no administrator UAC prompt required**.
3. On the final screen, choose whether to:
   - **Launch DesktopOrganizer** immediately.
   - **Start DesktopOrganizer automatically with Windows** (registers the installed production binary in `HKCU\...\Run` and stays synced with the in-app toggle).
4. Uninstall anytime via Windows **Settings → Apps → Installed apps** (automatically cleans up desktop shortcuts and the startup registry entry).

> **System Requirements:** Windows 11 (x64). Pure native Win32/Direct2D/DirectComposition — **no WebView2 or external runtime required**.

---

## 🧭 Usage & Configuration Guide

### 1. Opening the Control Center (Settings)
- **System Tray:** Right-click the **DesktopOrganizer** icon in the Windows notification tray (`^` near the clock):
  - **Settings...** — opens the Control Center window.
  - **Hide / Show Desktop** — toggles all panels on/off.
  - **Quit DesktopOrganizer** — saves layout, restores native desktop icons, and exits cleanly.
- **Quick Actions Widget:** Click the **Settings** tile directly on your desktop.

### 2. Navigating the Settings Hub
The Control Center is organized into 5 tabs:

1. **Widgets** — Enable or disable any of the 14 widgets with one click. Newly enabled widgets automatically find an open slot on the grid.
2. **Containers** — Create new **Icon Containers** or **Folder Portals** (linked to any local directory), rename panels, or run **Auto-Organize Desktop** to sort existing desktop items into *Programs*, *Folders*, and *Documents*.
3. **Desktop Grid** — Toggle **Grid Snap**, adjust **Columns**, **Rows**, **Gap**, **Outer Margin**, and **Auto-Hide Taskbar Padding**, or click **Auto-Arrange Panels** to pack everything cleanly inside your monitor's work area.
4. **Visuals & Style** — Pick a theme preset or switch to **Custom** to design your own **Solid** or **Gradient** glass look:
   - Drag the **Background Transparency** slider (`0%` solid → `100%` clear) for live real-time updates across all windows.
   - Adjust **Corner Radius**, **Accent Color**, **Border Contrast**, **Icon Size**, **Font Scale**, and **Grid Density**.
   - Click **Save & Apply** to persist your styling permanently.
5. **Profiles & Desktop**:
   - **Lock Layout** — Freezes panel positions/sizes and closes the hidden grid overlay to save ~35–40 MB RAM.
   - **Hide Native Desktop Icons** — Hides default Windows desktop icons cleanly while keeping your wallpaper intact.
   - **Start with Windows** — Toggles Windows startup registration (production build only, preventing broken dev-mode launches on reboot).
   - **Layout Profiles** — Save your current arrangement as a named profile, **Load** any profile with smooth animation, or **Overwrite** an existing profile (with confirmation).

### 3. Connecting Google Calendar (`.ics`)
1. Open [Google Calendar](https://calendar.google.com/) on the web.
2. Click the three dots next to your calendar → **Settings and sharing**.
3. Scroll to **Integrate calendar** and copy the **Secret address in iCal format** (`.ics` URL).
4. Paste the URL into **DesktopOrganizer → Settings → Widgets / Calendar** and save. Your upcoming events will automatically appear alongside local tasks.

### 4. Using Desktop Peek
- Click the **Desktop (`Plocha`)** button in the **Quick Actions** widget.
- All widgets smoothly glide off the nearest screen edges and your native Windows desktop icons appear.
- When you are done, click the floating **Return to Panels** pill in the top-right corner of the desktop (or use the tray icon) to hide native icons and slide all panels back into place.

### 5. Managing Favorites Dock & Folders
- Click the **`+`** button in the **Favorites Dock** header to pick from auto-discovered Windows Start Menu apps or browse for any `.exe` / `.lnk`.
- Group related apps (e.g., Word, Excel, PowerPoint) into expandable **2×2 folders** — clicking a folder expands it smoothly inside the panel.

### 6. Customizing the School Schedule
- Toggle between **Wide Weekly Grid** (days in rows, periods across columns — zero scrolling) and **Vertical Daily View** using the header button.
- Prefer a screenshot or photo of your own timetable? Upload any image in **Settings → Widgets → School Schedule** and switch between the interactive grid and your uploaded photo anytime.

---

## ⚙️ How It Works Under the Hood

### System Architecture

```mermaid
flowchart LR
    subgraph UI["Frontend (React 18 + TypeScript + Vite)"]
        direction TB
        W1["Single Desktop Canvas (desktop-canvas)\n1 shared WebView2 renderer · 14 lazy-loaded widgets\nBuilt-in Grid Guide & Desktop Peek Pill"]
        W2["Settings Control Center\n(On-demand window — freed on close)"]
    end

    subgraph IPC["Tauri v2 Bridge"]
        CMD["Async Commands (invoke)"]
        EVT["Live Events (emit / listen)"]
    end

    subgraph RUST["Rust Backend (src-tauri)"]
        direction TB
        STATE["AppState + Debounced Store\n(%APPDATA%/DesktopOrganizer/layout.json)"]
        GRID["Grid Engine (grid.rs)\nSnapping & Collision Squeezing"]
        WIN32["Win32 / DWM / Shell Layer\n(win32_desktop.rs)"]
        SYS["Native Integrations\nWinRT SMTC · sysinfo · notify · Open-Meteo · iCal"]
    end

    UI <--> IPC <--> RUST
    WIN32 --> OS["Windows 11 DWM & Desktop Shell\n(Progman / WorkerW / SysListView32)"]
```

### Key Technical Details

1. **Single-Canvas Architecture & Click-Through Desktop Gaps (v1.1.0)**
   - Instead of spawning a separate WebView2 renderer process for every widget (which previously used ~1.2 GB RAM across 17 processes), DesktopOrganizer renders **all widgets, the grid snap guide, and the Desktop Peek return pill inside one transparent desktop-layer WebView2 canvas (`desktop-canvas`)**.
   - A lightweight Win32 cursor hit-test worker (`GetCursorPos` + `set_ignore_cursor_events`) keeps empty spaces between widgets 100% click-through to the Windows desktop/wallpaper while instantly capturing mouse interaction, scrolling, and Windows Explorer drag-and-drop over any panel.
   - The canvas strips `WS_MINIMIZEBOX` (blocks `Win+M`), sets `WS_EX_TOOLWINDOW` (hides from Alt+Tab and Taskbar), attaches its Win32 owner (`GWLP_HWNDPARENT`) to the Windows Desktop host (`Progman`/`WorkerW` parent of `SHELLDLL_DefView`), and pins itself at `HWND_BOTTOM` so it survives `Win+D`.

2. **Per-Pixel Transparency & Artifact-Free Rounded Corners**
   - Instead of legacy Windows Acrylic (`SetWindowCompositionAttribute`) or `DwmExtendFrameIntoClientArea(-1)` — both of which cause opaque gray fallbacks or faint 90° corner triangles on desktop-owned Windows 11 windows — DesktopOrganizer uses Tauri's native DirectComposition `.transparent(true)` alpha sheet combined with `DWMWA_BORDER_COLOR = DWMWA_COLOR_NONE` and `DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_DONOTROUND`.
   - CSS draws smooth anti-aliased rounded corners at any radius (`4px–22px`) inset by `1px` to prevent DPI subpixel clipping at 125%/150% scaling, using a perceptual alpha curve (`effective = fill^2.15`) so `0%–100%` transparency feels visually linear.

3. **Hiding Native Desktop Icons Without Losing the Wallpaper**
   - On Windows 11, hiding `SHELLDLL_DefView` hides both icons and the desktop wallpaper. DesktopOrganizer explicitly keeps `SHELLDLL_DefView` visible (`SW_SHOW`) and toggles **only** its child `SysListView32` (`FolderView`) window.

4. **Butter-Smooth 120 FPS GPU Animations**
   - Panel dragging, 8-direction resizing, grid collision squeezing, profile switching, and Desktop Peek slide-out/in all run as GPU-accelerated CSS transitions inside the single canvas — completely eliminating multi-window Win32 flicker and `WM_SIZE` reflow stutter.

5. **RAM & CPU Engineering (~68% Lower RAM Footprint)**
   - **Single Renderer + Lean WebView2 Flags**: Passes `--renderer-process-limit=1 --process-per-site`, disables unused Chromium background features (sync, extensions, autofill, background networking, shader disk cache), and caps disk/media caches & V8 heap — cutting total working set from **~1,211 MB (17 processes) → ~385 MB (7 processes, 1 renderer)**, with the Rust host itself sitting at **~4.4 MB**.
   - **Win32 Working Set Trimming**: Calls `SetProcessWorkingSetSizeEx` after startup hydration, on Desktop Peek, and whenever the Settings window closes to immediately return unused pages to Windows.
   - **Lazy Widget Chunking (`React.lazy`)**: Only widgets currently active on your desktop are parsed and kept in memory (the 45 kB Settings UI is never loaded into the desktop canvas).
   - **Zero Idle Load When Hidden**: Entering Desktop Peek or hiding panels emits `"panels-paused"`, which suspends widget polling timers (`usePanelActive` hook) and pauses all CSS animations (`animation-play-state: paused`).
   - **Compact Release Build**: Compiled with `opt-level = "s"`, `lto = "thin"`, `codegen-units = 1`, `strip = true`, and `panic = "abort"`, yielding a **6.0 MB** standalone executable and a **2.1 MB** LZMA NSIS installer.

6. **Local Persistence**
   - All panels, profiles, custom colors, tasks, notes, and settings are stored in a single human-readable JSON file at:
     ```text
     %APPDATA%\DesktopOrganizer\layout.json
     ```
   - Window moves/resizes are written off the UI thread via a debounced saver (`1.2s`) so dragging never blocks Win32 `WndProc`.

---

## 🛠️ Building from Source

### Prerequisites
- **Windows 11** (or Windows 10 with WebView2 Runtime)
- **Node.js** 18+ (`npm`)
- **Rust** stable toolchain (`rustup` / `cargo`)
- **Visual Studio 2022 Build Tools** with *Desktop development with C++* (`link.exe` / Windows SDK)

### Development Mode
```powershell
git clone https://github.com/JustMeGoro/DesktopOrganizer.git
cd DesktopOrganizer
npm install
npm run tauri dev
```
*(Or simply double-click [`start-dev.cmd`](start-dev.cmd) on Windows.)*

### Production Build & NSIS Installer
```powershell
npm run tauri build -- --bundles nsis
```
The compiled installer is generated at:
```text
src-tauri/target/release/bundle/nsis/DesktopOrganizer_1.1.0_x64-setup.exe
```

---

## 📁 Project Structure

```text
DesktopOrganizer/
├── docs/screenshots/          # README showcase screenshots
├── src/                       # React 18 + TypeScript + Vite frontend
│   ├── App.tsx                # Canvas & Settings window router with React.lazy
│   ├── context/
│   │   └── CanvasContext.tsx  # Shared drag & overlay hit-test context
│   ├── theme.ts               # Theme presets, Custom Color Studio & WCAG contrast
│   ├── types.ts               # Shared TypeScript interfaces
│   ├── styles.css             # Responsive container-query glassmorphic styles
│   ├── hooks/
│   │   └── usePanelActive.ts  # Auto-pauses widget polling when desktop is hidden
│   └── components/            # DesktopCanvas, 14 widgets, and SettingsView
└── src-tauri/                 # Rust + Tauri v2 native backend
    ├── Cargo.toml             # Dependencies & optimized [profile.release]
    ├── tauri.conf.json        # Tauri v2 app & custom NSIS bundler config
    ├── nsis/                  # Custom NSIS hooks, Czech translations & branding BMPs
    └── src/
        ├── lib.rs             # Commands, window lifecycle, animations & tray menu
        ├── win32_desktop.rs   # Win32/DWM pinning, DeferWindowPos, SysListView32, autostart
        ├── grid.rs            # Smartphone-style grid snapping & collision squeezing
        ├── media.rs           # WinRT SMTC media controls & source window focusing
        ├── system_info.rs     # CPU, RAM, Disk & Win32 Battery telemetry
        ├── files.rs           # Desktop categorization, Start Menu discovery & recents
        ├── icons.rs           # Bounded GDI/Shell icon extractor (PNG base64)
        ├── calendar.rs        # Google Calendar .ics parser
        ├── weather.rs         # Open-Meteo geocoding & weather fetcher
        ├── clipboard.rs       # Win32 clipboard sequence watcher
        ├── quick_actions.rs   # Native Windows quick actions (Lock, Bin, Terminal, etc.)
        ├── models.rs          # Serde data models
        └── store.rs           # %APPDATA%\DesktopOrganizer\layout.json persistence
```

---

## 🧰 Tech Stack

- **Desktop Runtime:** [Tauri v2](https://v2.tauri.app/)
- **Backend:** Rust (`windows` 0.58 Win32/DWM/WinRT bindings, `sysinfo`, `notify`, `reqwest`, `chrono`, `image`)
- **Frontend:** React 18, TypeScript 5, Vite 6, Lucide Icons
- **Installer:** NSIS 3 (LZMA compression, per-user install, custom branding & startup hooks)
