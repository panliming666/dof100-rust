#!/usr/bin/env python3
"""Do not publish raw identity, auth replies, profile packets or owner snapshots."""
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
    encoded = json.dumps(safe, ensure_ascii=False, separators=(",", ":"), sort_keys=True)
    return hashlib.sha256(encoded.encode()).hexdigest()


def publish(source, native, dest):
    secrets = helper.replacements([source, native])
    dest.mkdir(parents=True, exist_ok=True)
    for path, name in [(source, "source.json"), (native, "rust.json")]:
        raw = json.loads(path.read_text(encoding="utf-8"))
        for entry in raw.get("Entries", []):
            entry.pop("Response", None)
            entry.pop("Body", None)
            if "Roster" in entry:
                entry["RosterFingerprint"] = fingerprint(entry.pop("Roster"), secrets)
        if "Initial" in raw:
            raw["InitialFingerprint"] = fingerprint(raw.pop("Initial"), secrets)
        steps = raw.get("Steps", raw.get("Cases", []))
        real = [c for c in steps if "Before" in c and not c.get("NativeOnly")]
        policy = [c for c in steps if c.get("NativeOnly")]
        if len(real) != 17 or len(policy) != 5:
            raise RuntimeError("Incomplete known-region and native-scope proof")
        for step in steps:
            if "Before" in step or "After" in step:
                before = step.pop("Before")
                after = step.pop("After")
                if before != after:
                    raise RuntimeError("Region display changed owner state")
                step["PhysicalUnchanged"] = True
                step["BeforeFingerprint"] = fingerprint(before, secrets)
                step["AfterFingerprint"] = fingerprint(after, secrets)
            if "Body" in step:
                step["BodyFingerprint"] = fingerprint(step.pop("Body"), secrets)
            if "Frames" in step:
                frames = step.pop("Frames")
                step["FrameCount"] = len(frames)
                step["FrameFingerprint"] = fingerprint(frames, secrets)
        projected = helper.sanitize(raw, secrets)
        projected["ProofRedacted"] = True
        payload = json.dumps(projected, ensure_ascii=False, separators=(",", ":"))
        if any(secret in payload for secret in secrets):
            raise RuntimeError("A generated fixture credential remained in proof")
        (dest / name).write_text(payload, encoding="utf-8")


if __name__ == "__main__":
    if sys.argv[1] == "stream":
        helper.stream([Path(path) for path in sys.argv[2:]])
    elif sys.argv[1] == "publish":
        publish(Path(sys.argv[2]), Path(sys.argv[3]), Path(sys.argv[4]))
    else:
        raise SystemExit("expected stream or publish")
