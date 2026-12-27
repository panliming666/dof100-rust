#!/usr/bin/env python3
"""Extract the original creature egg predicate. Additions are non-egg in ModCatalog."""
import hashlib
import pathlib
import re
import sys

source = pathlib.Path(sys.argv[1])
target = pathlib.Path(sys.argv[2])
raw = source.read_text()
body = re.search(r"Source\s*=>\s*\[(.*?)\];", raw, re.S)
assert body
nums = [int(x) for x in re.findall(r"-?\d+", body[1])]
assert len(nums) == 1999 * 8
eggs = sorted({nums[i] for i in range(0, len(nums), 8) if nums[i + 2] != 0})
assert len(eggs) == 568
target.write_text("# SourceCommit=68d38fbd5e2a26e6cbef6a500325a27299ddac1f\n"
                  f"# PetProgress.Pvf.cs sha256={hashlib.sha256(source.read_bytes()).hexdigest()}\n"
                  + "".join(f"{egg}\n" for egg in eggs))
