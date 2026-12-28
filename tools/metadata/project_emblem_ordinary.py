#!/usr/bin/env python3
"""Reproject the pinned ordinary raw gear-part and primary old badge colors."""
import argparse
import base64
import collections
import gzip
import json
import struct
from pathlib import Path

SOURCE = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
PART = {12:"[shoulder]",13:"[coat]",14:"[waist]",15:"[pants]",16:"[shoes]",
        18:"[support]",19:"[magic stone]",21:"[amulet]",22:"[wrist]",23:"[ring]"}

def project(root):
    with (root/"medal-daphne.json").open() as f:
        source=json.load(f)
    with gzip.open(root/"equipment-meta.json.gz","rt") as f:
        meta=json.load(f)
    with gzip.open(root/"wear-sale.json.gz","rt") as f:
        wear=json.load(f)
    ranges=[]
    counts=collections.Counter()
    for key in sorted(wear,key=int):
        part=wear[key][0]
        if part not in PART or key not in meta or not (2<=meta[key][0]<=7 and 1<=meta[key][1]<=100):
            continue
        item=int(key)
        counts[part]+=1
        if ranges and ranges[-1][1]+1==item and ranges[-1][2]==part:
            ranges[-1][1]=item
        else:
            ranges.append([item,item,part])
    raw=b"".join(struct.pack("<IIB",*row) for row in ranges)
    badges={key:colors for key,colors in source["Emblems"].items() if int(key)<3000000}
    assert len(badges)==558 and sum(counts.values())==42164 and len(ranges)==2515 and len(raw)==22635
    return {"SourceCommit":SOURCE,"Sockets":{str(part):source["Sockets"][name] for part,name in PART.items()},
            "Emblems":badges,"GearCount":sum(counts.values()),"RangeCount":len(ranges),"RawSize":len(raw),
            "GearRanges":base64.b64encode(gzip.compress(raw,mtime=0)).decode()}

def main():
    p=argparse.ArgumentParser()
    p.add_argument("source",type=Path)
    p.add_argument("output",type=Path)
    p.add_argument("--check",action="store_true")
    args=p.parse_args()
    expected=project(args.source)
    if args.check:
        actual=json.loads(args.output.read_text())
        assert gzip.decompress(base64.b64decode(actual["GearRanges"]))==gzip.decompress(base64.b64decode(expected["GearRanges"]))
        actual.pop("GearRanges")
        expected.pop("GearRanges")
        assert actual==expected
    else:
        args.output.write_text(json.dumps(expected,separators=(",",":"))+"\n")
    print("ordinary emblem primary colors=558 parts=10 raw metadata gears=42164")

if __name__=="__main__":
    main()
