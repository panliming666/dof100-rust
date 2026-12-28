#!/usr/bin/env python3
"""Project only the deterministic first ordinary forge step from the pinned source."""
import argparse
import base64
import gzip
import json
import re
import struct
from pathlib import Path

SOURCE = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"


def data(root, name):
    with gzip.open(root / name, "rt", encoding="utf-8") as stream:
        return json.load(stream)


def f32(value):
    return struct.unpack("<f", struct.pack("<f", value))[0]


def project(root):
    weapon = data(root, "weapon-craft-cn.json.gz")
    wear = data(root, "wear-sale.json.gz")
    meta = data(root, "equipment-meta.json.gz")
    source = (root / "WeaponCraftCN.Pvf.cs").read_text(encoding="utf-8-sig")
    success = re.search(r"Success=\[([^\]]+)\]", source).group(1).split(",")
    assert int(success[0]) == 10000
    rates = [f32(float(x.strip().rstrip("f"))) for x in re.search(r"RarityWeight=\[([^\]]+)\]", source).group(1).split(",")]
    high_rates = [f32(float(x.strip().rstrip("f"))) for x in re.search(r"HighRarityWeight=\[([^\]]+)\]", source).group(1).split(",")]
    assert len(rates) == len(high_rates) == 8
    remodel = (root / "RemodelCN.Pvf.cs").read_text(encoding="utf-8-sig").split("Group(long item) => item switch", 1)[1].split("};", 1)[0]
    blocked = set()
    for line in remodel.splitlines():
        if match := re.search(r">=(\d+) and <=(\d+) => (\d+)", line):
            first, last, group = map(int, match.groups())
            if group:
                blocked.update(range(first, last+1))
        elif match := re.search(r"^\s*(\d+) => (\d+)", line):
            item, group = map(int, match.groups())
            if group:
                blocked.add(item)
    assert len(blocked) == 1181
    rental = (root / "PcRoomRental.Pvf.cs").read_text(encoding="utf-8-sig").split("item switch", 1)[1].split("};", 1)[0]
    rental_ids = set(int(x) for line in rental.splitlines() for x in re.findall(r"\d+", line.split("=>")[0]))
    weapons = (root / "GameServer.PcRoomWeapon.cs").read_text(encoding="utf-8-sig").split("int[][] Weapons", 1)[1].split("];", 1)[0]
    for row in re.findall(r"\[([\d, ]+)\]", weapons):
        rental_ids.update(int(x) for x in row.split(","))
    privileges = (root / "PrivilegeRentals.Pvf.cs").read_text(encoding="utf-8-sig")
    packages = re.findall(r"\]\s*=\s*\[([\d, ]+)\]", privileges)
    assert len(packages) == 129
    privilege_ids = set()
    for package in packages:
        ids = list(map(int, package.split(",")))
        assert len(ids) == 48
        privilege_ids.update(ids[::4])
    blocked.update(rental_ids)
    blocked.update(privilege_ids)
    ranges = []
    count = 0
    for key in sorted(weapon, key=int):
        item = int(key)
        info = weapon[key]
        if item in blocked or key not in wear or wear[key][0] != 11 or key not in meta:
            continue
        grade, minimum = info[0], info[1]
        rarity, level = meta[key][0], meta[key][1]
        if not 0 <= minimum <= 100 or info[5] != 0 or not (1 <= level <= 100 and 0 <= rarity < 8):
            continue
        high = level >= 96
        if not high and not 1 <= grade <= 101:
            continue
        units = 51 if high else (grade+1)//2
        factor = f32((high_rates if high else rates)[rarity] + f32(1e-7))
        cost = max(1, int(f32(units*factor)))
        minimum = max(1, minimum)
        count += 1
        if ranges and ranges[-1][1]+1 == item and ranges[-1][2:] == [minimum,cost]:
            ranges[-1][1] = item
        else:
            ranges.append([item,item,minimum,cost])
    assert count == 22610 and len(ranges) == 16802
    return count, ranges


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    count, ranges = project(args.source)
    raw = b"".join(struct.pack("<IIBB", *row) for row in ranges)
    if args.check:
        assert gzip.decompress(base64.b64decode(args.output.read_text())) == raw
    else:
        encoded = base64.b64encode(gzip.compress(raw, mtime=0)).decode()
        args.output.write_text("\n".join(encoded[i:i+100] for i in range(0,len(encoded),100))+"\n")
    print(f"first ordinary forge source rules: {count} weapons, {len(ranges)} ranges")


if __name__ == "__main__":
    main()
