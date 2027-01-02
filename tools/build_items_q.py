"""Isolate growth raid exchanges. Read original CN100 and P through AradForge."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess

BASE = "5ae0ad18da6602cc5c051680fc3241fa10f9e8de638ea6c6fcd9d6f6c51c9192"
P = "7634e34f9ca9dfb4426b73463d3864458117ac566646e349d6015cf16938676d"
OLD = ("etc/additionalraidreward.etc", "itemshop/raidshop_anton.shp", "itemshop/raidshop_luke.shp")
SHOPS = [(10257, "anton", 328, "npc/wuun.npc", 78),
         (10258, "luke", 460, "npc/460_erika.npc", 28)]
LIST = "list/itemshop.lst"


def open_pvf(path, output=None):
    return subprocess.Popen([args.forge, "run", path, "--jsonl", "--quiet"]
                            + (["-o", output] if output else []),
                            stdin=subprocess.PIPE, stdout=subprocess.PIPE, encoding="utf8")


def close():
    proc.stdin.close()
    if proc.wait():
        raise RuntimeError("AradForge failed")


def call(**kw):
    proc.stdin.write(json.dumps(kw, ensure_ascii=False) + "\n")
    proc.stdin.flush()
    r = json.loads(proc.stdout.readline())
    if not r["ok"]:
        raise ValueError(str(r)[:500])
    return r["result"]


def read(path, tok=True):
    lines = []
    i = 1
    while True:
        r = call(op="read", path=path, start_line=i, max_lines=1000,
                 **({"decompile_mode": "nkpi_tokens"} if tok else {}))
        lines.append(r["content"])
        if not r.get("truncated"):
            return "\n".join(lines).strip()
        if r["end_line"] < i:
            raise ValueError(path)
        i = r["end_line"] + 1


def key(s):
    return [v.split("//")[0].strip() for v in s.strip().splitlines()]


def patch(original):
    batch = [{"path": path, "content": original[path]} for path in OLD + tuple(k for k in original if k.endswith('.xui'))]
    hiram = read("npc/hiram.npc")
    link = '6\t1123856\t// "[item shop]"\n0\t257\n'
    if hiram.count(link) != 1 or "[create raid]" not in hiram:
        raise ValueError("Hiram")
    batch.append({"path": "npc/hiram.npc", "content": hiram.replace(link, "")})
    # Raid Wuun is absent on both fleet lobby variants. Leave the ordinary
    # ship (Wuun 336) and the attack force waiting room untouched.
    for suffix in ("", "_hide"):
        name = f"map/town/battleship/battleship_main{suffix}.map"
        room = read(name)
        end = '3\t44072666\t// "[/NPC]"'
        if room.count(end) != 1 or "\n0\t328\n" in room or "\n0\t330\n" not in room:
            raise ValueError(name)
        pos = '0\t328\n6\t38460610\t// "[right]"\n0\t620\n0\t241\n0\t0\n'
        batch.append({"path": name, "content": room.replace(end, pos + end)})
    registry = read(LIST)
    for i, (shop, tag, npc, name, expected) in enumerate(SHOPS):
        path = f"itemshop/growth_{tag}.shp"
        if f"\n0\t{shop}\n" in registry or path in registry:
            raise ValueError(path)
        registry += f'\n0\t{shop}\n6\t"{path}"'
        # The native refund tab belongs exclusively to the assault window.
        goods = read(OLD[i+1])
        tabs = re.findall(r'3\t77365868\t.*?3\t77365922[^\n]*\n', goods, re.S)
        if len(tabs) != 5+i or "tab_name_refund" not in tabs[-1]:
            raise ValueError(tag)
        goods = goods.replace(tabs[-1], "")
        if len(re.findall(r"^0\t\d+$", "".join(tabs[:-1]), re.M)) != expected:
            raise ValueError(shop)
        role = read(name)
        if i == 0:
            marker = '3\t1123220\t// "[look around]"'
            if "[role]" in role or role.count(marker) != 1 or goods.count("\n0\t330\n") != 1:
                raise ValueError(name)
            menu = ('3\t1123816\t// "[role]"\n6\t1123856\t// "[item shop]"\n'
                    f'0\t{shop}\n3\t1123938\t// "[/role]"\n')
            role = role.replace(marker, menu + marker)
            goods = goods.replace("\n0\t330\n", f"\n0\t{npc}\n")
        else:
            if role.count('\n0\t246\n') != 1 or '[NPC]' in goods:
                raise ValueError(name)
            role = role.replace('\n0\t246\n', f'\n0\t{shop}\n')
            goods = goods.replace('3\t9596846\t', f'3\t40815160\t// "[NPC]"\n0\t{npc}\n3\t9596846\t')
            # All original normal goods are already in the themed tabs.
            # Preserve Erika's own refund tab, separate from raid-window refunds.
            erika = read("itemshop/zelbaerica_raid.shp")
            own = re.findall(r'3\t77365868\t.*?3\t77365922[^\n]*\n', erika, re.S)
            if len(own) != 2 or "tab_name_refund" not in own[-1] or not all(
                x in goods for x in re.findall(r"^0\t\d+$", own[0], re.M)
            ):
                raise ValueError(name)
            goods = goods.replace(tabs[-2], tabs[-2] + own[-1])
        batch += [{"path": path, "op": "create", "content": goods},
                  {"path": name, "content": role}]
    batch.append({"path": LIST, "content": registry})
    return batch


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("forge", "base", "pvf", "output"):
        parser.add_argument("--"+arg, type=Path, required=True)
    args = parser.parse_args()
    for path, digest in ((args.base, BASE), (args.pvf, P)):
        if hashlib.sha256(path.read_bytes()).hexdigest() != digest:
            raise ValueError(path)
    if args.output.exists() or args.output.resolve().parent != args.pvf.resolve().parent:
        raise ValueError(args.output)
    proc = open_pvf(args.base)
    native = [f"ui/raid/shop/raidshopwindowver{n}.xui" for n in (3, 4)]
    native += ["itemshop/"+k+".shp" for k in ("raidshop_fiendwar", "prey_wait",
               "raidshop_trophy", "raidshop_trophy2", "raidshop_siroco", "raidshop_ozma")]
    original = {p: read(p) for p in [*OLD, *native]}
    close()
    proc = open_pvf(args.pvf)
    batch = patch(original)
    if not call(op="edit", batch=batch, dry_run=True).get("passed"):
        raise ValueError("preflight")
    close()
    proc = open_pvf(args.pvf, args.output)
    if call(op="edit", batch=batch, reason="恢复原版攻坚商店，安徒恩和卢克兑换移至各自大厅NPC").get("count") != len(batch):
        raise ValueError("missing edit")
    close()
    proc = open_pvf(args.output)
    for p, text in original.items():
        if read(p).splitlines() != text.splitlines():
            raise ValueError(p)
    for row in batch:
        path = row["path"]
        if path != LIST and key(read(path)) != key(row["content"]):
            raise ValueError(path)
    result = read(LIST)
    if key(result)[:-4] != key(batch[-1]["content"])[:-4]:
        raise ValueError(LIST)
    for shop, tag, npc, name, _ in SHOPS:
        if not re.search(rf'0\t{shop}\n6\t\d+\t// "itemshop/growth_{tag}.shp"', result):
            raise ValueError(shop)
    close()
    print("verified", len(original), "native resources and both NPC stores",
          hashlib.sha256(args.output.read_bytes()).hexdigest())
