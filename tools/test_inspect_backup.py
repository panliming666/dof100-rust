"""Focused offline CLI regression against synthetic source-format archives."""
import copy
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import warnings
import zipfile

SCRIPT = Path(__file__).with_name("inspect-backup.py")
MAIN = "mysql/native100.json"
PROFILE = "state/solo-profile.dat"
MARKER = "PRIVATE-SYNTHETIC-NAME"

def fixture():
    return {
        "Format": 1, "Schema": 1, "CreatedUtc": "2026-12-27T12:34:56.1234567+00:00",
        "Revision": 9, "Globals": json.dumps({"NextCharId": 2}),
        "Accounts": [{"Id": "synthetic", "Ordinal": 0,
                      "Json": json.dumps({"Id": "synthetic", "Created": 0, "PasswordHash": None})}],
        "Characters": [{"Id": 1, "AccountId": "synthetic", "Ordinal": 0, "Slot": 0,
                        "Name": MARKER, "Json": json.dumps({
                            "Id": 1, "AccountId": "synthetic", "Slot": 0, "Name": MARKER,
                            "Level": 1, "Job": 0, "StateJson": "{}",
                        })}],
        "Documents": [{"Key": "test.fixture", "Revision": 1, "Json": json.dumps({"private": MARKER})}],
    }


class InspectBackupTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.path = self.root / "synthetic.zip"

    def make(self, image=None, *, profile=None, method=zipfile.ZIP_STORED, extra=None, raw=None):
        if image is None:
            image = fixture()
        with zipfile.ZipFile(self.path, "w", compression=method) as archive:
            archive.writestr(MAIN, raw if raw is not None else json.dumps(image))
            if profile is not None:
                archive.writestr(PROFILE, profile)
            if extra is not None:
                with warnings.catch_warnings():
                    warnings.simplefilter("ignore", UserWarning)
                    archive.writestr(extra, "{}")

    def cli(self, path=None):
        return subprocess.run([sys.executable, str(SCRIPT), str(self.path if path is None else path)],
                              capture_output=True, text=True, timeout=5,
                              env={"PATH": os.environ.get("PATH", "")}, cwd=self.root)

    def rejected(self, reason=None, path=None):
        run = self.cli(path)
        self.assertEqual(run.returncode, 1)
        self.assertEqual(run.stdout, "")
        self.assertTrue(run.stderr.startswith("inspect-backup: "))
        if reason is not None:
            self.assertEqual(run.stderr.strip(), f"inspect-backup: {reason}")
        self.assertNotIn(str(self.root), run.stderr)
        self.assertNotIn(MARKER, run.stderr)
        self.assertNotIn("Traceback", run.stderr)

    def test_normal_source_shape_crc_digest_and_no_write(self):
        for method in (zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED):
            with self.subTest(method=method):
                self.make(method=method, profile=b"opaque-synthetic-profile")
                before = self.path.read_bytes()
                stat_before = self.path.stat()
                run = self.cli()
                self.assertEqual(run.returncode, 0)
                self.assertEqual(run.stderr, "")
                self.assertNotIn(MARKER, run.stdout)
                self.assertNotIn("synthetic", run.stdout)
                self.assertNotIn(str(self.root), run.stdout)
                value = json.loads(run.stdout)
                self.assertEqual(value, {
                    "backend": "mysql", "format": 1, "schema": 1, "revision": 9,
                    "capturedUtc": "2026-12-27T12:34:56.1234567+00:00",
                    "accounts": 1, "characters": 1, "documents": 1,
                    "archiveSha256": hashlib.sha256(before).hexdigest(),
                    "zipCrcChecked": True, "soloProfilePresent": True, "integrityAuthenticated": False,
                })
                self.assertEqual(self.path.read_bytes(), before)
                self.assertEqual(self.path.stat().st_mtime_ns, stat_before.st_mtime_ns)
                self.assertEqual(list(self.root.iterdir()), [self.path])

    def test_empty_backup_no_optional_profile(self):
        image = fixture()
        image.update(Accounts=[], Characters=[], Documents=[], Globals="{}", Revision=0)
        self.make(image)
        run = self.cli()
        self.assertEqual(run.returncode, 0)
        value = json.loads(run.stdout)
        self.assertEqual((value["accounts"], value["characters"], value["documents"]), (0, 0, 0))
        self.assertFalse(value["soloProfilePresent"])

    def test_version_and_invalid_shape(self):
        for key, val, reason in (("Format", 2, "unsupported-version"),
                                 ("Schema", True, "unsupported-version"),
                                 ("Revision", -1, "invalid-format"),
                                 ("Documents", None, "invalid-format"),
                                 ("Globals", '{"Accounts":[]}', "invalid-format"),
                                 ("CreatedUtc", "SECRET-NOT-TIME", "invalid-format")):
            with self.subTest(key=key):
                image = fixture()
                image[key] = val
                self.make(image)
                self.rejected(reason)

    def test_duplicate_and_mismatching_records(self):
        for change in ("accounts", "character", "slot", "next-id", "document", "nested-json", "state"):
            with self.subTest(change=change):
                image = fixture()
                if change == "accounts":
                    image["Accounts"].append(copy.deepcopy(image["Accounts"][0]))
                elif change == "character":
                    image["Characters"][0]["AccountId"] = "not-owner"
                elif change == "slot":
                    row = copy.deepcopy(image["Characters"][0])
                    row.update(Id=2, Ordinal=1)
                    image["Characters"].append(row)
                elif change == "next-id":
                    image["Globals"] = '{"NextCharId":1}'
                elif change == "document":
                    image["Documents"].append(copy.deepcopy(image["Documents"][0]))
                elif change == "nested-json":
                    image["Accounts"][0]["Json"] = '{"Id":"synthetic","Id":"synthetic"}'
                else:
                    row = image["Characters"][0]
                    nested = json.loads(row["Json"])
                    nested["StateJson"] = "{broken"
                    row["Json"] = json.dumps(nested)
                self.make(image)
                self.rejected()

    def test_duplicate_top_level_json_and_invalid_utf8(self):
        self.make(raw='{"Format":1,"Format":1}')
        self.rejected("invalid-format")
        self.make(raw=b"\xff\xfe")
        self.rejected()

    def test_zip_member_whitelist(self):
        for extra in (MAIN, "../escape", "unrecognized.json", "mysql/", "mysql//native100.json"):
            with self.subTest(extra=extra):
                self.make(extra=extra)
                self.rejected("unsupported-member")
                self.assertEqual(list(self.root.iterdir()), [self.path])
        with zipfile.ZipFile(self.path, "w") as archive:
            archive.writestr(PROFILE, b"opaque")
        self.rejected("invalid-format")

    def test_crc_and_truncation(self):
        self.make()
        data = self.path.read_bytes()
        self.path.write_bytes(data.replace(MARKER.encode(), b"X" * len(MARKER), 1))
        self.rejected()
        self.make(profile=b"unique-opaque-profile")
        self.path.write_bytes(self.path.read_bytes().replace(b"unique-opaque-profile", b"changed-profile-bytes"))
        self.rejected()
        self.make()
        self.path.write_bytes(self.path.read_bytes()[:-10])
        self.rejected()

    def test_symlink_member_and_unexpected_compression(self):
        link = zipfile.ZipInfo(PROFILE)
        link.create_system = 3
        link.external_attr = 0o120777 << 16
        self.make(extra=link)
        self.rejected("unsupported-member")
        self.make(method=zipfile.ZIP_BZIP2)
        self.rejected("unsupported-member")

    def test_sizes_and_compression(self):
        self.make(profile=b"x" * (1024 * 1024 + 1))
        self.rejected("size-limit")
        # A real highly compressed synthetic member, not a declared-size-only test.
        image = fixture()
        image["Globals"] = json.dumps({"NextCharId": 2, "padding": "x" * (16 * 1024 * 1024)})
        self.make(image, method=zipfile.ZIP_DEFLATED)
        self.rejected("compression-limit")
        with self.path.open("wb") as f:
            f.truncate(67 * 1024 * 1024)
        self.rejected("size-limit")

    def test_explicit_regular_path_only(self):
        self.make()
        link = self.root / "link.zip"
        link.symlink_to(self.path)
        self.rejected(path=link)
        alias = self.root / "alias"
        alias.symlink_to(self.root, target_is_directory=True)
        self.rejected(path=alias / self.path.name)
        self.rejected(path=self.root)
        fifo = self.root / "fifo"
        os.mkfifo(fifo)
        self.rejected("invalid-local-path", fifo)
        self.rejected("invalid-local-path", str(self.root / ".." / self.root.name / self.path.name))
        self.rejected("invalid-local-path", "https://example.invalid/archive.zip")
        self.assertEqual(self.cli(self.path.name).returncode, 0)

if __name__ == "__main__":
    unittest.main()
