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
print(f"Private fixture execution finished: status={status}, log_lines={lines}; no raw log published")
