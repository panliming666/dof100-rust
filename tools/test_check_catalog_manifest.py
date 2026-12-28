"""Synthetic static-catalog manifest checker end-to-end CLI tests."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).with_name("check-catalog-manifest.py")
PIN = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
NAMES = {
    "tp_catalog": ("tp-costs.json", "commit", {"source": "synthetic", "source_sha256": "0" * 64}),
    "challenge_catalog": ("challenge-rules.json", "commit", {"source": "synthetic"}),
    "numeric_catalog": ("arad-catalog.json", "commit", {"workflow_run": 0}),
    "quest_catalog": ("quest-catalog.json", "commit", {"workflow_run": 0}),
    "quest_progress_catalog": ("quest-progress.json", "commit", {"source": "synthetic", "source_actions": []}),
    "journey_catalog": ("journey-catalog.json", "source_commit",
                        {"artifact_sha256": "0" * 64, "workflow_run": 0, "artifact_id": 0}),
    "craft_display": ("craft-display-catalog.json", "commit",
                      {"fusion_groups": 0, "source": "synthetic", "conditional_cards": 0, "workflow_run": 0}),
    "medal_rune_catalog": ("medal-rune-catalog.json", "commit", {"workflow_run": 0, "source": "synthetic"}),
}


class CheckManifestTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.manifest = self.root / "manifest.json"
        self.reset()

    def reset(self):
        self.doc = {"repository": "panliming666/dof100", "branch": "dev", "commit": PIN,
                    "assets": [{"file": "../not-a-scoped-resource"}]}
        for key, (name, version, extra) in NAMES.items():
            payload = ("synthetic-opaque-file:" + key).encode()
            (self.root / name).write_bytes(payload)
            self.doc[key] = {"file": name, version: PIN,
                             "sha256": hashlib.sha256(payload).hexdigest(), **extra}
        self.save()

    def save(self):
        self.manifest.write_text(json.dumps(self.doc))

    def run_cli(self, path=None):
        return subprocess.run([sys.executable, str(SCRIPT), str(self.root if path is None else path)],
                              capture_output=True, text=True, timeout=5)

    def reject(self, reason=None, path=None):
        result = self.run_cli(path)
        self.assertEqual(result.returncode, 1)
        self.assertEqual(result.stdout, "")
        self.assertTrue(result.stderr.startswith("check-catalog-manifest: "))
        if reason is not None:
            self.assertEqual(result.stderr.strip(), "check-catalog-manifest: " + reason)
        self.assertNotIn(str(self.root), result.stderr)
        self.assertNotIn("synthetic-opaque-file", result.stderr)
        self.assertNotIn("Traceback", result.stderr)

    def test_matched_all_eight_read_only(self):
        before = {entry.name: (entry.read_bytes(), entry.stat().st_mtime_ns)
                  for entry in self.root.iterdir()}
        result = self.run_cli()
        self.assertEqual(result.returncode, 0)
        value = json.loads(result.stdout)
        self.assertEqual(value, {
            "sourceCommit": PIN, "checkedOrdinaryCatalogs": sorted(NAMES),
            "matchingCatalogs": sorted(NAMES), "mismatchedCatalogs": [], "checkedCount": 8,
            "allScopedDigestsMatch": True, "completeManifestVerified": False,
            "integrityAuthenticated": False,
        })
        self.assertEqual(result.stderr, "")
        self.assertNotIn("synthetic-opaque-file", result.stdout)
        self.assertNotIn(str(self.root), result.stdout)
        self.assertEqual(before, {entry.name: (entry.read_bytes(), entry.stat().st_mtime_ns)
                                  for entry in self.root.iterdir()})

    def test_mismatch_fixed_categorical_report_nonzero(self):
        for name in ("craft-display-catalog.json", "medal-rune-catalog.json"):
            (self.root / name).write_bytes(b"synthetic-different")
        result = self.run_cli()
        self.assertEqual(result.returncode, 1)
        self.assertEqual(result.stderr, "")
        value = json.loads(result.stdout)
        self.assertFalse(value["allScopedDigestsMatch"])
        self.assertEqual(value["mismatchedCatalogs"], ["craft_display", "medal_rune_catalog"])
        self.assertEqual(len(value["matchingCatalogs"]), 6)
        self.assertFalse(value["completeManifestVerified"])
        self.assertNotIn("synthetic-different", result.stdout)

    def test_source_version_and_repository_mismatch(self):
        for field in ("commit", "branch", "repository"):
            with self.subTest(field=field):
                self.reset()
                self.doc[field] = "wrong"
                self.save()
                self.reject("unsupported-source")
        self.reset()
        self.doc["journey_catalog"]["source_commit"] = "0" * 40
        self.save()
        self.reject("unsupported-source")

    def test_unknown_duplicate_and_malformed_metadata(self):
        for mode in ("extra-root", "missing-root", "extra-record", "invalid-hash", "wrong-path", "duplicate-path"):
            with self.subTest(mode=mode):
                self.reset()
                if mode == "extra-root":
                    self.doc["unknown"] = {}
                elif mode == "missing-root":
                    del self.doc["tp_catalog"]
                elif mode == "extra-record":
                    self.doc["tp_catalog"]["unknown"] = True
                elif mode == "invalid-hash":
                    self.doc["tp_catalog"]["sha256"] = "not-a-digest"
                elif mode == "wrong-path":
                    self.doc["tp_catalog"]["file"] = "../outside.json"
                else:
                    self.doc["tp_catalog"]["file"] = "quest-catalog.json"
                self.save()
                self.reject("invalid-manifest")
        self.manifest.write_text('{"commit":"a","commit":"b"}')
        self.reject("invalid-manifest")
        self.manifest.write_bytes(b"\xff\xfe")
        self.reject()

    def test_missing_file_and_limits(self):
        (self.root / "tp-costs.json").unlink()
        self.reject()
        self.reset()
        with (self.root / "tp-costs.json").open("wb") as content:
            content.truncate(33 * 1024 * 1024)
        self.reject("size-limit")
        self.reset()
        with self.manifest.open("wb") as content:
            content.truncate(1024 * 1024 + 1)
        self.reject("size-limit")

    def test_symlink_and_nonregular(self):
        self.manifest.unlink()
        self.manifest.symlink_to(self.root / "quest-catalog.json")
        self.reject("invalid-file")
        self.manifest.unlink()
        self.save()
        selected = self.root / "tp-costs.json"
        selected.unlink()
        selected.symlink_to(self.root / "quest-catalog.json")
        self.reject("invalid-file")
        selected.unlink()
        os.mkfifo(selected)
        self.reject("invalid-file")
        alias = self.root / "alias"
        alias.symlink_to(self.root, target_is_directory=True)
        self.reject(path=alias)
        self.reject("invalid-local-path", str(self.root / ".." / self.root.name))
        self.reject("invalid-local-path", "https://example.invalid/manifest")

if __name__ == "__main__":
    unittest.main()
