"""Build a private shop L profile via AradForge. Without --output, preflight only."""

import argparse
import hashlib
import json
import pathlib
import re
import subprocess

from build_collection95 import K_SHA, L_SHA


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--forge", type=pathlib.Path, required=True)
    parser.add_argument("--pvf", type=pathlib.Path, required=True)
    parser.add_argument("--output", type=pathlib.Path)
    args = parser.parse_args()
    src, dest, forge = (args.pvf, args.output, args.forge)
    if hashlib.sha256(src.read_bytes()).hexdigest() != K_SHA:
        raise ValueError("expected starter K")
    if dest and dest.resolve().parent != src.resolve().parent:
        raise ValueError("keep output beside the input for AradForge readback")
    if dest and (dest.exists() or dest.is_symlink()):
        raise FileExistsError(dest)

    def start(s=src, out=None):
        return subprocess.Popen(
            [forge, "run", str(s), "--jsonl", "--quiet"]
            + (["-o", str(out)] if out else []),
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            encoding="utf8",
        )

    def do(**kw):
        proc.stdin.write(json.dumps(kw, ensure_ascii=False) + "\n")
        proc.stdin.flush()
        reply = json.loads(proc.stdout.readline())
        if not reply["ok"]:
            raise RuntimeError(str(reply)[:300])
        return reply["result"]

    def read(path, tok=True):
        chunks = []
        i = 1
        while True:
            o = do(
                op="read",
                path=path,
                start_line=i,
                max_lines=1000,
                **{"decompile_mode": "nkpi_tokens"} if tok else {},
            )
            chunks.append(o["content"])
            if not o.get("truncated"):
                return "\n".join(chunks)
            if o["end_line"] < i:
                raise ValueError("inconsistent PVF tokens")
            i = o["end_line"] + 1

    def paths(cat):
        return {
            int(k): v
            for k, v in re.findall(
                "(\\d+)\\s+\\x60([^\\x60]+)\\x60", read("list/" + cat + ".lst", False)
            )
        }

    def stop():
        proc.stdin.close()
        if proc.wait():
            raise RuntimeError("AradForge failed")

    changes = {}

    def edit(p, s):
        if p in changes:
            raise ValueError(p)
        changes[p] = s.strip()

    proc = start()
    items = paths("stackable")
    # These eight original cash-shop entitlements are also granted as
    # physical jar rewards. Use the ordinary right-click route (C44).
    for item in (30, 31, 43, 44, 2660703, 2660409, 10000391, 10000388):
        path = items[item]
        old = '6\t72408\t// "[etc]"' if item < 100 else '6\t83889884\t// "[contract]"'
        src_text = read(path)
        if src_text.count(old) != 1 or "[action type]" in src_text:
            raise ValueError(path)
        edit(path, src_text.replace(old, '6\t82893626\t// "[waste]"'))
    equipment = paths("equipment")
    shop = read("etc/(r)cerashop.etc", False)
    section = shop.split("[community package]")[1].split("[/community package]")[0]
    codes = re.findall(r"\d+\s+(495\d{6})\s+0\s+0\s+\d+", section)
    if len(codes) != 1317:
        raise ValueError("unexpected wedding shop inventory")
    for code in codes:
        path = items[int(code)].lower()
        if "wardrobe95/" not in path:
            raise ValueError(path)
        s = read(path)
        if "[package data]" in s:
            continue
        if "[booster selection]" not in s:
            raise ValueError(path)
        # Only the first outfit belongs in the shop display. Do not change
        # the booster type, its selectable styles, price, or any rewards.
        avatar = s.split('3\t76512446\t// "[avatar]"\n', 1)[1].split(
            '3\t76512464\t// "[/avatar]"', 1
        )[0]
        tokens = [int(line.split("\t")[1]) for line in avatar.splitlines()]
        parts = tokens[::4]
        if (len(tokens) != 4 * len(parts) or not 1 <= len(parts) <= 20
                or len(set(parts)) != len(parts) or not all(i in equipment for i in parts)
                or any(n != 1 for n in tokens[1::4])):
            raise ValueError(path)
        preview = (
            '3\t82817758\t// "[package data]"\n'
            + "".join(f"0\t{i}\n0\t1\n" for i in parts)
            + '3\t82817788\t// "[/package data]"\n'
        )
        edit(path, s.rstrip() + "\n" + preview)
    stop()

    def eq(p, s, t):
        return [l.split("//")[0].strip() for l in s.strip().splitlines()] == [
            l.split("//")[0].strip() for l in t.strip().splitlines()
        ]

    batch = [{"path": k, "content": v} for k, v in changes.items()]
    if len(batch) != 1293:
        raise ValueError("unexpected L edit count")
    proc = start()
    if not do(op="edit", batch=batch, dry_run=True).get("passed"):
        raise ValueError("preflight failed")
    stop()
    print("preflight", len(batch))
    if not dest:
        return
    proc = start(out=dest)
    if do(
        op="edit",
        batch=batch,
        reason="成长服结婚礼包使用首款装扮展示试穿，保留原选款并修复土罐契约右键入口",
    ).get("count") != len(batch):
        raise ValueError("edit incomplete")
    stop()
    proc = start(dest)
    for i, s in changes.items():
        if not eq(i, s, read(i)):
            raise ValueError(i)
    stop()
    digest = hashlib.sha256(dest.read_bytes()).hexdigest()
    print("verified", len(changes), digest)
    if digest != L_SHA:
        raise ValueError("different digest, do not pair with L server")


if __name__ == "__main__":
    main()
