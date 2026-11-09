import os
import re
import subprocess
from PySide6.QtCore import Qt, QSize
from PySide6.QtGui import QImage, QPainter
from PySide6.QtSvg import QSvgRenderer
from PIL import Image

base_dir = r"D:\Personal Projects\Clone Project"
svg_path = os.path.join(base_dir, "assets", "icons", "app_icon.svg")
png_path = os.path.join(base_dir, "assets", "icons", "app_icon.png")
ico_path = os.path.join(base_dir, "assets", "icons", "app_icon.ico")

with open(svg_path, "r", encoding="utf-8") as f:
    svg_content = f.read()

# Update viewBox to 295 225 650 650 (perfect 100% full bleed square)
new_svg = re.sub(r'viewBox="[^"]+"', 'viewBox="295 225 650 650"', svg_content)
with open(svg_path, "w", encoding="utf-8") as f:
    f.write(new_svg)

print("Updated app_icon.svg with viewBox='295 225 650 650'")

# Render to 512x512 PNG
renderer = QSvgRenderer(svg_path)
qimg = QImage(512, 512, QImage.Format_ARGB32_Premultiplied)
qimg.fill(Qt.transparent)
painter = QPainter(qimg)
renderer.render(painter)
painter.end()
qimg.save(png_path, "PNG")

pil_img = Image.open(png_path)
bbox = pil_img.getbbox()
print(f"Generated app_icon.png: size={pil_img.size}, bbox={bbox}")

# Generate multi-size ICO
sizes = [(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
pil_img.save(ico_path, format="ICO", sizes=sizes)
print(f"Generated multi-res app_icon.ico with sizes: {sizes}")

# Recompile Decoy.exe if gcc/windres are available
rc_path = os.path.join(base_dir, "launcher.rc")
res_path = os.path.join(base_dir, "launcher.res")
c_path = os.path.join(base_dir, "launcher.c")
exe_path = os.path.join(base_dir, "Decoy.exe")

try:
    cmd1 = ["windres", rc_path, "-O", "coff", "-o", res_path]
    subprocess.run(cmd1, cwd=base_dir, check=True)
    cmd2 = ["gcc", "-municode", "-mwindows", c_path, res_path, "-o", exe_path, "-s", "-O2"]
    subprocess.run(cmd2, cwd=base_dir, check=True)
    print("Recompiled Decoy.exe successfully with new icon!")
except Exception as e:
    print(f"Recompilation warning: {e}")

