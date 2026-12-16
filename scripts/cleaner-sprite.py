# Draws the cleaner on the self-test progress bar: a chubby, bald caretaker in a white
# vest and blue work trousers who pushes a street broom. Every body part is a simple
# shape (ellipse or capsule) that is lit from the top left and snapped to whole pixels,
# so the figure reads round without leaving the pixel style of the logo.
#
# Writes src/lib/components/cleaner-sprite.ts: a palette and one string per pixel row
# for every frame. Frames 0-3 are the walk cycle (contact, passing, contact, passing),
# the last frame is the waiting pose (leaning on the broom).
# CHARGE_FRAMES hold the easter egg: the caretaker running at the viewer.
# Usage: python3 scripts/cleaner-sprite.py [preview.png]  (preview needs Pillow;
# also writes preview-charge.png)
import math
import sys
from pathlib import Path

W, H = 36, 34  # sprite size in sprite pixels; the app shows it at 2x
GROUND = H - 1  # bottom row of the shoes / bristles

# Four tones per material, dark to light. Index 4 is an extra highlight where one exists.
RAMPS = {
    "skin": ["#6e4029", "#b06e48", "#d8976a", "#efbd93", "#fbe1c4"],
    "vest": ["#5f5a4f", "#aaa18c", "#ddd5c2", "#f4efe3"],
    "pants": ["#1b2230", "#2c374a", "#3f4e67", "#56698a"],
    "belt": ["#0f0d0a", "#1e1913", "#2e271f", "#433a2e"],
    "shoe": ["#0f0d0a", "#211b14", "#362d23", "#51453a"],
    "wood": ["#4a3119", "#76512c", "#a2763d", "#c79a5c"],
    "block": ["#3b2814", "#5e4222", "#84602f", "#a57c43"],
    "bristle": ["#7a5a0e", "#c39417", "#f2c230", "#fbe08a"],
}
DETAIL = {
    "eye": "#1a120c",
    "brow": "#6b4a33",
    "mouth": "#8a4c33",
    "buckle": "#f2c230",
    "stubble": "#b98a6a",
    "white": "#f4efe3",
    "maw": "#2a0d08",
    "tongue": "#b5423a",
}

LIGHT = (-0.55, -0.65, 0.53)  # from the top left, a bit in front


def norm(v):
    n = math.sqrt(sum(c * c for c in v))
    return tuple(c / n for c in v)


LIGHT = norm(LIGHT)


def tone(nx, ny, nz, ramp_len):
    """Lambert-ish light on a normal, mapped to a ramp index (no index 0: that is the outline)."""
    d = nx * LIGHT[0] + ny * LIGHT[1] + nz * LIGHT[2]
    if d > 0.86 and ramp_len > 4:
        return 4
    if d > 0.6:
        return 3
    if d > 0.15:
        return 2
    return 1


