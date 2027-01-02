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
            "equipment-price.json.gz": {},
            "gift-resources.json.gz": frozenset(),
        }

    def test_fields(self):
        self.assertEqual(lookup(self.tables, 100), {
            "id": 100, "equipment_price": None, "has_gift_reference": False,
            "rarity": 6, "minimum_level": 85, "kind": "[weapon]",
            "worn_slot": 11, "sell_price": 1, "repair_price": 129600,
            "repair_grade": 90, "maximum_durability": 45,
        })

    def test_unknown_is_not_fabricated(self):
        row = lookup(self.tables, 101)
        self.assertIs(row["has_gift_reference"], False)
        self.assertTrue(all(value is None for key, value in row.items()
                            if key not in ("id", "has_gift_reference")))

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


import unittest
import gzip
import json
from unittest.mock import patch
import query_original_equipment as q


def fixture():
    return {
        "equipment-meta.json.gz": {"1": [6, 85, 45]},
        "equipment-kinds.json.gz": {"1": "[weapon]", "2": "[coat]"},
        "wear-sale.json.gz": {"1": [11, 1]},
        "equipment-repair.json": {"1": [129600, 90, 45]},
        "equipment-price.json.gz": {"1": 12, "3": 7},
        "gift-resources.json.gz": frozenset({"1", "4"}),
    }


class ReferenceQueryTests(unittest.TestCase):
    def test_overlapping_tables_count_unique_ids(self):
        result = q.coverage(fixture())
        self.assertEqual(result["distinct_reference_ids"], 4)
        self.assertEqual(sum(result["table_entries"].values()), 9)
        self.assertFalse(result["complete_stackable_catalog"])
        self.assertFalse(result["item_names_available"])

    def test_distinct_price_and_existence_only_fields(self):
        rows = fixture()
        r = q.lookup(rows, 1)
        self.assertEqual((r["equipment_price"], r["sell_price"], r["repair_price"]),
                         (12, 1, 129600))
        self.assertIs(r["has_gift_reference"], True)
        self.assertIs(q.lookup(rows, 2)["has_gift_reference"], False)
        missing = q.lookup(rows, 4)
        self.assertIs(missing["has_gift_reference"], True)
        self.assertIsNone(missing["minimum_level"])
        self.assertIsNone(missing["equipment_price"])
        self.assertIsNone(q.lookup(rows, 3)["kind"])
        self.assertIsNone(q.lookup(rows, 999)["equipment_price"])

    def test_pinned_blob_and_gift_definitions_are_not_retained(self):
        name = "gift-resources.json.gz"
        raw = gzip.compress(json.dumps({"77": "synthetic definition not returned"}).encode())
        with patch.object(q, "TABLES", {name: q.git_blob_sha(raw)}), \
                patch.object(q.Path, "read_bytes", return_value=raw):
            self.assertEqual(q.read_catalog("."), {name: frozenset({"77"})})
        with patch.object(q, "TABLES", {name: "0" * 40}), \
                patch.object(q.Path, "read_bytes", return_value=raw):
            with self.assertRaisesRegex(ValueError, "pinned source blob mismatch"):
                q.read_catalog(".")

    def test_unknown_and_malformed_values_remain_distinct(self):
        r = q.lookup(fixture(), 999)
        self.assertIsNone(r["kind"])
        self.assertFalse(r["has_gift_reference"])
        for i in (-1, 0, True, 2**32):
            with self.assertRaises(ValueError):
                q.lookup(fixture(), i)
        rows = fixture()
        rows["equipment-price.json.gz"]["1"] = True
        with self.assertRaises(ValueError):
            q.lookup(rows, 1)
        rows = fixture()
        rows["gift-resources.json.gz"] = frozenset({"01"})
        with self.assertRaises(ValueError):
            q.coverage(rows)



if __name__ == "__main__":
    unittest.main()

