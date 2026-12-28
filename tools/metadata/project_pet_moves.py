#!/usr/bin/env python3
"""Project native pet identity/egg status without any add-on or generated assets."""
import argparse
import gzip
import json
import re
from pathlib import Path

SOURCE = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"


def project(root):
    source = (root / "PetProgress.Pvf.cs").read_text(encoding="utf-8-sig")
    body = source.split("Source => [", 1)[1].split("];", 1)[0]
    values = [int(n) for n in re.findall(r"\d+", body)]
    assert len(values) == 1999 * 8
    pets = {str(values[i]): bool(values[i+2]) for i in range(0, len(values), 8)}
    assert len(pets) == 1999 and sum(pets.values()) == 568
    with gzip.open(root / "miang-catalog.json.gz", "rt", encoding="utf-8") as f:
        jades = sorted(map(int, json.load(f)["OddDefinitions"]))
    assert len(jades) == 26
    return {"SourceCommit": SOURCE, "Pets": dict(sorted(pets.items(), key=lambda p: int(p[0]))), "Jades": jades}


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
