"""Project the I client's C80 upgrade rows plus C# grades into a compact side table."""
import argparse
import base64
import gzip
import hashlib
import json
from pathlib import Path
import re
import struct
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from build_story86 import decode
from project_forge_zero import data


def series(script, tag):
    return list(map(float, script.split("[" + tag + "]", 1)[1].strip().splitlines()[0].split()))


def project(proc, source):
    cfg = data(source, "equipment-craft.json.gz")
    tables = []
    for name, tag, material in [("upgrade", "normal", 3037), ("amplifyupgrade", "amplify", 3242)]:
        text = decode(proc, f"etc/{name}.etc")
        values = text.split(chr(96) + tag + chr(96), 1)[1].split("[/table]", 1)[0].split()
        assert len(values) == 255 * 24
        rows = [list(map(int, values[start+8:start+16])) for start in range(0, 31*24, 24)]
        assert all(r[6] == material and r[7] > 0 for r in rows)
        table = dict(steps=rows, cost=series(text, "cost"), high=series(text, "cost 100lv"),
                     quality=series(text, "cost weights by rarity"),
                     high_quality=series(text, "cost weights by rarity 100lv"),
                     by_part=series(text, "type"), weight=[])
        if tag == "normal":
            weights = series(text, "cost weight by upgrade level")
            assert weights[1::3] == weights[2::3] and len(weights) == 57
            table["weight"] = weights[1::3]
            assert series(text, "compensate value") == [11, 1000, 0, 12, 1000, 0]
        else:
            assert rows == [r[8:16] for r in cfg["Rows"][:31]]
            assert [table[k] for k in ("cost", "high", "quality", "high_quality", "by_part")] == [
                cfg[k] for k in ("Cost", "Cost100", "Rarity", "Rarity100", "Type")]
        tables.append(table)

    # Costs use EQU grade even for accessories with no durability.
    # Amplification prefers the repair rule grade where present.
    entries = Path(__file__).resolve().parents[2] / "apps/native-host/resources/native-entry"
    ids = (entries / "DurabilityCatalog.bin").read_bytes()
    costs = base64.b64decode((entries / "RepairCostCatalog.b64").read_bytes())
    assert len(ids) == 12 + len(costs)//5 * 6
    repair = {item: costs[i*5+4] for i, (item, _) in enumerate(struct.iter_unpack("<IH", ids[12:]))}
    wear = data(source, "wear-sale.json.gz")
    meta = data(source, "equipment-meta.json.gz")
    weapon = data(source, "weapon-craft-cn.json.gz")
    armor = data(source, "armor-craft-cn.json.gz")
    rental = (source / "PcRoomRental.Pvf.cs").read_text(encoding="utf-8-sig").split("item switch", 1)[1].split("};", 1)[0]
    exclude = {int(x) for line in rental.splitlines() for x in re.findall(r"\d+", line.split("=>")[0])}
    weapons = (source / "GameServer.PcRoomWeapon.cs").read_text(encoding="utf-8-sig").split("int[][] Weapons", 1)[1].split("];", 1)[0]
    for row in re.findall(r"\[([\d, ]+)\]", weapons):
        exclude.update(map(int, row.split(",")))
    privileges = (source / "PrivilegeRentals.Pvf.cs").read_text(encoding="utf-8-sig")
    for package in re.findall(r"\]\s*=\s*\[([\d, ]+)\]", privileges):
        exclude.update(list(map(int, package.split(",")))[::4])
    ranges = []
    for key in sorted(wear, key=int):
        slot = wear[key][0]
        item = int(key)
        if not 11 <= slot <= 24 or slot == 17 or key not in meta or item in exclude:
            continue
        quality, level = meta[key][:2]
        if not 1 <= level <= 100 or not 0 <= quality <= 7:
            continue
        row = (weapon if slot == 11 else armor).get(key)
        if not row or (slot == 11 and row[5] != 0):
            continue
        grade = row[0]
        packed = [slot, level, quality, grade, repair.get(item, grade)]
        if not 0 <= min(packed) <= max(packed) <= 255:
            raise ValueError((key, packed))
        if ranges and ranges[-1][1]+1 == item and ranges[-1][2:] == packed:
            ranges[-1][1] = item
        else:
            ranges.append([item, item, *packed])
    payload = json.dumps(dict(tables=tables, ranges=ranges), separators=(",", ":")).encode()
    print(len(ranges), len(payload), hashlib.sha256(payload).hexdigest())
    return base64.encodebytes(gzip.compress(payload, mtime=0))


def main():
    parser = argparse.ArgumentParser()
    for key in ("forge", "pvf", "source", "output"):
        parser.add_argument("--" + key, required=True, type=Path)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    if hashlib.sha256(args.pvf.read_bytes()).hexdigest() != "e3e50d5e769fc4363c5317002b6ca9535b139543a12a0a186ef7b14114c9fa04":
        raise ValueError("expected I client")
    with subprocess.Popen([args.forge, "run", args.pvf, "--jsonl", "--quiet"], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, text=True, encoding="utf-8") as proc:
        try:
            content = project(proc, args.source)
        finally:
            proc.stdin.close()
        if proc.wait():
            raise ValueError("AradForge read failure")
    if args.check:
        if gzip.decompress(base64.b64decode(content)) != gzip.decompress(base64.b64decode(args.output.read_bytes())):
            raise ValueError("projection mismatch")
    else:
        with args.output.open("xb") as f:
            f.write(content)


if __name__ == "__main__":
    main()
