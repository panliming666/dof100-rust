#!/usr/bin/env python3
"""Pinned ordinary equipment inheritance families and source restrictions."""
import argparse
import base64
import gzip
import re
import struct
from pathlib import Path

SOURCE = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"


def project(root):
    source=(root / "EquipmentInheritance.Pvf.cs").read_text(encoding="utf-8-sig")
    assert "internal const int Ore = 10312876, Price = 50;" in source
    groups={}
    for group, ids in re.findall(r"\bAdd\((-?\d+),\s*([\d,\s]+)\);", source):
        for item in re.findall(r"\d+",ids):
            item=int(item)
            assert item not in groups
            groups[item]=int(group)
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
    rows=[(item,group,item not in blocked) for item,group in sorted(groups.items())]
    assert len(rows)==2290 and sum(x[2] for x in rows)==1562
    return rows


def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("source",type=Path)
    parser.add_argument("output",type=Path)
    parser.add_argument("--check",action="store_true")
    args=parser.parse_args()
    rows=project(args.source)
    raw=b"".join(struct.pack("<IbB",item,group,allowed) for item,group,allowed in rows)
    if args.check:
        assert gzip.decompress(base64.b64decode(args.output.read_text()))==raw
    else:
        encoded=base64.b64encode(gzip.compress(raw,mtime=0)).decode()
        args.output.write_text("\n".join(encoded[i:i+100] for i in range(0,len(encoded),100))+"\n")
    print(f"ordinary inheritance families: {len(rows)} entries, {sum(x[2] for x in rows)} source-eligible")


if __name__=="__main__":
    main()
