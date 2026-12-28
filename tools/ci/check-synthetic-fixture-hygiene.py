"""Static workflow/fixture hygiene checks and isolated helper self-tests."""
from pathlib import Path
import os
import re
import subprocess
import tempfile
import yaml

root = Path(__file__).resolve().parents[2]
workflows = 0
private_blocks = 0
for path in (root / ".github/workflows").glob("*.yml"):
    text = path.read_text(encoding="utf-8")
    if "tools/csharp-auth-oracle" not in text:
        continue
    document = yaml.safe_load(text)
    for job in document["jobs"].values():
        steps = job.get("steps", [])
        if not any("tools/csharp-auth-oracle" in str(step.get("run", "")) for step in steps):
            continue
        workflows += 1
        assert sum(step.get("name") == "Initialize temporary synthetic fixture secret" for step in steps) == 1
        assert sum(step.get("name") == "Produce only safe fixture integrity summary and remove private data" for step in steps) == 1
        for step in steps:
            script = step.get("run", "")
            if "tools/csharp-auth-oracle" in script:
                assert "private_fixture_log" in script, path.name
            if "private_fixture_log" in script:
                private_blocks += 1
                result = subprocess.run(["bash", "-n"], input=script, text=True, capture_output=True)
                assert result.returncode == 0, path.name
            if str(step.get("uses", "")).startswith("actions/upload-artifact"):
                assert step["with"]["path"] == "safe-fixture-evidence/summary.txt", path.name
assert workflows >= 41 and private_blocks >= workflows

for path in (root / "tools/csharp-auth-oracle").glob("*.cs"):
    text = path.read_text(encoding="utf-8")
    assert not re.search(
        r'CreateAccount\([^\n,]+,\s*"[^"]+"|\bpassword\s*=\s*"[^"]+"',
        text, re.I,
    ), f"fixed accepted game fixture credential at {path.name}"
assert "Password=password" not in (root / "tools/csharp-auth-oracle/Program.cs").read_text(encoding="utf-8")

with tempfile.TemporaryDirectory(prefix="synthetic-fixture-check-") as tmp:
    directory = Path(tmp)
    env_file = directory / "runner.env"
    env = {**os.environ, "GITHUB_ACTIONS": "true", "GITHUB_ENV": str(env_file)}
    first = subprocess.run(
        ["bash", str(root / "tools/ci/init-synthetic-fixture.sh")],
        env=env, check=True, capture_output=True, text=True,
    )
    one = env_file.read_text()
    second = subprocess.run(
        ["bash", str(root / "tools/ci/init-synthetic-fixture.sh")],
        env=env, check=True, capture_output=True, text=True,
    )
    values = re.findall(r"^CN100_SYNTHETIC_LOGIN_SECRET=([0-9a-f]{32})$", env_file.read_text(), re.M)
    assert len(values) == 2 and values[0] != values[1]
    assert len(one.splitlines()) == 1
    assert first.stdout.startswith("::add-mask::") and second.stdout.startswith("::add-mask::")
    # Never forward captured runner command output or secret content.
    log = directory / "private-fixture.log"
    log.write_text(f"private value={values[0]}\nNATIVE_SYNTHETIC_CHECK_PASS hidden\nerror[E0001]: details\n")
    report = subprocess.run(
        ["python3", str(root / "tools/ci/report-synthetic-fixture.py"), str(log), "9"],
        check=True, capture_output=True, text=True,
    ).stdout
    assert values[0] not in report and "hidden" not in report and "details" not in report
    assert "NATIVE_SYNTHETIC_CHECK_PASS" in report and "E0001" in report

    workspace = directory / "workspace"
    workspace.mkdir()
    subprocess.run(["git", "init", "-q", str(workspace)], check=True, capture_output=True)
    subprocess.run(
        ["git", "-C", str(workspace), "-c", "user.name=Fixture",
         "-c", "user.email=fixture@example.invalid", "commit", "--allow-empty", "-qm", "synthetic fixture"],
        check=True, capture_output=True,
    )
    raw = workspace / "artifacts"
    raw.mkdir()
    (raw / "private.json").write_text(values[1])
    cleanup_env = {**env, "GITHUB_WORKSPACE": str(workspace), "FIXTURE_JOB_STATUS": "success"}
    subprocess.run(
        ["python3", str(root / "tools/ci/finalize-synthetic-fixture.py")],
        env=cleanup_env, check=True, capture_output=True,
    )
    summary = (workspace / "safe-fixture-evidence/summary.txt").read_text()
    assert not raw.exists() and all(value not in summary for value in values)
    assert "raw_fixture_retained=false" in summary
    assert env_file.read_text().endswith("CN100_SYNTHETIC_LOGIN_SECRET=\n")
print(f"SYNTHETIC_FIXTURE_HYGIENE_PASS workflows={workflows} private_blocks={private_blocks} random=true masked=true raw_cleanup=true")
