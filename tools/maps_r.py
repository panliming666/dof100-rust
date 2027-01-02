"""Restore the two CN100 selectors with custom labels to the last native XUI."""

import hashlib
import re


# SHA-256 of the original AradForge XUI text (Script.anton86-radio-J-market).
NATIVE = {
    "powerstation": (5, "b0a7a61dbc23b9cfd701d7f8c663638041089f84c00082bd7b94002508bf8c51"),
    "antonnormal": (6, "6d01f20dc14bc55c3d932df6eff8d3ac5dce28b6d4ed8754fdb46bc9046f773b"),
}
EDIT_COUNT = len(NATIVE)


def patch_maps(items, read, edit, paths):
    # Keep the built-in layer order and the hell/practice overlays together.
    # Item and encounter tables are independent from these two controls.
    for key, (expected, digest) in NATIVE.items():
        path = f"worldmap/ui/{key}.xui"
        source = read(path).replace("\r", "").strip()
        native, count = re.subn(
            r'^ +<CNUIControlText ID="STR:stage_label_\d+".*?/>\n', "", source, flags=re.M
        )
        if count != expected or hashlib.sha256(native.encode()).hexdigest() != digest:
            raise ValueError(f"unexpected world map definition: {path}")
        edit(path, native)
