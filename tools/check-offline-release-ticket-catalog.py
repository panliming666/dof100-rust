#!/usr/bin/env python3
"""O028 scoped *local*, offline release-artifact verification; not a publisher."""
import hashlib
import json
import os
from pathlib import Path
import stat
import subprocess
import sys

SOURCE = "fd72e69992bcdf9cf46257469944832420df8a28"
FILES = (("awakening-ticket-catalog.json", 9), ("growth-equip-ticket-catalog.json", 17))
MANIFEST = "release-ticket-catalog-manifest.json"
NAMES = {
    "二次觉醒/自觉任务完成券": (10303916, 10319000, 490025826),
    "辅助装备任务完成券": (10303917, 10319001, 490025823, 490710143, 490711256),
    "魔法石任务完成券": (10303918, 10319002, 490025824, 490710144, 490711257),
    "耳环任务完成券": (10303919, 10319003, 490025829, 10158900, 490009878, 490710145, 490711258),
    "一次觉醒任务完成券": (10318999, 490710141, 490711254, 490025821),
    "二次觉醒任务完成券": (490710142, 490711255),
}
def require(condition):
    if not condition:
        raise ValueError("scoped release invariant")
def regular(path):
    require(path.is_absolute() and path.resolve(strict=True) == path)
    require(stat.S_ISREG(path.lstat().st_mode))
    return path
def read_small(path):
    regular(path)
    require(0 < path.stat().st_size <= 1 << 20)
    return path.read_bytes()
def digest(path):
    regular(path)
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()
def unique_object(pairs):
    result={}
    for name,value in pairs:
        require(name not in result)
        result[name]=value
    return result
def parse(raw):
    return json.loads(raw, object_pairs_hook=unique_object)
def verify(repo, built, package):
    require(repo.is_absolute() and repo.resolve(strict=True)==repo and repo.is_dir())
    require(package.is_absolute() and package.resolve(strict=True)==package and package.is_dir())
    require(built.name=="dof100-native-host")
    require(built.parent.name=="release")
    dist=package/"dof100-native-host"
    require(sorted(p.name for p in package.iterdir())==["dof100-native-host"])
    require(digest(built)==digest(dist) and os.access(dist,os.X_OK))
    resources=repo/"apps/native-host/resources/native-entry"
    manifest=parse(read_small(resources/MANIFEST))
    require(manifest["schema"]==1 and manifest["scope"]=="public-source-completion-ticket-catalogs-only")
    require(manifest["source_repository"]=="panliming666/dof100" and manifest["source_commit"]==SOURCE)
    require(manifest["complete_manifest_verified"] is False)
    require(manifest["source_blobs"]=={"CompletionTickets.Pvf.cs":"4302ea2db0a0d855a211dfce6ed0467f008bbd12","FreshRoot.csproj":"cbdf11a915b911fea922af7688554620ee3f4e8f"})
    require(manifest["source_file_sha256"]=={"CompletionTickets.Pvf.cs":"bd07a36af325e866574d5681f77364082d350af5f862178fbf00e6ada6efec09","FreshRoot.csproj":"1b4c0383625f95bc6876b9eb73ebbf05352a62e9a8790f12c56b3612c276fb0c"})
    require([(r["file"],r["size"]) for r in manifest["resources"]]==[("awakening-ticket-catalog.json",3101),("growth-equip-ticket-catalog.json",2962)])
    require([(r["file"],r["rules"]) for r in manifest["resources"]]==list(FILES))
    name_by_item={i:name for name,ids in NAMES.items() for i in ids}
    require(len(name_by_item)==26)
    expected=[]
    for record,(name,count) in zip(manifest["resources"],FILES):
        raw=read_small(resources/name)
        require(record["schema"]==1 and len(raw)==record["size"] and hashlib.sha256(raw).hexdigest()==record["sha256"])
        data=parse(raw)
        require(data["Schema"]==1 and data["SourceCommit"]==SOURCE)
        require(len(data["Rules"])==count)
        for row in data["Rules"]:
            require(type(row["Item"]) is int and type(row["Level"]) is int and type(row["Stage"]) is int and type(row["Single"]) is bool)
            expected.append({"itemId":row["Item"],"name":name_by_item[row["Item"]],"level":row["Level"],"stage":row["Stage"],"single":row["Single"]})
    require(len(expected)==26 and {r["itemId"] for r in expected}==set(name_by_item))
    expected.sort(key=lambda r:(r["level"],r["stage"],r["itemId"]))
    # Package contains only the actual compiled executable; no C# checkout,
    # copied catalog, fixture response or inherited database/runtime settings.
    result=subprocess.run([str(dist),"--quest-ticket-list"],cwd=package,env={"PATH":"/usr/bin:/bin","HOME":str(package)},capture_output=True,timeout=20)
    require(result.returncode==0 and not result.stderr and len(result.stdout)<65536)
    require(parse(result.stdout)==expected)
    require(sorted(p.name for p in package.iterdir())==["dof100-native-host"])
    require(digest(built)==digest(dist))
    print("NATIVE_O028_SCOPED_RELEASE_PASS release_binary_copy=1 public_source_catalogs=2 exact_rows=26 no_source_checkout_no_fixture_response_no_database=true complete_manifest=false")
if __name__=="__main__":
    try:
        require(len(sys.argv)==4)
        verify(*(Path(v) for v in sys.argv[1:]))
    except (ValueError, OSError, KeyError, TypeError, subprocess.SubprocessError):
        print("O028 scoped release check failed",file=sys.stderr)
        sys.exit(1)
