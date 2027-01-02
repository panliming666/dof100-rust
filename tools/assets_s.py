"""Build S companion packs without touching an installed game.

Input names come from the verified R and P indexes, in physical table order.
Do not redistribute the local indexes or art in git. Only rewrite the offset
table and IMG payloads. Preserve every logical name and check the new digest.

Run with --root <Rust86-Bugs> --packs95 <95 Purple ImagePacks2>
--packs100 <CN100 ImagePacks2> --frames <山海与鬼雾/frames.csv>
--output <new directory>. See assets_s_test.py for synthetic format checks.
"""
import argparse
import collections
import json
from pathlib import Path
import statistics
import struct
import zlib

from assets_r import _identity, _table_digest


R = "8090b184976f923ca0e355253c3ada07968e43941e52cf160189711ee6dc4739"
INDEX = "db30b3bb7ee3ea8ebb6472a57e0295fac027912145a75f09d59a45b1bf4696c9"
P95 = "e15338d02b9e35c61ef39cb98c109015cbaa6a8c32b07863682f636812119ef4"
P100 = "d6aae0f363254b8e1b5cabbfea4ae39ae6114411a93dfaf9cef3509a319a2cac"
FRAMES = "5bbc74c94950f6c632d04d8a7c326cf67b0fb6348789b22bd9bbec17f67d85fb"
GHOST = "sprite/character/swordman/equipment/avatar/"
FIGHTER = "sprite/character/fighter/equipment/avatar/"
CLOUD = "!000000-Cloud227-Swordman-avatar.npk"
ORIGINAL = {
    "displaycompat-swordman-original-avatar.npk": "f81e42d8488735c8590b174fd3affbab47fc8ece6df75a8fa634349ec1f25d18",
    "displaycompat-fighter-original-avatar.npk": "fb282b3dba3b594ca40e8c54c9c41470bed0200df606819b980323b0054f464e",
}
ANCHORS = {
    "hair": "58b5b9dc4c0bf1957b5cce6f328b51b68b512eee68ea15211ce8332be5681489",
    "face": "51d901d90af69b4294acaccb7fde385118d59c61f5214ab777397f56ca31634a",
    "pants": "f7e1a466eee5fa570d6bfea8a77b3e47b689e27aa8eb04604f78f87ddd54e9c9",
    "shoes": "80aed0ce85a02b40fa3617b915c7bee7ea870d31e1f96a3ff815ab931d3970eb",
    "coat": "9b3d8b1cdcf4396c69ee388af6e2ddb01a5c07bf0bea008a24db46252f98cbbd",
    "belt": "521900fa44ea4f4c1434a7985ea61038af8c83e7a94b9f08658827c3ac025061",
    "skin": "819e189e6ca16aea0bbaa3279ce68ea5b0c81b0f2a95e96e1cde40973a146327",
}


def require(ok, detail):
    if not ok:
        raise ValueError(detail)


def pinned(path, digest):
    require(_identity(path) == digest, f"Unrecognized input: {path}")
    return path


def registry(path, digest):
    files = collections.defaultdict(list)
    with pinned(path, digest).open(encoding="utf-8-sig", errors="replace") as src:
        for line in src:
            pack, name, size, *count = line.rstrip().split("\t")
            files[pack].append((name, int(size), int(count[0]) if count else None))
    return files


def directory(stream, index, aliases=False):
    prefix = stream.read(20)
    signature, count = struct.unpack("<16sI", prefix)
    require(signature == b"NeoplePack_Bill\0" and count == len(index), stream.name)
    header = bytearray(prefix + stream.read(264 * count))
    require(stream.read(32) == _table_digest(header), stream.name)
    spans = {}
    seen = set()
    end = stream.tell()
    for i, (name, size, _) in enumerate(index):
        offset, length = struct.unpack_from("<2I", header, 20 + 264*i)
        shared = aliases and (offset, length) in seen
        require(length == size and (offset == end or shared) and name not in spans, name)
        spans[name] = (offset, length)
        if not shared:
            seen.add((offset, length))
            end += length
    require(end == Path(stream.name).stat().st_size, stream.name)
    return header, spans


