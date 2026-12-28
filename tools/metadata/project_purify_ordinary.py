#!/usr/bin/env python3
"""Pinned ordinary legacy purification material and known normal aura gear."""
import argparse
import base64
import gzip
import json
import re
import struct
from pathlib import Path

SOURCE="68d38fbd5e2a26e6cbef6a500325a27299ddac1f"

def project(root):
    with gzip.open(root/"equipment-craft.json.gz","rt") as f: craft=json.load(f)
    materials={k:v for k,v in craft["Purify"].items() if int(k)<100000000}
    assert len(materials)==11 and all(v==1 for v in materials.values())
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
    amalgamation=(root/"AmalgamationCN.Pvf.cs").read_text(encoding="utf-8-sig").split("Group(long item) => item switch",1)[1].split("};",1)[0]
    blocked.update(int(x) for line in amalgamation.splitlines() if "=>" in line for x in re.findall(r"\d+",line.split("=>")[0]))
    with gzip.open(root/"equipment-meta.json.gz","rt") as f: meta=json.load(f)
    with gzip.open(root/"wear-sale.json.gz","rt") as f: wear=json.load(f)
    ranges=[];count=0
    for key in sorted(wear,key=int):
        item=int(key)
        if item in blocked or key not in meta:continue
        rarity,level=meta[key][:2];part=wear[key][0]
        if not(1<=level<=100 and 0<=rarity<=7 and 11<=part<=23 and part!=17):continue
        count+=1
        if ranges and ranges[-1][1]+1==item:ranges[-1][1]=item
        else:ranges.append([item,item])
    assert count==69778 and len(ranges)==3807
    return {"SourceCommit":SOURCE,"Materials":materials},count,ranges

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("source",type=Path);parser.add_argument("metadata",type=Path);parser.add_argument("targets",type=Path)
    parser.add_argument("--check",action="store_true");args=parser.parse_args()
    metadata,count,ranges=project(args.source)
    raw=b"".join(struct.pack("<II",*r) for r in ranges)
    if args.check:
        assert json.loads(args.metadata.read_text())==metadata
        assert gzip.decompress(base64.b64decode(args.targets.read_text()))==raw
    else:
        args.metadata.write_text(json.dumps(metadata,separators=(",",":"))+"\n")
        coded=base64.b64encode(gzip.compress(raw,mtime=0)).decode()
        args.targets.write_text("\n".join(coded[i:i+100] for i in range(0,len(coded),100))+"\n")
    print(f"ordinary legacy purification: {len(metadata['Materials'])} materials, {count} known normal gears")

if __name__=="__main__":
    main()
