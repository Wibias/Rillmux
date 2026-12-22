"""Generate every icon size from assets/app-icon-source.png.

That file is assets/logo.svg at 1024 pixels with transparent corners. After a
change to the SVG, export it again, then run this and generate-loading.py.
"""
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SOURCE = Image.open(ROOT / "assets" / "app-icon-source.png").convert("RGBA")
OUT = ROOT / "app" / "assets"


def sized(size: int) -> Image.Image:
    return SOURCE.resize((size, size), Image.LANCZOS)


sized(32).save(OUT / "32x32.png", optimize=True)
sized(128).save(OUT / "app-icon-128.png", optimize=True)

sizes = [16, 24, 32, 48, 64, 256]
icons = [sized(size) for size in sizes]
icons[-1].save(
    OUT / "icon.ico",
    sizes=[(size, size) for size in sizes],
    append_images=icons[:-1],
)