def frame_count(blob):
    return struct.unpack_from("<I", blob, 28)[0]


def parse(blob, check=False):
    """Resolve IMG links. V5 texture payload is shared between frames."""
    size, _, version, count = struct.unpack_from("<4I", blob, 16)
    start, width = 32, 36
    indexed = False
    if version == 4:
        start = 36 + 4 * struct.unpack_from("<I", blob, 32)[0]
        indexed = start > 36
    elif version == 6:
        indexed = True
        start = 36
        for _ in range(struct.unpack_from("<I", blob, 32)[0]):
            start += 4 + 4 * struct.unpack_from("<I", blob, start)[0]
    elif version == 5:
        textures, total, palette = struct.unpack_from("<3I", blob, 32)
        require(total == len(blob) and not palette, "invalid V5 header")
        start, width = 44 + textures * 28, 64
    else:
        require(version == 2, f"unexpected IMG version {version}")
    pos, payload = start, start + size
    rows = []
    for i in range(count):
        fmt, mode = struct.unpack_from("<II", blob, pos)
        if fmt == 17:
            require(mode < i, "invalid link")
            rows.append(rows[mode])
            pos += 8
            continue
        record = blob[pos:pos+width]
        pos += width
        w, h, length = struct.unpack_from("<III", record, 8)
        pixels = blob[payload:payload+length]
        payload += length
        if version == 5:
            require(mode == 7 and not length and struct.unpack_from("<I", record, 40)[0] < textures,
                    "invalid texture index")
        else:
            require(mode in (5, 6) and fmt in (14, 15, 16), "invalid frame format")
            if check:
                stride = 4 if fmt == 16 else 1 if indexed and mode == 6 else 2
                raw = zlib.decompress(pixels) if mode == 6 else pixels
                require(len(raw) == w*h*stride, (version, fmt, mode, w, h, len(raw)))
        rows.append((record, pixels))
    require(pos == start + size, "bad frame table")
    if version == 5:
        for i in range(textures):
            length, expected = struct.unpack_from("<II", blob, 44 + i*28 + 12)
            if check:
                require(len(zlib.decompress(blob[payload:payload+length])) == expected, "texture size")
            payload += length
    require(payload == len(blob), "unexpected image payload")
    return version, blob[:start], rows, blob[start+size:] if version == 5 else b""


def poses(pack, rows, names):
    result = {}
    with pack.open("rb") as stream:
        _, spans = directory(stream, rows, aliases=True)
        for key in names:
            name = f"{GHOST}{key.split('_')[0]}/sm_{key.split('_')[1]}.img"
            pos, length = spans[name]
            stream.seek(pos)
            results = parse(stream.read(length))[2]
            result[key] = [struct.unpack_from("<9i", rec) for rec, _ in results]
    return result


