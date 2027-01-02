"""S growth exchanges, prize tables and nested selectors from verified references."""
import gzip
import hashlib
import json
import re

from build_story86 import numbers

JARS = {490703723: 8, 490700959: 24, 497000054: 849}
COMPASS = {490711039, 490711114, 490711115}
CLOAK = {*range(2680814, 2680819), 2749508, 2749643, 10005523, 490000091,
         2683249, 10002842, 10002843}
MIANG_SHA = "0499b66b2cc2316ee84cf1a6ccb21921885f166f3f2bf8774d37ac271fbf7aeb"


def prepare(item, raw):
    if item in (10159810, 10159815):
        # Deliberate gaps in the 9 x 5 weapon selector. Keep original coordinates.
        def sparse(match):
            coordinates = tuple(numbers(match[1]))
            if coordinates in {(i, 4) for i in range(5, 9)}:
                return ""
            return match[0]
        raw = re.sub(r"(?s)\[booster select category\](.*?)\[/booster select category\]", sparse, raw)
    return raw


def legacy(item, kind, raw, paths, gear, rules, pending):
    if kind != "upgradable legacy" or any("[" + k + "]" in raw for k in
                                           ("lottery use need item", "lottery use cost", "fix upgrade")):
        raise ValueError(("unknown jar policy", item))
    vals = numbers(re.search(r"(?s)\[int data\](.*?)\[/int data\]", raw)[1])
    if len(vals) != 3 * JARS[item] or min(vals) < 1:
        raise ValueError(("jar", item))
    rules[item]["lottery"] = [vals[n:n+3] for n in range(0, len(vals), 3)]
    for reward, _, n in rules[item]["lottery"]:
        if item == 497000054 and str(reward) in gear and str(reward) not in paths and n == 1:
            rules[reward] = dict(gear=True, limit=1)
        elif item == 490703723 and 490703724 <= reward <= 490703731 and n == 1:
            pending.add(reward)
        elif item == 490700959 and reward in {2681590, 2681593, 2681594} and n <= 8:
            pending.add(reward)
        else:
            raise ValueError(("unexpected jar child", item, reward))


def finish(rules, miang):
    # MiangCatalog.CreateCompassRaw: independent weighted options without replacement.
    packed = miang.read_bytes()
    if hashlib.sha256(packed).hexdigest() != MIANG_SHA:
        raise ValueError("expected pinned FreshRoot/miang-catalog.json.gz")
    source = json.loads(gzip.decompress(packed))
    eligible = {c["ItemId"]: f["Floor"] for f in source["Floors"] for c in f["Compasses"]
                if 11 <= f["Floor"] <= 17 and not c["Special"]}
    floors = rules[0]["floors"] = {}
    rewards = {j for i in COMPASS for pool in rules[i]["pools"] for j, _, _ in pool}
    if len(rewards) != 63 or not rewards <= eligible.keys():
        raise ValueError(("compass pool mismatch", len(rewards)))
    for j in rewards:
        rules[j] = dict(compass=eligible[j])
    for f in source["Floors"]:
        level = f["Floor"]
        if level not in set(eligible[j] for j in rewards):
            continue
        groups = [[g["Weight"], [[o["Weight"], o["Option"]] for o in g["Options"] if o["Weight"] > 0]]
                  for g in source["OptionGroupsByFloor"][str(level)] if g["Weight"] > 0]
        if not 1 <= f["OptionCount"] <= min(len(groups), 8) or any(not opts for _, opts in groups):
            raise ValueError(level)
        floors[level] = [f["OptionCount"], groups]
    # The wildcard wardrobe refers to old option numbers. Keep the exact pool
    # and each weight. Map only unavailable numbers to the corresponding
    # selectable row in the new ability list; never replace an existing ID.
    for item in range(495000001, 495000006):
        r = rules[item]
        for group, options in zip(r["pools"], r["abilities"], strict=True):
            for pos, (reward, _, _) in enumerate(group):
                supported = rules[reward]["avatar"][2]
                value = options[pos]
                if supported and value not in supported:
                    if value >= len(supported):
                        raise ValueError(("bad option", item, reward, value))
                    options[pos] = supported[value]
    for i in CLOAK:
        if not rules[i]["conditional"] or max(hi for _, _, hi, _ in rules[i]["conditional"]) < 100:
            raise ValueError(("obsolete cap", i))
    if sorted(p[0][::2] for p in rules[497000068]["pools"]) != [[2600014, 2], [490711015, 1]]:
        raise ValueError("old hammer reward")
    for source_id in JARS:
        for child, _, _ in rules[source_id]["lottery"]:
            if child not in rules or (source_id == 490703723 and not rules[child].get("choices")):
                raise ValueError((source_id, child))
    for i in (10159810, 10159815):
        if len(rules[i]["choices"]) != 41:
            raise ValueError(("fragment category count", i))
