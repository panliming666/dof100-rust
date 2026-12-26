"""Export immutable IDs; Actions checks this list against actual EpicQuests.IsDaily.

Usage: python tools/export-native-daily-quests.py PATH_TO_PINNED_FRESHROOT
No host, compiler, database, or tests are started by this export.
"""
import json
from pathlib import Path
import sys

repo = Path(__file__).resolve().parent.parent
source = Path(sys.argv[1]).resolve()
directory = repo / "apps/native-host/resources/native-entry"
catalog = json.loads((directory / "quest-catalog.json").read_text(encoding="utf-8"))
if catalog["Commit"] != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f":
    raise ValueError("Pinned merged quest catalog required")
epic = json.loads((source / "epic-quests-meta.json").read_text(encoding="utf-8-sig"))
daily = set(epic["Objectives"]["Dailies"])
daily.update(row["Id"] for row in catalog["Rows"] if row["Grade"] in {
    "`[daily]`", "`[daily mission]`", "`[auto daily mission]`"
})
metadata = {key: catalog[key] for key in ("Schema", "Source", "Branch", "Commit")}
metadata["Ids"] = sorted(daily)
(directory / "daily-quests.json").write_text(
    json.dumps(metadata, separators=(",", ":")) + "\n", encoding="utf-8"
)
print(f"Exported {len(daily)} daily quest IDs; original-code verification runs in Actions")
