#!/usr/bin/env python3
"""Offline fixed public C# and Rust catalog audit; no game or account data."""
import argparse
from collections import Counter
import gzip
import hashlib
import json
from pathlib import Path

def check(ok, label):
    if not ok:
        raise SystemExit("OFFLINE_PUBLIC_SOURCE_AGGREGATE_FAIL " + label)

def public_source(root, name, expected):
    data = (root / name).read_bytes()
    check(hashlib.sha256(data).hexdigest() == expected, "fixed_source_pin")
    return data

def rust_blob(root, name, expected):
    data = (root / name).read_bytes()
    digest = hashlib.sha1(b"blob " + str(len(data)).encode() + b"\0" + data).hexdigest()
    expected = (expected,) if isinstance(expected, str) else expected
    check(digest in expected, "rust_static_baseline_pin")
    return data

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source-root", type=Path, required=True)
    parser.add_argument("--rust-root", type=Path, required=True)
    args = parser.parse_args()
    host = args.rust_root / "apps/native-host"
    r = host / "resources/native-entry"
    src = json.loads(public_source(args.source_root, "quest-catalog.json", "60bb7c90c301028ee67558341f6f0e14b6a24885ec030b6f8aba413082fd0019"))
    rw = json.loads(gzip.decompress(public_source(args.source_root, "quest-rewards.json.gz", "a8940945471ebc102c61c20d1e4796cf0fb42b6e48d04eed647ead332a011280")))
    meta = json.loads(public_source(args.source_root, "epic-quests-meta.json", "6609b5027b846acab7be7c5ef4c0a3fafc6caf0ae8f2b17c619b3f79b27d3eb8"))
    # Only reviewed loader versions whose static catalog additions are identical.
    rust_blob(host / "src", "quest_complete.rs", ("f942fb4289f4521d388081aa865cde7f233f8c2a", "486c45271bbba55b0553ec766c244a40c5b5350f", "85f599c0017bd2ee66e136c63f9065c7a2a42fb6"))
    native = {q["Id"]: q for q in json.loads(rust_blob(r, "quest-catalog.json", "6e9aa860a5f1b1e6d2b47661352d64e7ff0c829b"))["Rows"]}
    covered = set()
    for filename, pin in (
        ("quest-complete-rewards.json", "e85fa273295fa4dace3e8537e8f0d56c2758bbe0"),
        ("quest-complete-midline-rewards.json", "8579e6001848680da01c5dba96e42300affcaf6b"),
        ("quest-complete-late-rewards.json", "4ccb37115b96c0251d63f0e09ddeb95443d1d752"),
        ("quest-complete-shared-cubes.json", "efe1a4e9496fa84c2e6dbdae43e7874033059d98"),
    ):
        table = json.loads(rust_blob(r, filename, pin))
        covered.update(map(int, table["Quests"]))
        check(table["GoldTable"] == rw["GoldTable"], "gold_table")
    extras = {6595, 6577, 6761, 6762, 13050, 13053}
    for filename, pin in (
        ("ordinary10100-reward.json", "66d8cc9bcfdbf9f3b7e3a35cb2516207ecf76059"),
        ("mia-faction-3870-reward.json", "963c53f69065a6c5f01244ac5b55d9f5e6e04a61"),
    ):
        extras.add(json.loads(rust_blob(r, filename, pin))["Quest"])
    for filename, pin in (
        ("ordinary3100-3101-rewards.json", "ef8f3a1dc54e0f33e322c092b9fe05c6435089c8"),
        ("ordinary-side-three-rewards.json", "5da0aa4a44309cb9c06d31a52e055f978aa99f9f"),
    ):
        entries = json.loads(rust_blob(r, filename, pin))["Entries"]
        if isinstance(entries, list):
            extras.update(int(x["Quest"]) for x in entries)
        else:
            extras.update(map(int, entries))
    covered |= extras
    counts = Counter()
    total = missing = 0
    for quest in src:
        if quest["Grade"] != "`[epic]`" or not 85 <= quest["Min"] <= 90:
            continue
        total += 1
        quest_id = quest["Id"]
        reward = rw["Quests"][str(quest_id)]
        if quest_id in covered:
            continue
        missing += 1
        check(all(quest.get(k) == native[quest_id].get(k) for k in ("Min", "Max", "Job", "Grade", "Grow", "Chain", "Previous", "OtherPrevious", "Excluded")), "quest_static_metadata")
        check((reward["Lv"], reward["Ign"], reward["Epic"]) == (quest["Min"], 0, 1) and reward["Exp"] > 0, "reward_shape")
        check(isinstance(reward["Fix"], list) and reward["Sel"] == [], "fixed_choice_shape")
        check(not any(x["Quest"] == quest_id and x.get("Percent", 0) > 0 for x in meta["Objectives"]["DungeonClears"]), "percent_override")
        counts[(quest["Min"], reward["Exp"], reward["Diff"], reward["Gold"], bool(reward["Fix"]))] += 1
    # Only reward shape/count checks, not award computation or item payload.
    expected = {
        (85, 710417, 30, 0, False): 8, (85, 1977444, 1867, 0, False): 4,
        (86, 733290, 30, 0, False): 5, (86, 2041111, 1867, 0, False): 11,
        (87, 756620, 30, 0, False): 5, (87, 2734117, 2722, 0, False): 9,
        (88, 780409, 30, 0, False): 5, (88, 2820081, 2722, -1, True): 1,
        (88, 2820081, 2722, 0, False): 9, (89, 804661, 30, -1, True): 3,
        (89, 804661, 30, 0, False): 15, (89, 1093715, 400, 0, False): 13,
        (89, 2907719, 2722, -1, True): 1, (89, 2907719, 2722, 0, False): 11,
        (90, 829380, 30, 0, False): 7, (90, 829380, 30, 0, True): 1,
        (90, 2914105, 2619, 0, False): 10, (90, 2914105, 2619, 0, True): 1,
    }
    check((total, missing) == (143, 119) and counts == expected, "aggregate_matrix")
    raw_all = {k[1] for k in counts}
    item_free_classes = [k[1] for k in counts if not k[4]]
    fixed = sum(v for k, v in counts.items() if k[4])
    check(len(raw_all) == len(item_free_classes) == len(set(item_free_classes)) == 13 and set(item_free_classes) == raw_all and fixed == 7, "class_membership")
    print("OFFLINE_PUBLIC_SOURCE_AGGREGATE_PASS total=143 missing=119 static_metadata_equal=119 groups=18 raw_classes=13 item_free_rows=112 fixed_rows_count_only=7")

if __name__ == "__main__":
    main()
