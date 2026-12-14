# Draws the four tray icons (one per status) from the app icon's shapes.
# Usage: python3 scripts/tray-icons.py  (needs Pillow)
from PIL import Image, ImageDraw

COLORS = {"good": "#9BC53D", "caution": "#F08A24", "bad": "#E5533D", "unknown": "#A69C88"}
S = 512
for name, color in COLORS.items():
    im = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    d.rectangle([24, 8, S - 24, S - 8], fill="#201D17", outline="#EDE6D6", width=36)
    d.ellipse([136, 70, 376, 310], outline="#EDE6D6", width=36)
    d.ellipse([226, 160, 286, 220], fill="#EDE6D6")
    # Status band at the bottom, like the hazard band of the app icon.
    d.rectangle([42, 340, S - 42, S - 26], fill=color)
    d.line([42, 340, S - 42, 340], fill="#EDE6D6", width=20)
    for size in (32,):
        im.resize((size, size), Image.LANCZOS).save(f"src-tauri/icons/tray/{name}.png")
