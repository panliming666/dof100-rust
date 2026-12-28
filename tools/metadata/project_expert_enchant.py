#!/usr/bin/env python3
"""Project the frozen C# enchanting data (no runtime assets outside the source checkout)."""
import argparse
import base64
import gzip
import json
import re
import struct
from pathlib import Path

SOURCE = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"


def read_json(root, name):
    with gzip.open(root / name, "rt", encoding="utf-8") as f:
        return json.load(f)


def project(root):
    src = (root / "EnchantCards.Pvf.cs").read_text(encoding="utf-8-sig")
    formulas = {}
    for item, learn, guaranteed, costs in re.findall(
        r"\[(\d+)\]\s*=\s*new\((\d+),\s*(\d+),\s*\[([^]]*)\]\)", src
    ):
        formulas[item] = {
            "Learn": int(learn),
            "Guaranteed": int(guaranteed),
            "Costs": [int(n) for n in costs.split(",") if n.strip()],
        }
    experience = [
        [int(a), int(b)]
        for a, b in re.findall(
            r"\((\d+),\s*(\d+)\)", src.split("Experience =", 1)[1].split("];", 1)[0]
        )
    ]
    cards = {
        item: {"Recipe": int(recipe), "Slots": int(slots)}
        for item, recipe, slots in re.findall(
            r"\[(\d+)\]\s*=\s*new\((\d+),\s*(\d+)\)", src.split("Items = new()", 1)[1]
        )
    }
    assert (len(formulas), len(cards), len(experience)) == (6, 1239, 11)
    meta = {"SourceCommit": SOURCE, "Formulas": formulas, "Cards": cards, "Experience": experience}
    wear = read_json(root, "wear-sale.json.gz")
    weapon = read_json(root, "weapon-craft-cn.json.gz")
    armor = read_json(root, "armor-craft-cn.json.gz")
    ranges = []
    count = allowed_count = 0
    for key in sorted(wear, key=int):
        slot = wear[key][0]
        if not 11 <= slot <= 23:
            continue
        item = int(key)
        allowed = (key not in weapon or weapon[key][4] == 0) and (
            key not in armor or armor[key][1] & 4 == 0
        )
        count += 1
        allowed_count += allowed
        if ranges and ranges[-1][1] + 1 == item and ranges[-1][2:] == [slot, allowed]:
            ranges[-1][1] = item
        else:
            ranges.append([item, item, slot, allowed])
    assert (count, allowed_count, len(ranges)) == (82014, 79548, 4909)
    encoded = b"".join(struct.pack("<IIBB", *row) for row in ranges)
    return meta, encoded


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=Path)
    parser.add_argument("metadata", type=Path)
    parser.add_argument("targets", type=Path)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    meta, targets = project(args.source)
    if args.check:
        assert json.loads(args.metadata.read_text(encoding="utf-8")) == meta
        assert gzip.decompress(base64.b64decode(args.targets.read_text())) == targets
    else:
        args.metadata.write_text(json.dumps(meta, separators=(",", ":")) + "\n", encoding="utf-8")
        b64 = base64.b64encode(gzip.compress(targets, mtime=0)).decode()
        args.targets.write_text("\n".join(b64[i:i+100] for i in range(0,len(b64),100)) + "\n")


if __name__ == "__main__":
    main()
