"""Exercise a newly provisioned, disposable loopback schema. Never drops a database."""
import argparse
import contextlib
import http.client
import json
import os
from pathlib import Path
import re
import secrets
import socket
import subprocess
import time


def trial_environment():
    keys = ("DATABASE", "DB_USER", "DB_PASSWORD", "DB_ADDRESS", "STORY86_DIR")
    env = {k: v for k, v in os.environ.items() if not k.startswith("DNF100_")}
    for suffix in keys:
        name = "DNF100_" + suffix
        env[name] = os.environ[name]
    if not re.fullmatch(r"trial[a-f0-9]{12}", env["DNF100_DATABASE"]):
        raise ValueError("expected a dedicated trial + 12 hex digit schema")
    if not re.fullmatch(r"127\.0\.0\.1:[1-9][0-9]{0,4}", env["DNF100_DB_ADDRESS"]):
        raise ValueError("expected a private IPv4 loopback MySQL address")
    if not Path(env["DNF100_STORY86_DIR"], "story86.json").is_file():
        raise ValueError("missing private story index")
    if os.environ.get("DNF100_STAGE_LAUNCH_CONFIG"):
        raise ValueError("this trial does not support staged launch")
    with contextlib.ExitStack() as stack:
        for key in ("AUTH_BIND", "GAME_BIND", "RELAY_PORT"):
            reserved = stack.enter_context(socket.socket())
            reserved.bind(("127.0.0.1", 0))
            port = str(reserved.getsockname()[1])
            env["DNF100_" + key] = port if key == "RELAY_PORT" else "127.0.0.1:" + port
    return env


def check_auth(env, endpoint, body, expected):
    conn = http.client.HTTPConnection(env["DNF100_AUTH_BIND"], timeout=15)
    try:
        data = json.dumps(body).encode()
        conn.putrequest("POST", "/auth/" + endpoint)
        conn.putheader("Content-Type", "application/json")
        conn.putheader("Content-Length", str(len(data)))
        conn.endheaders()
        # Deliberately deliver the body separately, as happens on slower hosts.
        time.sleep(0.08)
        conn.send(data)
        response = conn.getresponse()
        response.read()
        if response.status != expected:
            raise RuntimeError(f"{endpoint}: unexpected HTTP status {response.status}")
    finally:
        conn.close()


@contextlib.contextmanager
def trial_host(host, env):
    subprocess.run([host, "--preflight"], env=env, check=True, timeout=60)
    proc = subprocess.Popen([host, "run"], env=env, stdout=subprocess.DEVNULL)
    try:
        deadline = time.monotonic() + 30
        port = int(env["DNF100_GAME_BIND"].split(":")[1])
        while True:
            if proc.poll() is not None:
                raise RuntimeError("trial service exited before readiness")
            try:
                channel = socket.create_connection(("127.0.0.1", port), timeout=2)
                break
            except ConnectionRefusedError:
                if time.monotonic() >= deadline:
                    raise TimeoutError("trial host not ready")
                time.sleep(0.15)
        with channel, channel.makefile("rb") as stream:
            if stream.read(16)[:3] != b"\x01\x01\x00" or proc.poll() is not None:
                raise RuntimeError("unexpected game greeting")
        yield
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=10)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--host", type=Path, required=True)
    parser.add_argument("--initialize-empty", action="store_true", required=True,
                        help="initialize new trial schema and create one synthetic account")
    host = parser.parse_args().host.resolve(strict=True)
    env = trial_environment()
    # A bad resource path must be rejected before any schema writes.
    invalid = dict(env, DNF100_STORY86_DIR=str(Path(env["DNF100_STORY86_DIR"]) / "story86.json"))
    rejected = subprocess.run([host, "--initialize-db"], env=invalid, capture_output=True, timeout=60)
    if rejected.returncode == 0 or b"invalid DNF100_STORY86_DIR" not in rejected.stderr:
        raise RuntimeError("missing index did not reject initialization as expected")
    subprocess.run([host, "--initialize-db"], env=env, check=True, timeout=90)
    body = dict(account="trial" + secrets.token_hex(5), password=secrets.token_hex(12),
                mac="02" + secrets.token_hex(5))
    for status in (200, 409):
        with trial_host(host, env):
            check_auth(env, "register", body, status)
            check_auth(env, "login", body, 200)
    subprocess.run([host, "--validate-db"], env=env, check=True, timeout=60)
    print("Story86 loopback smoke passed: game greeting, register, login, restart, duplicate rejection, login")


if __name__ == "__main__":
    main()
