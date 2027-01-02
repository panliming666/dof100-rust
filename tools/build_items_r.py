"""Rebuild the isolated R client from Q and the 95/2.27 event data via AradForge."""
import argparse
import hashlib
import json
from pathlib import Path
import re

import assets_r
import build_items_q as q
import maps_r
from build_collection95 import Q_SHA

OLD = "06d915342c631c7e51ef85296d2991e5008d01ced1a58f64ef3b3ac3ce7d4c09"
IMPORT = (10002822, 10002824, 10002830, 10002844, 10002845)
CONTRACTS = {33: (31, 7), 45: (44, 7), 2660410: (2660409, 7),
             2660411: (2660409, 15), 10000389: (10000388, 7)}
LIST = "list/stackable.lst"


def mapping(path):
    return {int(k): v for k, v in re.findall(r"(\d+)\s+\x60([^\x60]+)\x60", q.read(path, False))}


def legacy():
    items = mapping("stackable/stackable.lst")
    result = {}
    for i in IMPORT:
        text = q.read("stackable/" + items[i], False)
        if "2014-02-25" not in text:
            raise ValueError(i)
        text = re.sub(r"\[expiration date\]\s*.[0-9: -]+.", "", text)
        text = re.sub(r"\(该道具[^()]*2014年[^()]+\)", "", text)
        if "2014" in text:
            raise ValueError(i)
        result[i] = text.replace(chr(96)*2, chr(96)+"迎新年感恩礼盒"+chr(96))
    return result


def patch(source):
    items = mapping(LIST)
    batch = []
    registry = q.read(LIST)
    for i, text in source.items():
        path = f"stackable/original_npc95/{i}.stk"
        if i in items or path in registry:
            raise ValueError(i)
        registry += f'\n0\t{i}\n6\t"{path}"'
        batch.append(dict(path=path, op="create", content=text))
    batch.append(dict(path=LIST, content=registry))

    def edit(path, content):
        batch.append(dict(path=path, content=content))

    for i, (original, days) in CONTRACTS.items():
        current = q.read(items[i])
        token = '3\t82822326\t// "[booster info]"'
        suffix = q.read(items[original]).split(token)[1]
        current, n = re.subn(r'6\t\d+\t// "\[(etc|contract)\]"', '6\t82822898\t// "[booster]"', current)
        if n != 1 or token in current or suffix.count("\n0\t3\n") != 1:
            raise ValueError(i)
        edit(items[i], current + "\n" + token + suffix.replace("\n0\t3\n", f"\n0\t{days}\n"))
    for i in (10002842, 10002843):
        raw = q.read(items[i])
        if i == 10002843:
            raw, n = re.subn(r'3\t231707190\t[^\n]+\n6\t[^\n]+\n0\t1\n0\t85\n0\t1\n3\t231707214\t[^\n]+\n', '', raw)
            if n != 24:
                raise ValueError(n)
        if raw.count("\n0\t85\n") != (24 if i == 10002842 else 96):
            raise ValueError(i)
        edit(items[i], raw.replace("\n0\t85\n", "\n0\t90\n"))
    maps_r.patch_maps(items, q.read, edit, mapping)
    batch.extend(assets_r.patch_assets(q.read))
    if len({r["path"] for r in batch}) != len(batch):
        raise ValueError("duplicate target")
    return batch


def verify(batch):
    for row in batch:
        path, expect = row["path"], row["content"]
        if row.get("op") == "create":
            if q.read(path, False).split() != expect.split():
                raise ValueError(path)
            continue
        actual = q.read(path).splitlines()
        if len(actual) != len(expect.splitlines()):
            raise ValueError(path)
        for a, b in zip(actual, expect.splitlines()):
            if b.startswith('6\t"'):
                # AradForge may auto-detect an ambiguous GBK rendering as Korean.
                decoded = a.partition("// ")[2]
                if decoded != b[2:] and decoded.encode("cp949") != b[2:].encode("gbk"):
                    raise ValueError((path, a, b))
            elif a.split("//")[0].strip() != b.split("//")[0].strip():
                raise ValueError((path, a, b))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("forge", "legacy", "pvf", "output"):
        parser.add_argument("--"+arg, type=Path, required=True)
    args = q.args = parser.parse_args()
    for path, digest in ((args.legacy, OLD), (args.pvf, Q_SHA)):
        if hashlib.sha256(path.read_bytes()).hexdigest() != digest:
            raise ValueError(path)
    if args.output.exists() or args.output.resolve().parent != args.pvf.resolve().parent:
        raise ValueError(args.output)
    q.proc = q.open_pvf(args.legacy)
    source = legacy()
    q.close()
    q.proc = q.open_pvf(args.pvf)
    batch = patch(source)
    if not q.call(op="edit", batch=batch, dry_run=True).get("passed"):
        raise ValueError("preflight")
    q.close()
    print("preflight", len(batch), flush=True)
    q.proc = q.open_pvf(args.pvf, args.output)
    if q.call(op="edit", batch=batch, reason="成长服契约、云幂、装扮与原生选图").get("count") != len(batch):
        raise ValueError("edit incomplete")
    q.close()
    q.proc = q.open_pvf(args.output)
    verify(batch)
    q.close()
    print("verified", len(batch), hashlib.sha256(args.output.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
