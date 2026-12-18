# Draws the small pictures the README uses between and below its sections:
#   docs/readme/sweep.gif    the caretaker from the self-test bar sweeps a floor clean
#   docs/readme/divider.svg  a strip of the Optimize block map, used as a section divider
# Both are language-free, so README.md and README.de.md share them.
# The caretaker comes straight from scripts/cleaner-sprite.py, so he stays in sync
# with the app. Usage: python3 scripts/readme-art.py  (needs Pillow)
import importlib.util
import random
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "docs/readme"

spec = importlib.util.spec_from_file_location("sprite", ROOT / "scripts/cleaner-sprite.py")
sprite = importlib.util.module_from_spec(spec)
spec.loader.exec_module(sprite)

BG = "#16140f"
LINE = "#332f26"
ACCENT = "#f2c230"
ACCENT_HI = "#fbe08a"
DUST = ["#5a5246", "#3e392f"]


def hexrgb(h):
    return tuple(int(h[i : i + 2], 16) for i in (1, 3, 5))


def sweep_gif():
    S = 2  # screen pixels per sprite pixel, as in the app
    W, H = 800, 80
    floor_h = 10
    floor_y = H - 12
    frames_px = [sprite.figure(s) for s in range(4)] + [sprite.figure(0, idle=True)]
    table, colours = sprite.char_table()
    inv = {k: hexrgb(colours[c]) for k, c in table.items()}

    rnd = random.Random(7)
    specks = [(rnd.randrange(2, W - 2), rnd.randrange(floor_y + 2, floor_y + floor_h - 2), rnd.choice(DUST)) for _ in range(260)]

    sw = sprite.W * S
    tip = 31 * S  # broom bristles sit near the right edge of the sprite
    walk_px = 6  # screen pixels per gif frame
    start_x = 0
    end_x = W - sw - 8
    steps = (end_x - start_x) // walk_px
    hold = 30  # waiting pose at the end, then the floor resets

    images, durations = [], []

    def frame(x, pose, edge):
        im = Image.new("RGB", (W, H), BG)
        px = im.load()
        # floor: border, dust where not yet swept, yellow where swept
        for xx in range(W):
            px[xx, floor_y] = hexrgb(LINE)
            px[xx, floor_y + floor_h - 1] = hexrgb(LINE)
        for xx in (0, W - 1):
            for yy in range(floor_y, floor_y + floor_h):
                px[xx, yy] = hexrgb(LINE)
        for sx, sy, c in specks:
            if sx > edge:
                px[sx, sy] = hexrgb(c)
        if edge > 1:
            im.paste(hexrgb(ACCENT), (1, floor_y + 1, min(edge, W - 1), floor_y + floor_h - 1))
            im.paste(hexrgb(ACCENT_HI), (1, floor_y + 1, min(edge, W - 1), floor_y + 3))
        # the caretaker stands on the floor's top edge
        top = floor_y - sprite.H * S + 2
        for y, row in enumerate(frames_px[pose]):
            for xx, v in enumerate(row):
                if v is None:
                    continue
                X, Y = x + xx * S, top + y * S
                if 0 <= X and X + S <= W:
                    im.paste(inv[v], (X, Y, X + S, Y + S))
        return im

    for i in range(steps + 1):
        x = start_x + i * walk_px
        images.append(frame(x, (i // 4) % 4, x + tip))
        durations.append(40)
    for _ in range(hold):
        images.append(frame(end_x, 4, W))
        durations.append(40)
    images[-1:] = [images[-1]]
    durations[-1] = 1400

    pal = [frame(end_x, 4, W).convert("P", palette=Image.ADAPTIVE, colors=64)]
    out = [im.quantize(palette=pal[0], dither=Image.Dither.NONE) for im in images]
    OUT.mkdir(parents=True, exist_ok=True)
    out[0].save(OUT / "sweep.gif", save_all=True, append_images=out[1:], duration=durations, loop=0, optimize=True, disposal=1)


def divider_svg():
    # one row of the Optimize block map: free, used, a few fragmented, system in front
    cell, gap, n = 8, 2, 80
    rnd = random.Random(3)
    colours = []
    for i in range(n):
        if i < 4:
            colours.append("#5d86c4")  # system area (MFT)
            continue
        r = rnd.random()
        if r < 0.08:
            colours.append("#e5533d")  # fragmented
        elif r < 0.5:
            colours.append("#8a7f6a")  # used
        else:
            colours.append("#2e2a22")  # free
    colours[-3:] = [ACCENT] * 3
    w = n * (cell + gap) - gap
    rects = "".join(f'<rect x="{i * (cell + gap)}" y="0" width="{cell}" height="{cell}" fill="{c}"/>' for i, c in enumerate(colours))
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{cell}" viewBox="0 0 {w} {cell}" shape-rendering="crispEdges">{rects}</svg>\n'
    (OUT / "divider.svg").write_text(svg)


if __name__ == "__main__":
    sweep_gif()
    divider_svg()
