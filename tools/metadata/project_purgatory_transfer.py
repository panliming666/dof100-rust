#!/usr/bin/env python3
"""Original direct permanent ordinary Purgatory transfer rules only."""
import argparse
import gzip
import json
import re
from pathlib import Path
SOURCE="68d38fbd5e2a26e6cbef6a500325a27299ddac1f"

def project(root):
    text=(root/"PurgatoryOptions.Pvf.cs").read_text(encoding="utf-8-sig")
    source=text.split("internal static Rule? Find",1)[1].split("};",1)[0]
    direct={}
    for items,family,part in re.findall(r"([\d\sor]+)\s*=>\s*new\(Family\.(Weapon|Armor|Eternal),\"([a-z]+)\"\)",source):
        if family=="Eternal":continue
        maximum=48 if family=="Weapon" else 24
        for item in re.findall(r"\d+",items):
            item=int(item);assert item not in direct
            direct[item]=[family,part,maximum]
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
    ability_source=(root/"RemodelCN.Pvf.cs").read_text(encoding="utf-8-sig").split("AbilitySource(long item) => item switch",1)[1].split("};",1)[0]
    blocked.update(int(x) for line in ability_source.splitlines() if "=>" in line and "_" not in line.split("=>")[0] for x in re.findall(r"\d+",line.split("=>")[0]))
    with gzip.open(root/"wear-sale.json.gz","rt") as f: wear=json.load(f)
    with gzip.open(root/"equipment-meta.json.gz","rt") as f: meta=json.load(f)
    result={str(i):rule for i,rule in sorted(direct.items()) if i not in blocked and str(i) in wear and str(i) in meta}
    assert len(result)==109
    return {"SourceCommit":SOURCE,"Rules":result}

def main():
    parser=argparse.ArgumentParser();parser.add_argument("source",type=Path);parser.add_argument("output",type=Path);parser.add_argument("--check",action="store_true");args=parser.parse_args()
    result=project(args.source)
    if args.check:assert json.loads(args.output.read_text())==result
    else:args.output.write_text(json.dumps(result,separators=(",",":"))+"\n")
    print(f"direct permanent transfer rules: {len(result['Rules'])}")

if __name__=="__main__":main()
