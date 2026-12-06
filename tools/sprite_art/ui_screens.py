from pathlib import Path

from PIL import Image, ImageDraw

from tools.sprite_art.ui_components import button, panel, progress, slider, tabs, text
from tools.sprite_art.ui_theme import ACTIVE, DANGER, FRAME, MUTED, PANEL_ALT, PANEL_SOLID, ROOM, TEXT, WARNING

ROOT = Path(__file__).resolve().parents[2]
SLUGS = ("no-tank", "new-tank", "running-in", "menu", "shop", "equipment", "fast-forward", "export-import")
DESKTOP_PANELS = {
    2: (1320, 72, 1872, 1008),
    3: (80, 800, 1160, 1032),
    4: (1410, 48, 1872, 524),
    5: (1240, 48, 1872, 1032),
    6: (1170, 48, 1872, 1032),
    7: (660, 270, 1260, 810),
    8: (600, 220, 1320, 860),
}


def load_asset(relative):
    return Image.open(ROOT / relative).convert("RGBA")


def base_tank(state):
    image = Image.new("RGBA", (640, 360), (17, 57, 72, 255))
    draw = ImageDraw.Draw(image)
    for y in range(360):
        depth = y / 360
        draw.line((0, y, 639, y), fill=(round(20 - depth * 7), round(67 - depth * 24), round(86 - depth * 28), 255))
    if state == "running":
        draw.rectangle((0, 0, 639, 100), fill=ROOM)
        draw.line((0, 100, 639, 100), fill=(105, 140, 143, 255), width=2)
    draw.polygon(((0, 305), (48, 272), (95, 282), (133, 226), (174, 248), (215, 214), (253, 267), (302, 238), (352, 282), (398, 230), (444, 260), (492, 219), (548, 270), (598, 244), (640, 278), (640, 360), (0, 360)), fill=(74, 83, 77, 255))
    for x, y, radius in ((76, 283, 8), (170, 253, 6), (265, 276, 9), (405, 262, 7), (519, 264, 8)):
        draw.ellipse((x - radius, y - radius, x + radius, y + radius), fill=(91, 98, 86, 255))
        draw.point((x - 2, y - 2), fill=(112, 116, 96, 255))
    draw.rectangle((0, 330, 639, 359), fill=(164, 154, 120, 255))
    draw.line((0, 330, 639, 330), fill=(190, 181, 144, 255), width=2)
    if state == "stocked":
        pink = load_asset("assets/shop/pocillopora_pink_portrait.png")
        green = load_asset("assets/shop/pocillopora_green_portrait.png")
        xenia = load_asset("assets/shop/xenia_cream_portrait.png")
        image.alpha_composite(pink, (146, 172))
        image.alpha_composite(green, (376, 169))
        image.alpha_composite(xenia, (268, 201))
    if state == "night":
        dark = Image.new("RGBA", image.size)
        dark.putdata([(round(r * 0.10), round(g * 0.15), round(b * 0.28), a) for r, g, b, a in image.getdata()])
        image = dark
    return image


