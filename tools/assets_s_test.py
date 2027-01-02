"""Synthetic regression cases for assets_s.py, no installed game required."""
import struct
import tempfile
import unittest
import zlib
from pathlib import Path

import assets_s as media


def img(version, table, frames, data, palette=b""):
    return (bytes(16) + struct.pack("<4I", len(table), 0, version, frames)
            + palette + table + data)


def indexed():
    frame = zlib.compress(bytes([0, 1, 0, 1]))
    row = struct.pack("<9I", 14, 6, 2, 2, len(frame), 57, 86, 500, 500)
    palette = struct.pack("<3I", 2, 0, 0xffffffff)
    table = row + struct.pack("<II", 17, 0) * 178
    return img(4, table, 179, frame, palette)


class AvatarFrames(unittest.TestCase):
    def test_mapping_resolves_links_before_per_pose_offsets(self):
        source = indexed()
        targets = [(i % 179, -30, 6) for i in range(242)]
        targets[179] = (97, 9, -2)
        result = media.remap(source, targets)
        version, _, rows, tail = media.parse(result, check=True)
        self.assertEqual((version, len(rows), tail), (4, 242, b""))
        self.assertEqual(struct.unpack_from("<ii", rows[0][0], 20), (27, 92))
        self.assertEqual(struct.unpack_from("<ii", rows[179][0], 20), (66, 84))
        self.assertEqual(rows[179][1], rows[0][1])
        self.assertEqual(media.frame_count(source), 179)

    def test_invalid_motion_and_link_fail_before_publication(self):
        with self.assertRaisesRegex(ValueError, "missing pose"):
            media.remap(indexed(), [(179, 0, 0)] * 242)
        loop = img(2, struct.pack("<II", 17, 0), 1, b"")
        with self.assertRaisesRegex(ValueError, "invalid link"):
            media.parse(loop)

    def test_nonindexed_v4_and_v2_use_full_color_width(self):
        frame = zlib.compress(b"\0\0")
        row = struct.pack("<9I", 14, 6, 1, 1, len(frame), 0, 0, 500, 500)
        for version, palette in [(2, b""), (4, bytes(4))]:
            src = img(version, row * 179, 179, frame * 179, palette)
            out = media.remap(src, [(90, -4, 10)] * 242)
            self.assertEqual(media.parse(out, check=True)[2][179], (row, frame))

    def test_v5_remaps_frame_records_but_keeps_texture_block(self):
        payload = zlib.compress(bytes(16))
        texture = struct.pack("<7I", 0, 0, 0, len(payload), 16, 4, 4)
        row = struct.pack("<9I", 18, 7, 4, 4, 0, 70, 82, 500, 500) + bytes(28)
        size = 44 + len(texture) + len(row) * 179 + len(payload)
        header = struct.pack("<3I", 1, size, 0) + texture
        data = img(5, row * 179, 179, payload, header)
        out = media.remap(data, [(40, -4, 10)] * 242)
        self.assertEqual(media.parse(out, check=True)[3], payload)
        self.assertEqual(struct.unpack_from("<I", out, 36)[0], len(out))

    def test_untouched_entry_and_digest_rechecked(self):
        body = indexed()
        raw = b"test-entry".ljust(256, b"\0")
        header = struct.pack("<16sIII", b"NeoplePack_Bill\0", 1, 316, len(body)) + raw
        rows = [("non-avatar", len(body), 179)]
        with tempfile.TemporaryDirectory() as folder:
            src, dst = Path(folder)/"r.npk", Path(folder)/"s.npk"
            src.write_bytes(header + media._table_digest(header) + body)
            self.assertEqual(media.build_pack(src, dst, rows, {}, {}, {}), 0)
            self.assertEqual(src.read_bytes(), dst.read_bytes())
            src.write_bytes(header + bytes(32) + body)
            with src.open("rb") as f, self.assertRaises(ValueError):
                media.directory(f, rows)


if __name__ == "__main__":
    unittest.main()
