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
# The source uses the framework cryptographic RNG in this exact handler.
# Capture the actual source's inclusive/exclusive domains and both grade switches.
source=(root/"CharStore.EquipmentCraft.cs").read_text(encoding="utf-8-sig")
gold_match=re.search(r"GoldAmplificationBook\(long item\) => item is (.*?);",source,re.S)
assert gold_match
gold_ids=sorted(map(int,re.findall(r"\d+",gold_match[1])))
type_match=re.search(r"rule\[1\]==6\?System\.Security\.Cryptography\.RandomNumberGenerator\.GetInt32\((\d+),(\d+)\)",source)
bound_match=re.search(r"int draw=System\.Security\.Cryptography\.RandomNumberGenerator\.GetInt32\((\d+)\);",source)
grade_match=re.search(r"int grade=bookItem==(\d+)\s*\? draw switch\{(.*?)\}\s*:\s*draw switch\{(.*?)\};",source,re.S)
assert type_match and bound_match and grade_match and len(gold_ids)==5
# Verify the original handler's call order, including the positive-count
# CraftBagRow precheck, random type before ConsumeCraft, and gold grade after.
amp_handler=source.split("public CraftOutcome UseAmplifyBook(",1)[1].split("public CraftOutcome PurifyEquipment(",1)[0]
assert amp_handler.index("CraftBagRow(expected,root,inv,bookSlot,bookItem)") < amp_handler.index("int type=rule[1]") < amp_handler.index("!ConsumeCraft(inv,bookSlot,bookItem,rule[2])") < amp_handler.index("int draw=System.Security.Cryptography.RandomNumberGenerator.GetInt32")
assert {v[2] for v in books.values()}=={1}
print("AMPLIFY_SOURCE_DRAW_ORDER positive-slot -> type-draw -> consume -> gold-draw existing_books_cost=1")
bound=int(bound_match[1])
def bands(text):
    result=[]
    for part in text.split(","):
        a,b=part.strip().split("=>")
        result.append([bound if a=="_" else int(a.removeprefix("<")),int(b)])
    assert result[-1][0]==bound
    return result
random={"GoldIds":gold_ids,"TypeRange":[int(type_match[1]),int(type_match[2])],
        "GoldBound":bound,"SpecialGold":int(grade_match[1]),
        "SpecialBands":bands(grade_match[2]),"RegularBands":bands(grade_match[3])}
(out/"amplify-random.json").write_text(json.dumps(random,sort_keys=True,separators=(",",":"))+"\n")
