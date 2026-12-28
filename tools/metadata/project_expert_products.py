#!/usr/bin/env python3
"""Generate pinned ordinary profession product placement projection.

The C# oracle separately compares the actual CharStore category, separate-copy
and stack-capacity functions for every produced template.
"""
import argparse
import json
from pathlib import Path
import re

def main():
    p=argparse.ArgumentParser()
    p.add_argument("source",type=Path)
    p.add_argument("formulas",type=Path)
    p.add_argument("output",type=Path)
    p.add_argument("--check",action="store_true")
    a=p.parse_args()
    data=json.loads(a.formulas.read_text())
    products=sorted({v["Product"] for v in data["Formulas"].values()})
    dragon=(a.source/"ExpertJobs.DragonBeads.cs").read_text(encoding="utf-8")
    materials=set(map(int,re.findall(r"\d+",dragon.split("HashSet<long> Materials")[1].split("};")[0])))
    recipes=(a.source/"ExpertJobs.Pvf.cs").read_text(encoding="utf-8")
    tools=set(map(int,re.findall(r"\[(\d+)\] = new",recipes.split("Dictionary<long,Tool> Tools")[1].split("};")[0])))
    fixed={3033:363,3034:364,3035:365,3036:366,3037:367,3262:368}
    caps={2600154,10015717,10015719,10015720,10015721}
    out={}
    for item in products:
        start,end=(fixed[item],fixed[item]) if item in fixed else (233,288) if item in materials else (121,176) if item==3167 else (65,120)
        out[item]={"Start":start,"End":end,"Capacity":1000 if item in caps else 2147483647,"Separate":item in tools}
    assert len(out)==131
    encoded=json.dumps({"SourceCommit":data["SourceCommit"],"Products":out},separators=(",",":"))+"\n"
    if a.check: assert a.output.read_text()==encoded
    else: a.output.write_text(encoded)
    print("native expert production catalog: 131 product templates")
if __name__=="__main__":main()
