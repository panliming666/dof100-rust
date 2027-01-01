"""Build a private starter K profile via AradForge. Without --output, preflight only."""

import argparse
import hashlib
import json
import pathlib
import re
import subprocess
import xml.etree.ElementTree as ET

from build_collection95 import J_SHA, K_SHA


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--forge", type=pathlib.Path, required=True)
    parser.add_argument("--pvf", type=pathlib.Path, required=True)
    parser.add_argument("--output", type=pathlib.Path)
    args = parser.parse_args()
    src, dest, forge = (args.pvf, args.output, args.forge)
    if hashlib.sha256(src.read_bytes()).hexdigest() != J_SHA:
        raise ValueError("expected radio J")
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
                raise ValueError("inconsistent radio J tokens")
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
    wardrobe = dict.fromkeys(
        path.lower()
        for path in paths("stackable").values()
        if "wardrobe95/" in path.lower()
    )
    for p in wardrobe:
        s = read(p)
        old = (
            '6\t4799217\t// "95jp_import20261108/item/stackable/cash_cn_2.img"\n0\t750'
        )
        if old in s:
            edit(
                p,
                s.replace(
                    old, '6\t82681686\t// "Item/stackable/cash_cn_2.img"\n0\t750'
                ),
            )
    if len(changes) != 1285:
        raise ValueError("unexpected wardrobe icon count")
    # Reuse the native fixed-level action while retaining the original starter item identity.
    p = "stackable/starter86/86-10100169.stk"
    s = read(p)
    t = read("stackable/cash/chn_490710140.stk")
    a = t[t.index("3\t82852106\t") : t.index("3\t228147790\t")].replace(
        "0\t95\n", "0\t86\n"
    )
    a = a.replace(
        "3\t82852008\t",
        '6\t82851962\t// "[village]"\n6\t82872642\t// "[dont use assult]"\n3\t82852008\t',
    )
    edit(
        p,
        s[: s.index("3\t83040310\t")] + s[s.index("3\t985016\t") :].strip() + "\n" + a,
    )
    # Fixed rental package, then native jar bundles and legacy exchanges.
    p = "stackable/starter86/95-490704509.stk"
    s = read(p)
    edit(
        p,
        s[: s.index("3\t82822326\t")].replace(
            '6\t82822898\t// "[booster]"', '6\t82817714\t// "[usable cera package]"'
        )
        + '3\t82817758\t// "[package data]"\n'
        + "".join(f"0\t{n}\n0\t1\n" for n in range(498000109, 498000113))
        + '3\t82817788\t// "[/package data]"\n'
        + s[s.index("3\t1189124\t") :],
    )
    for filename, qty in [("86-10007476.stk", 60), ("86-10007368.stk", 1)]:
        p = "stackable/starter86/" + filename
        s = read(p)
        h = read("stackable/starter86/86-10007476.stk")
        if qty == 60:
            s = (
                s[: s.index("3\t3888\t")]
                + '3\t3888\t// "[name]"\n8\t318103140\t// "<13::chn_name_490711015>"\n'
                + s[s.index("3\t4020\t") :]
            )
            s = s.replace(
                '6\t24868486\t// "Item/stackable/cash_cn.img"\n0\t1387',
                '6\t82681686\t// "Item/stackable/cash_cn_2.img"\n0\t767',
            )
        else:
            s = s[: s.index("3\t6996570\t")] + s[s.index("3\t4020\t") :]
        s = (
            s[: s.index("3\t82817680\t")]
            + h[h.index("3\t82817680\t") : h.index("0\t10007367\n")]
            + f"0\t490711015\n0\t10000\n0\t{qty}\n"
            + h[h.rindex("3\t82823606\t") :]
        )
        edit(p, s)
    # Ver3 and Ver4 reserve the first two category slots for trophy shops.
    for version in ["ver3", "ver4"]:
        p = "ui/raid/shop/raidshopwindow" + version + ".xui"
        s = read(p).replace("\r", "")
        for tab, img, title, guide in [
            (3, 1, "安徒恩·86", "入场券请在联合舰队向海岚兑换。"),
            (4, 2, "卢克·90", "90级阶段开放兑换。"),
        ]:
            for suffix, key, val in [
                ("", "imageIndex", "NUM:" + str(img)),
                ("_text", "string", "STR:" + title),
                ("guide", "string", "STR:" + guide),
            ]:
                id = (
                    "shop_category_" + str(tab) + suffix
                    if suffix != "guide"
                    else "txtGuide_" + str(tab)
                )
                s, n = re.subn(
                    r'(ID="STR:' + id + r'"[^>]*? ' + key + '=")[^"]*"',
                    lambda m, val=val: m[1] + val + '"',
                    s,
                )
                if n != 1:
                    raise ValueError((id, n))
        ET.fromstring(s)
        edit(p, s)
    for old, new in [
        ("raidshop_fiendwar", "raidshop_anton"),
        ("prey_wait", "raidshop_luke"),
    ]:
        p = "itemshop/" + old + ".shp"
        s = read(p)
        t = read("itemshop/" + new + ".shp")
        prefix = s[: s.index("3\t9596846\t")]
        if new == "raidshop_anton":
            tabs = re.findall(r"3\t77365868\t.*?3\t77365922[^\n]*\n", t, re.DOTALL)
            if "攻坚兑换" not in tabs[1]:
                raise ValueError(p)
            t = t.replace(tabs[0] + tabs[1], tabs[1] + tabs[0])
        edit(p, prefix + t[t.index("3\t9596846\t") :])
    stop()

    def eq(p, s, t):
        if p.endswith(".xui"):
            return s.replace("\r", "").strip() == t.replace("\r", "").strip()
        return [l.split("//")[0].strip() for l in s.strip().splitlines()] == [
            l.split("//")[0].strip() for l in t.strip().splitlines()
        ]

    batch = [{"path": k, "content": v} for k, v in changes.items()]
    if len(batch) != 1293:
        raise ValueError("unexpected K edit count")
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
        reason="成长服修正装扮图标，阶段攻坚商店，胶囊及新手礼盒",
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
    if digest != K_SHA:
        raise ValueError("different digest, do not pair with K server")


if __name__ == "__main__":
    main()
