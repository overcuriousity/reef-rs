"""The corals' portraits in the shop, 96 x 96: small solid models, lit from the upper left and put
on a few steps of colour. Each is drawn after photographs of a whole colony in the trade:
docs/art/review/references for Pocillopora and Xenia."""

import math
import random

from PIL import Image

from tools.sprite_art.core import Asset

SIZE = 96
LIGHT = tuple(v / math.sqrt(0.45**2 + 0.7**2 + 0.62**2) for v in (-0.45, -0.7, 0.62))

# Steps of colour from shade to light.
RAMPS = {
    "pocillopora_pink": ((74, 34, 58), (112, 54, 80), (150, 78, 102), (184, 105, 126), (208, 134, 148), (228, 168, 174), (244, 206, 204)),
    "pocillopora_green": ((30, 54, 38), (48, 82, 48), (70, 112, 60), (96, 144, 76), (126, 172, 96), (162, 198, 124), (206, 224, 168)),
    "pocillopora_brown": ((52, 34, 28), (80, 54, 38), (108, 78, 50), (138, 104, 68), (164, 130, 90), (192, 160, 118), (224, 202, 164)),
    "xenia_cream": ((66, 52, 58), (102, 84, 84), (140, 120, 112), (176, 156, 140), (206, 188, 166), (230, 216, 194), (248, 240, 224)),
    "montipora_orange": ((70, 32, 28), (112, 52, 34), (154, 76, 38), (192, 104, 48), (218, 134, 66), (234, 168, 102), (250, 220, 178)),
    "montipora_green": ((28, 50, 40), (44, 78, 50), (66, 110, 58), (92, 142, 70), (122, 172, 86), (160, 200, 118), (222, 240, 182)),
    "montipora_purple": ((44, 30, 66), (70, 48, 98), (98, 70, 128), (126, 94, 156), (154, 122, 180), (184, 156, 204), (228, 212, 240)),
}
# A two by two pattern that breaks the edge between two steps of colour.
DITHER = ((-0.18, 0.06), (0.18, -0.06))


class Model:
    """A picture with the depth and brightness of the nearest surface at each pixel."""

    def __init__(self):
        self.z = [[-1e9] * SIZE for _ in range(SIZE)]
        self.tone = [[None] * SIZE for _ in range(SIZE)]

    def put(self, x, y, z, tone):
        i, j = math.floor(x), math.floor(y)
        if 0 <= i < SIZE and 0 <= j < SIZE and z > self.z[j][i]:
            self.z[j][i] = z
            self.tone[j][i] = tone

    def ball(self, x, y, z, r, lift=0.0, bump=None):
        for j in range(math.floor(y - r), math.ceil(y + r) + 1):
            for i in range(math.floor(x - r), math.ceil(x + r) + 1):
                dx, dy = (i + 0.5 - x) / r, (j + 0.5 - y) / r
                q = dx * dx + dy * dy
                if q > 1:
                    continue
                nz = math.sqrt(1 - q)
                lit = max(0.0, dx * LIGHT[0] + dy * LIGHT[1] + nz * LIGHT[2])
                self.put(i + 0.5, j + 0.5, z + nz * r, lit + lift + (bump(i, j) if bump else 0))

    def image(self, name, reach=9.0, depth=0.3, outline=True):
        """The picture: a surface a little behind its neighbours is darker beside them, and one
        further back in the model darker as a whole."""
        ramp = RAMPS[name]
        out = Image.new("RGBA", (SIZE, SIZE))
        seen = [v for row in self.z for v in row if v > -1e8]
        near, far = max(seen), min(seen)
        for j in range(SIZE):
            for i in range(SIZE):
                tone = self.tone[j][i]
                if tone is None:
                    continue
                z = self.z[j][i]
                tone -= depth * (near - z) / max(1e-6, near - far)
                edge = False
                for di, dj in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    a, b = i + di, j + dj
                    step = self.z[b][a] - z if 0 <= a < SIZE and 0 <= b < SIZE else -1e9
                    if step > 2.5:
                        tone -= 0.22 * min(1.0, step / reach)
                    if step < -1e8 and (di, dj) in ((1, 0), (0, 1)):
                        edge = True
                if outline and edge:
                    tone -= 0.2
                k = tone * (len(ramp) - 1) + DITHER[j % 2][i % 2] * 0.8
                k = max(0, min(len(ramp) - 1, round(k)))
                out.putpixel((i, j), (*ramp[k], 255))
        return out


