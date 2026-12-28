#!/usr/bin/env python3
"""Generate ordinary native dye masks from the explicitly pinned source tree.

The separate C# oracle verifies the resulting whole-catalog digest through the
actual source eligibility function, rather than trusting the extraction alone.
"""
from pathlib import Path
import argparse
import base64
import bisect
import gzip
import json
import re
import struct

def seq(name, text):
    match = re.search(r"\b" + name + r"\s*(?:=>|=)\s*\[(.*?)\];", text, re.S)
    return list(map(int, re.findall(r"\d+", match[1])))

def contains(ranges, item):
    index = bisect.bisect_left(ranges, item)
    return (index < len(ranges) and ranges[index] == item) or index % 2

def project(root):
    source = (root / "AvatarDyes.Pvf.cs").read_text(encoding="utf-8")
    colors, ordinary, rare = (seq(name, source) for name in ("Colors", "Ordinary", "Rare"))
    values = seq("Ranges", (root / "AvatarServices.Pvf.g.cs").read_text(encoding="utf-8"))
    ranges = [values[i:i+6] for i in range(0, len(values), 6)]
    panda = (root / "MayRewardsCN.Pvf.cs").read_text(encoding="utf-8").split("internal static bool PandaOutfit")[0]
    pandas = set(map(int, re.findall(r"\[(\d+)\]\s*=", panda)))
    with gzip.open(root / "equipment-kinds.json.gz", "rt", encoding="utf-8") as stream:
        kinds = json.load(stream)
    parts = ["hat avatar","hair avatar","face avatar","coat avatar","pants avatar","shoes avatar","breast avatar","waist avatar"]
    slots = {int(k): parts.index(v.strip("[]")) for k, v in kinds.items() if v.strip("[]") in parts}
    starts = [r[0] for r in ranges]
    compact = []
    for item, part in sorted(slots.items()):
        if item in pandas:
            continue
        normal_mask = 65535 if contains(ordinary, item) else 0
        rare_mask = 65535 if contains(rare, item) else 0
        index = bisect.bisect_right(starts, item) - 1
        if index >= 0:
            first, last, mask, slot, grade, dye = ranges[index]
            if first <= item <= last and slot == part and dye:
                if grade in (1, 2):
                    normal_mask |= mask
                elif grade == 3:
                    rare_mask |= mask
        if compact and compact[-1][1]+1 == item and compact[-1][2:] == [normal_mask,rare_mask]:
            compact[-1][1] = item
        else:
            compact.append([item,item,normal_mask,rare_mask])
    assert len(colors) == 70 and len(compact) == 28464
    assert sum(last-first+1 for first,last,_,_ in compact) == 121082
    return bytes(colors)+b"".join(struct.pack("<IIHH",*r) for r in compact)

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    raw = project(args.source)
    if args.check:
        # Compression headers can vary across Python/zlib builds.
        assert gzip.decompress(base64.b64decode(args.output.read_text())) == raw
    else:
        encoded = base64.b64encode(gzip.compress(raw, mtime=0)).decode()
        args.output.write_text("\n".join(encoded[i:i+100] for i in range(0,len(encoded),100))+"\n")
    print("native avatar dye catalog: 70 colors, 121082 avatars, 28464 ranges")
if __name__ == "__main__":
    main()
