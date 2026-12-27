#!/usr/bin/env python3
"""Project original amplifier books and exact equipment/role gates from pinned metadata."""
import gzip,hashlib,json,pathlib,re,sys
root=pathlib.Path(sys.argv[1])
skills=pathlib.Path(sys.argv[2])
out=pathlib.Path(sys.argv[3])
def load(name):
    return json.loads(gzip.decompress((root/name).read_bytes()))
books=load("equipment-craft.json.gz")["Books"]
assert len(books)==152 and sum(v[1]==6 for v in books.values())==1
(out/"amplify-books.json").write_text(json.dumps(books,sort_keys=True,separators=(",",":"))+"\n")
meta=load("equipment-meta.json.gz")
wear=load("wear-sale.json.gz")
weapon=load("weapon-craft-cn.json.gz")
armor=load("armor-craft-cn.json.gz")
known=json.loads(skills.read_text())["Equipment"]
raw=(root/"RemodelCN.Pvf.cs").read_text(encoding="utf-8-sig")
body=raw.split("internal static int Group(long item) => item switch",1)[1].split("_ => 0",1)[0]
remodel=set()
for line in body.splitlines():
    line=line.strip()
    if not line or line=="{":continue
    m=re.fullmatch(r">=(\d+) and <=(\d+) => ([1-9]\d*),",line)
    if m:
        remodel.update(range(int(m[1]),int(m[2])+1));continue
    m=re.fullmatch(r"(\d+(?: or \d+)*) => ([1-9]\d*),",line)
    assert m,line
    remodel.update(map(int,m[1].split(" or ")))
eligible=[]
for key,values in meta.items():
    i=int(key)
    if values[0]<2 or values[1]<55 or key not in known or known[key][0] not in (11,12,13,14,15,16,18,19,20,21,22,23) or i in remodel:continue
    if wear.get(key,[-1])[0]==11:
        minimum=weapon.get(key,[0,0,0,0])[3]
        if minimum<0:continue
    else:
        if armor.get(key,[0,0])[1]&2:continue
        minimum=0
    eligible.append((i,minimum))
eligible.sort()
runs=[]
for item,minimum in eligible:
    if runs and runs[-1][1]+1==item and runs[-1][2]==minimum:runs[-1][1]=item
    else:runs.append([item,item,minimum])
prev=0
encoded=[]
for start,end,minimum in runs:
    encoded.append(f"{start-prev:x},{end-start:x},{minimum:x}")
    prev=end
names=["equipment-meta.json.gz","wear-sale.json.gz","weapon-craft-cn.json.gz","armor-craft-cn.json.gz","RemodelCN.Pvf.cs"]
header="# SourceCommit=68d38fbd5e2a26e6cbef6a500325a27299ddac1f\n"
header+="".join(f"# {name} sha256={hashlib.sha256((root/name).read_bytes()).hexdigest()}\n" for name in names)
header+=f"# skill-switch-catalog.json sha256={hashlib.sha256(skills.read_bytes()).hexdigest()}\n"
(out/"amplify-targets.txt").write_text(header+" ".join(encoded)+"\n")
print(f"AMPLIFY_TARGETS count={len(eligible)} runs={len(runs)} remodel={len(remodel)}")
