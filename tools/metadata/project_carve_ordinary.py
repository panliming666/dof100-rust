#!/usr/bin/env python3
"""Pinned ordinary 95→96–100 carving pairs; no item upgrade conversions."""
import argparse
import base64
import gzip
import json
import re
import struct
from pathlib import Path

SOURCE = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"

def project(root):
    text=(root/"CarvingCN.Pvf.cs").read_text(encoding="utf-8-sig")
    raw=text.split("private static readonly uint[] Ranges=[",1)[1].split("];",1)[0]
    raw=re.sub(r"//[^\n]*","",raw)
    values=list(map(int,re.findall(r"\d+",raw)))
    assert len(values)%3==0
    families={}
    for first,last,kind in zip(values[0::3],values[1::3],values[2::3]):
        assert first<=last and 12<=kind<=68
        for item in range(first,last+1):
            assert item not in families
            families[item]=kind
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
    amalgamated=set(int(x) for line in amalgamation.splitlines() if "=>" in line for x in re.findall(r"\d+",line.split("=>")[0]))
    with gzip.open(root/"equipment-meta.json.gz","rt") as f: meta=json.load(f)
    with gzip.open(root/"wear-sale.json.gz","rt") as f: wear=json.load(f)
    rows=[]
    for item,kind in sorted(families.items()):
        key=str(item)
        if key not in meta or key not in wear: continue
        level=meta[key][1];part=wear[key][0]
        if not 95<=level<=100 or not 11<=part<=23 or part==17: continue
        flags=int(item in blocked)|2*int(item in amalgamated)
        rows.append((item,kind,level,part,flags))
    assert len(rows)==10006 and sum(r[2]==95 for r in rows)==7498 and sum(r[4]==0 for r in rows)==8966
    return rows

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("source",type=Path);parser.add_argument("output",type=Path)
    parser.add_argument("--check",action="store_true");args=parser.parse_args()
    rows=project(args.source)
    raw=b"".join(struct.pack("<IBBBB",*r) for r in rows)
    if args.check:
        assert gzip.decompress(base64.b64decode(args.output.read_text()))==raw
    else:
        coded=base64.b64encode(gzip.compress(raw,mtime=0)).decode()
        args.output.write_text("\n".join(coded[i:i+100] for i in range(0,len(coded),100))+"\n")
    print(f"source ordinary carving: {len(rows)} templates")

if __name__=="__main__":
    main()