class Canvas:
    def __init__(self, w=W, h=H):
        # Per pixel: (material, tone index) or a detail colour name, plus a part id for outlines.
        self.w, self.h = w, h
        self.px = [[None] * w for _ in range(h)]
        self.part = [[0] * w for _ in range(h)]
        self.next_part = 1

    def put(self, x, y, value, part):
        if 0 <= x < self.w and 0 <= y < self.h:
            self.px[y][x] = value
            self.part[y][x] = part

    def ellipse(self, cx, cy, rx, ry, mat, clip=None, flat=0.0):
        part = self.next_part
        self.next_part += 1
        for y in range(self.h):
            for x in range(self.w):
                px, py = x + 0.5, y + 0.5
                u, v = (px - cx) / rx, (py - cy) / ry
                d = u * u + v * v
                if d > 1 or (clip and not clip(px, py)):
                    continue
                nz = math.sqrt(max(0.0, 1 - d)) + flat
                t = tone(u, v, nz, len(RAMPS[mat]))
                self.put(x, y, (mat, t), part)
        return part

    def blob(self, ellipses, mat, flat=0.0):
        """Union of ellipses (cx, cy, rx, ry) shaded as one soft body: each pixel takes the
        normal of the ellipse it sits deepest in, so the seams do not show."""
        part = self.next_part
        self.next_part += 1
        for y in range(self.h):
            for x in range(self.w):
                px, py = x + 0.5, y + 0.5
                best = None
                for cx, cy, rx, ry in ellipses:
                    u, v = (px - cx) / rx, (py - cy) / ry
                    d = u * u + v * v
                    if d <= 1:
                        nz = math.sqrt(1 - d)
                        if best is None or nz > best[2]:
                            best = (u, v, nz)
                if best:
                    u, v, nz = best
                    self.put(x, y, (mat, tone(u, v, nz + flat, len(RAMPS[mat]))), part)
        return part

    def capsule(self, x1, y1, x2, y2, r, mat, part=None):
        if part is None:
            part = self.next_part
            self.next_part += 1
        dx, dy = x2 - x1, y2 - y1
        L2 = dx * dx + dy * dy or 1e-9
        for y in range(self.h):
            for x in range(self.w):
                px, py = x + 0.5, y + 0.5
                t = max(0.0, min(1.0, ((px - x1) * dx + (py - y1) * dy) / L2))
                qx, qy = x1 + t * dx - px, y1 + t * dy - py
                dist = math.hypot(qx, qy)
                if dist > r:
                    continue
                # Cylinder normal: across the axis only.
                ox, oy = -qx / r, -qy / r
                nz = math.sqrt(max(0.0, 1 - ox * ox - oy * oy))
                self.put(x, y, (mat, tone(ox, oy, nz, len(RAMPS[mat]))), part)
        return part

    def rect(self, x, y, w, h, mat, t=2):
        part = self.next_part
        self.next_part += 1
        for yy in range(y, y + h):
            for xx in range(x, x + w):
                self.put(xx, yy, (mat, t), part)
        return part

    def dot(self, x, y, name):
        self.put(x, y, name, -1)

    def outline(self):
        """Silhouette pixels take the darkest tone of their material (no black lines); where a
        part lies behind another one it gets its shadow tone instead."""
        out = [row[:] for row in self.px]
        for y in range(self.h):
            for x in range(self.w):
                v = self.px[y][x]
                if not isinstance(v, tuple):
                    continue
                me = self.part[y][x]
                edge = None
                for ex, ey in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    nx, ny = x + ex, y + ey
                    if not (0 <= nx < self.w and 0 <= ny < self.h) or self.px[ny][nx] is None:
                        edge = 0  # silhouette: darkest tone
                        break
                    n = self.px[ny][nx]
                    if isinstance(n, tuple) and self.part[ny][nx] > me and n[0] != v[0]:
                        edge = 1  # a part in front of this one casts a soft line
                if edge is not None:
                    if edge == 0:
                        out[y][x] = (v[0], 0 if v[1] <= 2 else 1)
                    else:
                        out[y][x] = (v[0], min(v[1], 1))
        self.px = out


