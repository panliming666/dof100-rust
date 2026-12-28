#!/usr/bin/env python3
"""Reproduce the catalog from the pinned C# profession formula definitions."""
import argparse
import json
from pathlib import Path
import re

def project(root):
    source=(root/"ExpertJobs.Pvf.cs").read_text(encoding="utf-8")
    dragon=(root/"ExpertJobs.DragonBeads.cs").read_text(encoding="utf-8")
    rows=source.split("Dictionary<int,Formula> Recipes")[1].split("};")[0]
    rows+=dragon.split("Dictionary<int,Formula> DragonBeads")[1].split("};")[0]
    formulas={}
    for recipe,job,rank,product,count,inputs in re.findall(r"\[(\d+)\] = new\((\d+), (\d+), (\d+), (\d+), \[(.*?)\]\)",rows):
        formulas[int(recipe)]={"Job":int(job),"Rank":int(rank),"Product":int(product),"Count":int(count),"Inputs":list(map(int,re.findall(r"\d+",inputs)))}
    special=list(map(int,re.findall(r"\d+",re.search(r"SpecialRecipes = \[(.*?)\];",source)[1])))
    automatic=[int(recipe) for _,recipe in re.findall(r"\((\d+),\s*(\d+)\)",re.search(r"AutoEnchant = \[(.*?)\];",source)[1])]
    known=sorted(set(formulas)|set(special)|set(automatic))
    assert len(formulas)==139 and len(known)==159
    return {"SourceCommit":"68d38fbd5e2a26e6cbef6a500325a27299ddac1f","Known":known,"Formulas":dict(sorted(formulas.items()))}

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("source",type=Path)
    parser.add_argument("output",type=Path)
    parser.add_argument("--check",action="store_true")
    args=parser.parse_args()
    encoded=json.dumps(project(args.source),separators=(",",":"))+"\n"
    if args.check:
        assert args.output.read_text()==encoded
    else:
        args.output.write_text(encoded)
    print("native expert formulas: 139 formula definitions, 159 known recipe items")
if __name__=="__main__": main()
