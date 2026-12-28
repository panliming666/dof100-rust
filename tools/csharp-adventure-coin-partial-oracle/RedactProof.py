#!/usr/bin/env python3
"""Publish only redacted proof from the private Action runner directory."""
import base64
import json
import os
from pathlib import Path
import sys

SENSITIVE_KEYS = {"password", "passwordhash", "connectionstring", "credential"}
ENV_ALIASES = {
    "MYSQL_ROOT_PASSWORD": "<redacted>",
    "RUST_AUTH_TEST_PASSWORD": "<redacted>",
    "RUST_AUTH_TEST_USER": "<sql-user>",
    "CN100_MYSQL_CONNECTION": "<connection-redacted>",
    "CN100_TEST_GAME_PASSWORD": "<redacted>",
    "CN100_TEST_GAME_OWNER": "<fixture-owner>",
    "CN100_TEST_GAME_MAC": "<fixture-identifier>",
}


def key_kind(key):
    return str(key).replace("_", "").replace("-", "").lower()


def nested(value):
    if isinstance(value, str) and value.startswith(("{", "[")):
        try:
            return json.loads(value)
        except (ValueError, RecursionError):
            pass
    return None


def collect(value, secrets):
    if isinstance(value, dict):
        for key, field in value.items():
            if key_kind(key) in SENSITIVE_KEYS and isinstance(field, str) and field:
                secrets[field] = "<redacted>"
            else:
                collect(field, secrets)
    elif isinstance(value, list):
        for field in value:
            collect(field, secrets)
    elif isinstance(value, str):
        decoded = nested(value)
        if decoded is not None:
            collect(decoded, secrets)


def replacements(raw):
    secrets = {
        os.environ[key]: alias
        for key, alias in ENV_ALIASES.items()
        if os.environ.get(key)
    }
    for path in raw:
        if path.is_file():
            collect(json.loads(path.read_text(encoding="utf-8")), secrets)
    for value, alias in list(secrets.items()):
        encoded = base64.b64encode(value.encode()).decode()
        if encoded:
            secrets.setdefault(encoded, alias)
    return dict(sorted(secrets.items(), key=lambda item: -len(item[0])))


def redact_text(text, secrets):
    for value, alias in secrets.items():
        text = text.replace(value, alias)
    return text


def sanitize(value, secrets):
    if isinstance(value, dict):
        return {
            redact_text(key, secrets): (
                "<redacted>"
                if key_kind(key) in SENSITIVE_KEYS
                else sanitize(field, secrets)
            )
            for key, field in value.items()
        }
    if isinstance(value, list):
        return [sanitize(field, secrets) for field in value]
    if isinstance(value, str):
        decoded = nested(value)
        if decoded is not None:
            return json.dumps(sanitize(decoded, secrets), ensure_ascii=False, separators=(",", ":"))
        return redact_text(value, secrets)
    return value


def stream(raw):
    secrets = replacements(raw)
    for line in sys.stdin:
        if "passwordhash" in line.lower().replace("_", ""):
            line = "<redacted credential-bearing diagnostic>\n"
        sys.stdout.write(redact_text(line, secrets))


def publish(source_path, rust_path, dest):
    secrets = replacements([source_path, rust_path])
    dest.mkdir(parents=True, exist_ok=True)
    for path, name in ((source_path, "source.json"), (rust_path, "rust.json")):
        raw = json.loads(path.read_text(encoding="utf-8"))
        # The actual HTTP response is only an intra-run authentication check.
        # Do not export it or any raw authentication request in proof.
        for entry in raw.get("Entries", []):
            entry.pop("Body", None)
            entry.pop("Response", None)
        data = sanitize(raw, secrets)
        data["ProofRedacted"] = True
        encoded = json.dumps(data, ensure_ascii=False, separators=(",", ":"))
        if any(secret in encoded for secret in secrets):
            raise RuntimeError("A generated fixture credential remained in the public proof")
        (dest / name).write_text(encoded, encoding="utf-8")


if __name__ == "__main__":
    if sys.argv[1] == "stream":
        stream([Path(path) for path in sys.argv[2:]])
    elif sys.argv[1] == "publish":
        publish(Path(sys.argv[2]), Path(sys.argv[3]), Path(sys.argv[4]))
    else:
        raise SystemExit("expected stream or publish")