def figure(step, idle=False):
    """step 0-3 of the walk cycle; idle draws the waiting pose."""
    c = Canvas()
    bob = 0 if idle else (0, -1, 0, -1)[step]  # down on contact, up while passing
    jiggle = 0 if idle else (0, 1, 0, 1)[step]  # the belly lags one pixel behind the bob

    # --- legs (behind the body) ---------------------------------------------------
    hip_y = 25.5 + bob
    if idle:
        back_foot, front_foot = (11.5, 0), (15.0, 0)
    else:
        swing = (3.0, 0.0, -3.0, 0.0)[step]
        lift_front = (0, 0, 0, 1.2)[step]
        lift_back = (0, 1.2, 0, 0)[step]
        back_foot = (13.0 - swing, lift_back)
        front_foot = (13.8 + swing, lift_front)

    def leg(hx, foot):
        fx, lift = foot
        ay = GROUND - 2.2 - lift
        c.capsule(hx, hip_y, fx, ay, 2.3, "pants")
        # shoe: a flat ellipse, toes forward
        c.ellipse(fx + 1.2, GROUND - 0.6 - lift, 2.9, 1.7, "shoe", clip=lambda px, py, l=lift: py < GROUND + 1 - l)

    leg(11.8, back_foot)

    # --- back arm (mostly hidden behind the body) ----------------------------------
    if idle:
        hand_hi, hand_lo = (22.0, 13.5 + bob), (22.0, 16.5 + bob)
        broom_x = (22.0, 22.0)
    else:
        reach = (0.0, 1.5, 3.0, 1.5)[step]  # push the broom forward and back over one cycle
        hand_hi = (19.0 + reach * 0.5, 13.2 + bob)
        hand_lo = (21.6 + reach * 0.8, 17.0 + bob)
    c.capsule(15.0, 12.5 + bob, hand_hi[0], hand_hi[1], 1.6, "skin")

    # --- hips and trousers ------------------------------------------------------------
    c.ellipse(14.0, 24.0 + bob, 6.6, 3.6, "pants")
    leg(15.8, front_foot)

    # --- torso: vest over a big round belly -------------------------------------
    c.blob(
        [(12.4, 16.6 + bob, 6.2, 6.8), (15.6, 19.4 + bob + jiggle, 6.6, 5.4)],
        "vest",
    )
    # belt peeks out under the belly overhang
    y = round(24.4 + bob)
    for x in range(7, 15):
        if c.px[y][x] is not None and c.px[y][x][0] == "pants":
            c.put(x, y, ("belt", 2), -1)

    # deep vest neckline: a bit of chest shows under the chin
    c.ellipse(16.0, 12.6 + bob, 2.8, 2.0, "skin", flat=-0.1)
    # neck/double chin and head
    c.ellipse(15.2, 11.2 + bob, 3.6, 2.2, "skin")
    head = c.ellipse(14.4, 6.2 + bob, 4.7, 5.3, "skin")
    # ear on the left side of the head
    c.ellipse(10.6, 7.2 + bob, 1.3, 1.8, "skin")
    c.dot(10, 7 + bob, ("skin", 1))
    # nose sticks out to the right
    c.ellipse(19.0, 7.0 + bob, 1.4, 1.3, "skin")
    # face details
    c.dot(17, 6 + bob, "eye")
    c.dot(16, 4 + bob, "brow")
    c.dot(17, 4 + bob, "brow")
    c.dot(17, 9 + bob, "mouth")
    c.dot(18, 9 + bob, "mouth")
    # bald shine
    c.dot(12, 2 + bob, ("skin", 4))
    c.dot(13, 2 + bob, ("skin", 4))
    c.dot(12, 3 + bob, ("skin", 4))

    # --- broom ------------------------------------------------------------------
    if idle:
        top, bottom = (22.0, 8.0 + bob), (22.0, GROUND - 3.0)
        head_x = 22.0
    else:
        head_x = 27.5 + reach
        bottom = (head_x, GROUND - 3.0)
        dx, dy = hand_hi[0] - bottom[0], hand_hi[1] - bottom[1]
        k = 1 + 2.2 / math.hypot(dx, dy)
        top = (bottom[0] + dx * k, bottom[1] + dy * k)
    c.capsule(top[0], top[1], bottom[0], bottom[1], 0.75, "wood")
    # block and bristles; seen a little from the side, so it is wide
    bx = round(head_x - 4)
    c.rect(bx, GROUND - 3, 9, 2, "block", 2)
    c.rect(bx, GROUND - 3, 9, 1, "block", 3)
    c.rect(bx, GROUND - 1, 9, 2, "bristle", 2)
    for i in range(0, 9, 2):
        c.dot(bx + i, GROUND, ("bristle", 1))
    c.dot(bx + 8, GROUND - 1, ("bristle", 3))

    # --- front arm over everything, hands on the handle ----------------------------
    sh = (11.6, 13.0 + bob)
    elbow = (12.4, 17.6 + bob) if not idle else (14.0, 17.6 + bob)
    c.capsule(sh[0], sh[1], elbow[0], elbow[1], 1.9, "skin")
    c.capsule(elbow[0], elbow[1], hand_lo[0], hand_lo[1], 1.6, "skin")
    c.ellipse(hand_lo[0] + 0.3, hand_lo[1], 1.5, 1.4, "skin")
    c.ellipse(hand_hi[0] + 0.3, hand_hi[1], 1.4, 1.3, "skin")
    # vest strap over the shoulder
    c.capsule(12.4, 10.6 + bob, 11.6, 13.2 + bob, 0.9, "vest")

    c.outline()
    return c.px


CW, CH = 44, 54  # the charging caretaker, seen from the front


