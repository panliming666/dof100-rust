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
with path.open("r", encoding="utf-8", errors="replace") as log:
    for line in log:
        lines += 1
        # Do not forward the enclosing line, arbitrary text, packet bytes,
        # endpoint addresses, account fields or any value from a fixture.
        markers.update(re.findall(r"\b(?:CSHARP|NATIVE|DOMAIN|WIRE|SOURCE)_[A-Z0-9_]{1,100}_PASS\b", line))
        results.update(re.findall(r"\btest result: (?:ok|FAILED)\. [0-9]+ passed; [0-9]+ failed", line))
        codes.update(re.findall(r"\b(?:error\[(E[0-9]{4})\]|error (CS[0-9]{4})):?", line))
for marker in sorted(markers)[:200]:
    print(marker)
for result in sorted(results)[:100]:
    print(result)
for code in sorted({value for pair in codes for value in pair if value})[:50]:
    print("compiler diagnostic", code)
print(f"Private fixture execution finished: status={status}, log_lines={lines}; no raw log published")
