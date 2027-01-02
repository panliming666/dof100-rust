"""Read I-profile equipment and part-set rules for the pinned legacy drop list."""
import argparse
import collections
import hashlib
import json
from pathlib import Path
import re
import subprocess

from build_story86 import decode, field, lookup, native

J_SHA = "9ed0ec04e15acac395ccc868a1afffa7eeb4663849de44b3d586b33dcb39c2e1"
M_SHA = "c7d70dc238f65c58adc81be84c8bc364d931ee59781aca9664d3a823f58341d3"
N_SHA = "a6c71a25c1d14866966ccf39cb26fd4f5e987991d71d130c8ba9eafdc2666241"
S_SHA = "88c6b9dd0e685e7bd564265483230d98c2dd210f5798244660085d418d6ea8f3"
R_SHA = "ae338435fd91b680173369a5b8fa8786e2510d3d4cee78852ac2f6eaed23794f"
Q_SHA = "9df5544feb1087736bdb7032500db7bdcf2286fd3429c17ef7a6e86c9b0dc216"
P_SHA = "7634e34f9ca9dfb4426b73463d3864458117ac566646e349d6015cf16938676d"
O_SHA = "ec30d8b5777dea97227204acb372a3d8a5a826ef71071e542ecb9dd6f3ecaf4a"
L_SHA = "433c7e0ba26ae009c8ed2cdb7f17453be9a2d0a442478021d6ddf1379ff0106e"
K_SHA = "c6dca0b2b10e2ca803654bd198ce451fe68c3e667fde4b5ab951e2de40c6e427"
I_SHA = "e3e50d5e769fc4363c5317002b6ca9535b139543a12a0a186ef7b14114c9fa04"
POOLS_SHA = "bbd0a20f4ee7f51df73c3e108908bead67ac69279d72c2f2b06393e06662b3df"
JOBS = ("swordman", "fighter", "gunner", "mage", "priest", "at gunner", "thief",
        "at fighter", "at mage", "demonic swordman", "creator mage", "at swordman",
        "knight", "demonic lancer", "at priest", "gun blader")
PARTS = {"weapon": 11, "shoulder": 12, "coat": 13, "waist": 14, "pants": 15,
         "shoes": 16, "support": 18, "magic stone": 19, "amulet": 21,
         "wrist": 22, "ring": 23}


def build(proc, pool):
    equip = native("skill-switch-catalog")["Equipment"]
    sets = collections.defaultdict(list)
    rows = {}
    for item, raw in lookup(proc, "equipment", pool).items():
        part = re.search(r"\[equipment type\]\s*`\[([^]]+)\]`", raw)
        internal = PARTS[part[1]]
        level = int(field(raw, "minimum level"))
        if (level != pool[item]["lv"] or field(raw, "rarity") != "4"
                or field(raw, "attach type") != "[trade]"
                or equip[str(item)][:4] != [internal, level, 9, 64]):
            raise ValueError(item)
        permitted = raw.split("[usable job]")[1].split("[/usable job]")[0]
        jobs = set(re.findall(r"`\[([^]]+)\]`", permitted))
        mask = 65535 if jobs == {"all"} else sum(1 << JOBS.index(j) for j in jobs)
        if not mask:
            raise ValueError(item)
        group = int(field(raw, "part set index") or 0)
        if group:
            sets[group].append(internal)
        rows[item] = [internal, level, mask, group]
    thresholds = {}
    for group, parts in sets.items():
        raw = decode(proc, f"equipment/character/partset2/set_item_{group}.equ")
        thresholds[group], = map(int, re.findall(r"\[piece set ability\]\s*(\d+)", raw))
        if len(set(parts)) != len(parts) or thresholds[group] != len(parts):
            raise ValueError(group)
    return dict(rows=rows, thresholds=thresholds)


def main():
    parser = argparse.ArgumentParser()
    for flag in ("forge", "pvf", "pools", "output"):
        parser.add_argument("--" + flag, type=Path, required=True)
    args = parser.parse_args()
    pools = args.pools.read_bytes()
    if (hashlib.sha256(args.pvf.read_bytes()).hexdigest() not in (I_SHA, J_SHA, K_SHA, L_SHA, M_SHA, N_SHA, O_SHA, P_SHA, Q_SHA, R_SHA, S_SHA)
            or hashlib.sha256(pools).hexdigest() != POOLS_SHA):
        raise ValueError("Expected I or J PVF and pinned legacy-epic-pools.json")
    source = json.loads(pools)["sources"]["95"]["equipmentById"]
    pool = {int(k): v for k, v in source.items() if v["lv"] <= 85}
    with subprocess.Popen([args.forge, "run", args.pvf, "--jsonl", "--quiet"],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          text=True, encoding="utf-8") as proc:
        try:
            rules = build(proc, pool)
        finally:
            proc.stdin.close()
        if proc.wait():
            raise ValueError("AradForge read failed")
    data = json.dumps(rules, sort_keys=True, separators=(",", ":")).encode()
    with args.output.open("xb") as file:
        file.write(data)
    print(len(pool), len(rules["thresholds"]), hashlib.sha256(data).hexdigest())


if __name__ == "__main__":
    main()