def charge(step):
    """The easter egg: the caretaker runs straight at the viewer, broom raised over his
    head, screaming. Two frames, one per stride; the app scales this one up to fill the
    screen, so it is drawn bigger than the walking sprite."""
    c = Canvas(CW, CH)
    g = CH - 1
    bob = (0, -1)[step]
    cx = 22.0

    # --- legs: one knee comes up towards the viewer, the other foot stays down ---------
    hip_y = 41.5 + bob

    def leg(hx, fx, foot_y, knee):
        if knee:
            c.capsule(hx, hip_y, fx, foot_y - 2.0, 3.2, "pants")
        else:
            c.capsule(hx, hip_y, fx, foot_y - 2.2, 2.7, "pants")
        c.ellipse(fx, foot_y - 0.6, 3.4 if knee else 3.0, 2.0, "shoe")

    if step == 0:
        leg(26.5, 28.0, g, False)
        leg(17.5, 16.5, g - 4, True)
    else:
        leg(17.5, 16.0, g, False)
        leg(26.5, 27.5, g - 4, True)
    c.ellipse(cx, 41.0 + bob, 10.0, 4.2, "pants")

    # --- arms up: shoulders, elbows out wide, hands on the handle over the head -------
    lh, rh = (8.5, 7.5 + bob), (35.0, 4.5 + bob)
    c.capsule(13.0, 27.5 + bob, 6.5, 19.0 + bob, 2.4, "skin")
    c.capsule(6.5, 19.0 + bob, lh[0], lh[1], 2.0, "skin")
    c.capsule(31.0, 27.5 + bob, 37.5, 17.5 + bob, 2.4, "skin")
    c.capsule(37.5, 17.5 + bob, rh[0], rh[1], 2.0, "skin")

    # --- broom over the head: handle from top left to the block on the right --------
    c.capsule(1.5, 9.0 + bob, 37.5, 3.8 + bob, 0.9, "wood")
    c.rect(37, 0, 3, 11, "block", 2)
    c.rect(37, 0, 1, 11, "block", 3)
    c.rect(40, 0, 3, 11, "bristle", 2)
    for i in range(0, 11, 2):
        c.dot(43, i, ("bristle", 1))
    c.dot(40, 0, ("bristle", 3))
    c.dot(40, 1, ("bristle", 3))

    # --- torso: white vest over the belly, shoulders bare ---------------------------
    c.ellipse(13.5, 27.5 + bob, 3.6, 3.0, "skin")
    c.ellipse(30.5, 27.5 + bob, 3.6, 3.0, "skin")
    c.blob([(cx, 30.5 + bob, 8.6, 6.4), (cx, 35.5 + bob, 10.6, 6.6)], "vest")
    c.ellipse(cx, 26.6 + bob, 3.4, 2.2, "skin", flat=-0.1)
    y = round(41.2 + bob)
    for x in range(12, 33):
        if c.px[y][x] is not None and c.px[y][x][0] == "pants":
            c.put(x, y, ("belt", 2), -1)
    c.dot(21, y, "buckle")
    c.dot(22, y, "buckle")

    # --- head: big, bald, furious ---------------------------------------------------
    c.ellipse(cx, 24.0 + bob, 5.4, 2.4, "skin")  # double chin
    c.ellipse(13.4, 15.5 + bob, 1.7, 2.5, "skin")  # ears
    c.ellipse(30.6, 15.5 + bob, 1.7, 2.5, "skin")
    c.ellipse(cx, 14.6 + bob, 8.2, 9.2, "skin")
    c.dot(13, 15 + bob, ("skin", 1))
    c.dot(30, 15 + bob, ("skin", 1))
    for x, y in ((17, 7), (18, 7), (17, 8), (19, 6)):  # bald shine
        c.dot(x, y + bob, ("skin", 4))
    # brows slanting down to the middle
    for x, y in ((16, 11), (17, 11), (18, 12), (19, 12), (20, 13)):
        c.dot(x, y + bob, "brow")
        c.dot(43 - x, y + bob, "brow")
    # wide eyes, small pupils staring at you
    for x in (17, 18, 19):
        c.dot(x, 14 + bob, "white")
        c.dot(43 - x, 14 + bob, "white")
    c.dot(18, 15 + bob, "white")
    c.dot(25, 15 + bob, "white")
    c.dot(19, 14 + bob, "eye")
    c.dot(24, 14 + bob, "eye")
    # nose
    c.ellipse(cx, 17.6 + bob, 1.7, 1.5, "skin")
    # mouth wide open, top teeth and a tongue
    mouth = (cx, 21.2 + bob, 3.6, 2.3)
    for y in range(c.h):
        for x in range(c.w):
            u, v = (x + 0.5 - mouth[0]) / mouth[2], (y + 0.5 - mouth[1]) / mouth[3]
            if u * u + v * v <= 1:
                c.dot(x, y, "maw")
    top = round(mouth[1] - mouth[3] + 0.5)
    for x in range(19, 25):
        if c.px[top][x] == "maw":
            c.dot(x, top, "white")
    c.dot(21, top + 3, "tongue")
    c.dot(22, top + 3, "tongue")
    # stubble on the chin
    for x, y in ((18, 24), (20, 25), (23, 25), (25, 24)):
        c.dot(x, y + bob, "stubble")

    c.outline()
    return c.px


