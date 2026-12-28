#!/usr/bin/env python3
"""Offline structural checks for the scoped, no-client-run acceptance ledger."""
import json
import os
import re
import stat
import sys

SOURCE = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
REPOSITORY = "panliming666/dof100-rust"
CARDS = frozenset(("F-152", "F-157", "F-160", "F-163", "F-174", "F-175", "F-176",
                   "F-177", "F-179", "F-180", "F-181", "F-182", "F-183"))
CHECKS = frozenset(("button", "list", "appearance", "prompt", "settlement", "reconnect"))
SHA = re.compile(r"[0-9a-f]{40}", re.ASCII)
SIZE_LIMIT = 512 * 1024
MAX_RECEIPTS = 100


class Rejected(Exception):
    pass


def require(condition, reason="invalid-ledger"):
    if not condition:
        raise Rejected(reason)


def fields(record, expected):
    require(isinstance(record, dict) and set(record) == set(expected))


def no_duplicate_keys(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result)
        result[key] = value
    return result


def invalid_constant(_):
    raise Rejected("invalid-ledger")


def positive_id(value):
    return type(value) is int and 0 < value < 1 << 63


def sha(value):
    return isinstance(value, str) and SHA.fullmatch(value) and value != "0" * 40


def scope_text(value):
    return (isinstance(value, str) and 0 < len(value) <= 500 and value == value.strip()
            and all(ord(ch) >= 32 and ord(ch) != 127 for ch in value))


def validate(raw):
    record = json.loads(raw.decode("utf-8", errors="strict"),
                        object_pairs_hook=no_duplicate_keys, parse_constant=invalid_constant)
    fields(record, {"schemaVersion", "repository", "sourceCommit", "devSnapshot", "provenance",
                    "scope", "receipts", "cards"})
    require(type(record["schemaVersion"]) is int and record["schemaVersion"] == 1
            and record["repository"] == REPOSITORY and record["sourceCommit"] == SOURCE
            and record["provenance"] == "merged-pr-and-actions-metadata"
            and record["scope"] == "quest-and-adventure-narrow-paths"
            and sha(record["devSnapshot"]), "unsupported-ledger")
    receipts = record["receipts"]
    require(isinstance(receipts, list) and 0 < len(receipts) <= MAX_RECEIPTS)
    indexed = {}
    runs = set()
    heads = set()
    for receipt in receipts:
        fields(receipt, {"pr", "run", "headCommit", "base", "merged", "workflowConclusion", "kind", "visualProof"})
        pr, run, head = receipt["pr"], receipt["run"], receipt["headCommit"]
        require(positive_id(pr) and positive_id(run) and sha(head)
                and pr not in indexed and run not in runs and head not in heads)
        require(receipt["base"] == "dev" and receipt["merged"] is True
                and receipt["workflowConclusion"] == "success"
                and receipt["kind"] == "source-and-isolated-host", "invalid-interface-evidence")
        require(receipt["visualProof"] is False, "visual-not-run-only")
        indexed[pr] = receipt
        runs.add(run)
        heads.add(head)

    cards = record["cards"]
    require(isinstance(cards, list) and len(cards) == len(CARDS))
    seen = set()
    referenced = set()
    for card in cards:
        fields(card, {"card", "interface", "visual"})
        key = card["card"]
        require(isinstance(key, str) and key in CARDS and key not in seen)
        seen.add(key)
        interface = card["interface"]
        fields(interface, {"status", "receiptPrs", "verifiedScope", "remaining"})
        require(interface["status"] == "verified-narrow", "invalid-interface-evidence")
        require(scope_text(interface["verifiedScope"]) and scope_text(interface["remaining"]))
        refs = interface["receiptPrs"]
        require(isinstance(refs, list) and 0 < len(refs) <= len(indexed)
                and all(positive_id(pr) and pr in indexed for pr in refs)
                and len(set(refs)) == len(refs), "missing-or-duplicate-evidence")
        referenced.update(refs)
        visual = card["visual"]
        fields(visual, {"status", "clientVersion", "plannedChecks", "reason"})
        require(visual["status"] == "not-run" and visual["clientVersion"] is None
                and visual["reason"] == "requires-authorized-client-version-and-session",
                "visual-not-run-only")
        planned = visual["plannedChecks"]
        require(isinstance(planned, list) and 0 < len(planned) <= len(CHECKS)
                and all(isinstance(item, str) and item in CHECKS for item in planned)
                and len(set(planned)) == len(planned))
    require(seen == CARDS and referenced == set(indexed), "missing-or-duplicate-evidence")
    return {
        "structureValid": True,
        "scopedCards": len(seen),
        "uniqueInterfaceReceipts": len(indexed),
        "interfaceNarrowCards": len(seen),
        "visualNotRunCards": len(seen),
        "visualPassedCards": 0,
        "completeO031": False,
        "githubMetadataReverifiedByThisTool": False,
    }


def read_explicit_regular(path):
    require(os.name == "posix" and hasattr(os, "O_NOFOLLOW") and os.open in os.supports_dir_fd,
            "unsupported-platform")
    require(isinstance(path, str) and bool(path) and "://" not in path and "\x00" not in path
            and not path.startswith("//"), "invalid-local-path")
    parts = path.split("/")
    absolute = parts[0] == ""
    if absolute:
        parts.pop(0)
    require(bool(parts) and all(part not in ("", "..") for part in parts)
            and parts[-1] != ".", "invalid-local-path")
    flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW
    directory = os.open("/" if absolute else ".", flags)
    try:
        for part in parts[:-1]:
            following = os.open(part, flags, dir_fd=directory)
            os.close(directory)
            directory = following
        require(stat.S_ISREG(os.stat(parts[-1], dir_fd=directory, follow_symlinks=False).st_mode),
                "invalid-local-file")
        selected = os.open(parts[-1], os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=directory)
        try:
            before = os.fstat(selected)
            require(stat.S_ISREG(before.st_mode) and 0 < before.st_size <= SIZE_LIMIT, "invalid-local-file")
            with os.fdopen(selected, "rb", closefd=False) as content:
                raw = content.read(SIZE_LIMIT + 1)
            after = os.fstat(selected)
            current = os.stat(parts[-1], dir_fd=directory, follow_symlinks=False)
            stamp = lambda st: (st.st_dev, st.st_ino, st.st_size, st.st_mtime_ns, st.st_ctime_ns)
            require(len(raw) == before.st_size and stamp(before) == stamp(after) == stamp(current),
                    "changed-during-read")
            return raw
        finally:
            os.close(selected)
    finally:
        os.close(directory)


def main(argv):
    if len(argv) != 1:
        print("usage: check-ui-acceptance-ledger <explicit-local-json>", file=sys.stderr)
        return 2
    try:
        result = validate(read_explicit_regular(argv[0]))
    except Rejected as exc:
        print("check-ui-acceptance-ledger: " + str(exc), file=sys.stderr)
        return 1
    except Exception:
        print("check-ui-acceptance-ledger: unreadable-or-invalid", file=sys.stderr)
        return 1
    print(json.dumps(result, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
