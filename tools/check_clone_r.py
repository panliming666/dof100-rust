"""Audit the growth clone index against registered eight-part clear avatars."""
import argparse
import hashlib
import json
from pathlib import Path
import re

import build_items_q as q
from build_collection95 import Q_SHA, R_SHA, PARTS
from build_items_r import mapping


def registered():
    paths = {v.lower(): k for k, v in mapping("list/equipment.lst").items()}
    result = set()
    seen = set()
    while True:
        batch = q.call(op="search", keyword="clear avatar", kind="string", prefix="equipment/",
                       ext="equ", offset=len(seen), limit=100)
        for hit in batch["hits"]:
            path = hit["path"].lower()
            if path in seen:
                raise ValueError(path)
            seen.add(path)
            if path not in paths:
                continue
            raw = q.read(path, False)
            category = re.search(r"(?ms)^\[item category\]\s*(.*?)^(?:\[/item category\]|\[)", raw)
            kind = re.search(r"\[equipment type\]\s+\x60\[([^\]]+)\]\x60", raw)
            if (category and kind and re.search(r"(?:^|\s)\x60clear avatar\x60(?:\s|$)", category[1])
                    and kind[1] in {p + " avatar" for p in PARTS[:8]}):
                result.add(paths[path])
        if not batch.get("truncated"):
            return sorted(result)
        if not batch["hits"]:
            raise ValueError("empty page")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("forge", "pvf", "index"):
        parser.add_argument("--" + arg, type=Path, required=True)
    q.args = parser.parse_args()
    if hashlib.sha256(q.args.pvf.read_bytes()).hexdigest() not in (Q_SHA, R_SHA):
        raise ValueError("expected Q or R")
    q.proc = q.open_pvf(q.args.pvf)
    try:
        ids = registered()
    finally:
        q.close()
    if len(ids) != 4406 or ids != json.loads(q.args.index.read_bytes()):
        raise ValueError("clone membership mismatch")
    print("Verified clear avatars", len(ids))
