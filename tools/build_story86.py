"""Build a private story index. Requires AradForge and the pinned C# git objects.
Run after selecting the target PVF in the AradForge workspace. Never writes a PVF.
"""
import argparse
import gzip
import hashlib
import json
from pathlib import Path
import re
import subprocess

PIN = "2eeba68f45a1a86259722db908173d7841723825"
ROOT = Path(__file__).resolve().parents[1] / "apps/native-host/resources/native-entry"
CS = "100CN/02-开发源码/精灵的诗歌/src/FreshRoot/"


def native(name):
    return json.loads((ROOT / (name + ".json")).read_bytes())


def source(repo, name):
    data = subprocess.check_output(["git", "-C", repo, "show", PIN + ":" + CS + name])
    return gzip.decompress(data) if name.endswith(".gz") else data


def decode(proc, path):
    start, content = 1, []
    while True:
        req = dict(op="read", path=path, start_line=start, max_lines=1000)
        proc.stdin.write(json.dumps(req) + "\n")
        proc.stdin.flush()
        reply = json.loads(proc.stdout.readline())
        if not reply["ok"]:
            raise ValueError(path)
        part = reply["result"]
        content.append(part["content"])
        if not part.get("truncated"):
            return "\n".join(content)
        if part["end_line"] < start:
            raise ValueError(path)
        start = part["end_line"] + 1


def lookup(proc, kind, ids):
    paths = dict(re.findall(r"(\d+)\s+`([^`]+)`", decode(proc, "list/" + kind + ".lst")))
    return {i: decode(proc, paths[str(i)]) for i in sorted(ids)}


def numbers(text):
    return [int(s) for s in re.findall(r"-?\d+", text)]


def field(record, key):
    found = re.search(r"(?m)^\[" + re.escape(key) + r"\]\s*([^\n]+)", record)
    return found[1].strip().strip("`") if found else ""


def meetings(raw):
    # Only literal location branches. Do not drop guards on computed NPCs.
    out = {}
    for match in re.finditer(r"if\(quest(?:==| is )([\d\sor]+)\)\s*return ([^;]+);", raw):
        ids, cond = match.groups()
        pairs = []
        if re.fullmatch(r"s.Town==\d+ && s.Area(?:==| is )[\dor ]+", cond):
            town, *areas = numbers(cond)
            pairs = [(town, zone) for zone in areas]
        elif re.fullmatch(r"\(s.Town,s.Area\) is [0-9,() or]+", cond):
            pairs = [tuple(map(int, pair)) for pair in re.findall(r"\((\d+),(\d+)\)", cond)]
        if pairs:
            for q in numbers(ids):
                out.setdefault(q, pairs)
    return out


def build(args, proc):
    progress = native("quest-progress")
    directory = native("ordinary-source-directory")
    qrows = {q["Id"]: q for q in native("quest-catalog")["Rows"]
             if q["Min"] <= 86 and q["Grade"] in ("`[epic]`", "`[sub]`")
             and not (12450 <= q["Id"] <= 12461)}
    layouts = [l for e in directory["Entries"] for l in e["Layouts"] if l["Quest"] in qrows]
    quests = lookup(proc, "quest", qrows)
    dungeons = lookup(proc, "dungeon", {l["Dungeon"] for l in layouts})
    meta = json.loads(source(args.csharp, "epic-quests-meta.json"))
    awards = json.loads(source(args.csharp, "quest-rewards.json.gz"))
    awards["SourceCommit"] = PIN
    awards["Quests"] = {i: a for i, a in awards["Quests"].items() if int(i) in qrows}
    used = {m["Id"] for l in layouts for m in l["Rooms"]}
    rooms = {}
    for name in ["epic-quest-rooms.json.gz", "extended-quest-rooms.json"]:
        for room in json.loads(source(args.csharp, name)):
            if room["Id"] in used:
                rooms[room["Id"]] = room
    if set(rooms) != used:
        raise ValueError("missing actor catalog")
    npc = meetings(source(args.csharp, "GameServer.NpcQuests.cs").decode("utf-8-sig"))
    drops = json.loads(source(args.csharp, "quest-collection-drops.json"))
    collections = {item["Id"]: item for item in drops if item["Id"] in qrows and item["Rules"]}
    objects = []
    for line in source(args.csharp, "QuestObjects.Pvf.cs").decode().splitlines():
        if "[(" in line and "new(" in line:
            dungeon, room, code, quest, count = numbers(line.split("//")[0])
            if quest in qrows:
                objects.append([dungeon, room, code, quest, count])
    destinations = []
    for line in source(args.csharp, "LevelStory.Pvf.cs").decode().split("Destinations =", 1)[1].split(";", 1)[0].splitlines():
        point = numbers(line.split("//")[0])
        if len(point) == 7 and point[0] in qrows:
            destinations.append(point)
    nodes = {}
    for i, raw in quests.items():
        levels = numbers(field(raw, "level"))
        if levels[0] != qrows[i]["Min"]:
            raise ValueError(("level", i))
        block = re.search(r"(?s)\[int data\](.*?)\[/int data\]", raw)
        nodes[i] = dict(level=levels[0], kind=field(raw, "type"),
                        data=numbers(block[1]) if block else [],
                        sub=int(field(raw, "sub type") or -1), npc=npc.get(i, []),
                        hunt=progress["Hunts"].get(str(i), {}).get("Targets", []))
    grids = {}
    for layout in layouts:
        d = layout["Dungeon"]
        maze = dungeons[d].split("[maze info]")[layout["Maze"] + 1]
        links = numbers(field(maze, "quest connection"))
        if layout["Quest"] not in links:
            raise ValueError(("maze", d, layout["Quest"]))
        grid = re.search(r"\[greed\]\s*`([^`]+)`", maze)[1].split()
        for cell in layout["Rooms"]:
            if cell["Id"] not in numbers(maze) or len(grid[cell["Y"]]) <= 2 * cell["X"]:
                raise ValueError(("map", d, cell))
        grids[layout["Quest"]] = grid
    return dict(nodes=nodes, grids=grids, rooms=rooms, awards=awards,
                collections=collections, objects=objects, destinations=destinations,
                steps=meta["SubMapClears"], ranges=meta["Ranges"])


def main():
    p = argparse.ArgumentParser()
    for name in ("pvf", "forge", "csharp", "output"):
        p.add_argument("--" + name, required=True, type=Path)
    args = p.parse_args()
    with subprocess.Popen([args.forge, "run", args.pvf, "--jsonl", "--quiet"],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          text=True, encoding="utf-8") as proc:
        bundle = build(args, proc)
        proc.stdin.close()
        if proc.wait():
            raise ValueError("AradForge read failure")
    data = json.dumps(bundle, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()
    with args.output.open("xb") as output:
        output.write(data)
    print(len(data), hashlib.sha256(data).hexdigest())


if __name__ == "__main__":
    main()
