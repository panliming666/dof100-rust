"""Report only non-sensitive, bounded test markers from a private runner log."""
from pathlib import Path
import re
import sys

path = Path(sys.argv[1])
status = int(sys.argv[2])
lines = 0
markers = set()
results = set()
codes = set()
locations = set()
checkpoints = []
source_failures = set()
entry_differences = []
adventure_fields = "Retired Extra Capsule Display CapsuleWeek Redeemed Settled Crystals Month Purchases LoginDay LoginDays CreatedDate MasteryByCharacter Glory Coins ChallengeState AradState Materials Record WeeklyDungeons FeaturedChallenge EliteState RevelationWeek RevelationRewards SongWeek SongEarned RevelationEntries HopeAlbumWeek PalacePurchases TreeQuests SanctuaryQuests SanctuaryDay SanctuaryEntries SanctuaryKills NeoQuests Expedition Emotes FestivalRaidWins RecommendedWins JourneyDismantled EpicPieces UniqueGauge FinishedTimesOnly OtherFields OtherOwners".split()
with path.open("r", encoding="utf-8", errors="replace") as log:
    for line in log:
        lines += 1
        # Do not forward the enclosing line, arbitrary text, packet bytes,
        # endpoint addresses, account fields or any value from a fixture.
        markers.update(re.findall(r"\b(?:CSHARP|NATIVE|DOMAIN|WIRE|SOURCE)_[A-Z0-9_]{1,100}_PASS\b", line))
        results.update(re.findall(r"\btest result: (?:ok|FAILED)\. [0-9]+ passed; [0-9]+ failed", line))
        codes.update(re.findall(r"\b(?:error\[(E[0-9]{4})\]|error (CS[0-9]{4})):?", line))
        locations.update(re.findall(r"\bpanicked at ([A-Za-z0-9_./-]+\.rs:[0-9]+:[0-9]+):", line))
        checkpoints.extend(re.findall(r"\bFIXTURE_CHECKPOINT [a-z0-9_]{1,40} index=[0-9]{1,6}\b", line))
        source_failures.update(re.findall(r"\bSOURCE_EXCEPTION creature_hatch category=(?:argument_null|argument|not_supported|invalid_data|invalid_operation|json|mysql|null_reference|io|other)\b", line))
        entry_differences.extend(re.findall(r"\bPERSONAL_CARGO_SWAP_ENTRY_COMMITS source=[0-9]{1,6} rust=[0-9]{1,6}\b", line))
        entry_differences.extend(re.findall(r"\bPERSONAL_CARGO_SWAP_ENTRY_ADVENTURE (?:" + "|".join(adventure_fields) + r") changed=[01] source=(?:missing|null|bool|number|string|array|object) rust=(?:missing|null|bool|number|string|array|object) parsed=[01]\b", line))
        entry_differences.extend(re.findall(r"\bPERSONAL_CARGO_SWAP_ENTRY_WORLD (?:adventure|wallet|fixed|guild|cargo|options|other)=[01]\b", line))
        entry_differences.extend(re.findall(r"\bPERSONAL_CARGO_SWAP_ENTRY_ROLES count=[01] metadata=[0-9]{1,6}\b", line))
        entry_differences.extend(re.findall(r"\bPERSONAL_CARGO_SWAP_ENTRY_STATE (?:inventory|equipment|skills|sp_spent|exp|fatigue|fatigue_day|avatar_inventory|ex_equip_slot_stat|personal_cargo_items|durability|unsealed|equipment_craft|change_ability|collect_box|gm_room_fatigue)=[0-9]{1,6}\b", line))
for marker in sorted(markers)[:200]:
    print(marker)
for result in sorted(results)[:100]:
    print(result)
for code in sorted({value for pair in codes for value in pair if value})[:50]:
    print("compiler diagnostic", code)
for location in sorted(locations)[:20]:
    print("Rust assertion location", location)
for checkpoint in checkpoints[-10:]:
    print(checkpoint)
for failure in sorted(source_failures):
    print(failure)
for difference in entry_differences[:80]:
    print(difference)
print(f"Private fixture execution finished: status={status}, log_lines={lines}; no raw log published")
