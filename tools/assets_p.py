"""Growth P. Correct stale client expiry entries and resolve out-of-range avatar frames.

The companion media files are built locally from the matching 95 installation.
The original 100 image archives are never overwritten. The additional 556 icon
frames are appended to a 95-only sprite sheet, preserving its original 406 frames.
"""

import hashlib
import re

# A full frame decode of the two imported equipment namespaces found 555
# out-of-bounds frames and one fully transparent image across 591 definitions.
# Ranges use Python’s exclusive stop. Every original (sheet, frame) is verified below.
AFFECTED = (
    101535005,
    101535014,
    *range(101535043, 101535047),
    101555005,
    101555014,
    *range(101555043, 101555047),
    101575005,
    101575014,
    *range(101575043, 101575047),
    102535045, 102535046,
    102575045, 102575046,
    103525001,
    103525005,
    103525010,
    103525040, 103525041,
    106535045,
    *range(106575043, 106575046),
    *range(333300001, 333300011),
    *range(333300014, 333300025),
    *range(333300026, 333300053),
    *range(333300057, 333300069),
    *range(333300075, 333300081),
    *range(333300086, 333300095),
    *range(416505000, 416505036),
    *range(416505043, 416505046),
    *range(416515000, 416515036),
    *range(416515043, 416515046),
    *range(416525000, 416525036),
    *range(416525043, 416525046),
    *range(416535000, 416535036),
    *range(416535043, 416535046),
    *range(416545000, 416545036),
    *range(416545043, 416545046),
    *range(416555000, 416555036),
    *range(416555043, 416555046),
    *range(416565000, 416565036),
    *range(416565043, 416565046),
    *range(416575000, 416575036),
    *range(416575043, 416575046),
    495113750,
    495114481,
    495115150,
    495120362,
    495127651,
    495130067,
    495130072,
    495132370,
    495134747,
    495134751,
    495137238,
    495142901,
    495145544,
    *range(495145709, 495145723),
    *range(495145725, 495145729),
    *range(495145844, 495145858),
    *range(495145860, 495145864),
    *range(495145979, 495145993),
    *range(495145995, 495145999),
    *range(495146108, 495146122),
    *range(495146124, 495146128),
    *range(495146243, 495146257),
    *range(495146259, 495146263),
    *range(495146379, 495146393),
    *range(495146395, 495146399),
    *range(495146514, 495146528),
    *range(495146530, 495146534),
    *range(495146646, 495146660),
    *range(495146662, 495146666),
    *range(495146939, 495146947),
    *range(495147051, 495147059),
)
ICON_INDEX_SHA256 = "c8c34d277ca51da9481dba57fb36446fcdce2866e0fe7cef69fb8b316fdd9585"
EXTENDED = '6\t4780973\t// "95jp_import115/item/avatar/archer/ac_acap.img"'
EDIT_COUNT = 593


def unexpire(text, active, expected):
    """Retain every retired item except codes deliberately reintroduced by the NPC shops."""
    imported = {
        code for code, path in active.items() if "/original_npc95/" in path.lower()
    }
    header, *rows = text.strip().splitlines()
    if header != "#NKPI_Tokens none" or len(rows) % 2:
        raise ValueError("unexpected retirement list")
    output = [header]
    removed = set()
    for number, path in zip(rows[::2], rows[1::2]):
        if not number.startswith("0\t") or not path.startswith("6\t"):
            raise ValueError("unexpected retirement row")
        code = int(number[2:])
        if code in imported:
            removed.add(code)
        else:
            output.extend((number, path))
    if len(removed) != expected or len(rows) + 1 - len(output) != 2 * expected:
        raise ValueError("unexpected number of retired NPC entries")
    return "\n".join(output)


def patch_assets(items, read, edit, paths):
    equipment = paths("equipment")
    # The client consults *_expire.lst even when the regular list contains
    # a new definition. This also affects rewards nested below a selector.
    for category, active, expected in (("stackable", items, 310), ("equipment", equipment, 29)):
        path = f"list/{category}_expire.lst"
        edit(path, unexpire(read(path), active, expected))

    fields = re.compile(r'(?m)^3\t4912\t// "\[icon\]"\n(6\t\d+\t// "([^"]+)"\n0\t(\d+))$')
    plan = {}
    for code in AFFECTED:
        path = equipment[code]
        text = read(path)
        found = fields.findall(text)
        if len(found) != 1 or not path.lower().startswith(
            ("equipment/wardrobe95/", "equipment/original_npc95/")
        ):
            raise ValueError(f"unexpected icon definition for {code}")
        old, img, frame = found[0]
        plan[path] = text, old, (img.lower(), int(frame))
    frames = sorted({v[2] for v in plan.values()})
    index = "\n".join(f"{img}\t{frame}" for img, frame in frames)
    if len(plan) != 591 or hashlib.sha256(index.encode()).hexdigest() != ICON_INDEX_SHA256:
        raise ValueError("companion icon sheet no longer matches the imported avatars")
    numbers = {key: n for n, key in enumerate(frames, 406)}
    for path, (text, old, key) in plan.items():
        edit(path, text.replace(old, f"{EXTENDED}\n0\t{numbers[key]}", 1))
