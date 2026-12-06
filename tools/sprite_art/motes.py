from tools.sprite_art.core import Asset, pixel_map

SNOW = {"A": (224, 216, 193), "B": (188, 184, 166), "C": (151, 153, 143)}
CELL = {"A": (135, 144, 87), "B": (151, 121, 79), "C": (99, 126, 78)}
BASE_MAPS = {
    "snow1": ("A",),
    "snow2": ("AB",),
    "snow3": ("A.", "BA"),
    "snow4": (".A.", "ABA"),
    "cell1": ("A",),
    "cell2": ("AB",),
    "cell3": ("AA", "AB"),
    "cell4": (".A.", "ABA", ".B."),
}
DETAIL_MAPS = {
    "snow1": (".A..", "ABA.", ".B..", "...."),
    "snow2": ("..A...", ".ABA..", "AABB..", ".B...."),
    "snow3": ("...A...", ".A.BA..", "..ABA..", ".AB.B..", "B..A...", "..B....", "......."),
    "snow4": ("....A.....", ".A..B.A...", "..ABA.....", "A..BB..A..", ".B.A..B...", "...A..AA..", ".B....B...", ".........."),
    "cell1": (".AA.", "AABA", "AAA.", ".A.."),
    "cell2": ("..AA..", ".AABA.", "AAAAA.", ".ABBA.", "..B..."),
    "cell3": ("...AA...", ".AAAAA..", "AAAABAA.", "AAAAAAA.", "AABBBAA.", ".ABBBAA.", "..ABA...", "...A...."),
    "cell4": ("....AA....", "..AAAAA...", ".AAAAAAA..", ".AAAABAA..", "AAAAABAAAA", "AAAABBBAA.", ".AABBBBAA.", ".ABBBBA...", "..ABBBA...", "...ABA...."),
}


def create_assets():
    assets = []
    for maps, size in ((BASE_MAPS, "base"), (DETAIL_MAPS, "detail")):
        for name, rows in maps.items():
            colours = SNOW if name.startswith("snow") else CELL
            frame = pixel_map(rows, colours)
            assets.append(Asset(f"mote_{name}_{size}.png", frame.size, (frame,)))
    return assets