def char_table():
    keys = []
    for mat, ramp in RAMPS.items():
        for i, col in enumerate(ramp):
            keys.append(((mat, i), col))
    for name, col in DETAIL.items():
        keys.append((name, col))
    chars = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789"
    table = {}
    used = {}
    for i, (k, col) in enumerate(keys):
        table[k] = chars[i]
        used[chars[i]] = col
    return table, used


def encode(frames):
    table, colours = char_table()
    out = []
    for px in frames:
        rows = []
        for row in px:
            rows.append("".join("." if v is None else table[v] for v in row))
        out.append(rows)
    return out, colours


def main():
    frames = [figure(s) for s in range(4)] + [figure(0, idle=True)]
    rows, colours = encode(frames)
    charge_rows, _ = encode([charge(s) for s in range(2)])
    used = sorted({ch for f in rows + charge_rows for r in f for ch in r if ch != "."})
    palette = {ch: colours[ch] for ch in used}
    lines = [
        "// Generated by scripts/cleaner-sprite.py. Do not edit by hand.",
        "// One string per pixel row; '.' is transparent. Frames 0-3: walk cycle, 4: waiting.",
        "// CHARGE_FRAMES: the easter egg, two strides running at the viewer.",
        f"export const SPRITE_W = {W};",
        f"export const SPRITE_H = {H};",
        "export const PALETTE: Record<string, string> = {",
    ]
    lines += [f"  {ch}: '{col}'," for ch, col in palette.items()]
    lines.append("};")
    lines.append("export const FRAMES: string[][] = [")
    for f in rows:
        lines.append("  [")
        lines += [f"    '{r}'," for r in f]
        lines.append("  ],")
    lines.append("];")
    lines.append(f"export const CHARGE_W = {CW};")
    lines.append(f"export const CHARGE_H = {CH};")
    lines.append("export const CHARGE_FRAMES: string[][] = [")
    for f in charge_rows:
        lines.append("  [")
        lines += [f"    '{r}'," for r in f]
        lines.append("  ],")
    lines.append("];")
    root = Path(__file__).resolve().parent.parent
    (root / "src/lib/components/cleaner-sprite.ts").write_text("\n".join(lines) + "\n")

    if len(sys.argv) > 1:
        from PIL import Image

        s = 10
        im = Image.new("RGB", (len(rows) * (W + 2) * s, H * s), "#16140f")
        for i, f in enumerate(rows):
            for y, r in enumerate(f):
                for x, ch in enumerate(r):
                    if ch != ".":
                        x0 = (i * (W + 2) + x) * s
                        im.paste(palette[ch], (x0, y * s, x0 + s, y * s + s))
        im.save(sys.argv[1])
        im = Image.new("RGB", (len(charge_rows) * (CW + 2) * s, CH * s), "#16140f")
        for i, f in enumerate(charge_rows):
            for y, r in enumerate(f):
                for x, ch in enumerate(r):
                    if ch != ".":
                        x0 = (i * (CW + 2) + x) * s
                        im.paste(palette[ch], (x0, y * s, x0 + s, y * s + s))
        im.save(sys.argv[1].replace(".png", "-charge.png"))


if __name__ == "__main__":
    main()
