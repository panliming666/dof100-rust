"""Synthetic offline acceptance ledger structure tests; never launches a client."""
import copy
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).with_name("check-ui-acceptance-ledger.py")
PIN = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
CARDS = ("F-152", "F-157", "F-160", "F-163", "F-174", "F-175", "F-176",
         "F-177", "F-179", "F-180", "F-181", "F-182", "F-183")
MARKER = "synthetic-untrusted-record"


def receipt(pr=1, run=100, head="1" * 40):
    return {"pr": pr, "run": run, "headCommit": head, "base": "dev", "merged": True,
            "workflowConclusion": "success", "kind": "source-and-isolated-host", "visualProof": False}


def fixture():
    return {
        "schemaVersion": 1, "repository": "panliming666/dof100-rust", "sourceCommit": PIN,
        "devSnapshot": "2" * 40, "provenance": "merged-pr-and-actions-metadata",
        "scope": "quest-and-adventure-narrow-paths", "receipts": [receipt()],
        "cards": [{"card": card, "interface": {"status": "verified-narrow", "receiptPrs": [1],
                    "verifiedScope": MARKER, "remaining": "synthetic pending condition"},
                   "visual": {"status": "not-run", "clientVersion": None,
                              "plannedChecks": ["button", "reconnect"],
                              "reason": "requires-authorized-client-version-and-session"}}
                  for card in CARDS],
    }


class UiAcceptanceLedgerTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.path = self.root / "ledger.json"
        self.record = fixture()
        self.save()

    def save(self):
        self.path.write_text(json.dumps(self.record))

    def cli(self, path=None):
        return subprocess.run([sys.executable, str(SCRIPT), str(self.path if path is None else path)],
                              capture_output=True, text=True, timeout=5)

    def rejected(self, reason=None, path=None):
        run = self.cli(path)
        self.assertEqual(run.returncode, 1)
        self.assertEqual(run.stdout, "")
        self.assertTrue(run.stderr.startswith("check-ui-acceptance-ledger: "))
        self.assertNotIn(str(self.root), run.stderr)
        self.assertNotIn(MARKER, run.stderr)
        self.assertNotIn("Traceback", run.stderr)
        if reason is not None:
            self.assertEqual(run.stderr.strip(), f"check-ui-acceptance-ledger: {reason}")

    def test_scoped_interfaces_are_not_visual_acceptance(self):
        before = self.path.read_bytes(), self.path.stat().st_mtime_ns
        result = self.cli()
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stderr, "")
        self.assertNotIn(MARKER, result.stdout)
        self.assertEqual(json.loads(result.stdout), {
            "structureValid": True, "scopedCards": 13, "uniqueInterfaceReceipts": 1,
            "interfaceNarrowCards": 13, "visualNotRunCards": 13, "visualPassedCards": 0,
            "completeO031": False, "githubMetadataReverifiedByThisTool": False,
        })
        self.assertEqual(before, (self.path.read_bytes(), self.path.stat().st_mtime_ns))
        self.assertEqual(list(self.root.iterdir()), [self.path])

    def test_visual_claims_rejected(self):
        for field, value in (("status", "pass"), ("status", "verified"), ("clientVersion", "synthetic"),
                             ("reason", "none")):
            with self.subTest(field=field, value=value):
                self.record = fixture()
                self.record["cards"][0]["visual"][field] = value
                self.save()
                self.rejected("visual-not-run-only")
        self.record = fixture()
        self.record["receipts"][0]["visualProof"] = True
        self.save()
        self.rejected("visual-not-run-only")

    def test_interface_claims_require_explicit_narrow_success_metadata(self):
        for field, value in (("merged", False), ("base", "wrong"), ("workflowConclusion", "failure"),
                             ("kind", "component-only")):
            with self.subTest(field=field):
                self.record = fixture()
                self.record["receipts"][0][field] = value
                self.save()
                self.rejected("invalid-interface-evidence")
        self.record = fixture()
        self.record["cards"][0]["interface"]["status"] = "complete"
        self.save()
        self.rejected("invalid-interface-evidence")

    def test_duplicate_and_mismatched_receipts(self):
        for extra in (receipt(), receipt(pr=2, run=100, head="3" * 40),
                      receipt(pr=2, run=101, head="1" * 40), receipt(pr=2, run=True, head="3" * 40)):
            with self.subTest():
                self.record = fixture()
                self.record["receipts"].append(extra)
                self.save()
                self.rejected()
        self.record = fixture()
        self.record["receipts"].append(receipt(pr=2, run=101, head="3" * 40))
        self.save()
        self.rejected("missing-or-duplicate-evidence")
        for refs in ([], [2], [1, 1], [True]):
            with self.subTest():
                self.record = fixture()
                self.record["cards"][0]["interface"]["receiptPrs"] = refs
                self.save()
                self.rejected("missing-or-duplicate-evidence")

    def test_duplicate_unknown_card_and_visual_checks(self):
        for mode in ("duplicate-card", "unknown-card", "missing-card", "unknown-check", "duplicate-check"):
            with self.subTest(mode=mode):
                self.record = fixture()
                if mode == "duplicate-card":
                    self.record["cards"][0] = copy.deepcopy(self.record["cards"][1])
                elif mode == "unknown-card":
                    self.record["cards"][0]["card"] = "F-999"
                elif mode == "missing-card":
                    self.record["cards"].pop()
                elif mode == "unknown-check":
                    self.record["cards"][0]["visual"]["plannedChecks"] = ["unknown"]
                else:
                    self.record["cards"][0]["visual"]["plannedChecks"] = ["button", "button"]
                self.save()
                self.rejected()

    def test_unknown_metadata_not_echoed_and_wrong_versions(self):
        self.record["receipts"][0]["rawLog"] = MARKER
        self.save()
        self.rejected()
        for field, value in (("schemaVersion", True), ("schemaVersion", 2), ("sourceCommit", "9" * 40),
                             ("repository", "wrong"), ("devSnapshot", "not-a-sha")):
            with self.subTest(field=field):
                self.record = fixture()
                self.record[field] = value
                self.save()
                self.rejected("unsupported-ledger")
        self.path.write_text('{"schemaVersion":1,"schemaVersion":1}')
        self.rejected()
        self.path.write_bytes(b"\xff\xfe")
        self.rejected()

    def test_explicit_local_regular_file_only(self):
        link = self.root / "link.json"
        link.symlink_to(self.path)
        self.rejected("invalid-local-file", link)
        alias = self.root / "alias"
        alias.symlink_to(self.root, target_is_directory=True)
        self.rejected(path=alias / self.path.name)
        self.rejected("invalid-local-path", "https://example.invalid/ledger.json")
        self.rejected("invalid-local-path", str(self.root / ".." / self.root.name / self.path.name))
        fifo = self.root / "fifo"
        os.mkfifo(fifo)
        self.rejected("invalid-local-file", fifo)
        with self.path.open("wb") as content:
            content.truncate(512 * 1024 + 1)
        self.rejected("invalid-local-file")

if __name__ == "__main__":
    unittest.main()
