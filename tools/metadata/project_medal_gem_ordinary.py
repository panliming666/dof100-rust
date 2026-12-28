#!/usr/bin/env python3
"""Project the old unrestricted stable medal and guardian pearl metadata."""
import argparse,json
from pathlib import Path

def project(root):
    src=json.loads((root/"medal-daphne.json").read_text())
    result={"SourceCommit":"68d38fbd5e2a26e6cbef6a500325a27299ddac1f",
            "Medals":sorted(int(k) for k,v in src["Flags"].items() if not v and 100380017<=int(k)<=100380063),
            "Gems":{k:v["Attributes"] for k,v in src["Gems"].items() if not v["Medals"] and 90000<=int(k)<=122766}}
    assert len(result["Medals"])==47 and len(result["Gems"])==52
    return result

def main():
    p=argparse.ArgumentParser()
    p.add_argument("source",type=Path)
    p.add_argument("output",type=Path)
    p.add_argument("--check",action="store_true")
    args=p.parse_args()
    expected=project(args.source)
    if args.check: assert json.loads(args.output.read_text())==expected
    else: args.output.write_text(json.dumps(expected,separators=(",",":"))+"\n")
    print("ordinary guardian pearl: 47 medals, 52 unrestricted gems")

if __name__=="__main__": main()
