"""Extract private growth item groups from the matching FreshRoot checkout."""

import argparse
import gzip
import json
import re
from pathlib import Path


def build(source: Path) -> dict[str, list[int]]:
    def read(stem):
        with gzip.open(source / (stem + ".json.gz")) as stream:
            return json.load(stream)

    binding = read("account-cargo-policy")
    meta = read("equipment-meta")
    wear = read("wear-sale")
    # Require ordinary durable equipment with explicit free binding.
    gear = {
        int(item)
        for item, (slot, _) in wear.items()
        if slot in (11, 12, 13, 14, 15, 16, 21, 22, 23)
        and binding.get(item) == "[free]"
        and item in meta
        and 0 <= meta[item][0] <= 1
        and meta[item][2] > 0
    }
    myth = {int(item) for item in wear if item in meta and meta[item][0] == 7}
    potions = (source / "RegularPotions.Pvf.cs").read_text(encoding="utf-8-sig")
    supplies = {int(v) for v in re.findall(r"\[(\d+)\]\s*=\s*new\(", potions)}
    teleport = potions.split("item is ", 1)[1].split("||", 1)[0]
    supplies.update(map(int, re.findall(r"\d{6,}", teleport)))
    base = Path(__file__).resolve().parents[1] / "apps/native-host/resources/native-entry"
    jar = json.loads((base / "jar-request-catalog.json").read_bytes())["Classic"]
    stacks = supplies | {v["Item"] for v in jar["Rewards"] if not v["Single"]}
    stacks.update([10007850, 490711015, 3171, 3326, 3330, 10007367, 10158964])
    shared = {
        item for item in stacks if binding.get(str(item)) in ("[free]", "[account]")
    }
    # Additional free/account materials verified against the growth archive.
    shared.update([490986800, 72683718, 2681762])
    assert {101030473, 400080187} <= gear and 899 in shared and 1198 not in shared
    assert 2600014 in shared and 400230082 not in gear
    return dict(
        gear=sorted(gear),
        myth=sorted(myth),
        supplies=sorted(supplies),
        shared=sorted(shared),
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("freshroot", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    data = build(args.freshroot)
    args.output.write_text(json.dumps(data, separators=(",", ":")), encoding="utf-8")
    print({name: len(rows) for name, rows in data.items()})
