"""Build the private I-profile exchange index from the selected AradForge workspace."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess

from build_story86 import decode, field, numbers

I_SHA = "e3e50d5e769fc4363c5317002b6ca9535b139543a12a0a186ef7b14114c9fa04"


def pools(script):
    # Only support complete 1-draw stackable pools; never prune an outcome.
    block = re.search(r"(?s)\[booster info\](.*?)\[/booster info\]", script)
    if not block or not re.fullmatch(r"\s*(?:\[etc\][\d\s]+\[/etc\]\s*)+", block[1]):
        return []
    groups = []
    for raw in re.findall(r"\[etc\]([\d\s]+)\[/etc\]", block[1]):
        draw, *data = numbers(raw)
        if draw != 1 or not data or len(data) % 3 or min(data) < 1:
            return []
        groups.append([data[i:i+3] for i in range(0, len(data), 3)])
    return groups


def build(proc):
    paths = dict(re.findall(r"(\d+)\s+`([^`]+)`",
                            decode(proc, "list/stackable.lst")))
    products = {}
    for shop, npc, name, length in [(10255, 200114, "ufo", 68), (10256, 200115, "cloud", 219)]:
        raw = decode(proc, f"itemshop/collection95_{name}.shp")
        items = numbers(" ".join(re.findall(r"\[item list\]([\s\d]+)\[/item list\]", raw)))
        if int(field(raw, "NPC")) != npc or len(items) != length:
            raise ValueError(shop)
        for item in items:
            products[item] = shop
    rules = {}
    pending = set(products) | {490986800, 72683718}
    while pending:
        item = pending.pop()
        if item in rules or item <= 1 or str(item) not in paths:
            continue
        raw = decode(proc, paths[str(item)])
        kind = re.search(r"\[stackable type\]\s*.\[(.+?)\]", raw)
        if not kind:
            continue
        kind = kind[1]
        maximum = int(field(raw, "stack limit") or 2147483647)
        level = int(field(raw, "minimum level") or 1)
        price = int(field(raw, "price") or 0)
        material = numbers(field(raw, "need material")) or [0, 0]
        if len(material) != 2 or maximum < 1 or level < 1 or price < 0 or min(material) < 0:
            raise ValueError((item, maximum,level,price,material))
        groups = pools(raw) if kind == "booster" else []
        rules[item] = dict(shop=products.get(item, 0), price=price, cost=material, level=level,
                           material=kind == "material", limit=maximum, pools=groups,
                           box=kind in ("booster", "booster selection"))
        if material[0]:
            pending.add(material[0])
        for group in groups:
            pending.update(row[0] for row in group)
    for rule in rules.values():
        if any(row[0] not in rules for group in rule["pools"] for row in group):
            rule["pools"] = []
    return rules


def main():
    parser = argparse.ArgumentParser()
    for key in ("forge", "pvf", "output"):
        parser.add_argument("--" + key, required=True, type=Path)
    args = parser.parse_args()
    if hashlib.sha256(args.pvf.read_bytes()).hexdigest() != I_SHA:
        raise ValueError("expected I client")
    with subprocess.Popen([args.forge, "run", args.pvf, "--jsonl", "--quiet"],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          text=True, encoding="utf-8") as proc:
        try:
            rules = build(proc)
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