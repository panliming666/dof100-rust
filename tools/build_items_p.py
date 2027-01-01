"""Build growth P from O using the selected AradForge workspace."""
from build_collection95 import O_SHA, P_SHA
from build_items_m import run
import re
from build_collection95 import job_mask, field, numbers
import assets_p
import maps_p


def align_packages(items, read, edit, paths):
    # Preserve commodity, actual package ID, price and sale conditions. Read
    # each label from the linked package, never from the adjacent offer.
    path = "etc/(r)cerashop.etc"
    tokens = read(path).splitlines()
    equipment = paths("equipment")
    seen = set()
    corrections = 0
    for i, token in enumerate(tokens[:-10]):
        if not re.fullmatch(r"0\t15\d{5}", token) or not re.fullmatch(r"0\t495\d{6}", tokens[i+1]):
            continue
        if token == "0\t1504253":  # event gate 70289
            continue
        if token in seen or tokens[i+7:i+10] != ["0\t0","0\t-1","0\t-1"]:
            raise ValueError(token)
        seen.add(token)
        item = int(tokens[i+1].split()[1])
        source = items[item]
        label = read(source).splitlines()
        idx = next(j for j,line in enumerate(label) if line.endswith('"[name]"'))
        if not all(x.startswith("6\t") for x in (tokens[i+5], label[idx+1])):
            raise ValueError(source)
        tokens[i+5] = label[idx+1]
        job = int(tokens[i+10].split()[1])
        if not 0 <= job < 16:
            continue
        raw = read(source, False)
        if "[usable cera package]" not in raw:
            continue
        mask = job_mask(raw)
        if mask == 65535:
            for part in numbers(field(raw, "package data"))[::2]:
                if part in equipment:
                    mask &= job_mask(read(equipment[part], False))
                    if mask != 65535:
                        break
        if not mask & (1 << job):
            if mask.bit_count() != 1 and mask not in (513, 1032):
                raise ValueError((item, mask))
            tokens[i+10] = "0\t" + str((mask & -mask).bit_length()-1)
            corrections += 1
    if len(seen) != 4285 or corrections != 251:
        raise ValueError((len(seen), corrections))
    edit(path, "\n".join(tokens))


def patch_p(items, read, edit, paths):
    assets_p.patch_assets(items, read, edit, paths)
    align_packages(items, read, edit, paths)
    maps_p.patch_maps(items, read, edit, paths)


if __name__ == "__main__":
    run(O_SHA, P_SHA, patch_p, assets_p.EDIT_COUNT + maps_p.EDIT_COUNT + 1,
        "成长服商品过期索引、装扮、攻坚商店与地图")
