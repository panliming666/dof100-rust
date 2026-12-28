#!/usr/bin/env python3
"""Read-only checksum verification of eight declared, ordinary static catalogs."""
import contextlib
import hashlib
import hmac
import json
import os
import re
import stat
import sys

PIN = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
REPOSITORY = "panliming666/dof100"
MANIFEST = "manifest.json"
MANIFEST_LIMIT = 1024 * 1024
RESOURCE_LIMIT = 32 * 1024 * 1024
CHUNK = 65536
HEX = re.compile(r"[0-9a-f]{64}", re.ASCII)
# Known entries in the existing manifest; only these eight are inspected.
SCOPE = {
    "tp_catalog": ("tp-costs.json", "commit", {"source", "source_sha256"}),
    "challenge_catalog": ("challenge-rules.json", "commit", {"source"}),
    "numeric_catalog": ("arad-catalog.json", "commit", {"workflow_run"}),
    "quest_catalog": ("quest-catalog.json", "commit", {"workflow_run"}),
    "quest_progress_catalog": ("quest-progress.json", "commit", {"source_actions", "source"}),
    "journey_catalog": ("journey-catalog.json", "source_commit",
                        {"artifact_sha256", "workflow_run", "artifact_id"}),
    "craft_display": ("craft-display-catalog.json", "commit",
                      {"fusion_groups", "source", "conditional_cards", "workflow_run", "repository_sha256"}),
    "medal_rune_catalog": ("medal-rune-catalog.json", "commit", {"workflow_run", "source", "repository_sha256"}),
}
# These are existing manifest metadata keys only. Their contents are not used to open
# any file; in particular packet/capture assets are never part of this checker.
EXPORT_RELATION = {"craft_display", "medal_rune_catalog"}
OTHER_MANIFEST_KEYS = {
    "repository", "source", "branch", "commit", "purpose", "assets", "catalog",
    "avatar_option_repairs", "pet_actor",
    "entry_account_catalogs", "room_combat_catalogs", "town_exit_catalog",
    "combat_switch_catalogs", "town_movement_catalog", "ordinary3_room_catalog",
    "ordinary3_combat_catalog", "selection_sync_catalog", "ordinary3_settlement_catalog",
    "ordinary3_card_claim_catalog",
}


class Rejected(Exception):
    pass


def require(value, reason="invalid-manifest"):
    if not value:
        raise Rejected(reason)


def pairs(data):
    result = {}
    for k, v in data:
        require(k not in result)
        result[k] = v
    return result


def invalid_constant(_):
    raise Rejected("invalid-manifest")


@contextlib.contextmanager
def directory(path):
    require(os.name == "posix" and hasattr(os, "O_NOFOLLOW") and os.open in os.supports_dir_fd,
            "unsupported-platform")
    require(isinstance(path, str) and bool(path) and "://" not in path
            and "\x00" not in path and not path.startswith("//"), "invalid-local-path")
    parts = path.split("/")
    absolute = parts[0] == ""
    if absolute:
        parts.pop(0)
    require(bool(parts) and all(part not in ("", "..") for part in parts), "invalid-local-path")
    flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW
    fd = os.open("/" if absolute else ".", flags)
    try:
        for part in parts:
            next_fd = os.open(part, flags, dir_fd=fd)
            os.close(fd)
            fd = next_fd
        yield fd
    finally:
        os.close(fd)


