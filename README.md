<div align="center">

<img src="assets/icons/app_icon.png" alt="myCam Logo" width="160" />

<br />

<img src="assets/icons/mycam_title.svg" alt="myCam" width="210" />

[![Platform](https://custom-icon-badges.demolab.com/badge/Platform-Windows%2010%20%7C%2011-0078D6?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/Jit-Roy/myCam)
[![Rust](https://img.shields.io/badge/Rust-2024-DEA584?style=for-the-badge&logo=rust&logoColor=black)](https://www.rust-lang.org/)
[![egui](https://img.shields.io/badge/UI-eframe%20%2F%20egui-4A90E2?style=for-the-badge&logo=rust&logoColor=white)](https://github.com/emilk/egui)
[![Media Foundation](https://img.shields.io/badge/Video-Media%20Foundation-5C3EE8?style=for-the-badge&logo=windows&logoColor=white)](https://learn.microsoft.com/en-us/windows/win32/medfound/microsoft-media-foundation-sdk)
[![WebView2](https://img.shields.io/badge/Browser-WebView2-0078D7?style=for-the-badge&logo=googlechrome&logoColor=white)](https://developer.microsoft.com/en-us/microsoft-edge/webview2/)
[![Output](https://img.shields.io/badge/Output-DirectShow-1f2328?style=for-the-badge&logo=webrtc&logoColor=white)](https://github.com/Jit-Roy/myCam)
[![License](https://img.shields.io/badge/License-MIT-222222?style=for-the-badge&logo=opensourceinitiative&logoColor=white)](LICENSE)
[![GitHub](https://img.shields.io/badge/GitHub-Jit--Roy%2FmyCam-181717?style=for-the-badge&logo=github&logoColor=white)](https://github.com/Jit-Roy/myCam)

</div>

**myCam** is a Windows virtual camera studio built in pure Rust and `egui` that lets you compose and manage multiple scenes with photos, looping videos, and live interactive browser sources on a configurable aspect-ratio canvas. It provides real-time layer transforms (move, resize, rotate, flip, fit, and center), video playback speed and seeking controls, WASAPI audio device routing, customizable webcam identity cloaking, and live DirectShow virtual camera streaming for video calls, browsers, and streaming software.

<div align="center">

![myCam Virtual Camera Studio](assets/screenshot.png)

</div>

---

## Prebuilt Release (Windows x64)

Download the prebuilt portable archive directly and run `myCam\mycam.exe` after extracting:

- **Direct Zip Download:** [myCam-v1-win64.zip](https://github.com/Jit-Roy/myCam/releases/download/v1/myCam-v1-win64.zip)
- **All Releases:** [GitHub Releases](https://github.com/Jit-Roy/myCam/releases)

## Running from Source

```bash
git clone https://github.com/Jit-Roy/myCam.git
cd myCam
cargo run --release --bin mycam
```

## Building the Executable

With the Rust toolchain (MSVC Windows target) installed, build the standalone executable with:

```bash
cargo build --release --bin mycam
```

The built application (alongside `WebView2Loader.dll`) will be output to `target\release\mycam.exe`.

## Cache Location

myCam stores its application cache and persistent session data under Windows Local AppData (`%LOCALAPPDATA%\myCamStudio`, i.e., `C:\Users\<Username>\AppData\Local\myCamStudio`):

- `app_state.json` (and `.bak`) — scenes, media sources, layer transforms, window geometry, and studio settings
- `webview_profile\` — browser source session data and WebView2 cache
- `driver\` — local DirectShow driver DLLs and standby placeholder image
