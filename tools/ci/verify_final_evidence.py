#!/usr/bin/env python3
"""Offline consistency check only; this is not a GitHub attestation verifier."""

import argparse
import json
import re
import sys

SOURCE_SHA = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
CORE = ".github/workflows/rust-core.yml"
INTEGRATION = ".github/workflows/rust-integration.yml"
CORE_JOBS = frozenset(
    (
        "Latest stable - format, full core tests, strict Clippy",
        "Rust 1.85.0 - format and full core tests",
    )
)
INTEGRATION_JOBS = frozenset(
    ("core (ubuntu-24.04)", "core (windows-2025)")
    + tuple(f"mysql ({case})" for case in ("room", "disassembly", "first-combat", "seria", "combat", "clear"))
)
MAX_BYTES = 1_048_576
SHA = re.compile(r"[0-9a-f]{40}\Z")
CASE = re.compile(r"[A-Za-z0-9][A-Za-z0-9._:-]{0,127}\Z")
BRANCH = re.compile(r"integration/prd-final-[A-Za-z0-9._-]+\Z")
WORKFLOW = re.compile(r"\.github/workflows/[A-Za-z0-9._-]+\.ya?ml\Z")


class EvidenceError(ValueError):
    """Only fixed categories; never include supplied metadata values."""


def require(condition, code):
    if not condition:
        raise EvidenceError(code)


def exact(obj, keys, code):
    require(type(obj) is dict and set(obj) == set(keys.split()), code)


def positive(value):
    return type(value) is int and value > 0


def match_revision(item, expected, branch):
    require(
        item["rust_sha"] == expected[0]
        and item["rust_tree"] == expected[1]
        and item["branch"] == branch,
        "E_REVISION",
    )


def check_run(run, workflow, jobs, expected, branch):
    exact(
        run,
        "workflow run_id run_attempt rust_sha rust_tree branch event status conclusion jobs",
        "E_RUN",
    )
    match_revision(run, expected, branch)
    require(
        run["workflow"] == workflow
        and positive(run["run_id"])
        and positive(run["run_attempt"])
        and run["event"] == "push"
        and run["status"] == "completed"
        and run["conclusion"] == "success",
        "E_RUN",
    )
    require(type(run["jobs"]) is list, "E_JOBS")
    seen = set()
    job_ids = set()
    for job in run["jobs"]:
        exact(job, "name job_id run_attempt status conclusion", "E_JOBS")
        require(
            type(job["name"]) is str
            and job["name"] in jobs
            and job["name"] not in seen
            and positive(job["job_id"])
            and job["job_id"] not in job_ids
            and job["run_attempt"] == run["run_attempt"]
            and type(job["run_attempt"]) is int
            and job["status"] == "completed"
            and job["conclusion"] == "success",
            "E_JOBS",
        )
        seen.add(job["name"])
        job_ids.add(job["job_id"])
    require(seen == jobs, "E_JOBS")


def check_host_cases(cases, required, expected, branch, core_ids):
    require(type(cases) is list, "E_CASES")
    seen = set()
    for case in cases:
        exact(
            case,
            "case_id workflow run_id job_id run_attempt rust_sha rust_tree branch source_sha "
            "event status conclusion source_executed mysql_executed tcp_executed persisted_state_verified",
            "E_HOST",
        )
        match_revision(case, expected, branch)
        require(
            type(case["case_id"]) is str
            and case["case_id"] in required
            and case["case_id"] not in seen,
            "E_CASES",
        )
        require(
            type(case["workflow"]) is str
            and WORKFLOW.fullmatch(case["workflow"]) is not None
            and case["workflow"] not in (CORE, INTEGRATION)
            and positive(case["run_id"])
            and case["run_id"] not in core_ids
            and positive(case["job_id"])
            and positive(case["run_attempt"])
            and case["source_sha"] == SOURCE_SHA
            and case["event"] == "push"
            and case["status"] == "completed"
            and case["conclusion"] == "success"
            and case["source_executed"] is True
            and case["mysql_executed"] is True
            and case["tcp_executed"] is True
            and case["persisted_state_verified"] is True,
            "E_HOST",
        )
        seen.add(case["case_id"])
    require(seen == required, "E_CASES")


def check(evidence, expected_sha, expected_tree, required_cases):
    require(
        type(expected_sha) is str
        and SHA.fullmatch(expected_sha) is not None
        and type(expected_tree) is str
        and SHA.fullmatch(expected_tree) is not None
        and type(required_cases) is list
        and bool(required_cases)
        and all(type(case) is str and CASE.fullmatch(case) is not None for case in required_cases)
        and len(set(required_cases)) == len(required_cases),
        "E_EXPECTATION",
    )
    required = frozenset(required_cases)
    exact(evidence, "rust_sha rust_tree source_sha branch core integration host_cases", "E_INPUT")
    branch = evidence["branch"]
    require(type(branch) is str and BRANCH.fullmatch(branch) is not None, "E_BRANCH")
    expected = (expected_sha, expected_tree)
    match_revision(evidence, expected, branch)
    require(evidence["source_sha"] == SOURCE_SHA, "E_SOURCE")
    check_run(evidence["core"], CORE, CORE_JOBS, expected, branch)
    check_run(evidence["integration"], INTEGRATION, INTEGRATION_JOBS, expected, branch)
    core_ids = {evidence["core"]["run_id"], evidence["integration"]["run_id"]}
    require(len(core_ids) == 2, "E_RUN")
    check_host_cases(evidence["host_cases"], required, expected, branch, core_ids)


def reject_duplicate_keys(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, "E_INPUT")
        result[key] = value
    return result


class Parser(argparse.ArgumentParser):
    def error(self, message):
        raise EvidenceError("E_EXPECTATION")


def main():
    parser = Parser(description=__doc__)
    parser.add_argument("--expected-rust-sha", required=True)
    parser.add_argument("--expected-rust-tree", required=True)
    parser.add_argument("--required-case", action="append", default=[])
    try:
        args = parser.parse_args()
        raw = sys.stdin.buffer.read(MAX_BYTES + 1)
        require(len(raw) <= MAX_BYTES, "E_INPUT")
        evidence = json.loads(raw, object_pairs_hook=reject_duplicate_keys)
        check(evidence, args.expected_rust_sha, args.expected_rust_tree, args.required_case)
    except EvidenceError as error:
        print(f"FINAL_EVIDENCE_REJECTED {error}", file=sys.stderr)
        return 1
    except (ValueError, UnicodeError, RecursionError, OSError):
        print("FINAL_EVIDENCE_REJECTED E_INPUT", file=sys.stderr)
        return 1
    print("FINAL_EVIDENCE_METADATA_CONSISTENT_ONLY")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
