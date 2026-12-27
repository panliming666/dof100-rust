#!/usr/bin/env python3
"""Project the verified 490710857 fixed package from the exact source STK."""
import gzip,hashlib,json,pathlib,re,sys
root=pathlib.Path(sys.argv[1])
out=pathlib.Path(sys.argv[2])
source=root/"gift-resources.json.gz"
raw=source.read_bytes()
text=json.loads(gzip.decompress(raw))["490710857"]
def section(tag):
    m=re.search(r"(?ms)^\["+re.escape(tag)+r"\]\s*\r?\n(.*?)(?=^\[|\Z)",text)
    return m[1].strip() if m else ""
assert section("stackable type").startswith("`[usable cera package]`")
assert all(not section(tag) for tag in ("usable date","enable period","usable count","use limit","set epic exchange instance type","set disjoint instance type","set ban transport stone"))
minimum=int(section("minimum level"))
values=list(map(int,section("package data").split()))
assert minimum==1 and len(values)==22 and all(v==1 for v in values[1::2])
orb_source=(root/"CharStore.ElfResolveOrb.cs").read_text()
orb_stack=int(re.search(r"const int Stack=(\d+);",orb_source)[1])
assert orb_stack==1000
rewards=[[item,count,orb_stack if item==490710864 else 2147483647] for item,count in zip(values[::2],values[1::2])]
out.write_text(json.dumps({"SourceCommit":"68d38fbd5e2a26e6cbef6a500325a27299ddac1f",
    "GiftResourceSha256":hashlib.sha256(raw).hexdigest(),"SourceId":490710857,"MinimumLevel":minimum,
    "Rewards":rewards},sort_keys=True,separators=(",",":"))+"\n")
