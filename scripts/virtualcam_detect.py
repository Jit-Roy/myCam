#!/usr/bin/env python3
"""virtualcam_detect.py - Windows virtual camera detector."""
import json
import re
import subprocess
import sys
import winreg

# DirectShow category: CLSID_VideoInputDeviceCategory
DSHOW_VIDEO_INPUT = r"CLSID\{860BB310-5D01-11d0-BD3B-00A0C911CE86}\Instance"

NAME_PATTERN = re.compile(
    r"obs[\s\-_]*(virtual|camera)|virtual\s*(cam|camera|webcam)|\bvcam\b|manycam|xsplit|"
    r"snap\s*camera|splitcam|\bndi\b|droidcam|iriun|epoccam|\bcamo\b|e2esoft|"
    r"unity\s*video\s*capture|webcamoid|chromacam|mmhmm|streamlabs|alter\s*cam|"
    r"webcammax|webcam\s*splitter|logi\s*capture|nvidia\s*broadcast|prism\s*live|"
    r"vtube|camtwist|fake\s*cam|screen\s*capture|obsbot\s*virtual|vmix|wirecast|"
    r"kinect\s*virtual|youcam\s*virtual|v4l2loopback",
    re.I,
)

# Process names of common virtual-cam hosts (weak signal, lowercase)
PROCESS_HINTS = {
    "obs64.exe", "obs32.exe", "manycam.exe", "xsplit.core.exe", "xsplitbroadcaster.exe",
    "splitcam.exe", "snap camera.exe", "droidcam.exe", "droidcamx.exe", "iriunwebcam.exe",
    "camo studio.exe", "chromacam.exe", "mmhmm.exe", "ndi-webcam-input.exe",
    "streamlabs desktop.exe", "altercam.exe", "webcammax.exe", "nvidia broadcast.exe",
    "prismlive.exe", "vmix64.exe",
}

# Legit software-backed cameras you may want to allow (extend as needed)
ALLOWLIST = re.compile(r"windows\s*studio\s*effects", re.I)

THRESHOLD = 50


def run_ps(cmd: str):
    r = subprocess.run(
        ["powershell", "-NoProfile", "-NonInteractive", "-Command", cmd],
        capture_output=True, text=True, timeout=30,
    )
    return r.stdout.strip()


def pnp_cameras():
    out = run_ps(
        "Get-PnpDevice -Class Camera,Image -PresentOnly -ErrorAction SilentlyContinue | "
        "Select-Object FriendlyName,InstanceId,Manufacturer,Status | ConvertTo-Json -Compress"
    )
    if not out:
        return []
    try:
        data = json.loads(out)
        return data if isinstance(data, list) else [data]
    except Exception:
        return []


def dshow_software_filters():
    """Video-input filters registered in the registry = software filters (not hardware)."""
    found = []
    for hive, hive_name in ((winreg.HKEY_LOCAL_MACHINE, "HKLM"), (winreg.HKEY_CURRENT_USER, "HKCU")):
        for view, view_name in ((winreg.KEY_WOW64_64KEY, "64"), (winreg.KEY_WOW64_32KEY, "32")):
            path = r"SOFTWARE\Classes\\" + DSHOW_VIDEO_INPUT
            try:
                root = winreg.OpenKey(hive, path, 0, winreg.KEY_READ | view)
            except OSError:
                continue
            with root:
                i = 0
                while True:
                    try:
                        sub = winreg.EnumKey(root, i)
                    except OSError:
                        break
                    i += 1
                    try:
                        with winreg.OpenKey(root, sub, 0, winreg.KEY_READ | view) as k:
                            def val(n):
                                try:
                                    return winreg.QueryValueEx(k, n)[0]
                                except OSError:
                                    return None
                            found.append({
                                "name": val("FriendlyName"),
                                "clsid": val("CLSID"),
                                "device_path": val("DevicePath"),
                                "source": f"{hive_name}-{view_name}bit",
                            })
                    except OSError:
                        continue
    return found


def running_hint_processes():
    out = subprocess.run(["tasklist", "/FO", "CSV", "/NH"], capture_output=True, text=True).stdout
    names = {line.split('","')[0].strip('"').lower() for line in out.splitlines() if line}
    return sorted(names & PROCESS_HINTS)


def detect():
    devices = {}  # name -> {score, reasons}

    def add(name, score, reason):
        name = name or "<unnamed>"
        d = devices.setdefault(name, {"score": 0, "reasons": []})
        d["score"] += score
        d["reasons"].append(reason)

    for dev in pnp_cameras():
        name, iid = dev.get("FriendlyName"), (dev.get("InstanceId") or "")
        if name and ALLOWLIST.search(name):
            continue
        if name and NAME_PATTERN.search(name):
            add(name, 100, "name matches known virtual camera")
        bus = iid.split("\\", 1)[0].upper()
        if bus in ("SWD", "ROOT"):
            add(name, 60, f"software/root-enumerated device ({bus}\\)")
        elif bus not in ("USB", "PCI", "ACPI", "BTHENUM", "HDAUDIO", "") and bus:
            add(name, 20, f"unusual bus: {bus}")

    for f in dshow_software_filters():
        name = f["name"]
        if name and ALLOWLIST.search(name):
            continue
        if name and NAME_PATTERN.search(name):
            add(name, 100, f"known virtual name in DirectShow registry ({f['source']})")
        if not f["device_path"]:
            add(name, 50, f"software DirectShow filter, no hardware DevicePath ({f['source']})")

    procs = running_hint_processes()

    flagged = {n: d for n, d in devices.items() if d["score"] >= THRESHOLD}
    return {
        "virtual_camera_detected": bool(flagged),
        "flagged_devices": flagged,
        "all_scored_devices": devices,
        "suspicious_processes": procs,
    }


if __name__ == "__main__":
    if sys.platform != "win32":
        sys.exit("Windows only")
    result = detect()
    print(json.dumps(result, indent=2))
    sys.exit(1 if result["virtual_camera_detected"] else 0)