def motion(path, pack95, pack100, reg95, reg100):
    # Common action records in 95 山海与鬼雾/frames.csv. The three missing
    # poses are the explicit correspondences in that project, not clamping.
    votes = collections.defaultdict(collections.Counter)
    for line in pinned(path, FRAMES).read_text().splitlines():
        i, j, _ = line.split(",")
        votes[int(i)][int(j)] += 1
    for i, j in [(60, 0), (61, 1), (62, 5)]:
        votes[i][j] = 1
    mapping = [votes[i].most_common(1)[0][0] for i in range(242)]
    require(mapping[179] == 97 and max(mapping) < 179, "movement correspondence")
    parts = dict(skin=["body0013"], hair=["hair20200a", "hair20600a"],
                 face=["face19000b", "face18600b"], belt=["belt18100c", "belt17600c"],
                 shoes=["shoes20400a", "shoes20800a"], pants=["pants21100a", "pants20700d"],
                 coat=["coat22600a", "coat23000a"])
    native, modern = {}, {}
    for part, names in parts.items():
        archive = f"sprite_character_swordman_equipment_avatar_{part}.NPK"
        target = pinned(pack100/archive, ANCHORS[part])
        native.update(poses(target, reg100[archive], [part+"_"+n for n in names]))
    source = pinned(pack95/CLOUD, "4dbed75c1d4593f224041d695e00c27305c5340967aa75605cbbb9afd2de95cc")
    modern.update(poses(source, reg95[CLOUD], native.keys()))
    require(all(len(native[n]) == 242 and len(modern[n]) == 179 for n in native), "anchors")

    def difference(a, b):
        return (a[5]-b[5]+(a[2]-b[2])/2, a[6]-b[6]+(a[3]-b[3])/2)

    def delta(slot, i, j):
        a, b = native["skin_body0013"][i], modern["skin_body0013"][j]
        dx, dy = difference(a, b)
        if slot == "skin":
            return round(dx), round(dy)
        if slot in {"hair", "face", "neck", "cap"}:
            group, base = ("face", "hair"), a[6]-b[6]
        elif slot in {"shoes", "pants"}:
            group, base = ("pants", "shoes"), a[6]+a[3]-b[6]-b[3]
        else:
            group, base = ("belt", "coat"), dy
        offsets = [(dx, base)]
        for key in native:
            if key.startswith(group):
                x, y = native[key][i], modern[key][j]
                if min(*x[2:4], *y[2:4]) >= 4:
                    u, v = difference(x, y)
                    if abs(u-dx) < 18 and abs(v-dy) < 15:
                        offsets.append((u, v))
        return tuple(round(statistics.median(c)) for c in zip(*offsets))

    return {slot: [(j, *delta(slot, i, j)) for i, j in enumerate(mapping)]
            for slot in (*parts, "neck", "cap")}


def remap(data, motion):
    version, prefix, rows, tail = parse(data)
    require(len(rows) in (179, 389) and len(motion) == 242, "motion width")
    # Two legacy 389-frame composites start with the same 179 poses and
    # have a second, 210-frame timeline. Use only their first timeline.
    header = bytearray(prefix)
    table, payload = bytearray(), bytearray()
    for src, dx, dy in motion:
        require(0 <= src < 179, "missing pose")
        rec, image = rows[src]
        row = bytearray(rec)
        w, h, _, x, y, cw, ch = struct.unpack_from("<7i", row, 8)
        if (w, h) not in ((1, 1), (500, 500)) and (cw, ch) == (500, 500):
            struct.pack_into("<ii", row, 20, x+dx, y+dy)
        table.extend(row)
        payload.extend(image)
    struct.pack_into("<I", header, 16, len(table))
    struct.pack_into("<I", header, 28, len(motion))
    if version == 5:
        struct.pack_into("<I", header, 36, len(header)+len(table)+len(tail))
    return bytes(header+table+payload+tail)


def originals(pack95, reg95, requested):
    sources = {}
    for name, digest in ORIGINAL.items():
        with pinned(pack95/name, digest).open("rb") as src:
            _, spans = directory(src, reg95[name])
            for path, (at, size) in spans.items():
                relative = path.replace("sprite/displaycompat/original/", "sprite/", 1)
                if relative not in requested:
                    continue
                src.seek(at)
                blob = src.read(size)
                if frame_count(blob) == (242 if relative.startswith(GHOST) else 161):
                    require(relative not in sources, relative)
                    sources[relative] = blob
    return sources


