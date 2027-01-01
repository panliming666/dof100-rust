"""Project only Hope gear shared by C# personal drops and native PVF selection boxes."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from build_story86 import decode, field, lookup, native

PIN = "2eeba68f45a1a86259722db908173d7841723825"
CS = "100CN/02-开发源码/精灵的诗歌/src/FreshRoot/OperationHope.Gear.Pvf.cs"
BOXES = [10307547, 10307548, 10307549, 10307684, 10307685, 10307918]
JOBS = ("swordman", "fighter", "gunner", "mage", "priest", "at gunner", "thief",
        "at fighter", "at mage", "demonic swordman", "creator mage", "at swordman",
        "knight", "demonic lancer", "at priest", "gun blader")


def pools(source):
    rows = re.findall(r"\[\((\d+),(\d+)\)\]=\[([\d,]+)\]", source)
    return {(int(j), int(b)): list(map(int, seq.split(","))) for j, b, seq in rows}


def project(personal, raw, shop):
    gear = native("skill-switch-catalog")["Equipment"]
    choices = {}
    for box in BOXES:
        record = shop[box]
        expected = 900 if box == 10307547 else 500
        if field(record, "need material").split() != ["10307438", str(expected)] or field(
                record, "booster selection num") != "1":
            raise ValueError(box)
        for tab, branch, group in re.findall(
                r"\[booster select category\]\s*(\d+)\s+(\d+)(.+?)\[/booster select category\]",
                record, re.S):
            for item, count in re.findall(r"\b(\d{9})\s+(\d+)\b", group):
                code = int(item)
                if code in choices or count != "1":
                    raise ValueError(item)
                choices[code] = (int(tab), int(branch), box)
    if len(personal) != 64 or len(choices) != 1152 or set(choices) != set(raw):
        raise ValueError("incomplete Hope gear projection")
    result = []
    for (job, branch), pool in sorted(personal.items()):
        parts = []
        for item in pool:
            script = raw[item]
            part, level, lo, hi, _ = gear[str(item)]
            if ((level, lo, hi) != (95, 9, 64)
                    or field(script, "usable job") != f"[{JOBS[job]}]"
                    or field(script, "minimum level") not in ("95", "86")
                    or field(script, "rarity") != "6"
                    or field(script, "attach type") != "[trade]"):
                raise ValueError(item)
            tab, sub, box = choices[item]
            parts.append([item, part, int(field(script, "part set index")), box, tab, sub])
        result.append([job, branch, parts])
    return "[\n" + ",\n".join(json.dumps(r, separators=(",", ":")) for r in result) + "\n]\n"


def check_tiers(proc, projection):
    paths = dict(re.findall(
        r"\[equipment part set\]\s*(\d+)\s+\x60([^\x60]+)\x60",
        decode(proc, "etc/equipmentpartset.etc"),
    ))
    sets = {}
    for _, _, group in json.loads(projection):
        for _, slot, part_set, *_ in group:
            sets.setdefault(part_set, set()).add(slot)
    if len(sets) != 256:
        raise ValueError("missing Operation Hope sets")
    for part_set, slots in sets.items():
        script = decode(proc, "equipment/" + paths[str(part_set)])
        actual = re.findall(r"\[piece set ability\]\s*(\d+)", script)
        expected = ["3"] if slots == {18, 19, 20} else ["6", "9"]
        if actual != expected or len(slots) != int(expected[-1]):
            raise ValueError(part_set)


def main():
    p = argparse.ArgumentParser()
    for flag in ("source", "forge", "pvf", "output"):
        p.add_argument("--" + flag, required=True, type=Path)
    args = p.parse_args()
    source = subprocess.check_output(["git", "-C", args.source, "show", PIN + ":" + CS])
    personal = pools(source.decode("utf-8-sig"))
    with subprocess.Popen([args.forge, "run", args.pvf, "--jsonl", "--quiet"],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
                          encoding="utf-8") as proc:
        try:
            raw = lookup(proc, "equipment", set().union(*personal.values()))
            out = project(personal, raw, lookup(proc, "stackable", BOXES))
            check_tiers(proc, out)
        finally:
            proc.stdin.close()
        if proc.wait():
            raise ValueError("PVF read failure")
    with args.output.open("xb") as dst:
        dst.write(out.encode())


if __name__ == "__main__":
    main()
