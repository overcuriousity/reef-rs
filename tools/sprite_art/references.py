from pathlib import Path

FIELDS = (
    "id",
    "species",
    "source_url",
    "creator",
    "licence",
    "accessed",
    "local_file",
    "features_used",
)


def load_manifest(path: Path) -> list[dict[str, str]]:
    lines = [line.strip() for line in path.read_text().splitlines() if line.startswith("|")]
    if len(lines) < 3:
        raise ValueError("reference manifest has no entries")
    header = tuple(cell.strip() for cell in lines[0].strip("|").split("|"))
    if header != FIELDS:
        raise ValueError("reference manifest columns do not match required fields")
    records = []
    for line in lines[2:]:
        values = [cell.strip() for cell in line.strip("|").split("|")]
        record = dict(zip(FIELDS, values, strict=True))
        for field in FIELDS:
            if not record[field]:
                raise ValueError(f"reference {record.get('id', '?')}: missing {field}")
        if record["licence"].lower() in {"unknown", "all rights reserved"}:
            raise ValueError(f"reference {record['id']}: licence does not permit inclusion")
        records.append(record)
    return records


def write_reference_boards(manifest_path: Path, output_dir: Path) -> None:
    from PIL import Image, ImageDraw

    records = load_manifest(manifest_path)
    groups = {
        "clownfish": {"ocellaris"},
        "trochus": {"trochus"},
        "copepod": {"copepod", "tisbe"},
        "pocillopora": {"pocillopora"},
        "xenia": {"xenia"},
    }
    output_dir.mkdir(parents=True, exist_ok=True)
    for board, species in groups.items():
        selected = [record for record in records if record["species"] in species]
        image = Image.new("RGBA", (960, 310 * len(selected) + 52), (20, 23, 27, 255))
        draw = ImageDraw.Draw(image)
        draw.text((12, 12), f"{board}: sourced visual references", fill=(230, 234, 236, 255))
        for index, record in enumerate(selected):
            y = 48 + index * 310
            draw.text((12, y), f"{record['id']} | {record['creator']} | {record['licence']}", fill=(220, 224, 228, 255))
            draw.text((12, y + 18), record["features_used"], fill=(180, 190, 194, 255))
            if record["local_file"] == "linked-only":
                draw.rectangle((12, y + 42, 448, y + 286), outline=(83, 97, 102, 255))
                draw.text((28, y + 140), "Linked text reference; no image redistributed", fill=(180, 190, 194, 255))
                continue
            with Image.open(manifest_path.parent / record["local_file"]) as source:
                photo = source.convert("RGB")
                photo.thumbnail((920, 250), Image.Resampling.LANCZOS)
                image.paste(photo, (12, y + 42))
        image.save(output_dir / f"{board}.png", optimize=False)
