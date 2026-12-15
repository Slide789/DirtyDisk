# Draws the app icon, the tray icons and assets/icon.svg from one shape: the sector map.
# Nine sectors in a 3x3 grid. The bottom-right one is the "dirty" sector in the signal colour
# (accent yellow in the app icon, status colour in the tray), the one above it is a dead sector
# shown only as an outline. Drawn per size on whole pixels, so every size stays sharp.
# Usage: python3 scripts/icons.py  (needs Pillow)
from PIL import Image, ImageDraw

BG, INK, DEAD, ACCENT = "#16140F", "#EDE6D6", "#4A443A", "#F2C230"
STATUS = {"good": "#9BC53D", "caution": "#F08A24", "bad": "#E5533D", "unknown": "#A69C88"}
DIRTY, DEAD_CELL = (2, 2), (1, 2)  # (row, column)


def layout(n):
    """Pixel boxes for the nine cells at size n: gap and margin one sixteenth, cells share the rest."""
    g = max(1, n // 16)
    c = (n - 4 * g) // 3
    m = (n - 3 * c - 2 * g) // 2  # leftover pixels go to the margin
    return g, [(m + k * (c + g), c) for k in range(3)]


def rects(n, signal):
    g, axis = layout(n)
    out = [(0, 0, n, n, BG, 0)]
    for r, (y, c) in enumerate(axis):
        for k, (x, _) in enumerate(axis):
            if (r, k) == DIRTY:
                out.append((x, y, c, c, signal, 0))
            elif (r, k) == DEAD_CELL:
                out.append((x, y, c, c, DEAD, g))  # outline of width g
            else:
                out.append((x, y, c, c, INK, 0))
    return out


def png(n, signal=ACCENT):
    im = Image.new("RGBA", (n, n))
    d = ImageDraw.Draw(im)
    for x, y, w, h, color, line in rects(n, signal):
        box = [x, y, x + w - 1, y + h - 1]
        if line:
            d.rectangle(box, outline=color, width=line)
        else:
            d.rectangle(box, fill=color)
    return im


def svg():
    parts = []
    for x, y, w, h, color, line in rects(16, ACCENT):
        if line:
            parts.append(f'  <rect x="{x + 0.5}" y="{y + 0.5}" width="{w - 1}" height="{h - 1}" fill="none" stroke="{color}"/>')
        else:
            parts.append(f'  <rect x="{x}" y="{y}" width="{w}" height="{h}" fill="{color}"/>')
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="1024" height="1024" '
            'shape-rendering="crispEdges">\n' + "\n".join(parts) + "\n</svg>\n")


if __name__ == "__main__":
    out = "src-tauri/icons/"
    for name, n in {"32x32.png": 32, "64x64.png": 64, "128x128.png": 128,
                    "128x128@2x.png": 256, "icon.png": 512}.items():
        png(n).save(out + name)
    ico = [16, 24, 32, 48, 64, 256]
    png(256).save(out + "icon.ico", sizes=[(n, n) for n in ico],
                  append_images=[png(n) for n in ico[:-1]])
    for name, color in STATUS.items():
        png(32, color).save(f"{out}tray/{name}.png")
    open("assets/icon.svg", "w").write(svg())
