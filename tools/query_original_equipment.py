#!/usr/bin/env python3
"""Read explicit item IDs from pinned C# 100CN reference catalogs (no gameplay authority)."""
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
    "equipment-price.json.gz": "e5309ee61d87532212d7bd0058981beb123ec7fe",
    "gift-resources.json.gz": "9fc39c82ea9961c6a3803560b9cbb3a81579c094",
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
        # The gift snapshot is an existence-only reference. Do not retain or
        # expose its definition strings in the query model.
        tables[name] = frozenset(data) if name == "gift-resources.json.gz" else data
    return tables


def coverage(tables):
    """Counts overlap; the union is not a complete client PVF inventory."""
    ids = set()
    table_counts = {}
    for name in TABLES:
        keys = tables[name].keys() if isinstance(tables[name], dict) else tables[name]
        if any(not (isinstance(key, str) and key.isascii() and key.isdecimal()
                    and key == str(int(key)) and 1 <= int(key) <= 0xFFFFFFFF)
               for key in keys):
            raise ValueError(f"{name}: invalid item ID key")
        table_counts[name] = len(keys)
        ids.update(keys)
    return {"table_entries": table_counts, "distinct_reference_ids": len(ids),
            "scope": "union of pinned reference tables; not full client inventory or gameplay authority",
            "item_names_available": False, "complete_stackable_catalog": False}


def integers(tables, table, key, n):
    row = tables[table].get(key)
    if row is None:
        return None
    if not isinstance(row, list) or len(row) != n or any(type(x) is not int for x in row):
        raise ValueError(f"{table}: invalid row for {key}")
    return row


def lookup(tables, item):
    if type(item) is not int or not (1 <= item <= 0xFFFFFFFF):
        raise ValueError("item ID must be a positive u32")
    key = str(item)
    meta = integers(tables, "equipment-meta.json.gz", key, 3)
    wear = integers(tables, "wear-sale.json.gz", key, 2)
    repair = integers(tables, "equipment-repair.json", key, 3)
    kind = tables["equipment-kinds.json.gz"].get(key)
    if kind is not None and not isinstance(kind, str):
        raise ValueError(f"equipment-kinds.json.gz: invalid row for {key}")
    price = tables["equipment-price.json.gz"].get(key)
    if price is not None and type(price) is not int:
        raise ValueError(f"equipment-price.json.gz: invalid row for {key}")
    return {
        "id": item,
        "equipment_price": price,
        "has_gift_reference": key in tables["gift-resources.json.gz"],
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
        parser.error("query at most 50 explicit item IDs")
    try:
        tables = read_catalog(args.csharp_root)
        rows = [lookup(tables, item) for item in args.ids]
        counts = coverage(tables)
    except (OSError, ValueError, EOFError) as exc:
        parser.exit(1, f"catalog query failed: {exc}\n")
    print(json.dumps({"source_commit": SOURCE_COMMIT, "coverage": counts, "items": rows},
                     ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()

