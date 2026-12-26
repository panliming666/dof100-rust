#!/usr/bin/env python3
"""Run exact adapter contracts against a fresh, socket-only MySQL and a real restart."""
import argparse
import json
import os
from pathlib import Path
import re
import secrets
import subprocess
import tempfile
import time


IMAGE = "docker.io/library/mysql@sha256:40cbe63f35f4ebcf8261d4bf3eceabce8a7d0043fef38b36315206a0c91a60ea"
CASES = {
    "room": ("pinned_native_job9_room_session", "fixture_pinned_job9_material_v15.sql",
             "MYSQL84_V15_PINNED_JOB9_ROOM_SESSION_CONTRACT_PASS", "MYSQL84_V15_PINNED_JOB9_ROOM_SESSION_RESTART_PASS"),
    "disassembly": ("pinned_native_job9_disassembly", "fixture_pinned_job9_disassembly_v16.sql",
                    "MYSQL84_V16_STARTER_MATERIAL_ATOMIC_PASS", "MYSQL84_V16_STARTER_MATERIAL_RESTART_PASS"),
    "first-combat": ("pinned_native_job9_first_combat", "fixture_pinned_job9_combat_v17.sql",
                     "MYSQL84_V17_PINNED_JOB9_FIRST_COMBAT_CONTRACT_PASS", "MYSQL84_V17_PINNED_JOB9_FIRST_COMBAT_RESTART_PASS"),
    "seria": ("pinned_native_job9_seria_material", "fixture_pinned_job9_seria_material_v18.sql",
              "MYSQL84_V18_SHARED_SERIA_EXCHANGE_PASS", "MYSQL84_V18_SHARED_SERIA_RESTART_PASS"),
    "combat": ("pinned_native_job9_full_combat", "fixture_pinned_job9_full_combat_v19.sql",
               "MYSQL84_V19_PINNED_JOB9_FULL_COMBAT_CONTRACT_PASS", "MYSQL84_V19_PINNED_JOB9_FULL_COMBAT_RESTART_PASS"),
    "clear": ("pinned_native_job9_story_clear", "fixture_pinned_job9_story_clear_v20.sql",
              "MYSQL84_V20_PINNED_JOB9_STORY_CLEAR_CONTRACT_PASS", "MYSQL84_V20_PINNED_JOB9_STORY_CLEAR_RESTART_PASS"),
}


