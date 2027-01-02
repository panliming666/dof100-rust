"""Build the private I-profile exchange index from the selected AradForge workspace."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess

import build_collection95_s as growth_s
from build_story86 import decode, field, numbers

S_SHA = "88c6b9dd0e685e7bd564265483230d98c2dd210f5798244660085d418d6ea8f3"
J_SHA = "9ed0ec04e15acac395ccc868a1afffa7eeb4663849de44b3d586b33dcb39c2e1"
M_SHA = "c7d70dc238f65c58adc81be84c8bc364d931ee59781aca9664d3a823f58341d3"
N_SHA = "a6c71a25c1d14866966ccf39cb26fd4f5e987991d71d130c8ba9eafdc2666241"
R_SHA = "ae338435fd91b680173369a5b8fa8786e2510d3d4cee78852ac2f6eaed23794f"
Q_SHA = "9df5544feb1087736bdb7032500db7bdcf2286fd3429c17ef7a6e86c9b0dc216"
P_SHA = "7634e34f9ca9dfb4426b73463d3864458117ac566646e349d6015cf16938676d"
O_SHA = "ec30d8b5777dea97227204acb372a3d8a5a826ef71071e542ecb9dd6f3ecaf4a"
L_SHA = "433c7e0ba26ae009c8ed2cdb7f17453be9a2d0a442478021d6ddf1379ff0106e"
K_SHA = "c6dca0b2b10e2ca803654bd198ce451fe68c3e667fde4b5ab951e2de40c6e427"
I_SHA = "e3e50d5e769fc4363c5317002b6ca9535b139543a12a0a186ef7b14114c9fa04"


JOBS = ("swordman", "fighter", "gunner", "mage", "priest", "at gunner", "thief", "at fighter",
        "at mage", "demonic swordman", "creator mage", "at swordman", "knight", "demonic lancer",
        "at priest", "gun blader")
PARTS = ("hat", "hair", "face", "coat", "pants", "shoes", "breast", "waist", "skin",
         "aurora", "weapon", "aura skin")


def job_mask(script):
    block = re.search(r"(?s)\[usable job\](.*?)\[/usable job\]", script)
    if not block:
        return 65535
    names = set(re.findall(r"\[([a-z ]+)\]", block[1]))
    return 65535 if "all" in names else sum(1 << JOBS.index(job) for job in names)


def selections(script, equipment, days):
    boxes = []
    for body in re.findall(r"(?s)\[booster select category\](.*?)\[/booster select category\]", script):
        header = re.match(r"\s*(\d+)\s+(\d+)\s+", body)
        if not header:
            return []
        category, color = map(int, header.groups())
        blocks = body[header.end():]
        pattern = r"(?s)\[(avatar|equipment|etc|creature|stackable|emblem)\]([\s\d]+)\[/\1\]"
        if re.sub(pattern, "", blocks).strip():
            return []
        rewards = []
        for key, value in re.findall(pattern, blocks):
            width = 4 if key == "avatar" else 2
            values = numbers(value)
            if not values or len(values) % width:
                return []
            for offset in range(0, len(values), width):
                item, count, *avatar = values[offset:offset+width]
                if min(item, count) <= 0:
                    return []
                if avatar and (avatar[1] or days):
                    # Resolve the exact type row. Two imported suits supply the
                    # initial coat skill, verified against the actual list.
                    record = equipment(item)
                    rows = numbers(field(record, "avatar type select"))[::7]
                    model, initial = avatar
                    if not 1 <= model <= len(rows) or rows[model - 1] != days:
                        return []
                    if initial:
                        info = equipment_rule(record)
                        if not info or not info.get("avatar") or info["avatar"][2][:1] != [initial]:
                            return []
                if not avatar and days:
                    return []
                rewards.append([item, count, avatar[0] if avatar else 3])
        if not rewards or len({row[0] for row in rewards}) != len(rewards):
            return []
        boxes.append([category, color, rewards])
    if len({(a, b) for a, b, _ in boxes}) != len(boxes):
        return []
    return boxes


def pools(script, equipment, source):
    # Keep complete groups and draw counts, including job-specific pools.
    block = re.search(r"(?s)\[booster info\](.*?)\[/booster info\]", script)
    pattern = r"(?s)\[(etc|equipment|stackable|cera|avatar|charactor|creature|emblem)\](.*?)\[/\1\]"
    if not block or re.sub(pattern, "", block[1]).strip():
        return [], []
    groups, conditional = [], []
    for key, raw in re.findall(pattern, block[1]):
        if key == "charactor":
            match = re.fullmatch(r"\s*.\[([a-z ]+)\].\s+([\s\d]+)", raw)
            if not match or match[1] not in JOBS:
                return [], []
            low, high, draw, *data = numbers(match[2])
        else:
            if not re.fullmatch(r"[-\d\s]+", raw):
                return [], []
            draw, *data = numbers(raw)
        width = 5 if key == "avatar" else 3
        if not 1 <= draw <= 255 or not data or len(data) % width:
            return [], []
        pool = []
        for pos in range(0, len(data), width):
            item, weight, qty, *extra = data[pos:pos+width]
            if extra and extra != [0, 0]:
                # Only the two priest packages with a verified permanent row.
                rows = numbers(field(equipment(item), "avatar type select"))[::7]
                if (source not in (490702262, 497000034) or extra[1] or
                        not 1 <= extra[0] <= len(rows) or rows[extra[0] - 1]):
                    return [], []
            # Jolin's second group has an explicit non-winning branch.
            if source == 490010014 and [item, weight, qty] == [-1, 9970, 1]:
                pool.append([0, weight, qty])
                continue
            if min(item, weight, qty) <= 0:
                return [], []
            pool.append([item, weight, qty])
        if key == "charactor":
            conditional.extend([[JOBS.index(match[1]), low, high, pool]] * draw)
        else:
            groups.extend([pool] * draw)
    return groups, conditional


def equipment_rule(script):
    kind = re.search(r"\[equipment type\]\s*.\[(.+?)\]", script)
    if not kind:
        return None
    if kind[1] == "creature":
        return dict(pet=True)
    if not kind[1].endswith(" avatar") or kind[1][:-7] not in PARTS:
        return None
    part = PARTS.index(kind[1][:-7])
    options = []
    block = re.search(r"(?s)\[avatar select ability\](.*?)\[/avatar select ability\]", script)
    if block:
        options = sorted(set(map(int, re.findall(r"(\d+)\s+.\[[A-Z_ ]+\]", block[1]))))
    return dict(avatar=[part, job_mask(script), options])


def children(rule):
    for _, _, rewards in rule.get("choices", []):
        yield from (row[0] for row in rewards)
    for group in rule.get("pools", []):
        yield from (row[0] for row in group)
    for _, _, _, group in rule.get("conditional", []):
        yield from (row[0] for row in group)


def growth_inputs(proc, full=False):
    # LocalCashAvatarCatalog.ParseAbilityCases + FreshRoot AvatarOptionRules.
    cases = {}
    for key, body in re.findall(r"(?s)\[ability case\]\s*(\d+)\s*(.*?)\[/ability case\]",
                                decode(proc, "skill/abilitydatas.dat")):
        cases[int(key)] = {int(i) for i in re.findall(r"(\d+)\s+.\[[A-Z_ ]+\]", body)}
    raw = decode(proc, "etc/(r)cerashop.etc")
    data = " ".join(raw.split(f"[{tag}]")[1].split(f"[/{tag}]")[0] for tag in ("community package", "package"))
    rows = re.findall(r"(15\d{5})\s+(495\d{6})\s+0\s+0\s+(\d+)\s+.[^" + chr(96) + r"]+.\s+[012]\s+0\s+-1\s+-1\s+(-?\d+)", data)
    offers = {int(k): [int(i), int(price), int(job) % 256] for k, i, price, job in rows}
    # The S PVF publishes the previously event-only SKU as a regular product.
    if len(offers) != len(rows) or len(rows) != (4286 if full else 4285):
        raise ValueError(("wardrobe products", len(offers)))
    # LocalPvfCashPackageCatalog: the growth catalogue has no supplemental
    # coupons, purchase periods or bonuses for the imported products.
    for tag in ("buy restrict item", "discount list", "buy only cera point"):
        if f"[{tag}]" in raw:
            extra = numbers(raw.split(f"[{tag}]")[1].split(f"[/{tag}]")[0])
            if set(extra).intersection(set(offers) | {o[0] for o in offers.values()}):
                raise ValueError(("unhandled wardrobe policy", tag))
    for path in ("etc/chn_coupon.etc", "etc/chn_cerashop_multibonus.etc"):
        if set(offers).intersection(numbers(decode(proc, path))):
            raise ValueError(("unhandled wardrobe policy", path))
    return cases, offers


def random_outfit(raw):
    # GiftCatalog.ReadRandom: repeated IDs with distinct ability IDs are
    # different weighted rows. Keep the option alongside each draw.
    text = re.search(r"(?s)\[booster info\](.*?)\[/booster info\]", raw)[1]
    pattern = r"(?s)\[avatar\]([\s\d]+)\[/avatar\]"
    if re.sub(pattern, "", text).strip():
        raise ValueError("unexpected outfit group")
    groups, options = [], []
    for block in re.findall(pattern, text):
        draws, *v = numbers(block)
        if not 1 <= draws <= 255 or not v or len(v) % 5 or any(v[3::5]):
            raise ValueError("unexpected outfit weights")
        group = [v[i:i+3] for i in range(0, len(v), 5)]
        if any(min(entry) < 1 for entry in group):
            raise ValueError("invalid outfit amount")
        groups.extend([group] * draws)
        options.extend([v[4::5]] * draws)
    return groups, options


def build(proc, custody=None, raid=False, event=False, miang=None):
    full = miang is not None
    extended = custody is not None
    cases, offers = growth_inputs(proc, full) if extended else ({}, {})
    paths = dict(re.findall(r"(\d+)\s+`([^`]+)`",
                            decode(proc, "list/stackable.lst")))
    gear = dict(re.findall(r"(\d+)\s+\x60([^\x60]+)\x60", decode(proc, "list/equipment.lst")))
    scripts = {}

    def equipment(item):
        if item not in scripts:
            scripts[item] = decode(proc, gear[str(item)])
        return scripts[item]

    products = {}
    for shop, npc, name, length in [(10255, 200114, "ufo", 68), (10256, 200115, "cloud", 219)]:
        raw = decode(proc, f"itemshop/collection95_{name}.shp")
        items = numbers(" ".join(re.findall(r"\[item list\]([\s\d]+)\[/item list\]", raw)))
        if int(field(raw, "NPC")) != npc or len(items) != length:
            raise ValueError(shop)
        for item in items:
            products[item] = shop
    rules = {1: dict(limit=2147483647)}
    pending = set(products) | {490986800, 72683718}
    if extended:
        rules[0] = dict(offers=offers, custody=custody)
        pending.update(v[0] for v in offers.values())
        pending.update((2600014, 490718786))
    if full:
        pending.update(growth_s.COMPASS)
    raid_ids = {}
    if raid:
        for shop, npc, name, length in [(10257, 328, "anton", 78), (10258, 460, "luke", 28)]:
            raw = decode(proc, f"itemshop/growth_{name}.shp")
            if name == "luke" and full:
                length += 4
            elif name == "luke":
                # Keep Erika's original refund tab out of direct purchases.
                raw, tabs = re.subn(r"(?s)\[tab\]\s*<5::tab_name_refund>.*?\[/tab\]", "", raw)
                if tabs != 1:
                    raise ValueError(shop)
            ids = numbers(" ".join(re.findall(r"\[item list\]([\s\d]+)\[/item list\]", raw)))
            if int(field(raw, "NPC")) != npc or len(ids) != length or set(ids) & raid_ids.keys():
                raise ValueError(shop)
            for item in ids:
                # Entry tickets/stone use the existing single-ticket transaction.
                if item not in (3341, 490014758):
                    raid_ids[item] = shop
                    pending.add(item)
    raid_children = set()
    # Pre-collect the verified event equipment before traversing the graph.
    # One item may be reached through several nested rewards.
    event_gear = set()
    if event:
        lord, conditional = pools(decode(proc, paths["10002757"]), equipment, 10002757)
        if conditional or len(lord) != 1 or len(lord[0]) != 100:
            raise ValueError("lord jar")
        event_gear.update(row[0] for row in lord[0])
        event_gear.add(2747342)  # Adventurer without Fear, Lv20 gift
        weapon = decode(proc, paths["10153503"])
        for group in re.findall(r"(?s)\[equipment\](.*?)\[/equipment\]", weapon):
            event_gear.update(numbers(group)[::2])
        if any(str(i) not in gear or str(i) in paths for i in event_gear):
            raise ValueError(("unresolved event gear", [i for i in event_gear if str(i) not in gear or str(i) in paths]))
    visited = set()
    while pending:
        item = pending.pop()
        if item in visited or item <= 1:
            continue
        visited.add(item)
        if str(item) not in paths:
            if str(item) in gear:
                special = equipment_rule(equipment(item))
                if extended and special and "avatar" in special:
                    case = int(field(equipment(item), "ability case index") or 0)
                    if case in cases:
                        old = special["avatar"][2]
                        special["avatar"][2] = sorted(set(old) | cases[case])
                if not special and (item in raid_ids or item in raid_children or item in event_gear):
                    special = dict(gear=True, limit=1)
                    if item in raid_ids:
                        price = numbers(field(equipment(item), "need material"))
                        if len(price) != 2 or min(price) <= 0:
                            raise ValueError(item)
                        special.update(raid=raid_ids[item], cost=price)
                        pending.add(price[0])
                if special:
                    rules[item] = special
            continue
        raw = decode(proc, paths[str(item)])
        if full:
            raw = growth_s.prepare(item, raw)
        kind = re.search(r"\[stackable type\]\s*.\[(.+?)\]", raw)
        if not kind:
            continue
        kind = kind[1]
        maximum = int(field(raw, "stack limit") or 2147483647)
        level = int(field(raw, "minimum level") or 1)
        price = int(field(raw, "price") or 0)
        material = numbers(field(raw, "need material")) or [0, 0]
        extra = []
        if item in raid_ids and len(material) == 4:
            material, extra = material[:2], material[2:]
            if min(material + extra) <= 0 or extra[0] == material[0]:
                raise ValueError(item)
            pending.add(extra[0])
        if len(material) != 2 or maximum < 1 or level < 1 or price < 0 or min(material) < 0:
            raise ValueError((item, maximum, level, price, material))
        rule = rules[item] = dict(shop=products.get(item, 0), price=price, cost=material, level=level,
                                  material=kind == "material", limit=maximum,
                                  box=kind in ("booster", "booster selection"))
        if item in raid_ids:
            rule["raid"] = raid_ids[item]
            if kind == "material expert job":
                rule["expert"] = True
            if extra:
                rule["extra"] = extra
        if full and kind == "material expert job":
            rule["expert"] = True
        if full and item in growth_s.JARS:
            growth_s.legacy(item, kind, raw, paths, gear, rules, pending)
        if extended and kind == "avatar emblem":
            rule["emblem"] = True
        if raid and item == 10094738:
            rows = numbers(re.search(r"(?s)\[int data\](.*?)\[/int data\]", raw)[1])
            if (kind != "upgradable legacy" or field(raw, "lottery use cost")
                    or not rows or len(rows) % 3 or min(rows) < 1):
                raise ValueError(item)
            rule["lottery"] = [rows[i:i+3] for i in range(0, len(rows), 3)]
            for reward, _, count in rule["lottery"]:
                if str(reward) not in gear or count != 1:
                    raise ValueError(reward)
                raid_children.add(reward)
                pending.add(reward)
        if extended and item == 497000087:
            values = numbers(re.search(r"(?s)\[int data\](.*?)\[/int data\]", raw)[1])
            if kind != "upgradable legacy" or not values or len(values) % 3 or min(values) < 1:
                raise ValueError("invalid legacy jar")
            rule["fee"] = int(field(raw, "lottery use cost"))
            rule["lottery"] = [values[i:i+3] for i in range(0, len(values), 3)]
            for reward, _, n in rule["lottery"]:
                if str(reward) in gear and n == 1:
                    rules[reward] = dict(gear=True, limit=1)
                elif reward == 3330:
                    pending.add(reward)
                else:
                    raise ValueError(("unknown legacy jar reward", reward, n))
        if extended and kind == "usable cera package" and (full or "wardrobe95/" in paths[str(item)].lower()):
            data = numbers(field(raw, "package data"))
            if data and len(data) % 2 == 0 and min(data) > 0:
                rule.update(box=True, package=True, jobs=job_mask(raw),
                            pools=[[[i, 1, n]] for i, n in zip(data[::2], data[1::2])])
                pending.update(data[::2])
                continue
        if material[0]:
            pending.add(material[0])
        # N and later use premium booster rows for the multi-use dialog.
        # The contract service owns the credit. Never mint preview items.
        if (item in (30, 31, 43, 44, 2660703, 2660409, 10000391, 10000388)
                or event and item in (33, 45, 2660410, 2660411, 10000389)):
            rule["box"] = False
        if not rule["box"]:
            continue
        rule["jobs"] = job_mask(raw)
        if any("[" + key + "]" in raw for key in
                ("usable date", "enable period", "usable count", "use limit", "booster material")):
            continue
        if extended and (495000001 <= item <= 495000005 or item in (495001931, 495001932)):
            rule["pools"], rule["abilities"] = random_outfit(raw)
        elif kind == "booster selection":
            # Durations belong to a specific type row on each actual reward.
            # A nominal model number alone is not a duration.
            days = {10089514: 30, 490000396: 30, 497000055: 30, 490004318: 30,
                    10153497: 7, 10097844: 15, 497000029: 120}.get(item, 0)
            if full and item in (490700958, 490703730, 490703731):
                days = 15 if item == 490700958 else 30
            if days:
                rule["days"] = days
            if extended:
                # A single colour may omit the colour field, which is zero on C160.
                raw = re.sub(r"(\[booster select category\]\s*\d+)(?=\s*\[)", r"\1 0", raw)
            if event and item == 10153503:
                attrs = r"\[booster equipment upgrade\]\s*7\s+\[booster equipment separate\]\s*3\s+\[booster equipment grade\]\s*4\s+"
                raw, groups = re.subn(attrs, "", raw)
                if groups != 6:
                    raise ValueError("Elsword weapon properties")
                rule["craft"] = [7, 3]
            rule["choices"] = selections(raw, equipment, days)
            rule["choose"] = int(field(raw, "booster selection num"))
        else:
            rule["pools"], rule["conditional"] = pools(raw, equipment, item)
            if item == 2683249 and "30天" in raw:
                rule["days"] = 30
        if item in raid_ids or item in raid_children:
            raid_children.update(children(rule))
        pending.update(children(rule))

    if full:
        growth_s.finish(rules, miang)
    # Deny the whole transaction if a nested reward cannot be resolved.
    def supported(item, seen):
        if item not in rules or item in seen:
            return False
        rule = rules[item]
        if not rule.get("box"):
            return True
        ids = set(children(rule)) - {0}
        return bool(ids) and all(supported(i, seen | {item}) for i in ids)
    for item, rule in rules.items():
        if not supported(item, set()):
            for key in ("choices", "pools", "conditional"):
                rule.pop(key, None)
    if event:
        missing = [i for i, rule in rules.items() if rule.get("shop") == 10256 and
                   rule.get("box") and not supported(i, set())]
        if missing:
            raise ValueError(("incomplete Cloud offers", missing))
    if full:
        for item, rule in rules.items():
            if rule.get("box") and not supported(item, set()):
                raise ValueError(("incomplete reward graph", item))
        for item, _, _ in offers.values():
            if not rules[item].get("box"):
                raise ValueError(("no wearable product", item))
    return rules


def main():
    parser = argparse.ArgumentParser()
    for key in ("forge", "pvf", "output"):
        parser.add_argument("--" + key, required=True, type=Path)
    parser.add_argument("--custody", type=Path)
    parser.add_argument("--miang", type=Path)
    args = parser.parse_args()
    digest = hashlib.sha256(args.pvf.read_bytes()).hexdigest()
    if (digest == S_SHA) != bool(args.miang):
        raise ValueError("S requires --miang")
    if (digest in (P_SHA, Q_SHA, R_SHA, S_SHA)) != bool(args.custody):
        raise ValueError("P through S require matching custody rules")
    if digest not in (I_SHA, J_SHA, K_SHA, L_SHA, M_SHA, N_SHA, O_SHA, P_SHA, Q_SHA, R_SHA, S_SHA):
        raise ValueError("expected a known growth client (I through S)")
    with subprocess.Popen([args.forge, "run", args.pvf, "--jsonl", "--quiet"],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          text=True, encoding="utf-8") as proc:
        try:
            rules = build(proc, json.loads(args.custody.read_bytes()) if args.custody else None,
                          digest in (Q_SHA, R_SHA, S_SHA), digest in (R_SHA, S_SHA), args.miang)
        finally:
            proc.stdin.close()
        if proc.wait():
            raise ValueError("AradForge read failure")
    data = json.dumps(rules, sort_keys=True, separators=(",", ":")).encode()
    with args.output.open("xb") as target:
        target.write(data)
    print(len(rules), len(data), hashlib.sha256(data).hexdigest())


if __name__ == "__main__":
    main()