def pocillopora_portrait(form):
    """A bushy colony of short, blunt, forking branches covered in wart-like verrucae, their tips
    paler."""
    rng = random.Random(7)
    model = Model()

    # the warts: a lattice in the picture, each lit above and dark below
    def warts(i, j):
        row = j // 4
        a, b = (i + (row % 2) * 2) % 4, j % 4
        return 0.12 if (a, b) == (1, 0) else -0.16 if (a, b) in ((1, 2), (2, 2)) else 0

    def branch(x, y, z, ax, ay, az, length, r, order):
        steps = int(length * 1.5)
        for k in range(steps + 1):
            t = k / steps
            # a knob at the end of the last branches, thinner between
            fat = r * (1 - 0.18 * math.sin(math.pi * t)) * (1.15 if order == 0 and t > 0.75 else 1)
            tip = max(0.0, (t - 0.55) / 0.45) * 0.2 if order == 0 else 0
            model.ball(x + ax * length * t, y + ay * length * t, z + az * length * t, fat, tip - 0.04 * order, warts)
        x, y, z = x + ax * length, y + ay * length, z + az * length
        if order == 0:
            return
        turn = rng.uniform(0, math.tau)
        for k in range(3 if order > 1 else rng.choice((2, 3))):
            a = turn + k * math.tau / 3
            spread = rng.uniform(0.5, 0.75)
            bx, by, bz = ax + spread * math.cos(a), ay + 0.35 * spread * math.sin(a) - 0.12, az + spread * math.sin(a)
            n = math.sqrt(bx * bx + by * by + bz * bz)
            branch(x, y, z, bx / n, by / n, bz / n, length * rng.uniform(0.72, 0.9), r * 0.86, order - 1)

    model.ball(48, 85, 0, 7)
    for a, lean, length in ((0.3, 0.75, 21), (1.5, 0.5, 21), (2.8, 0.75, 21), (4.0, 0.6, 22), (5.3, 0.6, 22), (0, 0.05, 25)):
        x, z = lean * math.cos(a), lean * math.sin(a)
        n = math.sqrt(x * x + z * z + 1)
        branch(48 + 3 * x, 83, 3 * z, x / n, -1 / n, z / n, length, 5.2, 2)
    return model.image(f"pocillopora_{form}")


def xenia_portrait():
    """Smooth fleshy stalks from one foot, each with a bouquet of polyps: slender stems that end in
    an open hand of eight feathered arms round a dark mouth."""
    model = Model()
    stalks = ((48, 44, 0, 5.4), (31, 53, 4, 4.8), (66, 52, 3, 4.8), (48, 62, 14, 4.6))
    for tx, ty, tz, r in stalks:
        fx = 48 + (tx - 48) * 0.3
        for k in range(121):
            t = k / 120
            fat = r * (1.35 - 0.5 * t + (0.25 * (t - 0.8) / 0.2 if t > 0.8 else 0))
            model.ball(fx + (tx - fx) * t**1.4, 87 + (ty - 87) * t, tz * t, fat, 0.05 - 0.45 * max(0, t - 0.75))
    # the hands, the far ones first: (stalk, x and y from its end, reach, how far each is seen
    # from the front, the turn of its arms)
    hands = (
        (0, -13, -20, 10, 0.75, 0.1), (0, 12, -21, 10, 0.75, 0.5), (0, 0, -31, 9, 0.6, 0.3), (0, 0, -12, 10, 0.95, 0.2),
        (1, -16, -8, 9, 0.7, 0.6), (1, -8, -21, 9, 0.7, 0.0), (1, 1, -6, 10, 0.95, 0.35),
        (2, 17, -8, 9, 0.7, 0.2), (2, 10, -20, 9, 0.7, 0.45), (2, 1, -5, 10, 0.95, 0.05),
        (3, -9, -3, 8, 0.8, 0.5), (3, 9, -2, 8, 0.8, 0.15), (3, 0, -13, 9, 0.95, 0.3),
    )
    for n, (stalk, dx, dy, reach, tilt, turn) in enumerate(hands):
        tx, ty, tz, _ = stalks[stalk]
        hx, hy, hz = tx + dx, ty + dy, 24 + 5 * n
        for k in range(41):
            t = k / 40
            model.ball(tx + dx * t, ty + dy * t, tz + 6 * t, 1.6, -0.3)
        for j in range(math.floor(-reach) - 1, math.ceil(reach) + 2):
            for i in range(math.floor(-reach) - 1, math.ceil(reach) + 2):
                x, y = i / reach, j / (reach * tilt)
                far = math.hypot(x, y)
                a = math.atan2(y, x) + turn
                # 1 along an arm, -1 half way to the next
                arm = math.cos(8 * a)
                if far > 0.42 and arm < 1.7 * far - 1.62 + (0.25 if (i + j) % 2 else -0.1):
                    continue
                if far > 1:
                    continue
                tone = 0.5 + 0.45 * far + 0.09 * arm - 0.1 * y - 0.05 * x
                if arm < -0.35:
                    tone -= 0.3
                if far < 0.17:
                    tone = 0.12
                model.put(hx + i + 0.5, hy + j + 0.5, hz, tone)
    return model.image("xenia_cream", depth=0.12)


