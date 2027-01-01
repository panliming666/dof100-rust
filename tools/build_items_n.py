"""Build growth N from M using AradForge. Omit --output for preflight only."""

import re

from build_collection95 import M_SHA, N_SHA
from build_items_m import CONTRACTS, run


# Native one-day premium rewards. Each adjacent pair is a 1/3 day jar item.
PREMIUM = (490700031, 490700028, 490700021, 490700034)
# Only these legacy weapon IDs also name consumables in the client's item list.
WEAPONS = {498100003: 401030066, 498100004: 401010061,
           498100005: 401020065, 498100006: 401040059}


def contract(s, reward, days):
    empty = '3\t82822326\t// "[booster info]"\n3\t82822386\t// "[/booster info]"'
    if s.count(empty) != 1 or "[hide booster info]" in s or "[booster]" not in s:
        raise ValueError("expected empty contract booster")
    return s.replace(empty + "\n", "").rstrip() + (
        '\n3\t82822326\t// "[booster info]"\n3\t82822356\t// "[cera]"\n'
        f'0\t1\n0\t{reward}\n0\t1000\n0\t{days}\n'
        '3\t82822370\t// "[/cera]"\n3\t82822386\t// "[/booster info]"\n'
        '3\t225762488\t// "[hide booster info]"\n0\t1'
    )


def patch_n(items, read, edit, paths):
    for idx, item in enumerate(CONTRACTS):
        reward = PREMIUM[idx // 2]
        if reward not in items or reward in CONTRACTS:
            raise ValueError("unexpected contract reward")
        path = items[item]
        edit(path, contract(read(path), reward, (1, 3)[idx % 2]))

    equipment = paths("equipment")
    path = items[498000109]
    s = read(path)

    def icon(item):
        return re.search(r"\[icon\]\s+[^\n]+", read(equipment[item], False))[0]

    for old, new in WEAPONS.items():
        if old not in items or new in items or icon(old) != icon(new):
            raise ValueError(f"unexpected weapon preview {old} -> {new}")
        s, count = re.subn(rf"^0\t{old}$", f"0\t{new}", s, flags=re.M)
        if not count:
            raise ValueError(f"missing weapon {old}")
    if set(map(int, re.findall(r"^0\t(\d{9})$", s, re.M))) & items.keys():
        raise ValueError("ambiguous weapon preview")
    edit(path, s)


if __name__ == "__main__":
    run(M_SHA, N_SHA, patch_n, 9, "成长服契约批量使用与释魂武器自选图标修复")
