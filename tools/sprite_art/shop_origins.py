"""The maps beside a coral's origin in the shop: the Indo-Pacific from East Africa to the Americas,
the reefs of its home bright. The home is drawn after the origin line of the species' sheet
(crates/reef-core/species/*/sheet.toml): the coasts of the seas it names, not a survey of where it
was found."""

from PIL import Image

from tools.sprite_art.core import Asset

WIDTH, HEIGHT = 96, 48
# The map's west edge, degrees east, and degrees per pixel: 30 E to 90 W, 60 N to 60 S.
WEST, DEGREES = 30, 2.5
# Land and islands, a row of 96 bits each, from Natural Earth's 1:50 million land (public domain).
# An island smaller than a pixel is given one.
LAND = (
    "fffffffffff88c001f27fffe",
    "ffffffffffe03a019e07ffff",
    "fffffffffff83141f003ffff",
    "fffffffffffc207f0001ffff",
    "fffffffffff0400000007fff",
    "ffffffffffe9800000003fff",
    "0fffffffffce000000003fff",
    "ffffffffff18000000003fff",
    "fffffffff698000000001fff",
    "fffffffffb70000000001fff",
    "3ffffffff3f0000000001fff",
    "fffffffff9800000000007ff",
    "fffffffff900000000000fff",
    "ffbffffff1080000000001fc",
    "dfe1fffffe000000000001f8",
    "eff0feffc80000001c000078",
    "efe07c7f080200000400013f",
    "ff80787e080200000000000f",
    "fe40305f0c06000000000001",
    "fd0070df1e00020000000000",
    "ff00585a2650000000000000",
    "ff0008782e00958000000000",
    "fe00403ff280004008000000",
    "fc00003ceb00004004000000",
    "f800001fefe3034000000001",
    "f020000f6f7ec00302000000",
    "f000800b6ddf601004000000",
    "f0000000779ff81100180000",
    "f40000020ce8ca2001080000",
    "f300000002ec020d00000000",
    "f300000007fc033801600000",
    "e30000000ffe111a80940000",
    "c63000003fff834e08080000",
    "c60000007fff820000008000",
    "800000007fffc00000000080",
    "800000003fffc00000000000",
    "000000003fff800000000000",
    "000000003c3f800000000000",
    "00000000003f002000000000",
    "000000000006002000000000",
    "000000000007004000000000",
    "000000000003018400000000",
    "108000000000030000000000",
    "000100000000000000000000",
    "000000000000020000000000",
    "000040000000110000000000",
    "000000000000000000000000",
    "000000000000000000000000",
)
PALETTE = {
    "sea": (24, 58, 70), "coast": (33, 77, 88), "line": (30, 68, 79), "land": (112, 112, 86),
    "lit": (150, 146, 110), "shade": (76, 80, 66), "home": (242, 150, 112),
}
# How far from the equator reefs grow, degrees north and south, and from a coast, pixels.
NORTH, SOUTH, REACH = 30, 28, 2
# Each species' home from west to east, degrees east.
HOMES = {
    "pocillopora": (32, 285),
    "xenia": (32, 190),
    "montipora": (90, 200),
}


def is_land(x, y):
    return 0 <= x < WIDTH and 0 <= y < HEIGHT and (int(LAND[y], 16) >> (WIDTH - 1 - x)) & 1 == 1


def origin(species):
    west, east = HOMES[species]
    image = Image.new("RGBA", (WIDTH, HEIGHT))
    for y in range(HEIGHT):
        north = (HEIGHT / 2 - y - 0.5) * DEGREES
        for x in range(WIDTH):
            degrees_east = WEST + (x + 0.5) * DEGREES
            if is_land(x, y):
                name = "lit" if y > 0 and not is_land(x, y - 1) else "shade" if not is_land(x, y + 1) else "land"
            else:
                near = min(
                    (abs(i) + abs(j) for j in range(-REACH, REACH + 1) for i in range(-REACH, REACH + 1) if is_land(x + i, y + j)),
                    default=99,
                )
                # the Gulf of Mexico and the Mediterranean are other seas
                other = (degrees_east > 259 and north > 17) or (degrees_east < 36 and north > 29)
                home = -SOUTH <= north <= NORTH and west <= degrees_east <= east and not other
                if home and near <= REACH:
                    name = "home"
                elif near == 1:
                    name = "coast"
                else:
                    name = "line" if y == HEIGHT // 2 and x % 4 < 2 else "sea"
            image.putpixel((x, y), (*PALETTE[name], 255))
    return image


def create_origins():
    return [Asset(f"{species}_origin.png", (WIDTH, HEIGHT), (origin(species),), kind="shop") for species in HOMES]