def empty_scene(size):
    image = Image.new("RGBA", size, ROOM)
    stand = load_asset("assets/sprites/surroundings_empty_stand_base.png")
    scale = 3 if size == (1920, 1080) else 2
    stand = stand.resize((stand.width * scale, stand.height * scale), Image.Resampling.NEAREST)
    image.alpha_composite(stand, ((size[0] - stand.width) // 2, size[1] - stand.height))
    return image


def tank_scene(size: tuple[int, int], state: str) -> Image.Image:
    if state == "empty":
        return empty_scene(size)
    base = base_tank(state)
    if size == (1920, 1080):
        return base.resize(size, Image.Resampling.NEAREST)
    if size != (390, 844):
        raise ValueError(f"unsupported scene size: {size}")
    scene = Image.new("RGBA", size, ROOM)
    scaled = base.resize((1280, 720), Image.Resampling.NEAREST)
    scene.paste(scaled.crop((445, 0, 835, 720)), (0, 41))
    lamp = load_asset("assets/sprites/surroundings_lamp_tile_base.png").resize((240, 60), Image.Resampling.NEAREST)
    scene.alpha_composite(lamp, (75, 0))
    cabinet = load_asset("assets/sprites/surroundings_cabinet_tile_base.png").resize((240, 480), Image.Resampling.NEAREST)
    scene.alpha_composite(cabinet.crop((0, 0, 240, 83)), (75, 761))
    return scene


def readings(image, device):
    if device == "desktop":
        panel(image, (16, 16, 365, 110), "TANK DAY 110")
        text(image, (30, 56), "NH3 0.04   NO2 0.00   NO3 0.06 umol/L", 13, TEXT)
    else:
        panel(image, (8, 8, 374, 76), "DAY 110")
        text(image, (18, 44), "NH3 0.04  NO2 0.00  NO3 0.06", 11, TEXT)


def field(image, box, label, value):
    ImageDraw.Draw(image).rectangle(box, fill=PANEL_ALT, outline=FRAME)
    text(image, (box[0] + 8, box[1] + 5), label.upper(), 11, MUTED)
    text(image, (box[0] + 8, box[1] + 23), value, 16, TEXT)


def screen_1(device):
    image = tank_scene((1920, 1080) if device == "desktop" else (390, 844), "empty")
    if device == "desktop":
        text(image, (690, 116), "NO TANK YET", 24, TEXT)
        text(image, (690, 154), "Use the key to create a reef.", 16, MUTED)
    else:
        text(image, (92, 62), "NO TANK YET", 16, TEXT)
        text(image, (54, 92), "Use the key to create a reef.", 11, MUTED)
    return image


def screen_2(device):
    image = tank_scene((1920, 1080) if device == "desktop" else (390, 844), "setup")
    box = DESKTOP_PANELS[2] if device == "desktop" else (8, 398, 382, 836)
    panel(image, box, "NEW TANK")
    x, y, right, _ = box
    width = right - x
    field(image, (x + 16, y + 48, x + width // 2 - 5, y + 100), "Length", "120 cm")
    field(image, (x + width // 2 + 5, y + 48, right - 16, y + 100), "Depth", "60 cm")
    field(image, (x + 16, y + 112, right - 16, y + 164), "Height / volume", "54 cm  |  388.8 L")
    text(image, (x + 16, y + 184), "CHOOSE A ROCKSCAPE", 12, MUTED)
    card_width = (width - 48) // 4 if device == "desktop" else (width - 30) // 2
    card_height = 112 if device == "desktop" else 80
    row_step = 132 if device == "desktop" else 86
    for index in range(4):
        row, column = divmod(index, 4 if device == "desktop" else 2)
        left = x + 16 + column * (card_width + 4)
        top = y + 208 + row * row_step
        draw = ImageDraw.Draw(image)
        draw.rectangle((left, top, left + card_width, top + card_height), fill=PANEL_ALT, outline=ACTIVE if index == 0 else FRAME)
        if device == "desktop":
            points = ((left + 4, top + 94), (left + 18, top + 48 + index * 5), (left + 38, top + 68), (left + 58, top + 30 + index * 4), (left + card_width - 5, top + 94))
            label_y = top + 94
        else:
            points = ((left + 4, top + 62), (left + 18, top + 25 + index * 3), (left + 38, top + 43), (left + 58, top + 15 + index * 3), (left + card_width - 5, top + 62))
            label_y = top + 62
        draw.polygon(points, fill=(91, 98, 86, 255))
        text(image, (left + 8, label_y), f"SCAPE {index + 1}", 11, TEXT)
    button(image, (x + 16, box[3] - 62, right - 16, box[3] - 34), "SHOW ME FOUR OTHERS")
    button(image, (x + 16, box[3] - 28, right - 16, box[3] - 4), "CREATE TANK", "active")
    return image


def screen_3(device):
    image = tank_scene((1920, 1080) if device == "desktop" else (390, 844), "running")
    box = DESKTOP_PANELS[3] if device == "desktop" else (8, 566, 382, 836)
    panel(image, box, "RUNNING IN")
    x, y, right, _ = box
    text(image, (x + 18, y + 48), "DAY 18 / 84   |   66 DAYS LEFT", 16, TEXT)
    progress(image, (x + 18, y + 82, right - 18, y + 100), 18 / 84)
    text(image, (x + 18, y + 124), "AMMONIA   0.42 umol/L", 13, WARNING)
    text(image, (x + 18, y + 152), "NITRITE   0.08 umol/L", 13, TEXT)
    text(image, (x + 18, y + 180), "NITRATE   2.40 umol/L", 13, TEXT)
    return image


def screen_4(device):
    image = tank_scene((1920, 1080) if device == "desktop" else (390, 844), "stocked")
    readings(image, device)
    box = DESKTOP_PANELS[4] if device == "desktop" else (8, 470, 382, 836)
    panel(image, box, "MENU / KEY HOLDER")
    x, y, right, _ = box
    labels = ("READINGS", "LENS", "SPECIES SHEETS", "SHOP", "EQUIPMENT", "FAST FORWARD", "EXPORT", "IMPORT")
    for index, label in enumerate(labels):
        if device == "desktop":
            column, row = 0, index
            width = right - x - 32
        else:
            column, row = index % 2, index // 2
            width = (right - x - 40) // 2
        left = x + 16 + column * (width + 8)
        button(image, (left, y + 46 + row * 50, left + width, y + 82 + row * 50), label, "active" if label == "SHOP" else "normal")
    return image


def screen_5(device):
    image = tank_scene((1920, 1080) if device == "desktop" else (390, 844), "stocked")
    readings(image, device)
    box = DESKTOP_PANELS[5] if device == "desktop" else (8, 398, 382, 836)
    panel(image, box, "SHOP / SPECIES CARD")
    x, y, right, _ = box
    tabs(image, (x + 14, y + 42, right - 14, y + 70), ("SHOP", "DETAILS"), 1)
    portrait = load_asset("assets/shop/pocillopora_pink_portrait.png")
    image.alpha_composite(portrait, (x + 18, y + 88))
    text(image, (x + 130, y + 94), "POCILLOPORA / PINK", 15, TEXT)
    text(image, (x + 130, y + 122), "Pocillopora damicornis", 12, MUTED)
    origin_label = 204 if device == "desktop" else 178
    origin_image = 224 if device == "desktop" else 194
    origin_text = 232 if device == "desktop" else 202
    text(image, (x + 18, y + origin_label), "ORIGIN", 11, MUTED)
    origin = load_asset("assets/shop/pocillopora_origin.png").resize((96, 64), Image.Resampling.NEAREST)
    image.alpha_composite(origin, (x + 18, y + origin_image))
    text(image, (x + 128, y + origin_text), "Indo-Pacific reef flats", 12, TEXT)
    light_y = 310 if device == "desktop" else 268
    flow_y = 340 if device == "desktop" else 294
    space_y = 370 if device == "desktop" else 320
    text(image, (x + 18, y + light_y), "LIGHT   suitable now", 13, ACTIVE)
    text(image, (x + 18, y + flow_y), "FLOW    suitable now", 13, ACTIVE)
    text(image, (x + 18, y + space_y), "SPACE   8 cm frag", 13, TEXT)
    frag = load_asset("assets/shop/pocillopora_pink_frag_detail.png")
    frag_y = 410 if device == "desktop" else 330
    image.alpha_composite(frag, (x + 18, y + frag_y))
    text(image, (x + 96, y + frag_y + 8), "DRAG THE FRAG INTO THE TANK", 11, TEXT)
    button(image, (x + 18, box[3] - 44, right - 18, box[3] - 14), "DRAG FRAG", "active")
    return image


def screen_6(device):
    image = tank_scene((1920, 1080) if device == "desktop" else (390, 844), "stocked")
    readings(image, device)
    box = DESKTOP_PANELS[6] if device == "desktop" else (8, 398, 382, 836)
    panel(image, box, "EQUIPMENT / LAMP")
    x, y, right, _ = box
    labels = ("LAMP", "HEATER", "SKIMMER", "DOSERS", "FEEDER", "WATER CHANGER", "PUMPS")
    for index, label in enumerate(labels):
        left = x + 16 + (index % 2) * ((right - x - 24) // 2)
        top = y + 46 + (index // 2) * 36
        icon_size = 32 if device == "desktop" else 16
        icon = load_asset(f"docs/art/ui/icons/icon_{labels[index].lower().replace(' ', '_')}_{icon_size}.png")
        image.alpha_composite(icon, (left, top - 5))
        text(image, (left + icon_size + 6, top + (5 if device == "desktop" else 0)), label, 12, ACTIVE if index == 0 else MUTED)
    channel_title = 202 if device == "desktop" else 190
    channel_start = 230 if device == "desktop" else 214
    channel_step = 52 if device == "desktop" else 44
    text(image, (x + 18, y + channel_title), "FOUR CHANNELS", 12, MUTED)
    for index, label in enumerate(("ROYAL BLUE", "BLUE", "WHITE", "RED")):
        top = y + channel_start + index * channel_step
        text(image, (x + 18, top), label, 11, TEXT)
        slider(image, (x + 150, top, right - 24, top + 16), (0.9, 0.8, 0.55, 0.2)[index])
    schedule_y = 452 if device == "desktop" else 388
    moon_y = 482 if device == "desktop" else 412
    text(image, (x + 18, y + schedule_y), "SCHEDULE  08:00 - 20:00", 12, TEXT)
    text(image, (x + 18, y + moon_y), "MOONLIGHT  22:00 - 02:00", 12, MUTED)
    return image


def screen_7(device):
    image = tank_scene((1920, 1080) if device == "desktop" else (390, 844), "stocked")
    readings(image, device)
    box = DESKTOP_PANELS[7] if device == "desktop" else (28, 278, 362, 640)
    panel(image, box, "FAST FORWARD")
    x, y, right, _ = box
    text(image, (x + 20, y + 52), "SIMULATE 7 DAYS", 18, TEXT)
    text(image, (x + 20, y + 92), "Daily copies and chemistry logs remain enabled.", 11, MUTED)
    progress(image, (x + 20, y + 132, right - 20, y + 152), 0.62)
    text(image, (x + 20, y + 174), "DAY 4.3 / 7   |   RUNNING", 13, TEXT)
    button(image, (x + 20, box[3] - 58, x + 210, box[3] - 24), "CANCEL")
    button(image, (right - 210, box[3] - 58, right - 20, box[3] - 24), "CONFIRM", "active")
    return image


def screen_8(device):
    image = tank_scene((1920, 1080) if device == "desktop" else (390, 844), "stocked")
    readings(image, device)
    box = DESKTOP_PANELS[8] if device == "desktop" else (28, 278, 362, 640)
    panel(image, box, "EXPORT / IMPORT")
    x, y, right, _ = box
    button(image, (x + 20, y + 52, right - 20, y + 88), "EXPORT TANK", "active")
    button(image, (x + 20, y + 104, right - 20, y + 140), "IMPORT TANK")
    text(image, (x + 20, y + 176), "REPLACE THIS TANK", 14, DANGER)
    text(image, (x + 20, y + 208), "The old tank is archived before replacement.", 11, MUTED)
    button(image, (x + 20, box[3] - 58, right - 20, box[3] - 24), "ARCHIVE AND REPLACE", "focus")
    return image


SCREENS = {1: screen_1, 2: screen_2, 3: screen_3, 4: screen_4, 5: screen_5, 6: screen_6, 7: screen_7, 8: screen_8}


def render_screen(screen_id: int, device: str) -> Image.Image:
    if screen_id not in SCREENS:
        raise ValueError(f"unknown screen_id: {screen_id}")
    if device not in {"desktop", "phone"}:
        raise ValueError(f"unknown device: {device}")
    return SCREENS[screen_id](device)
