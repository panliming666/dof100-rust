"""Project the growth shops onto the CN100 assault menu via AradForge."""

import re


def _products(rows):
    return "".join(f"0\t{item}\n" for item in rows)


def _section(s, name):
    m = re.search(rf'3\t\d+\t// "\[{name}\]"\n(.*?)3\t\d+\t// "\[/{name}\]"', s, re.S)
    return list(map(int, re.findall(r"^0\t(\d+)$", m[1], re.M))) if m else []


def _window(s, items, read, luke):
    # Keep the complete NPC tables (257/258) separate. Every native assault
    # offer, unlike a regular NPC offer, is a stackable with a material price.
    tabs = re.findall(r'3\t77365868\t.*?3\t77365922[^\n]*\n', s, re.S)
    if len(tabs) != 2 or "tab_name_refund" not in tabs[1]:
        raise ValueError("unexpected assault menu")
    sale, refunds = (_section(tab, "item list") for tab in tabs)
    if (len(sale), len(refunds)) != (28 if luke else 78, 14):
        raise ValueError("unexpected growth shop inputs")
    shown = []
    for item in sale:
        if item not in items:
            continue
        cost = _section(read(items[item]), "need material")
        if not cost:
            continue
        if len(cost) % 2 or any(i not in items for i in cost[::2]) or min(cost[1::2]) < 1:
            raise ValueError(f"invalid raid product {item}")
        shown.append(item)

    # Native refund buttons reference a single matching sale and return
    # fixed goods. Selection boxes and orphaned refunds stay in NPC shops.
    matches = {}
    for refund in refunds:
        definition = read(items[refund])
        cost = _section(definition, "need material")
        if (len(cost) == 2 and cost[1] == 1 and cost[0] in shown
                and '"[booster]"' in definition and '"[booster info]"' in definition):
            matches[cost[0]] = refund
    if (len(shown), len(matches)) != ((22, 6) if luke else (31, 2)):
        raise ValueError("unexpected assault sale/refund relationships")

    # Use existing localized ItemShop string references (native type 8).
    if luke:
        label = '8\t77562072\t// "<5::tab_name_luke_equipment>"'
    else:
        label = '8\t77765234\t// "<5::raid_shop_00>"'
        shown.remove(490014758)
        shown.insert(0, 490014758)
    blocked = set(_section(s, "not refundable items"))
    restricted = set(_section(s, "not trade items"))
    if blocked.intersection(matches):
        raise ValueError("nonrefundable offer in the refund tab")
    header = tabs[0].splitlines()
    return (
        s[:s.index(tabs[0])] + header[0] + "\n" + label + "\n"
        + '3\t39708850\t// "[item list]"\n' + _products(shown)
        + '3\t39708874\t// "[/item list]"\n3\t77365922\t// "[/tab]"\n'
        + tabs[1].split("\n0\t", 1)[0] + "\n" + _products(matches.values())
        + '3\t39708874\t// "[/item list]"\n3\t77365922\t// "[/tab]"\n'
        + '3\t77538334\t// "[not trade items]"\n'
        + _products(i for i in shown if i in restricted or i in matches)
        + '3\t77538370\t// "[/not trade items]"\n'
        + '3\t77538408\t// "[not refundable items]"\n'
        + _products(i for i in shown if i not in matches)
        + '3\t77538454\t// "[/not refundable items]"\n'
        + '3\t77365972\t// "[/sell info]"\n3\t1285486\t// "[message]"\n'
        + ("" if luke else label)
    ).rstrip()


def patch_raid(items, read, edit, paths):
    shop_ids = paths("itemshop")
    npc_ids = paths("npc")
    config = "etc/additionalraidreward.etc"
    s = read(config)
    rows = re.findall(r'3\t88393732\t.*?3\t88394116[^\n]*\n', s, re.S)
    seen = set()
    for row in rows:
        category, shop, npc = map(int, re.findall(r"^0\t(\d+)$", row, re.M))
        # Historical CN event overlays the same category with two missing
        # resources. Keep only the native Fiend War slot repurposed by K.
        if (category, shop, npc) == (3, 101298, 20315):
            if shop in shop_ids or npc in npc_ids:
                raise ValueError("unexpected event resource")
            s = s.replace(row, "")
            continue
        if category in seen or shop not in shop_ids or npc not in npc_ids:
            raise ValueError("unresolved assault menu entry")
        seen.add(category)
    if seen != set(range(1, 7)) or len(rows) != 7:
        raise ValueError("unexpected assault configuration")
    edit(config, s)
    for shop in (274, 400000052):
        p = shop_ids[shop].lower()
        edit(p, _window(read(p), items, read, shop == 400000052))
