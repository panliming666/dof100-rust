"""Restore J assault controls and isolate NPC inventory. All writes via AradForge."""
import hashlib
from pathlib import Path
import re
import xml.etree.ElementTree as ET

# NKPI from the pre-K J package. The 100-client native refund tables,
# category structure and NPC references belong together.
SHOPS = {
    "raidshop_fiendwar": "17d76e6c794619eb25087b428c102674f847311f924912d5a385480d29baa836",
    "prey_wait": "8fd244e74fe2787745a33329d59d70c14f31aa24670225936c4641999248e93e",
}
WINDOWS = {
    3: "a73e927df9457050dec352774d1f6cc0d9fd87d78cd2e67a11b374b51e4d53e4",
    4: "00a50c3fe3167246c89d8e622919f744e3a66d3628c7ef4117308a6850469697",
}
EDIT_COUNT = len(SHOPS) + len(WINDOWS) + 3


def _restore_window(s):
    s = s.replace("\r", "").strip()
    for tab, image, title, ticket in [
        (3, 26, "超时空漩涡", "微型粒子加速器"),
        (4, 44, "普雷·伊希斯", "卢芙松的圣者遗物"),
    ]:
        guide = f"[{ticket}礼盒]只能在{title}攻坚战频道中购买。"
        for control, key, value in [
            (f"shop_category_{tab}", "imageIndex", f"NUM:{image}"),
            (f"shop_category_{tab}_text", "string", f"STR:{title}"),
            (f"txtGuide_{tab}", "string", f"STR:{guide}"),
        ]:
            s, count = re.subn(
                rf'(ID="STR:{control}"[^>]*? {key}=")[^"]*"',
                lambda m, v=value: m[1] + v + '"',
                s,
            )
            if count != 1:
                raise ValueError(control)
    ET.fromstring(s)
    return s


def _labels(s, labels):
    # Old balloon backgrounds have no painted names. Use ordinary outlined
    # XUI captions on the map, outside the hit areas. Layer variants share
    # one marker; place only one label per distinct destination.
    s = s.replace("\r", "").strip()
    root = ET.fromstring(s)
    points = {
        int(c.get("dungeonIndex")[4:]): tuple(map(int, c.get("Pos")[7:].split(",")))
        for c in root.iter("CNUIControlWorldmapBalloonForRDAR")
        if c.get("dungeonIndex")
    }
    lines = []
    for d, name in labels.items():
        x, y = points[d]
        lines.append(
            f'        <CNUIControlText ID="STR:stage_label_{d}" IsEnable="BOOL:false" '
            f'Pos="VECTOR:{x - 6 * len(name)}, {y - 31}" Size="VECTOR:110, 16" '
            'TextColor="COLOR:255, 230, 170" font="STR:system font" isBold="BOOL:true" '
            'isOutLine="BOOL:true" isSortToEachLine="BOOL:false" lineGap="NUM:0" '
            f'lineNum="NUM:1" sortType="NUM:0" string="STR:{name}" stringLenth="NUM:110" />'
        )
    s = s.replace("    </CONTROL>", "\n".join(lines) + "\n    </CONTROL>")
    if len(ET.fromstring(s).findall(".//CNUIControlText")) != len(root.findall(".//CNUIControlText")) + len(labels):
        raise ValueError("unexpected worldmap hierarchy")
    return s


def patch_maps(items, read, edit, paths):
    for key, digest in SHOPS.items():
        data = Path(__file__).with_name(key + ".j.tokens").read_text("utf8").strip()
        if hashlib.sha256(data.encode()).hexdigest() != digest:
            raise ValueError(key)
        path = "itemshop/" + key + ".shp"
        if '"[sell info]"' not in read(path):
            raise ValueError(path)
        edit(path, data)
    for version, digest in WINDOWS.items():
        path = f"ui/raid/shop/raidshopwindowver{version}.xui"
        data = _restore_window(read(path))
        if hashlib.sha256(data.encode()).hexdigest() != digest:
            raise ValueError(path)
        edit(path, data)

    # Hiram must be identifiable from the store itself, e.g. when a raid
    # member opens supplies from the team view rather than clicking the NPC.
    shop = paths("itemshop")[257].lower()
    s = read(shop)
    if '"[NPC]"' in s or "宠物称号" not in s or "\n0\t490014758\n" not in s:
        raise ValueError(shop)
    edit(shop, s.replace('3\t9596846\t', '3\t40815160\t// "[NPC]"\n0\t330\n3\t9596846\t', 1))

    for key, names in {
        "powerstation": {101: "克雷发电站", 102: "普鲁兹发电站", 103: "特伦斯发电站", 104: "格兰迪发电站", 522: "能量阻断室"},
        "antonnormal": {9595: "黑雾之源", 9596: "震颤的大地", 9597: "擎天之柱", 9599: "能量阻截战", 9603: "黑色火山", 9607: "安徒恩的心脏"},
    }.items():
        path = f"worldmap/ui/{key}.xui"
        edit(path, _labels(read(path), names))
