"""Growth O shop compatibility patch for the 100 client, applied to N via AradForge."""

import re


# Match each sacred emblem to the same colour and attribute in the 100 client.
# Copy only the icon fields, never the reference emblem's stats or binding.
EMBLEMS = (*range(490706338, 490706378), *range(490710384, 490710392))
# The first four are selectable rare costumes. The last three are the imported
# outfit boxes in the first fashion tab. Use native outfit art, not JP add-ons.
BOXES = {
    76000004: (76000009, None),
    76000005: (76000013, None),
    76000006: (76000008, None),
    76000007: (76000012, None),
    491000293: (490703810, 485),
    491000370: (490703810, None),
    491000415: (490703810, None),
}
EDIT_COUNT = len(EMBLEMS) + len(BOXES) + 4


def patch_shops(items, read, edit, paths):
    def tokens(item):
        return read(items[item])

    def fields(s, name, lines):
        marker = f'// "[{name}]"\n'
        if s.count(marker) != 1:
            raise ValueError(f"unexpected {name} field")
        return "\n".join(s.split(marker, 1)[1].splitlines()[:lines])

    def replace(s, old, new):
        if s.count(old) != 1 or old == new:
            raise ValueError(f"unexpected shop value {old}")
        return s.replace(old, new, 1)

    def icon(item, native, frame=None):
        s = tokens(item)
        old = fields(s, "icon", 2)
        new = fields(tokens(native), "icon", 2)
        if not re.fullmatch(r"6\t\d+\t[^\n]+\n0\t\d+", new) or "95jp_" in new:
            raise ValueError(f"unexpected native icon for {native}")
        if frame is not None:
            new = new.splitlines()[0] + f"\n0\t{frame}"
        edit(items[item], replace(s, old, new))

    for item, native in enumerate(EMBLEMS, 490718786):
        icon(item, native)
    for item, (native, frame) in BOXES.items():
        icon(item, native, frame)
    icon(490986800, 490026177)  # round gold coin

    # Reuse the localized amplification protection name and explanation.
    s = tokens(10162074)
    for field in ("name", "explain"):
        s = replace(s, fields(s, field, 1), fields(tokens(490711038), field, 1))
    edit(items[10162074], s)

    # The legacy Christmas-event socks do not exist in this client. Preserve
    # the JP shop's 888888 gold price and the original single-potion reward.
    if 490003503 in items or fields(tokens(497000075), "price", 1) != "0\t888888":
        raise ValueError("unexpected mixed potion price")
    extra = ('3\t4502\t// "[need material]"\n0\t490003503\n0\t5\n'
             '3\t4534\t// "[/need material]"')
    for item in (497000075, 490007848):
        edit(items[item], replace(tokens(item), extra, "").replace("\n\n", "\n"))
