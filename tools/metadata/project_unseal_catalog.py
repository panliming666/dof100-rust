#!/usr/bin/env python3
"""Extract every source seal item, group, rarity and level; fail on drift."""
import gzip
import hashlib
import json
import pathlib
import re
import sys

root = pathlib.Path(sys.argv[1])
output = pathlib.Path(sys.argv[2])
seal = root / "SealCatalog.Pvf.cs"
meta = root / "equipment-meta.json.gz"
wear = root / "wear-sale.json.gz"
ranges = re.search(r"Equip\s*=>\s*\[(.*?)\];", seal.read_text(), re.S)
if not ranges:
    raise ValueError("missing original equipment range table")
numbers = list(map(int, re.findall(r"-?\d+", ranges[1])))
assert len(numbers) % 3 == 0
metadata = json.loads(gzip.decompress(meta.read_bytes()))
worn = json.loads(gzip.decompress(wear.read_bytes()))
rows = []
for first, last, group in zip(numbers[::3], numbers[1::3], numbers[2::3]):
    for item in range(first, last + 1):
        rarity, level, *_ = metadata[str(item)]
        assert rarity in (2, 3) and worn[str(item)][0] >= 0
        assert group in (-1, 1000, 1001, 1002, 1003, 1004)
        assert not rows or item > rows[-1][0]
        rows.append((item, group, rarity, level))
assert len(rows) == 3655
header = "# item,group,rarity,level\n# SourceCommit=68d38fbd5e2a26e6cbef6a500325a27299ddac1f\n"
for path in (seal, meta, wear):
    header += f"# {path.name} sha256={hashlib.sha256(path.read_bytes()).hexdigest()}\n"
output.write_text(header + "".join(",".join(map(str, row)) + "\n" for row in rows))
