"""Build growth O from N with AradForge. Without --output, only preflight."""

from build_collection95 import N_SHA, O_SHA
from build_items_m import run
from raid_o import patch_raid
from shop_o import EDIT_COUNT, patch_shops


def patch_o(items, read, edit, paths):
    patch_shops(items, read, edit, paths)
    patch_raid(items, read, edit, paths)


if __name__ == "__main__":
    run(N_SHA, O_SHA, patch_o, EDIT_COUNT + 3, "成长服云幂飞碟商品图标、混合药水、BTC与攻坚商店兼容性")