def read_file(root, name, limit, collect=False, export_relation=False):
    # Names are never supplied by manifest records or caller strings.
    require(name == MANIFEST or name in {record[0] for record in SCOPE.values()})
    require(not export_relation or (not collect and name in {SCOPE[key][0] for key in EXPORT_RELATION}))
    require(stat.S_ISREG(os.stat(name, dir_fd=root, follow_symlinks=False).st_mode),
            "invalid-file")
    fd = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=root)
    try:
        before = os.fstat(fd)
        require(stat.S_ISREG(before.st_mode), "invalid-file")
        require(0 < before.st_size <= limit, "size-limit")
        result = bytearray() if collect else None
        sha = hashlib.sha256()
        export_sha = hashlib.sha256() if export_relation else None
        tail = b""
        lf_count = cr_count = 0
        total = 0
        with os.fdopen(fd, "rb", closefd=False) as content:
            while chunk := content.read(CHUNK):
                total += len(chunk)
                require(total <= before.st_size, "changed-during-read")
                if result is None:
                    sha.update(chunk)
                    if export_sha is not None:
                        lf_count += chunk.count(b"\n")
                        cr_count += chunk.count(b"\r")
                        # Keep exactly one final byte aside. No arbitrary newline normalization.
                        block = tail + chunk
                        export_sha.update(block[:-1])
                        tail = block[-1:]
                else:
                    result.extend(chunk)
        after = os.fstat(fd)
        current = os.stat(name, dir_fd=root, follow_symlinks=False)
        stamp = lambda s: (s.st_dev, s.st_ino, s.st_size, s.st_mtime_ns, s.st_ctime_ns)
        require(total == before.st_size and stamp(before) == stamp(after) == stamp(current),
                "changed-during-read")
        if export_sha is not None:
            historical = None
            if lf_count == 1 and cr_count == 0 and tail == b"\n":
                export_sha.update(b"\r\n")
                historical = export_sha.hexdigest()
            return sha.hexdigest(), historical
        return result if result is not None else sha.hexdigest()
    finally:
        os.close(fd)


def manifest_entries(raw):
    doc = json.loads(raw.decode("utf-8"), object_pairs_hook=pairs, parse_constant=invalid_constant)
    require(isinstance(doc, dict) and set(SCOPE) <= set(doc)
            and set(doc) <= set(SCOPE) | OTHER_MANIFEST_KEYS)
    require(doc.get("repository") == REPOSITORY and doc.get("branch") == "dev"
            and doc.get("commit") == PIN, "unsupported-source")
    result = {}
    for key, (name, version_field, extra) in SCOPE.items():
        record = doc[key]
        require(isinstance(record, dict)
                and set(record) == {"file", version_field, "sha256"} | extra)
        require(record["file"] == name)  # rejects reassignment, aliases, traversal, duplicates
        require(record[version_field] == PIN, "unsupported-source")
        digest = record["sha256"]
        require(isinstance(digest, str) and HEX.fullmatch(digest))
        if key in EXPORT_RELATION:
            repository_digest = record["repository_sha256"]
            require(isinstance(repository_digest, str) and HEX.fullmatch(repository_digest))
            result[key] = (repository_digest, digest)
        else:
            result[key] = (digest, None)
    return result


def verify(path):
    with directory(path) as root:
        raw = read_file(root, MANIFEST, MANIFEST_LIMIT, collect=True)
        entries = manifest_entries(raw)
        matched = []
        mismatched = []
        relation_matched = []
        relation_mismatched = []
        for key, (digest, source_export_digest) in entries.items():
            relation_ok = True
            if source_export_digest is None:
                actual = read_file(root, SCOPE[key][0], RESOURCE_LIMIT)
            else:
                actual, historical = read_file(root, SCOPE[key][0], RESOURCE_LIMIT, export_relation=True)
                relation_ok = historical is not None and hmac.compare_digest(historical, source_export_digest)
                (relation_matched if relation_ok else relation_mismatched).append(key)
            (matched if hmac.compare_digest(actual, digest) and relation_ok else mismatched).append(key)
        # Reject a replaced manifest between verification and result.
        require(read_file(root, MANIFEST, MANIFEST_LIMIT, collect=True) == raw,
                "changed-during-read")
    return {
        "sourceCommit": PIN, "checkedOrdinaryCatalogs": sorted(SCOPE),
        "matchingCatalogs": sorted(matched), "mismatchedCatalogs": sorted(mismatched),
        "checkedCount": len(SCOPE), "allScopedDigestsMatch": not mismatched,
        "repositoryExportRelationMatches": sorted(relation_matched),
        "repositoryExportRelationMismatches": sorted(relation_mismatched),
        "completeManifestVerified": False,
        "integrityAuthenticated": False,
    }


def main(argv):
    if len(argv) != 1:
        print("usage: check-catalog-manifest <explicit-local-directory>", file=sys.stderr)
        return 2
    try:
        verdict = verify(argv[0])
    except Rejected as exc:
        print("check-catalog-manifest: " + str(exc), file=sys.stderr)
        return 1
    except Exception:
        print("check-catalog-manifest: unreadable-or-invalid", file=sys.stderr)
        return 1
    print(json.dumps(verdict, sort_keys=True))
    return 0 if verdict["allScopedDigestsMatch"] else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
