"""Check the delivered coral art (base size) against docs/art/sprite-brief.md.

Prints one table row per file: size, frames, colours, seam, and what failed. A finding is
recorded, not fixed: the view works with the art as it is. Exits 1 when there are findings.
Usage: python3 tools/check_coral_art.py
"""

from pathlib import Path
import sys

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
SPRITES = ROOT / "assets" / "sprites"
MAX_COLOURS = 16

# (file pattern, width, height, frames, tiles in x, tiles in y). A tile that repeats in a
# direction must be seamless there; the xenia stalk repeats down the stalk only.
KINDS = [
    ("pocillopora_{form}_tissue_base", 16, 16, 1, True, True),
    ("pocillopora_{form}_tip_base", 8, 8, 1, False, False),
    ("pocillopora_{form}_tip45_base", 16, 8, 1, False, False),
    ("pocillopora_{form}_polyp_{lean}_base", 12, 3, 4, False, False),
    ("pocillopora_skeleton_tile_base", 16, 16, 1, True, True),
    ("xenia_cream_stalk_base", 6, 12, 1, False, True),
    ("xenia_cream_stalk_base_base", 6, 4, 1, False, False),
    ("xenia_cream_stalk_top_base", 6, 4, 1, False, False),
    ("xenia_cream_pulse_{lean}_base", 72, 12, 6, False, False),
    ("xenia_cream_bud_base", 36, 12, 3, False, False),
]
FORMS = ["pink", "green"]
LEANS = ["upright", "slight", "strong"]


def pixels(img):
    get = getattr(img, "get_flattened_data", None) or img.getdata
    return list(get())


def load(path):
    return Image.open(path).convert("RGBA")


def luma(p):
    return 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]


def colours(img):
    return {p[:3] for p in pixels(img) if p[3] > 0}


def tone_step(img):
    """The largest gap between neighbouring tones (by luma) of the picture's own palette."""
    tones = sorted({round(luma(c)) for c in colours(img)})
    return max([b - a for a, b in zip(tones, tones[1:])] or [0])


def seam(img, along_x, along_y):
    """Worst luma step across the wrap, in tone steps, for each direction that must repeat."""
    w, h = img.size
    px = img.load()
    step = max(tone_step(img), 1)
    worst = 0.0
    if along_y:
        for x in range(w):
            a, b = px[x, h - 1], px[x, 0]
            if a[3] and b[3]:
                worst = max(worst, abs(luma(a) - luma(b)) / step)
    if along_x:
        for y in range(h):
            a, b = px[w - 1, y], px[0, y]
            if a[3] and b[3]:
                worst = max(worst, abs(luma(a) - luma(b)) / step)
    return worst


def alpha_mask(img):
    return {(x, y) for x in range(img.width) for y in range(img.height) if img.getpixel((x, y))[3] > 0}


def check(name, w, h, frames, tile_x, tile_y):
    path = SPRITES / f"{name}.png"
    if not path.exists():
        return None, ["missing"]
    img = load(path)
    found = []
    if img.size != (w, h):
        found.append(f"size {img.size[0]}x{img.size[1]}, wanted {w}x{h}")
    fw = img.width // frames
    if img.width % frames:
        found.append(f"width {img.width} does not cut into {frames} frames")
    n = len(colours(img))
    if n > MAX_COLOURS:
        found.append(f"{n} colours, at most {MAX_COLOURS}")
    partial = {p[3] for p in pixels(img)} - {0, 255}
    if partial:
        found.append(f"partial alpha {sorted(partial)}")
    s = seam(img, tile_x, tile_y)
    if (tile_x or tile_y) and s > 1.0:
        found.append(f"seam {s:.1f} tone steps")
    if name.startswith("xenia_cream_pulse") or name == "xenia_cream_bud_base":
        # The frame is 12 px wide, so "bottom centre" is column 6 (the right of the two middle
        # columns); the attachment must be the same single pixel in every frame.
        want = [fw // 2]
        for f in range(frames):
            bottom = [x for x in range(fw) if img.getpixel((f * fw + x, img.height - 1))[3]]
            if bottom != want:
                found.append(f"frame {f}: bottom row opaque at columns {bottom}, wanted {want}")
    for f in range(frames):
        if not alpha_mask(img.crop((f * fw, 0, (f + 1) * fw, img.height))):
            found.append(f"frame {f} is empty")
    return (img, n, s), found


def glow_findings():
    out = []
    for glow in sorted(SPRITES.glob("pocillopora_green_*_glow_base.png")):
        base = SPRITES / glow.name.replace("_glow_base", "_base")
        g, b = alpha_mask(load(glow)), alpha_mask(load(base))
        stray = g - b
        if stray:
            out.append((glow.name, f"{len(stray)} glow pixels where the base is transparent"))
        if not g:
            out.append((glow.name, "glow mask is empty"))
    return out


def motes_and_swatches():
    rows = []
    for p in sorted(SPRITES.glob("mote_*_base.png")):
        img = load(p)
        f = []
        if not (1 <= img.width <= 3 and 1 <= img.height <= 3):
            f.append(f"size {img.width}x{img.height}, wanted 1 to 3 px")
        if not colours(img):
            f.append("empty")
        rows.append((p.stem, img.size, len(colours(img)), f))
    for p in sorted(SPRITES.glob("*_symbiont_swatch.png")):
        img = load(p)
        f = [] if len(set(pixels(img))) == 1 else [f"{len(set(pixels(img)))} colours, wanted one flat colour"]
        rows.append((p.stem, img.size, len(set(pixels(img))), f))
    return rows


def main():
    findings = []
    print(f"{'file':44} {'size':>7} {'frames':>6} {'colours':>7} {'seam':>5}  findings")
    for pattern, w, h, frames, tx, ty in KINDS:
        names = []
        for form in FORMS if "{form}" in pattern else [None]:
            for lean in LEANS if "{lean}" in pattern else [None]:
                names.append(pattern.format(form=form, lean=lean))
        for name in names:
            res, found = check(name, w, h, frames, tx, ty)
            if res:
                img, n, s = res
                print(f"{name:44} {img.width:>3}x{img.height:<3} {frames:>6} {n:>7} {s:>5.1f}  {'; '.join(found) or 'ok'}")
            else:
                print(f"{name:44} {'':>7} {frames:>6} {'':>7} {'':>5}  {'; '.join(found)}")
            findings += [(name, f) for f in found]
    for name, size, n, found in motes_and_swatches():
        print(f"{name:44} {size[0]:>3}x{size[1]:<3} {1:>6} {n:>7} {'':>5}  {'; '.join(found) or 'ok'}")
        findings += [(name, f) for f in found]
    for name, f in glow_findings():
        print(f"{name:44} {'':>7} {'':>6} {'':>7} {'':>5}  {f}")
        findings.append((name, f))
    print(f"\n{len(findings)} findings")
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())