def montipora_portrait(form):
    """Thin leaf-like plates that rise as shallow, wavy bowls one within and above the other from
    one foot, fine-grained above, with a pale growing rim."""
    model = Model()
    for k in range(30):
        model.ball(48, 90 - 0.4 * k, -40, 8 - 0.05 * k, -0.35)
    # (centre x, height of the plate's middle, depth, radius, how steeply it rises, its open side,
    # how much of the way round it goes, seed)
    plates = (
        (47, 76, 0, 38, 0.34, 0.0, 1.0, 1), (54, 60, -2, 32, 0.4, 2.2, 0.8, 2), (42, 48, -4, 27, 0.44, 5.4, 0.78, 3),
        (54, 36, -6, 21, 0.5, 2.6, 0.8, 4), (46, 26, -8, 14, 0.55, 5.6, 0.85, 5),
    )
    tilt = 0.4  # seen from a little above
    for cx, cy, cz, radius, rise, gap, share, seed in plates:
        turns = 900
        for q in range(turns):
            a = q * math.tau / turns
            off = abs(math.remainder(a - gap, math.tau)) / math.pi
            if off < 1 - share:
                continue
            wave = 1 + 0.07 * math.sin(3 * a + seed) + 0.05 * math.sin(7 * a + 2 * seed)
            # toward the gap the plate's edge draws in
            full = radius * wave * min(1.0, 0.6 + 1.6 * (off - (1 - share))) if share < 1 else radius * wave
            rings = int(full * 2)
            for s in range(3, rings + 1):
                t = s / rings
                r = full * t
                lift = rise * full * t * t * (0.55 + 0.12 * math.sin(5 * a + seed))
                x, y = cx + r * math.cos(a), cy + r * math.sin(a) * tilt - lift * 0.9
                z = cz + r * math.sin(a) + lift * 0.4
                # the slope of the bowl against the light
                slope = 2 * rise * t * 0.6
                n = math.sqrt(1 + slope * slope)
                nx, ny, nz = -slope * math.cos(a) / n, -1 / n, -slope * math.sin(a) / n
                nyv, nzv = ny * 0.92 + nz * -0.4, nz * 0.92 + 0.4 / n
                lit = max(0.0, nx * LIGHT[0] + nyv * LIGHT[1] + nzv * LIGHT[2])
                grain = (0.07 if (int(x) * 7 + int(y) * 5) % 11 == 0 else 0) - (0.08 if (int(x) * 3 + int(y) * 7) % 13 == 0 else 0)
                rings_shown = -0.05 if int(r) % 7 == 0 else 0
                tone = 0.72 * lit + 0.06 + 0.12 * t + grain + rings_shown
                if full - r < 1.6:
                    tone = 0.98 if math.sin(a) > -0.6 else 0.85
                model.put(x, y, z, tone)
                # the plate's thickness and its shaded underside, seen below its near edge
                if full - r < 1:
                    model.put(x, y + 1, z - 0.5, 0.42)
                    model.put(x, y + 2, z - 1, 0.16)
                elif math.sin(a) > 0:
                    model.put(x, y + 2, z - 3, 0.08)
    return model.image(f"montipora_{form}", reach=30, depth=0.12, outline=False)


def create_portraits():
    assets = []
    for form in ("pink", "green", "brown"):
        assets.append((f"pocillopora_{form}", pocillopora_portrait(form)))
    assets.append(("xenia_cream", xenia_portrait()))
    for form in ("orange", "green", "purple"):
        assets.append((f"montipora_{form}", montipora_portrait(form)))
    return [Asset(f"{name}_portrait.png", (SIZE, SIZE), (frame,), max_colours=32, kind="shop") for name, frame in assets]
