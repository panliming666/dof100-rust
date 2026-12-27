#!/usr/bin/env python3
"""Extract the source material counts, including the two explicit removal scrolls."""
import gzip,json,pathlib,sys
source=pathlib.Path(sys.argv[1])
target=pathlib.Path(sys.argv[2])
rules=json.loads(gzip.decompress(source.read_bytes()))["Purify"]
assert len(rules)==61 and all(v==1 for v in rules.values())
assert "490710301" not in rules and "490025101" not in rules
rules.update({"490710301":1,"490025101":1})
target.write_text(json.dumps(rules,sort_keys=True,separators=(",",":"))+"\n")
