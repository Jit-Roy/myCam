# Decoy - Virtual Camera Studio (PySide6)

A completely standalone, independent Python application for **Scene Compositing** and **Virtual Camera DirectShow Streaming**, reverse-engineered using the **REA (Reverse Engineer Anything)** analysis suite.

---

## Folder Structure

```text
D:\Personal Projects\Clone Project\
├── main.py                     # Main application entry point
├── run.bat                     # Double-click launcher (windowless)
├── run.vbs                     # VBScript silent runner
├── README.md                   # Documentation
├── Decoy.lnk                   # Desktop & local shortcut
├── core\                       # Core models & engine
│   ├── media_item.py           # Media decoder & layer model
│   ├── media_source.py         # Hardware & audio enumeration
│   ├── scene_model.py          # Scene & Z-index compositing
│   ├── virtualcam_ipc.py       # DirectShow shared memory IPC writer
│   └── camera_cloak.py         # Automatic stealth & anti-detection manager
├── ui\                         # UI presentation layer
│   ├── main_window.py          # Modern monochrome studio window
│   ├── video_canvas.py         # Interactive canvas with pinned gizmo & grey differentiation
│   ├── theme.py                # Strict grey/black/white stylesheet
│   └── icon_provider.py        # Vector SVG icon renderer
├── assets\
│   ├── icons\                  # Custom SVG & multi-resolution app icon assets
│   │   ├── app_icon.svg, app_icon.ico, app_icon.png (Decoy stealth detective logo)
│   │   ├── camera.svg, play.svg, pause.svg, plus.svg, check.svg, restart.svg...
│   └── driver\                 # Bundled DirectShow COM DLLs (100% standalone)
│       ├── obs-virtualcam-module64.dll
│       ├── obs-virtualcam-module32.dll
│       └── placeholder.png
└── scripts\                    # Admin utilities
    ├── apply_stealth_admin.bat
    ├── restore_default_admin.bat
    └── virtualcam_detect.py
```

---

## 100% Standalone (Zero External Dependencies)

The project bundles its own standalone DirectShow filter driver in `assets/driver/`. 

- **Independent COM Registration:** Automatically registers `InprocServer32` in Windows pointing directly to `assets/driver/obs-virtualcam-module64.dll`.
- **Safe to Delete OBS:** You can safely uninstall or completely delete any external OBS installation without affecting Decoy in any way.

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
- **Media Playback & Duration Seeking (OBS Studio Architecture):**
  - **Interactive Seek Bar (Scrubber)**: Click-to-seek (`AbsoluteSliderClicked`) and drag-to-seek across the entire video with live hover tooltips.
  - **Exact Duration Jump ("Play From")**: Type any specific timestamp (`HH:mm:ss`) to instantly jump to that exact point in long videos.
  - **Fine Scrubbing & Controls**: One-click Play/Pause (`Space`), Restart from beginning, and `[-10s]` / `[+10s]` step buttons.
  - **Real-Time Frame Preview**: Immediately decodes and renders the target frame on the canvas even while paused.
- **Stealth Cloaking:** Automatically disguises the virtual camera as your real connected hardware camera (`USB2.0 HD UVC WebCam`) on startup.

---

## How to Run

Double-click the **`Decoy`** shortcut on your Desktop, or run:

```bash
python main.py
```