def build_pack(src, dest, rows, native, actions, report):
    patched = {}
    with src.open("rb") as old, dest.open("xb") as out:
        header, spans = directory(old, rows)
        out.seek(len(header)+32)
        for i, (key, length, n) in enumerate(rows):
            require(old.tell() == spans[key][0], key)
            data = old.read(length)
            require(frame_count(data) == n, key)
            if key in native:
                data = native[key]
                patched[key] = "original"
            elif key.startswith(GHOST):
                data = remap(data, actions[key.split("/")[-2]])
                patched[key] = "aligned"
            elif key.startswith(FIGHTER) and n < 161:
                report["unmatched"].append(key)
            struct.pack_into("<II", header, 20+i*264, out.tell(), len(data))
            out.write(data)
        out.seek(0)
        out.write(header)
        out.write(_table_digest(header))
    # Reopen the actual candidate; validate every rewritten row, texture,
    # pointer, table and archive. Also compare untouched assets byte-for-byte.
    verify = [(k, struct.unpack_from("<I", header, 24+i*264)[0], n)
              for i, (k, _, n) in enumerate(rows)]
    with dest.open("rb") as fresh, src.open("rb") as old:
        a, _ = directory(fresh, verify)
        b, _ = directory(old, rows)
        for i, (k, size, _) in enumerate(verify):
            require(a[28+264*i:284+264*i] == b[28+264*i:284+264*i], k)
            data = fresh.read(size)
            if k not in patched:
                require(data == old.read(rows[i][1]), k)
                continue
            old.seek(rows[i][1], 1)
            count = frame_count(data)
            require(count == (242 if k.startswith(GHOST) else 161), k)
            try:
                parse(data, check=True)
            except Exception as exc:
                raise ValueError(f"{k} {patched[k]}: {exc}") from exc
            report["checked_frames"] += count
            report["changed"][k.split("/")[2] + "_" + patched[k]] += 1
    return len(patched)


def build(root, packs95, packs100, frames, output):
    require(not output.exists(), f"Destination exists: {output}")
    source = root/"R/media"
    original = json.loads(pinned(source/"assets-r-manifest.json", R).read_bytes())
    reg = registry(root/"R/check-r/verify/verified.tsv", INDEX)
    reg95 = registry(root/"P/a95.txt", P95)
    reg100 = registry(root/"P/a100.txt", P100)
    actions = motion(frames, packs95, packs100, reg95, reg100)
    required = {key for pack in reg.values() for key, _, n in pack
                if key.startswith(GHOST) or (key.startswith(FIGHTER) and n == 136)}
    native = originals(packs95, reg95, required)
    print("Matched", len(native), "originals of", len(required), flush=True)
    report = dict(changed=collections.Counter(), unmatched=[], checked_frames=0,
                  other_short_candidates=collections.Counter())
    # Shorter than the dominant native action table is a reason to review,
    # not proof of a defect. Do not expand these without a source timeline.
    reference = {"gunner/equipment": 215, "mage/equipment": 174, "swordman/atequipment": 246}
    for pack in reg.values():
        for key, _, count in pack:
            if key.startswith("sprite/character/") and "/avatar/" in key:
                family = "/".join(key.split("/")[2:4])
                if count < reference.get(family, 0):
                    report["other_short_candidates"][f"{family}/{count}"] += 1
    (output/"ImagePacks2").mkdir(parents=True)
    files = []
    for row in original["files"]:
        src = pinned(source/row["path"], row["sha256"])
        dst = output/row["path"]
        count = build_pack(src, dst, reg[src.name], native, actions, report)
        files.append(dict(path=row["path"], bytes=dst.stat().st_size, images=row["images"],
                          sha256=_identity(dst), replaces_sha256=row["sha256"]))
        print(src.name, count, "changed", flush=True)
    require(sum(report["changed"].values()) + len(report["unmatched"]) == len(required), report)
    require(report["changed"] == {"swordman_original": 4361, "swordman_aligned": 1971,
                                  "fighter_original": 2737}, report)
    require(len(report["unmatched"]) == 52, "unexpected fighter coverage")
    result = dict(files=files, total_bytes=sum(x["bytes"] for x in files))
    for name, value in [("checks", report), ("manifest", result)]:
        (output/f"assets-s-{name}.json").write_text(
            json.dumps(value, indent=2) + "\n", encoding="utf8")
    print(result["total_bytes"], report["changed"], len(report["unmatched"]))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("root", "packs95", "packs100", "frames", "output"):
        parser.add_argument("--"+arg, type=Path, required=True)
    build(**vars(parser.parse_args()))
