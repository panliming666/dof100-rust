#!/usr/bin/env python3
"""Conservative reservation set for C4's pinned C# character-state namespace.

Scan tracked FreshRoot C# source, including literal names assigned to constants
and dynamically concatenated prefixes. Reserve more than just field readers:
false positives preserve the old fail-closed rule; a source-owned unsupported
field must never become an opaque extension. Known implemented names still
follow native C4's explicit allowlist and typed validators.
"""
import argparse
import hashlib
import json
import pathlib
import re
import subprocess

PIN = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
NAME = re.compile(r'\\?"([A-Za-z_][A-Za-z0-9_.:/-]{0,127})\\?"')
PREFIX = re.compile(r'"([A-Za-z_][A-Za-z0-9_]*_)"\s*\+|\$"([A-Za-z_][A-Za-z0-9_]*_)\{')


def render(source: pathlib.Path) -> str:
    def git(*args: str) -> bytes:
        return subprocess.check_output(["git", "-C", str(source), *args])
    if git("rev-parse", "HEAD").decode().strip() != PIN:
        raise SystemExit("reserved character keys require the exact pinned C# checkout")
    files = sorted(x for x in git("ls-files", "-z").decode().split("\0")
                   if "/FreshRoot/" in x and x.endswith(".cs"))
    if not files:
        raise SystemExit("pinned FreshRoot C# files missing")
    keys: set[str] = set()
    prefixes: set[str] = set()
    digest = hashlib.sha256()
    for name in files:
        data = (source / name).read_bytes()
        digest.update(name.encode() + b"\0" + hashlib.sha256(data).digest())
        text = data.decode("utf-8-sig")
        keys.update(NAME.findall(text))
        prefixes.update(first or second for first, second in PREFIX.findall(text))
    # Dynamic root keys reviewed in the pinned CharStore.DungeonCounts, Hope,
    # and AssaultExchange. Fail closed if the source scan misses any prefix.
    required = {"blackcrow_daily_", "hope_ticket_", "raid_shop_"}
    if not required <= prefixes:
        raise SystemExit("known computed state-key prefixes not found")
    return json.dumps({"Schema": 1, "SourceCommit": PIN, "SourceFiles": len(files),
                       "CorpusSha256": digest.hexdigest(), "Keys": sorted(keys),
                       "Prefixes": sorted(prefixes)}, separators=(",", ":")) + "\n"


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=pathlib.Path)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    path = pathlib.Path(__file__).resolve().parent.parent / "apps/native-host/resources/native-entry/character-reserved-keys.json"
    result = render(args.source)
    if args.check:
        if path.read_text() != result:
            raise SystemExit("pinned character reserved keys differ")
        print("CSHARP_CHARACTER_RESERVED_KEYS_SOURCE_PASS")
    else:
        path.write_text(result)


if __name__ == "__main__":
    main()
