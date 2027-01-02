#!/usr/bin/env python3
"""Read only identified equipment IDs from the pinned C# 100CN derived catalogs."""
import argparse
import gzip
import hashlib
import json
from pathlib import Path

SOURCE_COMMIT = "fd72e69992bcdf9cf46257469944832420df8a28"
SOURCE_DIR = Path("100CN/02-开发源码/精灵的诗歌/src/FreshRoot")
TABLES = {
    "equipment-meta.json.gz": "232d3b002d535c121039b42a251a81a2069b78b1",
    "equipment-kinds.json.gz": "6efd417a711d8fe198f70443bfc681e7b66d75be",
    "wear-sale.json.gz": "92734eb0c0187bc4fc62ca05dbca5252f5edd2ae",
    "equipment-repair.json": "e6ef26aedf248f5636f71d56974bfbac132f304e",
}


def git_blob_sha(data):
    return hashlib.sha1(f"blob {len(data)}\0".encode("ascii") + data).hexdigest()


def read_catalog(root):
    tables = {}
    for name, expected in TABLES.items():
        raw = (Path(root) / SOURCE_DIR / name).read_bytes()
        if git_blob_sha(raw) != expected:
            raise ValueError(f"{name}: pinned source blob mismatch")
        data = json.loads(gzip.decompress(raw) if name.endswith(".gz") else raw)
        if not isinstance(data, dict):
            raise ValueError(f"{name}: expected ID-keyed object")
        tables[name] = data
    return tables


def integers(tables, table, key, n):
    row = tables[table].get(key)
    if row is None:
        return None
    if not isinstance(row, list) or len(row) != n or any(type(x) is not int for x in row):
        raise ValueError(f"{table}: invalid row for {key}")
    return row


def lookup(tables, item):
    if type(item) is not int or not (1 <= item <= 0xFFFFFFFF):
        raise ValueError("equipment ID must be a positive u32")
    key = str(item)
    meta = integers(tables, "equipment-meta.json.gz", key, 3)
    wear = integers(tables, "wear-sale.json.gz", key, 2)
    repair = integers(tables, "equipment-repair.json", key, 3)
    kind = tables["equipment-kinds.json.gz"].get(key)
    if kind is not None and not isinstance(kind, str):
        raise ValueError(f"equipment-kinds.json.gz: invalid row for {key}")
    return {
        "id": item,
        "rarity": meta[0] if meta is not None else None,
        "minimum_level": meta[1] if meta is not None else None,
        "kind": kind,
        "worn_slot": wear[0] if wear is not None else None,
        "sell_price": wear[1] if wear is not None else None,
        "repair_price": repair[0] if repair is not None else None,
        "repair_grade": repair[1] if repair is not None else None,
        "maximum_durability": repair[2] if repair is not None else None,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--csharp-root", required=True, type=Path)
    parser.add_argument("ids", nargs="+", type=int)
    args = parser.parse_args()
    if len(args.ids) > 50:
        parser.error("query at most 50 explicit equipment IDs")
    try:
        tables = read_catalog(args.csharp_root)
        rows = [lookup(tables, item) for item in args.ids]
    except (OSError, ValueError, EOFError) as exc:
        parser.exit(1, f"catalog query failed: {exc}\n")
    print(json.dumps({"source_commit": SOURCE_COMMIT, "items": rows},
                     ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
