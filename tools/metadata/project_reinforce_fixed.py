#!/usr/bin/env python3
"""Project source-confirmed permanent deterministic enhancement vouchers and eligible native gear."""
import argparse
import base64
import gzip
import json
import re
import struct
from pathlib import Path

SOURCE = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"


def data(root, filename):
    with gzip.open(root / filename, "rt", encoding="utf-8") as f:
        return json.load(f)


def project(root):
    text = (root / "ReinforcementTickets.Pvf.cs").read_text(encoding="utf-8-sig")
    active = text.split("Active = new()", 1)[1].split("};", 1)[0]
    tickets = {
        item: int(target)
        for item, target, chance in re.findall(r"\[(\d+)\]\s*=\s*new\((\d+),\s*(\d+)\)", active)
        if int(item) < 100_000_000 and int(chance) == 100
    }
    assert len(tickets) == 21
    # The independent C# oracle also checks EventOf, VoucherDays and CategoryRange.
    wear = data(root, "wear-sale.json.gz")
    meta = data(root, "equipment-meta.json.gz")
    weapon = data(root, "weapon-craft-cn.json.gz")
    armor = data(root, "armor-craft-cn.json.gz")
    remodel = (root / "RemodelCN.Pvf.cs").read_text(encoding="utf-8-sig")
    groups = remodel.split("Group(long item) => item switch", 1)[1].split("};", 1)[0]
    blocked = set()
    for line in groups.splitlines():
        if match := re.search(r">=(\d+) and <=(\d+) => (\d+)", line):
            first, last, group = map(int, match.groups())
            if group:
                blocked.update(range(first, last+1))
        elif match := re.search(r"^\s*(\d+) => (\d+)", line):
            item, group = map(int, match.groups())
            if group:
                blocked.add(item)
    assert len(blocked) == 1181
    ranges = []
    count = 0
    for key in sorted(wear, key=int):
        item = int(key)
        slot = wear[key][0]
        info = meta.get(key)
        if not 11 <= slot <= 23 or slot == 17 or not info or not (1 <= info[1] <= 100 and 0 <= info[0] <= 7) or item in blocked:
            continue
        if slot == 11:
            level = weapon.get(key, [0, 0, 0])[2]
            if not 0 <= level <= 100:
                continue
            minimum = max(1, level)
        else:
            if armor.get(key, [0, 0])[1] & 1:
                continue
            minimum = 1
        count += 1
        if ranges and ranges[-1][1] + 1 == item and ranges[-1][2:] == [slot, minimum]:
            ranges[-1][1] = item
        else:
            ranges.append([item, item, slot, minimum])
    assert count == 56377 and len(ranges) == 4835
    return {"SourceCommit": SOURCE, "Tickets": tickets}, b"".join(struct.pack("<IIBB", *row) for row in ranges)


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
        coded = base64.b64encode(gzip.compress(targets, mtime=0)).decode()
        args.targets.write_text("\n".join(coded[i:i+100] for i in range(0,len(coded),100))+"\n")


if __name__ == "__main__":
    main()
