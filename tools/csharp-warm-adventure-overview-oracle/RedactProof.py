#!/usr/bin/env python3
"""Export only verified owner overview receipts and redacted state fingerprints."""
import hashlib
import importlib.util
import json
from pathlib import Path
import sys

base = Path(__file__).resolve().parent.parent / "csharp-adventure-coin-partial-oracle" / "RedactProof.py"
spec = importlib.util.spec_from_file_location("shared_proof_redactor", base)
helper = importlib.util.module_from_spec(spec)
spec.loader.exec_module(helper)


def fingerprint(value, secrets):
    safe = helper.sanitize(value, secrets)
    payload = json.dumps(safe, ensure_ascii=False, sort_keys=True, separators=(",", ":"))
    return hashlib.sha256(payload.encode()).hexdigest()


def publish(source, rust, dest):
    secrets = helper.replacements([source, rust])
    raw = json.loads(source.read_text(encoding="utf-8"))
    native = json.loads(rust.read_text(encoding="utf-8"))
    cases = []
    for case in raw["Cases"]:
        if case["RawBefore"] != case["RawAfter"] or case["Attempts"] != 0:
            raise RuntimeError("Owner overview changed original storage")
        cases.append({
            "Label": case["Label"], "Target": case["Target"],
            "FrameCount": len(case["Frames"]), "FrameFingerprint": fingerprint(case["Frames"], secrets),
            "BeforeFingerprint": fingerprint(case["RawBefore"], secrets),
            "AfterFingerprint": fingerprint(case["RawAfter"], secrets),
            "PhysicalUnchanged": True, "Attempts": 0,
        })
    if len(cases) != 5 or sum(c["FrameCount"] for c in cases) != 70 or native.get("FrameCount") != 70:
        raise RuntimeError("Incomplete owner overview proof")
    if [c["Label"] for c in cases] != [c["Label"] for c in native["Cases"]]:
        raise RuntimeError("Different owner overview proof cases")
    if not all(c["FramesCompared"] and c["PhysicalUnchanged"] and c["Attempts"] == 0 for c in native["Cases"]):
        raise RuntimeError("Native owner overview verification incomplete")
    source_proof = {
        "SourceCommit": raw["SourceCommit"], "RustCommit": raw["RustCommit"],
        "Cases": cases, "FrameCount": 70, "Complete": True,
    }
    dest.mkdir(parents=True, exist_ok=True)
    for payload, name in [(source_proof, "source.json"), (native, "rust.json")]:
        projected = helper.sanitize(payload, secrets)
        projected["ProofRedacted"] = True
        encoded = json.dumps(projected, ensure_ascii=False, separators=(",", ":"))
        if any(secret in encoded for secret in secrets):
            raise RuntimeError("Generated fixture credential remained in proof")
        (dest / name).write_text(encoded, encoding="utf-8")


if __name__ == "__main__":
    if sys.argv[1] == "stream":
        helper.stream([Path(path) for path in sys.argv[2:]])
    elif sys.argv[1] == "publish":
        publish(Path(sys.argv[2]), Path(sys.argv[3]), Path(sys.argv[4]))
    else:
        raise SystemExit("expected stream or publish")
