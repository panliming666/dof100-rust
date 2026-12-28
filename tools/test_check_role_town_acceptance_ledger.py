import copy
import json
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "tools/check-role-town-acceptance-ledger.py"
LEDGER = ROOT / "docs/evidence/O031_ROLE_TOWN_LEDGER.json"
CHECKER = runpy.run_path(str(SCRIPT))
validate = CHECKER["validate"]
Rejected = CHECKER["Rejected"]


class RoleLedgerTests(unittest.TestCase):
    def setUp(self):
        self.record = json.loads(LEDGER.read_text(encoding="utf-8"))

    def check(self, record):
        return validate(json.dumps(record, ensure_ascii=False).encode("utf-8"))

    def rejected(self, edit):
        record = copy.deepcopy(self.record)
        edit(record)
        with self.assertRaises(Rejected):
            self.check(record)

    def test_counts_are_unique_and_do_not_claim_visual_or_complete(self):
        result = self.check(self.record)
        self.assertEqual(result["scopedParentCards"], 33)
        self.assertEqual(result["supplementalRecords"], 3)
        self.assertEqual(result["uniqueMergedReceipts"], 25)
        self.assertEqual(result["uniqueIsolatedHostReceipts"], 20)
        self.assertEqual(result["uniqueComponentReceipts"], 5)
        self.assertEqual(result["uniqueHistoricalReceipts"], 11)
        self.assertEqual(result["interfaceNarrowParentCards"], 25)
        self.assertEqual(result["partialViewOnlyParentCards"], 1)
        self.assertEqual(result["componentOrHistoryParentCards"], 2)
        self.assertEqual(result["notOpenParentCards"], 5)
        self.assertEqual(result["visualNotRunParentCards"], 33)
        self.assertEqual(result["visualNotRunSupplementalRecords"], 3)
        self.assertEqual(result["visualPassedCards"], 0)
        self.assertFalse(result["completeO031"])
        self.assertFalse(result["githubMetadataReverifiedByThisTool"])

    def test_rejects_fabricated_graphical_proof(self):
        self.rejected(lambda r: r["cards"][0]["visual"].update(status="pass"))
        self.rejected(lambda r: r["cards"][0]["visual"].update(clientVersion="synthetic"))
        self.rejected(lambda r: r["receipts"][0].update(visualProof=True))
        self.rejected(lambda r: r["supplemental"][0]["visual"].update(status="pass"))
        self.rejected(lambda r: r["historicalReceipts"][0].update(visualProof=True))

    def test_rejects_interface_upgrade_and_wrong_receipt_kind(self):
        self.rejected(lambda r: next(c for c in r["cards"] if c["card"] == "R-186")["interface"].update(status="verified-narrow"))
        self.rejected(lambda r: next(c for c in r["cards"] if c["card"] == "R-033")["interface"].update(status="verified-narrow"))
        self.rejected(lambda r: next(c for c in r["cards"] if c["card"] == "R-025")["interface"].update(status="verified-narrow"))
        self.rejected(lambda r: next(c for c in r["receipts"] if c["pr"] == 94).update(kind="isolated-host"))
        self.rejected(lambda r: r["historicalReceipts"][0].update(workflowConclusion="failure"))

    def test_rejects_missing_duplicate_and_cross_card_evidence(self):
        self.rejected(lambda r: r["cards"].pop())
        self.rejected(lambda r: r["supplemental"].append(copy.deepcopy(r["cards"][0])))
        self.rejected(lambda r: r["cards"][0]["interface"].update(receiptPrs=[21, 21]))
        self.rejected(lambda r: r["cards"][0]["interface"].update(receiptPrs=[13]))
        self.rejected(lambda r: r["receipts"][0].update(run=r["receipts"][1]["run"]))
        self.rejected(lambda r: r["receipts"][0].update(headCommit="1" * 40))
        self.rejected(lambda r: r["historicalReceipts"][0].update(run=r["historicalReceipts"][1]["run"]))

    def test_rejects_unknown_scope_fields_and_client_record(self):
        self.rejected(lambda r: r.update(scope="quest-and-adventure-narrow-paths"))
        self.rejected(lambda r: r.update(privateField="synthetic-marker"))
        self.rejected(lambda r: r["cards"][0]["visual"].update(record="synthetic-marker"))
        self.rejected(lambda r: r["cards"][0]["interface"].update(remaining=""))

    def test_cli_failure_is_fixed_and_does_not_echo_local_content(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "bad.json"
            record = copy.deepcopy(self.record)
            record["privateField"] = "synthetic-marker"
            path.write_text(json.dumps(record), encoding="utf-8")
            result = subprocess.run([sys.executable, str(SCRIPT), str(path)],
                                    capture_output=True, text=True)
            self.assertEqual(result.returncode, 1)
            self.assertEqual(result.stdout, "")
            self.assertEqual(result.stderr, "check-role-town-acceptance-ledger: invalid-ledger\n")
            link = Path(tmp) / "link.json"
            link.symlink_to(path)
            result = subprocess.run([sys.executable, str(SCRIPT), str(link)],
                                    capture_output=True, text=True)
            self.assertEqual(result.returncode, 1)
            self.assertEqual(result.stdout, "")
            self.assertEqual(result.stderr, "check-role-town-acceptance-ledger: invalid-local-file\n")


if __name__ == "__main__":
    unittest.main()
