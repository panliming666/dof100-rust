#!/usr/bin/env python3
"""Encode every original metadata id with level>=55 and rarity>=2, as delta/runs."""
import gzip,hashlib,json,pathlib,sys
source=pathlib.Path(sys.argv[1])
target=pathlib.Path(sys.argv[2])
raw=source.read_bytes()
rows=json.loads(gzip.decompress(raw))
assert len(rows)==217751
ids=sorted(int(k) for k,v in rows.items() if v[0]>=2 and v[1]>=55)
assert len(ids)==50983
runs=[]
for item in ids:
    if runs and runs[-1][1]+1==item:
        runs[-1][1]=item
    else:
        runs.append([item,item])
assert len(runs)==6200
prev=0
encoded=[]
for start,end in runs:
    encoded.append(f"{start-prev:x},{end-start:x}")
    prev=end
target.write_text("# SourceCommit=68d38fbd5e2a26e6cbef6a500325a27299ddac1f\n"+
                  f"# equipment-meta.json.gz sha256={hashlib.sha256(raw).hexdigest()}\n"+
                  " ".join(encoded)+"\n")
