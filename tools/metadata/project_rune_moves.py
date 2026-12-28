#!/usr/bin/env python3
"""Project the frozen original rune/stone and worn-equipment restriction catalogs."""
import argparse
import base64
import gzip
import json
from pathlib import Path

SOURCE = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"


def read(root, name):
    with gzip.open(root / name, "rt", encoding="utf-8") as f:
        return json.load(f)


def project(root):
    items = sorted(read(root, "rune-book.json.gz")["Items"], key=lambda row: row[0])
    equipment = read(root, "equipment-meta.json.gz")
    myth = sorted(int(key) for key, row in equipment.items() if row[0] == 5)
    assert len(items) == 17972 and len(myth) == 24438
    return {"SourceCommit": SOURCE, "Entries": items, "Rarity5": myth}


def compress(meta):
    raw = json.dumps(meta, separators=(",", ":")).encode()
    encoded = base64.b64encode(gzip.compress(raw, mtime=0)).decode()
    return "\n".join(encoded[i:i+100] for i in range(0, len(encoded), 100)) + "\n"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    expected = project(args.source)
    if args.check:
        actual = json.loads(gzip.decompress(base64.b64decode(args.output.read_text())))
        assert actual == expected
    else:
        args.output.write_text(compress(expected))


if __name__ == "__main__":
    main()
