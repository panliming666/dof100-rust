"""Build the isolated growth M client from L via AradForge. Preview without --output."""

import argparse
import hashlib
import json
import pathlib
import re
import subprocess

from build_collection95 import L_SHA, M_SHA


CONTRACTS = (30, 31, 43, 44, 2660703, 2660409, 10000391, 10000388)


def use_box(s, expected):
    # The client expands every any-quest-clear ID into the dialog. Keep the
    # authoritative job-filtered lists on the server and send a single C160.
    if expected:
        a, b = s.index("3\t82852106\t"), s.index("3\t82852170\t")
        if "[any quest clear]" not in s[a:b] or s[a:b].count("\n0\t") != expected:
            raise ValueError("ticket list mismatch")
        s = s[:a] + s[s.index("\n", b) + 1:]
        s, n = re.subn(r'3\t82864200\t[^\n]+\n0\t0\n', '', s)
        if n != 1:
            raise ValueError("ticket action flag")
    kind = 72408 if expected else 82893626
    s, n = re.subn(rf'6\t{kind}\t[^\n]+\n0\t[01]\b', lambda _: (
        '6\t82822898\t// "[booster]"\n0\t0\n'
        '3\t82822326\t// "[booster info]"\n3\t82822386\t// "[/booster info]"'
    ), s)
    if n != 1 or "[action type]" in s:
        raise ValueError("unexpected item type")
    return s


def two_tabs(s, luke):
    # These native windows bind sale and refund at fixed indices. Keep the
    # original order of all goods and preserve refund and trade restrictions.
    tabs = re.findall(r'3\t77365868\t.*?3\t77365922[^\n]*\n', s, re.S)
    if len(tabs) != (6 if luke else 5) or 'tab_name_refund' not in tabs[-1]:
        raise ValueError("unexpected raid tabs")
    items = "".join(re.findall(r'^0\t\d+\n', "".join(tabs[:-1]), re.M))
    if items.count("\n") != (28 if luke else 78):
        raise ValueError("unexpected goods count")
    first = tabs[0]
    merged = first[:first.index("\n0\t")+1] + items + first[first.index("3\t39708874\t"):]
    out = s.replace("".join(tabs[:-1]), merged)
    if luke:
        out = out.replace('6\t77365822\t// "[etc shop]"', '6\t77367764\t// "[weapon shop]"')
        pos = out.index("3\t77365868\t")
        out = out[:pos] + '3\t77376310\t// "[use category]"\n6\t77376340\t// "basic job"\n' + out[pos:]
    if (out.count('3\t77365868\t') != 2 or tabs[-1] not in out
            or re.findall(r'^0\t\d+', out, re.M) != re.findall(r'^0\t\d+', s, re.M)):
        raise ValueError("raid goods changed")
    return out


def weapon_preview(s):
    # Keep the server's rental grant (+10, forge 5), show bare weapons like
    # the other equipment selectors. Do not change class mapping or IDs.
    pattern = r'3\t82861112\t[^\n]+\n0\t10\n3\t88242868\t[^\n]+\n0\t5\n'
    out, n = re.subn(pattern, "", s)
    if n != 16 or out.count('3\t620544\t') != 16:
        raise ValueError("weapon selection layout")
    return out


def patch_m(items, read, edit, paths):
    for item in CONTRACTS + (498000002, 498000003):
        path = items[item]
        edit(path, use_box(read(path), {498000002: 671, 498000003: 208}.get(item)))
    path = items[498000109]
    edit(path, weapon_preview(read(path)))
    for shop in ("raidshop_fiendwar", "prey_wait"):
        path = "itemshop/" + shop + ".shp"
        edit(path, two_tabs(read(path), shop == "prey_wait"))


def run(source_sha, target_sha, edit_profile, count, reason):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--forge", type=pathlib.Path, required=True)
    parser.add_argument("--pvf", type=pathlib.Path, required=True)
    parser.add_argument("--output", type=pathlib.Path)
    args = parser.parse_args()
    src, dest, forge = (args.pvf, args.output, args.forge)
    if hashlib.sha256(src.read_bytes()).hexdigest() != source_sha:
        raise ValueError("unexpected input PVF")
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

    edit_profile(items, read, edit, paths)
    stop()

    def eq(p, s, t):
        return [l.split("//")[0].strip() for l in s.strip().splitlines()] == [
            l.split("//")[0].strip() for l in t.strip().splitlines()
        ]

    batch = [{"path": k, "content": v} for k, v in changes.items()]
    if len(batch) != count:
        raise ValueError("unexpected edit count")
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
        reason=reason,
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
    if digest != target_sha:
        raise ValueError("different digest, do not pair with server")


if __name__ == "__main__":
    run(L_SHA, M_SHA, patch_m, 13, "成长服任务券和契约直接使用，武器自选预览与攻坚商店双页签适配")
