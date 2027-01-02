"""Derive the independent 61086 hunt catalog from the growth PVF via AradForge."""
import argparse
import base64
import json
from pathlib import Path
import re
import struct

import build_items_q as forge

CATALOG = Path(__file__).resolve().parents[1] / "apps/native-host/resources/native-entry"
DUNGEON = 61086
LEVEL = 86
FIRST = 960000
BOSS = 960017
SLOTS = re.compile(r"(\d+)\s+1\s+86\s+(-?\d+)\s+(-?\d+)\s+-?\d+\s+1\s+1"
                   r"\s+`\[fixed\]`\s+`\[(normal|boss)\]`")


def registry(name, lo, hi):
    data = forge.read(f"list/{name}.lst", False)
    results = {}
    for num, path in re.findall(r"^(\d+)\s+`([^`]+)`", data, re.M):
        key = int(num)
        if lo <= key <= hi:
            if key in results:
                raise ValueError((name, key, "duplicate"))
            results[key] = path.lower()
    if sorted(results) != list(range(lo, hi + 1)):
        raise ValueError((name, "missing entries"))
    return results


def section(text, tag):
    block, = re.findall(rf"^\[{tag}\]\s*(.*?)\s*^\[/{tag}\]", text, re.S | re.M)
    return block


def encode(data):
    return base64.b64encode(data).decode("ascii")


def build():
    src = forge.read(registry("dungeon", DUNGEON, DUNGEON)[DUNGEON], False)
    route = re.findall(r"`(map|boss)`\s+(\d+)\s+(\d+)\s+(\d+)", section(src, "map specification"))
    expected = [("boss" if i == 17 else "map", str(i if i < 9 else 17 - i), str(i // 9),
                 str(FIRST + i)) for i in range(18)]
    if (route != expected or section(src, "start map").split() != ["0", "0"]
            or section(src, "boss map").split() != ["0", "1"]):
        raise ValueError("unexpected challenge path")
    maps = registry("map", FIRST, BOSS)
    monsters = registry("monster", 960000, 960023)
    cells, records = [], []
    actor_id = 402
    for kind, sx, sy, index in route:
        x, y, room = int(sx), int(sy), int(index)
        text = forge.read(maps[room], False)
        placements = section(text, "monster")
        if section(text, "dungeon") != str(DUNGEON) or SLOTS.sub("", placements).strip():
            raise ValueError((room, "unsupported placement or dungeon"))
        cells.append(dict(Id=room, X=x, Y=y, Layer=False))
        actors = []
        rows = bytearray()
        # Match CN100 Packets.StartMap. Placement is the original u32 PVF
        # index, even if a non-combat placeholder or killed actor is omitted.
        for placement, (code, px, py, role) in enumerate(SLOTS.findall(placements)):
            monster = int(code)
            if monster not in monsters:
                raise ValueError((room, monster))
            if (room, placement, monster, px, py) == (960009, 0, 960012, "-255", "1831"):
                # Off-map goblin marker in the borrowed raid room.
                continue
            if int(px) < 0 or int(py) < 0 or role != ("boss" if kind == "boss" else "normal"):
                raise ValueError((room, placement, role))
            rank = 3 if role == "boss" else 0
            actors.append(dict(Id=actor_id, Code=monster, Level=LEVEL, Kind=rank,
                               Special=0, Friend=False, Boss=rank == 3))
            rows.extend(struct.pack("<HIHIBBBBBIB", 0, placement, actor_id, monster, LEVEL,
                                    rank, 0, 0, 255, 0, 0))
            actor_id += 1
        if not actors:
            raise ValueError((room, "unexpected empty room"))
        header = struct.pack("<BBBIBBIBIB", x, y, 0, 0x1f2e3d4c, 2, 0, 1, 1, room, len(actors))
        records.append(dict(Map=room, Body29=encode(header + rows + b"\0\0\0\xff"),
                            RoomMonsterCount=len(actors), BossRoom=room == BOSS, Actors=actors))

    # Reuse the fixed-difficulty CN100 ordinary header and zero-XP schedule.
    # The challenge award is handled separately by the server.
    base = json.loads((CATALOG / "ordinary9595-source-catalog.json").read_text(encoding="utf8"))
    info = bytearray(base64.b64decode(base["Body28"]))
    struct.pack_into("<I", info, 0, DUNGEON)
    info[8:10] = bytes([0, 1])
    door = dict(Gate=28, Level=LEVEL, Party=0, Fatigue=0, DifficultyMask=31, FixedDifficulty=2,
                Active=[], Finished=[], LockQuest=0, StartCost=0)
    gate = dict(Id=28, Level=LEVEL, Finished=0, Alternative=0)
    return dict(Schema=1, Dungeon=DUNGEON, OriginTown=20, OriginArea=2, Door=door, Gate=gate,
                FirstMap=FIRST, Rooms=[c["Id"] for c in cells], Ordinary=cells, Layouts=[],
                Maps=records, Body28=encode(info), Cost=[3341, 50], Fatigue=0, Independent=[],
                Clear=base["Clear"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--pvf", type=Path, required=True)
    parser.add_argument("--forge", type=Path, required=True)
    parser.add_argument("--check", action="store_true")
    args = forge.args = parser.parse_args()
    forge.proc = forge.open_pvf(args.pvf.resolve())
    try:
        if not forge.call(op="status")["can_edit"]:
            raise ValueError("expected growth PVF")
        result = build()
    finally:
        forge.close()
    path = CATALOG / "ordinary61086-source-catalog.json"
    if args.check:
        if json.loads(path.read_text(encoding="utf8")) != result:
            raise ValueError("challenge catalog drift")
    else:
        path.write_text(json.dumps(result, separators=(",", ":")) + "\n", encoding="utf8", newline="\n")
    print(len(result["Maps"]), "rooms,", sum(m["RoomMonsterCount"] for m in result["Maps"]), "actors")
