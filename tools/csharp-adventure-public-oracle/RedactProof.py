#!/usr/bin/env python3
"""Keep two synthetic identities and private physical snapshots off proof artifacts."""
import hashlib
import importlib.util
import json
from pathlib import Path
import sys

base = Path(__file__).resolve().parent.parent / "csharp-adventure-coin-partial-oracle" / "RedactProof.py"
spec = importlib.util.spec_from_file_location("shared_proof_redactor", base)
helper = importlib.util.module_from_spec(spec)
spec.loader.exec_module(helper)
helper.ENV_ALIASES.update({
    "CN100_TEST_GAME_OWNER2": "<fixture-subject>",
    "CN100_TEST_GAME_PASSWORD2": "<redacted>",
    "CN100_TEST_GAME_MAC2": "<fixture-subject-identifier>",
})


def fingerprint(value, secrets):
    safe = helper.sanitize(value, secrets)
    payload = json.dumps(safe, ensure_ascii=False, separators=(",", ":"), sort_keys=True)
    return hashlib.sha256(payload.encode()).hexdigest()


def publish(source, native, dest):
    secrets = helper.replacements([source, native])
    dest.mkdir(parents=True, exist_ok=True)
    for path, name in [(source, "source.json"), (native, "rust.json")]:
        raw = json.loads(path.read_text(encoding="utf-8"))
        for entry in raw.get("Entries", []):
            entry.pop("Response", None)
            entry.pop("Body", None)
        if "Initial" in raw:
            raw["InitialFingerprint"] = fingerprint(raw.pop("Initial"), secrets)
        for step in raw.get("Steps", []) + raw.get("Cases", []):
            if "Before" in step or "After" in step:
                before = step.pop("Before")
                after = step.pop("After")
                if before != after:
                    raise RuntimeError("Public profile unexpectedly changed physical state")
                step["PhysicalUnchanged"] = True
                step["BeforeFingerprint"] = fingerprint(before, secrets)
                step["AfterFingerprint"] = fingerprint(after, secrets)
        data = helper.sanitize(raw, secrets)
        data["ProofRedacted"] = True
        payload = json.dumps(data, ensure_ascii=False, separators=(",", ":"))
        if any(secret in payload for secret in secrets):
            raise RuntimeError("A generated fixture credential remained in the public proof")
        (dest / name).write_text(payload, encoding="utf-8")


if __name__ == "__main__":
    if sys.argv[1] == "stream":
        helper.stream([Path(path) for path in sys.argv[2:]])
    elif sys.argv[1] == "publish":
        publish(Path(sys.argv[2]), Path(sys.argv[3]), Path(sys.argv[4]))
    else:
        raise SystemExit("expected stream or publish")
