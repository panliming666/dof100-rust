"""Synthetic metadata only; no network, actual runners, or repository logs."""

import copy
import json
import pathlib
import subprocess
import sys
import unittest

from verify_final_evidence import (
    CORE,
    CORE_JOBS,
    INTEGRATION,
    INTEGRATION_JOBS,
    SOURCE_SHA,
    EvidenceError,
    check,
)

SHA = "1" * 40
TREE = "2" * 40
BRANCH = "integration/prd-final-synthetic"
CASES = ["synthetic-a", "synthetic-b"]


def run(workflow, run_id, jobs):
    return {
        "workflow": workflow,
        "run_id": run_id,
        "run_attempt": 1,
        "rust_sha": SHA,
        "rust_tree": TREE,
        "branch": BRANCH,
        "event": "push",
        "status": "completed",
        "conclusion": "success",
        "jobs": [
            {
                "name": name,
                "job_id": run_id * 100 + index,
                "run_attempt": 1,
                "status": "completed",
                "conclusion": "success",
            }
            for index, name in enumerate(sorted(jobs), 1)
        ],
    }


def host(case_id, job):
    return {
        "case_id": case_id,
        "workflow": ".github/workflows/synthetic-host.yml",
        "run_id": 3,
        "job_id": job,
        "run_attempt": 1,
        "rust_sha": SHA,
        "rust_tree": TREE,
        "branch": BRANCH,
        "source_sha": SOURCE_SHA,
        "event": "push",
        "status": "completed",
        "conclusion": "success",
        "source_executed": True,
        "mysql_executed": True,
        "tcp_executed": True,
        "persisted_state_verified": True,
    }


def evidence():
    return {
        "rust_sha": SHA,
        "rust_tree": TREE,
        "source_sha": SOURCE_SHA,
        "branch": BRANCH,
        "core": run(CORE, 1, CORE_JOBS),
        "integration": run(INTEGRATION, 2, INTEGRATION_JOBS),
        "host_cases": [host(CASES[0], 301), host(CASES[1], 302)],
    }


class EvidenceTest(unittest.TestCase):
    def test_complete_synthetic_shape_is_only_consistent(self):
        self.assertIsNone(check(evidence(), SHA, TREE, CASES))

    def test_cannot_infer_full_matrix_from_submitted_evidence(self):
        for required in ([], ["synthetic-a"], ["synthetic-a", "synthetic-a"]):
            with self.subTest(required=required), self.assertRaises(EvidenceError):
                check(evidence(), SHA, TREE, required)
        bad = evidence()
        bad["host_cases"] = []
        with self.assertRaises(EvidenceError):
            check(bad, SHA, TREE, CASES)
        bad = evidence()
        bad["host_cases"][1] = copy.deepcopy(bad["host_cases"][0])
        with self.assertRaises(EvidenceError):
            check(bad, SHA, TREE, CASES)

    def test_revision_branch_source_must_match(self):
        for section, key, replacement in (
            ("root", "rust_sha", "3" * 40),
            ("root", "branch", "dev"),
            ("root", "source_sha", "4" * 40),
            ("core", "rust_tree", "3" * 40),
            ("integration", "rust_sha", "3" * 40),
            ("host", "source_sha", "4" * 40),
            ("host", "branch", "integration/prd-final-other"),
        ):
            bad = evidence()
            target = bad if section == "root" else bad["host_cases"][0] if section == "host" else bad[section]
            target[key] = replacement
            with self.subTest(section=section, key=key), self.assertRaises(EvidenceError):
                check(bad, SHA, TREE, CASES)

    def test_unexecuted_failed_skipped_or_incomplete_jobs_reject(self):
        for section in ("core", "integration"):
            for outcome in ("skipped", "failure", "cancelled"):
                bad = evidence()
                bad[section]["jobs"][0]["conclusion"] = outcome
                with self.assertRaises(EvidenceError):
                    check(bad, SHA, TREE, CASES)
            bad = evidence()
            bad[section]["jobs"].pop()
            with self.assertRaises(EvidenceError):
                check(bad, SHA, TREE, CASES)
        for flag in ("source_executed", "mysql_executed", "tcp_executed", "persisted_state_verified"):
            bad = evidence()
            bad["host_cases"][0][flag] = False
            with self.assertRaises(EvidenceError):
                check(bad, SHA, TREE, CASES)

    def test_core_or_manual_dispatch_not_substitute_for_host_run(self):
        for key, value in (
            ("workflow", CORE),
            ("run_id", 1),
            ("event", "workflow_dispatch"),
            ("status", "queued"),
            ("conclusion", "skipped"),
        ):
            bad = evidence()
            bad["host_cases"][0][key] = value
            with self.assertRaises(EvidenceError):
                check(bad, SHA, TREE, CASES)

    def test_cli_fixed_output_does_not_echo_unrecognized_values(self):
        executable = pathlib.Path(__file__).with_name("verify_final_evidence.py")
        argv = [sys.executable, str(executable), "--expected-rust-sha", SHA,
                "--expected-rust-tree", TREE, "--required-case", CASES[0],
                "--required-case", CASES[1]]
        result = subprocess.run(argv, input=json.dumps(evidence()).encode(), capture_output=True, check=False)
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout, b"FINAL_EVIDENCE_METADATA_CONSISTENT_ONLY\n")
        bad = evidence()
        bad["synthetic-unrecognized"] = "synthetic-sentinel"
        result = subprocess.run(argv, input=json.dumps(bad).encode(), capture_output=True, check=False)
        self.assertEqual(result.returncode, 1)
        self.assertEqual(result.stderr, b"FINAL_EVIDENCE_REJECTED E_INPUT\n")
        self.assertEqual(result.stdout, b"")
        result = subprocess.run(argv, input=b'{"x":1,"x":2}', capture_output=True, check=False)
        self.assertEqual(result.returncode, 1)
        self.assertEqual(result.stderr, b"FINAL_EVIDENCE_REJECTED E_INPUT\n")


if __name__ == "__main__":
    unittest.main()
