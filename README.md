# PyCam - Virtual Camera Studio (PySide6)

A completely standalone, independent Python application for **Scene Compositing** and **Virtual Camera DirectShow Streaming**.

---

## Folder Structure

```text
PyCam\
├── main.py                     # Main application entry point
├── run.bat                     # Double-click launcher (windowless)
├── run.vbs                     # VBScript silent runner
├── PyCam.exe                   # Compiled launcher executable
├── README.md                   # Documentation
├── launcher.c                  # Launcher source (C, compiled to PyCam.exe)
├── launcher.rc                 # Resource file (icon binding for PyCam.exe)
├── core\                       # Core models & engine
│   ├── media_item.py           # Media decoder & layer model
│   ├── media_source.py         # Hardware & audio enumeration
│   ├── scene_model.py          # Scene & Z-index compositing
│   ├── virtualcam_ipc.py       # DirectShow shared memory IPC writer
│   ├── camera_cloak.py         # Automatic stealth & anti-detection manager
│   └── app_cache.py            # Persistent JSON state cache
├── ui\                         # UI presentation layer
│   ├── main_window.py          # Modern monochrome studio window
│   ├── video_canvas.py         # Interactive canvas with pinch gizmo & grey differentiation
│   ├── browser_dialog.py       # Embedded Chromium browser source dialog
│   ├── theme.py                # Strict grey/black/white stylesheet
│   └── icon_provider.py        # Vector SVG icon renderer
├── assets\
│   ├── icons\                  # Custom SVG & multi-resolution app icon assets
│   │   ├── app_icon.svg, app_icon.ico, app_icon.png
│   │   └── camera.svg, play.svg, pause.svg, plus.svg, check.svg, restart.svg...
│   └── driver\                 # Bundled DirectShow COM DLLs (100% standalone)
│       ├── pycam-module64.dll
│       ├── pycam-module32.dll
│       └── placeholder.png
└── scripts\                    # Admin utilities
    ├── apply_stealth_admin.bat
    ├── restore_default_admin.bat
    ├── build_assets.py
    ├── update_shortcut.py
    └── virtualcam_detect.py
```

---

## 100% Standalone (Zero External Dependencies)

The project bundles its own standalone DirectShow filter driver in `assets/driver/`.

- **Independent COM Registration:** Automatically registers `InprocServer32` in Windows pointing directly to `assets/driver/pycam-module64.dll`.
- **No OBS Required:** PyCam does not depend on any external OBS installation.

---

## Visual Design & UI Specifications

- **Strict Monochrome Palette:** Designed exclusively with deep black (`#090a0d`), differentiated studio canvas grey (`#1c1d25`), subtle charcoal/slate (`#121318`, `#20222a`), and clean white accents (`#ffffff`). Zero bright saturated colors.
- **Canvas Grey Differentiation:** Dark grey `#1c1d25` active stage, dashed center alignment guides, 14px corner L-brackets, and `#52576c` boundary border so empty vs occupied canvas space is immediately distinguishable.
- **Custom White SVG Tick:** When `Repeat / Loop` is enabled, a custom white checkmark vector (`check.svg`) is rendered inside the indicator box.
- **Zero Emojis:** All UI symbols are rendered using crisp, anti-aliased SVG vector icons.
- **Interactive Transform Gizmo & Actions:** 8-point resize bounding box with mathematically pinned opposite-anchor scaling, 360-degree rotation, and one-click alignment:
  - **Fit to Screen (`Ctrl+F`)**: Scales media proportionally to fit inside canvas bounds without distortion.
  - **Stretch to Screen (`Ctrl+S`)**: Stretches media to directly fill the entire canvas (`0, 0, width, height`), filling all edges.
  - **Center on Screen (`Ctrl+D`)**: Repositions media to the exact center without changing dimensions.
- **Media Playback & Duration Seeking:**
  - **Interactive Seek Bar (Scrubber)**: Click-to-seek and drag-to-seek across the entire video with live hover tooltips.
  - **Exact Duration Jump ("Play From")**: Type any specific timestamp (`HH:mm:ss`) to instantly jump to that exact point in long videos.
  - **Fine Scrubbing & Controls**: One-click Play/Pause (`Space`), Restart from beginning, and `[-10s]` / `[+10s]` step buttons.
  - **Real-Time Frame Preview**: Immediately decodes and renders the target frame on the canvas even while paused.
- **Camera Identity (Stealth Cloaking):** Disguises the virtual camera as any webcam name via the Identity dialog. Preserves your chosen name across restarts.

---

## How to Run

Double-click **`PyCam.exe`** or **`run.bat`**, or run:

```bash
python main.py
```