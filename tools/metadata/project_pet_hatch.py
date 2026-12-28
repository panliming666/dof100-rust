#!/usr/bin/env python3
"""Project only the frozen original legal egg -> creature transformations."""
import argparse
import json
import re
from pathlib import Path

SOURCE = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"


def project(root):
    text = (root / "PetProgress.Pvf.cs").read_text(encoding="utf-8-sig")
    thresholds = [int(n) for n in re.findall(r"\d+", text.split("Thresholds = [", 1)[1].split("];", 1)[0])]
    values = [int(n) for n in re.findall(r"\d+", text.split("Source => [", 1)[1].split("];", 1)[0])]
    forms = {values[i]: values[i+1:i+8] for i in range(0, len(values), 8)}
    assert len(forms) == 1999
    fixes = (root / "PetProgress.Hatch.cs").read_text(encoding="utf-8-sig")
    pairs = re.findall(r"Pair\((\d+),\s*(\d+),\s*(\d+),\s*(\d+)\);", fixes)
    assert len(pairs) == 4
    for egg, old_kind, target, kind in (map(int, values) for values in pairs):
        source, dest = forms[egg], forms[target]
        if source[1] == 1 and source[3] > 0 and source[4] == 0 and source[0] == old_kind and dest[1] == 0 and dest[3] > 0 and dest[0] == kind:
            source[0], source[4] = kind, target
    eggs = {}
    for item in sorted(forms):
        form = forms[item]
        if not form[1]:
            continue
        target = forms.get(form[4])
        eggs[str(item)] = (
            {"Output": form[4], "Start": max(1, target[2])}
            if form[3] > 0 and form[4] > 0 and target and not target[1] and target[3] > 0 and form[0] == target[0]
            else None
        )
    assert len(eggs) == 568 and sum(v is not None for v in eggs.values()) == 553
    assert len(thresholds) == 55
    return {"SourceCommit": SOURCE, "Thresholds": thresholds, "Eggs": eggs}


def main():
    p = argparse.ArgumentParser()
    p.add_argument("source", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--check", action="store_true")
    a = p.parse_args()
    expected = project(a.source)
    if a.check:
        assert json.loads(a.output.read_text()) == expected
    else:
        a.output.write_text(json.dumps(expected, separators=(",", ":")) + "\n")


if __name__ == "__main__":
    main()
