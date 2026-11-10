import os

base_dir = r"D:\Personal Projects\Clone Project"
exe_path = os.path.join(base_dir, "PyCam.exe")
ico_path = os.path.join(base_dir, "assets", "icons", "app_icon.ico")
lnk_path = os.path.join(base_dir, "PyCam.lnk")

vbs_script = f"""
Set oWS = WScript.CreateObject("WScript.Shell")
sLinkFile = "{lnk_path}"
Set oLink = oWS.CreateShortcut(sLinkFile)
oLink.TargetPath = "{exe_path}"
oLink.WorkingDirectory = "{base_dir}"
oLink.Description = "PyCam Virtual Camera Studio"
oLink.IconLocation = "{ico_path}, 0"
oLink.Save
"""
vbs_path = os.path.join(base_dir, "temp_create_lnk.vbs")
with open(vbs_path, "w", encoding="utf-8") as f:
    f.write(vbs_script)

import subprocess
subprocess.run(["cscript", "//nologo", vbs_path], check=True)
if os.path.exists(vbs_path):
    os.remove(vbs_path)

print("PyCam.lnk updated successfully pointing to PyCam.exe with custom icon!")