def command(args, **kwargs):
    return subprocess.run(args, check=True, text=True, capture_output=True, **kwargs).stdout


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case", choices=CASES)
    parser.add_argument("--toolchain", default="1.88.0")
    parser.add_argument("--validate", action="store_true", help="Check exact fixtures/tests without starting MySQL")
    args = parser.parse_args()
    repo = Path(__file__).resolve().parents[1]
    target, fixture_name, contract_marker, restart_marker = CASES[args.case]
    fixture = repo / "adapters/mysql/tests" / fixture_name
    test_source = (fixture.parent / f"{target}.rs").read_text(encoding="utf-8")
    prefix = target.replace("pinned_native_", "mysql_pinned_")
    tests = [f"{prefix}_contract", f"{prefix}_restart"]
    for name, marker in zip(tests, [contract_marker, restart_marker]):
        if not re.search(rf"\bfn {re.escape(name)}\s*\(", test_source) or marker not in test_source:
            raise RuntimeError(f"Missing exact test/marker: {name}")
    sql_fixture = fixture.read_text(encoding="utf-8")
    if "__MARKER_HEX__" not in sql_fixture or "__PASSWORD_HEX__" not in sql_fixture:
        raise RuntimeError("Fixture must require per-run credentials and marker")
    if args.validate:
        print(json.dumps({"case": args.case, "fixture": fixture_name, "tests": tests}))
        return
    if os.name != "posix":
        raise RuntimeError("Real contracts require Linux Unix sockets")

    logs = repo / "artifacts/mysql" / args.case
    logs.mkdir(parents=True, exist_ok=True)
    label = secrets.token_hex(12)
    container = f"dof100-rust-contract-{label}"
    marker, password, root_password = secrets.token_hex(16), secrets.token_hex(24), secrets.token_hex(24)
    for value in [marker, password, root_password]:
        if os.environ.get("GITHUB_ACTIONS") == "true":
            print(f"::add-mask::{value}", flush=True)
    parent = os.environ.get("RUNNER_TEMP", str(repo / "artifacts"))
    socket_dir = Path(tempfile.mkdtemp(prefix="dof100-rust-mysql-", dir=parent)).resolve()
    socket_dir.chmod(0o755)
    volume = f"dof100-rust-contract-{label}"
    cid = None
    volume_created = False
    env = dict(os.environ, MYSQL_ROOT_PASSWORD=root_password)
    test_env = dict(os.environ, DOF100_MYSQL_TEST_SOCKET_DIR=str(socket_dir),
                    DOF100_MYSQL_TEST_MARKER=marker, DOF100_MYSQL_TEST_PASSWORD=password)
    results = []

    def sql(text):
        return command(["docker", "exec", "-i", cid, "sh", "-c",
                        'MYSQL_PWD="$MYSQL_ROOT_PASSWORD" exec mysql -uroot --protocol=SOCKET '
                        '--socket=/run/dof100-rust/mysql.sock --batch --skip-column-names'], input=text)

    def inspect():
        return json.loads(command(["docker", "inspect", cid]))[0]

    def wait_ready():
        for _ in range(90):
            if not inspect()["State"]["Running"]:
                raise RuntimeError("Disposable MySQL exited")
            try:
                # The entrypoint's temporary bootstrap daemon must not count as ready.
                process = command(["docker", "exec", cid, "cat", "/proc/1/comm"]).strip()
                if process == "mysqld" and (socket_dir / "mysql.sock").is_socket() and sql("SELECT 1;").strip() == "1":
                    state = inspect()
                    if state["HostConfig"]["NetworkMode"] != "none" or state["HostConfig"]["PortBindings"]:
                        raise RuntimeError("Unexpected networking")
                    if sql("SELECT CONCAT(@@GLOBAL.skip_networking,':',@@GLOBAL.local_infile);").strip() != "1:0":
                        raise RuntimeError("Unexpected database configuration")
                    return
            except subprocess.CalledProcessError:
                pass
            time.sleep(1)
        raise RuntimeError("Disposable MySQL readiness timeout")

    def run_test(name, pass_marker):
        proc = subprocess.run(["cargo", f"+{args.toolchain}", "test", "--manifest-path",
                               "adapters/mysql/Cargo.toml", "--locked", "--offline", "--test", target,
                               name, "--", "--ignored", "--exact", "--nocapture", "--test-threads=1"],
                              cwd=repo, env=test_env, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        output = proc.stdout
        for value in [password, root_password, marker]:
            output = output.replace(value, "[REDACTED]")
        (logs / f"{name}.log").write_text(output, encoding="utf-8")
        print(output, flush=True)
        # Zero selected tests, ignored tests, or a copied PASS line cannot pass the gate.
        valid = (proc.returncode == 0 and output.count("test result: ok. 1 passed; 0 failed; 0 ignored;") == 1
                 and "running 1 test" in output and f"test {name} ..." in output and pass_marker in output)
        if not valid:
            raise RuntimeError(f"Exact real contract did not pass: {name}")
        results.append({"test": name, "marker": pass_marker, "passed": True})

    try:
        command(["docker", "pull", IMAGE])
        command(["docker", "volume", "create", "--label", f"dof100-audit={label}", volume])
        volume_created = True
        cid = command(["docker", "run", "-d", "--name", container, "--label", f"dof100-audit={label}",
                       "--network", "none", "--mount", f"type=bind,source={socket_dir},target=/run/dof100-rust",
                       "--mount", f"type=volume,source={volume},target=/var/lib/mysql",
                       "-e", "MYSQL_ROOT_PASSWORD", "-e", "MYSQL_ROOT_HOST=localhost", IMAGE,
                       "--skip-networking", "--mysqlx=OFF", "--local-infile=OFF", "--max-allowed-packet=64M",
                       "--socket=/run/dof100-rust/mysql.sock"], env=env).strip()
        wait_ready()
        sql(sql_fixture.replace("__MARKER_HEX__", marker).replace("__PASSWORD_HEX__", password))
        run_test(tests[0], contract_marker)
        before = inspect()["State"]["StartedAt"]
        command(["docker", "stop", "--time", "30", cid])
        if inspect()["State"]["Running"]:
            raise RuntimeError("MySQL did not stop")
        command(["docker", "start", cid])
        wait_ready()
        after = inspect()["State"]["StartedAt"]
        if before == after:
            raise RuntimeError("Missing real restart evidence")
        run_test(tests[1], restart_marker)
        (logs / "result.json").write_text(json.dumps({"case": args.case, "tests": results,
            "image": IMAGE, "same_container": cid, "same_volume": volume,
            "started_before": before, "started_after": after,
            "commit": command(["git", "rev-parse", "HEAD"], cwd=repo).strip()}, indent=2), encoding="utf-8")
    finally:
        if cid and inspect()["Config"]["Labels"].get("dof100-audit") == label:
            raw = command(["docker", "logs", cid])
            for value in [marker, password, root_password]:
                raw = raw.replace(value, "[REDACTED]")
            (logs / "mysql.log").write_text(raw, encoding="utf-8")
            command(["docker", "rm", "-f", cid])
        if volume_created:
            details = json.loads(command(["docker", "volume", "inspect", volume]))[0]
            if details["Labels"].get("dof100-audit") == label:
                command(["docker", "volume", "rm", volume])
        # This new per-run directory contains only the socket; no recursive deletion.
        for file in [socket_dir / "mysql.sock", socket_dir / "mysql.sock.lock"]:
            try:
                file.unlink(missing_ok=True)
            except PermissionError:
                command(["sudo", "rm", "-f", "--", str(file)])
        socket_dir.rmdir()


if __name__ == "__main__":
    main()
