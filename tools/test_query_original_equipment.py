import tempfile
import unittest
from pathlib import Path
from query_original_equipment import (
    SOURCE_DIR, TABLES, git_blob_sha, lookup, read_catalog,
)


class OriginalEquipmentQueryTests(unittest.TestCase):
    def setUp(self):
        self.tables = {
            "equipment-meta.json.gz": {"100": [6, 85, 45]},
            "equipment-kinds.json.gz": {"100": "[weapon]"},
            "wear-sale.json.gz": {"100": [11, 1]},
            "equipment-repair.json": {"100": [129600, 90, 45]},
        }

    def test_fields(self):
        self.assertEqual(lookup(self.tables, 100), {
            "id": 100, "rarity": 6, "minimum_level": 85, "kind": "[weapon]",
            "worn_slot": 11, "sell_price": 1, "repair_price": 129600,
            "repair_grade": 90, "maximum_durability": 45,
        })

    def test_unknown_is_not_fabricated(self):
        row = lookup(self.tables, 101)
        self.assertTrue(all(value is None for key, value in row.items() if key != "id"))

    def test_bad_id_and_malformed_row(self):
        with self.assertRaises(ValueError):
            lookup(self.tables, 0)
        self.tables["equipment-meta.json.gz"]["100"] = [True, 85, 45]
        with self.assertRaises(ValueError):
            lookup(self.tables, 100)

    def test_git_blob_and_pinned_mismatch(self):
        self.assertEqual(git_blob_sha(b""), "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391")
        with tempfile.TemporaryDirectory() as root:
            p = Path(root) / SOURCE_DIR
            p.mkdir(parents=True)
            for name in TABLES:
                (p / name).write_bytes(b"unverified")
            with self.assertRaisesRegex(ValueError, "pinned source blob mismatch"):
                read_catalog(root)


if __name__ == "__main__":
    unittest.main()
