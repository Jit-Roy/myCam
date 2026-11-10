<div align="center">

<img src="assets/icons/app_icon.png" alt="PyCam Logo" width="160" />

<br />

<img src="assets/icons/pycam_title.svg" alt="PyCam" width="210" />

[![Platform](https://custom-icon-badges.demolab.com/badge/Platform-Windows%2010%20%7C%2011-0078D6?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/Jit-Roy/PyCam)
[![Python](https://img.shields.io/badge/Python-3.13-3776AB?style=for-the-badge&logo=python&logoColor=white)](https://www.python.org/)
[![PySide6](https://img.shields.io/badge/UI-PySide6-41CD52?style=for-the-badge&logo=qt&logoColor=white)](https://doc.qt.io/qtforpython-6/)
[![OpenCV](https://img.shields.io/badge/Video-OpenCV-5C3EE8?style=for-the-badge&logo=opencv&logoColor=white)](https://opencv.org/)
[![WebView2](https://img.shields.io/badge/Browser-WebView2-0078D7?style=for-the-badge&logo=googlechrome&logoColor=white)](https://developer.microsoft.com/en-us/microsoft-edge/webview2/)
[![Output](https://img.shields.io/badge/Output-DirectShow-1f2328?style=for-the-badge&logo=webrtc&logoColor=white)](https://github.com/Jit-Roy/PyCam)
[![PyInstaller](https://img.shields.io/badge/Build-PyInstaller-FFCC00?style=for-the-badge&logo=python&logoColor=black)](https://pyinstaller.org/)
[![License](https://img.shields.io/badge/License-MIT-222222?style=for-the-badge&logo=opensourceinitiative&logoColor=white)](LICENSE)
[![GitHub](https://img.shields.io/badge/GitHub-Jit--Roy%2FPyCam-181717?style=for-the-badge&logo=github&logoColor=white)](https://github.com/Jit-Roy/PyCam)

</div>

**PyCam** is a Windows virtual camera studio that lets you compose and manage multiple scenes with photos, looping videos, and live interactive browser sources on a configurable aspect-ratio canvas. It provides real-time layer transforms (move, resize, rotate, flip, fit, and center), video playback and seeking controls, audio device routing, customizable webcam identity cloaking, and live DirectShow virtual camera streaming for video calls, browsers, and streaming software.

<div align="center">

![PyCam Virtual Camera Studio](assets/screenshot.png)

</div>

---

## Prebuilt Release (Windows x64)

Download the prebuilt portable archive directly and run `PyCam\PyCam.exe` after extracting:

- **Direct Zip Download:** [PyCam-v1.0.0-win64.zip](https://github.com/Jit-Roy/PyCam/releases/download/v1.0.0/PyCam-v1.0.0-win64.zip)
- **All Releases:** [GitHub Releases](https://github.com/Jit-Roy/PyCam/releases)

## Running from Source

```bash
git clone https://github.com/Jit-Roy/PyCam.git
cd PyCam
pip install -r requirements.txt
python main.py
```

## Building the Executable

With all packages from `requirements.txt` installed, bundle the standalone Windows build using PyInstaller:

```bash
pyinstaller PyCam.spec --noconfirm
```

The built application will be output to `dist\PyCam\PyCam.exe`.

## Cache Location

PyCam stores its application cache and persistent session data under Windows Local AppData (`%LOCALAPPDATA%\PyCamStudio`, i.e., `C:\Users\<Username>\AppData\Local\PyCamStudio`):

- `app_state.json` (and `.bak`) — scenes, media sources, layer transforms, window geometry, and studio settings
- `PyCam\WebView2_UserData\` — browser source session data and WebView2 cache
- `driver\` — local DirectShow driver DLLs and standby placeholder image
