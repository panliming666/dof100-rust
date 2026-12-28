"""Retain an aggregate integrity receipt, then remove private fixture outputs."""
from pathlib import Path
import hashlib
import os
import shutil
import subprocess

if os.environ.get("GITHUB_ACTIONS") != "true":
    raise SystemExit("runner-only fixture cleanup")
workspace = Path(os.environ["GITHUB_WORKSPACE"]).resolve()
root = workspace / "artifacts"
if root.is_symlink():
    raise SystemExit("unsafe fixture output path")
# Never remove tracked project data.
tracked = subprocess.check_output(["git", "-C", str(workspace), "ls-files", "--", "artifacts"])
if tracked:
    raise SystemExit("fixture directory unexpectedly includes tracked files")
digests = []
if root.is_dir():
    for p in root.rglob("*"):
        if p.is_file() and not p.is_symlink():
            h = hashlib.sha256()
            with p.open("rb") as f:
                for block in iter(lambda: f.read(1 << 20), b""):
                    h.update(block)
            digests.append(h.digest())
    shutil.rmtree(root)
summary = workspace / "safe-fixture-evidence"
if summary.is_symlink():
    raise SystemExit("unsafe summary directory")
summary.mkdir(exist_ok=True)
aggregate = hashlib.sha256(b"".join(sorted(digests))).hexdigest()
job_status = os.environ.get("FIXTURE_JOB_STATUS", "unknown")
if job_status not in {"success", "failure", "cancelled", "skipped"}:
    job_status = "unknown"
commit = subprocess.check_output(["git", "-C", str(workspace), "rev-parse", "HEAD"], text=True).strip()
(summary / "summary.txt").write_text(
    f"commit={commit}\njob_status={job_status}\nprivate_files={len(digests)}\n"
    f"aggregate_sha256={aggregate}\nraw_fixture_retained=false\n",
    encoding="utf-8",
)

# Remove the game fixture secret from subsequent runner steps. The hosted
# runner itself discards its temporary environment file at job completion.
env_file = os.environ.get("GITHUB_ENV")
if env_file:
    with open(env_file, "a", encoding="utf-8") as handle:
        handle.write("CN100_SYNTHETIC_LOGIN_SECRET=\n")
