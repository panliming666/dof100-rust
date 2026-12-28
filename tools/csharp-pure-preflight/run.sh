#!/usr/bin/env bash
set -euo pipefail
umask 077

usage() {
    printf '%s\n' 'usage: run.sh activity|social|guild|quest|skill|room|room-visit /path/to/authorized/csharp-checkout [--rust] [--keep-private]' >&2
    exit 2
}

[[ $# -ge 2 && $# -le 4 ]] || usage
module=$1
checkout_arg=$2
shift 2
with_rust=false
keep_private=false
for option in "$@"; do
    case "$option" in
        --rust) ! "$with_rust" || usage; with_rust=true ;;
        --keep-private) ! "$keep_private" || usage; keep_private=true ;;
        *) usage ;;
    esac
done
case "$module" in
    activity) project_name=csharp-activity-control-oracle ;;
    social) project_name=csharp-pure-social-oracle ;;
    guild) project_name=csharp-pure-guild-oracle ;;
    quest) project_name=csharp-quest-pure-preflight ;;
    skill) project_name=csharp-skill-pure-preflight ;;
    room|room-visit) project_name=csharp-ordinary-room-preflight ;;
    *) usage ;;
esac
if "$with_rust"; then
    case "$module" in
        quest|skill|room|room-visit) ;;
        *) usage ;;
    esac
fi

pin=68d38fbd5e2a26e6cbef6a500325a27299ddac1f
repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd -P)
checkout=$(cd -- "$checkout_arg" && pwd -P)
source_root="$checkout/100CN/02-开发源码/精灵的诗歌/src/FreshRoot"
project="$repo/tools/$project_name/Oracle.csproj"

check_source() {
    # Never print git status (paths may be private). No fetch, reset, or
    # mutation of the provided checkout.
    local top head status
    top=$(GIT_OPTIONAL_LOCKS=0 git -C "$checkout" rev-parse --show-toplevel) || return 1
    head=$(GIT_OPTIONAL_LOCKS=0 git -C "$checkout" rev-parse HEAD) || return 1
    status=$(GIT_OPTIONAL_LOCKS=0 git -C "$checkout" status --porcelain --untracked-files=normal) || return 1
    [[ "$top" == "$checkout" && "$head" == "$pin" &&
       -z "$status" && -f "$source_root/FreshRoot.csproj" ]] || {
        printf '%s\n' 'C# source must be the exact clean pinned checkout.' >&2
        return 1
    }
}
check_source
[[ -f "$project" ]] || { printf '%s\n' 'Selected local oracle is missing.' >&2; exit 2; }
command -v dotnet >/dev/null

# One explicit module, no parallel builds, no automatic restore. Existing
# offline-restore prerequisites are documented; no DB or network fixture.
out=$(mktemp -d "${TMPDIR:-/tmp}/csharp-pure-${module}.XXXXXXXX")
cleanup() {
    local rc=$?
    if "$keep_private"; then
        printf 'Explicitly retained private local diagnostics: %s\n' "$out"
    elif ! rm -rf -- "$out"; then
        printf '%s\n' 'Private temporary output cleanup failed.' >&2
        rc=1
    fi
    trap - EXIT
    exit "$rc"
}
trap cleanup EXIT
fail_local() {
    local message=$1 log=$2
    if "$keep_private"; then
        printf '%s; private log: %s\n' "$message" "$out/$log" >&2
    else
        printf '%s; details withheld (use --keep-private only for authorized local diagnostics).\n' "$message" >&2
    fi
    exit 1
}
export DOTNET_CLI_TELEMETRY_OPTOUT=1
export DOTNET_SKIP_FIRST_TIME_EXPERIENCE=1
export DOTNET_NOLOGO=1
export DOTNET_CLI_WORKLOAD_UPDATE_NOTIFY_DISABLE=true
export SOURCE_COMMIT="$pin"
if ! dotnet build "$project" --no-restore -p:CSharpSourceRoot="$source_root" >"$out/build.log" 2>&1; then
    fail_local 'Local build failed' build.log
fi

# Each module has its actual existing argument and output contract. A
# summary marker is extracted to a private receipt; other stdout is also
# private. No module accepts an arbitrary command or game inputs.
response="$out/response.json"
case "$module" in
    activity)
        if ! dotnet run --project "$project" --no-build --no-restore \
            -p:CSharpSourceRoot="$source_root" -- "$response" >"$out/run.log" 2>&1 ||
           ! grep -qx 'ACTIVITY_CONTROL_SOURCE_PASS' "$out/run.log"; then
            fail_local 'Local source precheck failed' run.log
        fi
        ;;
    social|guild|room|room-visit)
        case "$module" in
            social|guild) arg=--pure ;;
            room) arg=--summary ;;
            room-visit) arg=--visit-summary ;;
        esac
        if ! dotnet run --project "$project" --no-build --no-restore \
            -p:CSharpSourceRoot="$source_root" -- "$arg" >"$response" 2>"$out/run.log"; then
            fail_local 'Local source precheck failed' run.log
        fi
        ;;
    quest|skill)
        response="$out/source-summary.txt"
        case "$module" in
            quest) marker='QUEST_PURE_PREFLIGHT_PASS ordinary=1 blocked=10 read-only=true no-db=true' ;;
            skill) marker='SKILL_PURE_PREFLIGHT_PASS cases=12 sha256=[[:xdigit:]]{64} read-only=true no-db=true' ;;
        esac
        if ! dotnet run --project "$project" --no-build --no-restore \
            -p:CSharpSourceRoot="$source_root" >"$out/run.log" 2>&1 ||
           ! grep -xE "CSHARP_$marker" "$out/run.log" >"$response" ||
           [[ "$(wc -l <"$response")" != 1 ]]; then
            fail_local 'Local source precheck failed' run.log
        fi
        ;;
esac
[[ -s "$response" ]] || fail_local 'No source response or summary generated' run.log
if [[ "$module" == room || "$module" == room-visit ]]; then
    # Validate the declared low-sensitive aggregate shape even without Rust.
    # Do not print JSON or an exception containing source-derived content.
    command -v python3 >/dev/null
    if ! python3 - "$module" "$response" "$pin" <<'PYTHON'
import json
import sys

def require(condition):
    if not condition:
        raise ValueError("invalid aggregate shape")

def unique_keys(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result)
        result[key] = value
    return result

def fields(value, names):
    require(type(value) is dict and set(value) == set(names.split()))

def count(value):
    require(type(value) is int and value >= 0)
    return value

try:
    module, path, pin = sys.argv[1:]
    with open(path, encoding="utf-8") as stream:
        root = json.load(stream, object_pairs_hook=unique_keys)
    if module == "room":
        fields(root, "schema sourceCommit routes")
    else:
        fields(root, "schema mode sourceCommit routes")
        require(root["mode"] == "ordinaryVisit")
    require(type(root["schema"]) is int and root["schema"] == 1 and root["sourceCommit"] == pin)
    routes = root["routes"]
    require(type(routes) is list and len(routes) == 16)
    ids = [3, 5, 6, 7, 8, 9, 1000, 101, 102, 103, 104, 190, 191, 192, 193, 194]
    cases = ["initial", "unconfirmed", "confirmed", "confirmedRepeat", "mismatchedCache", "otherCellCache"]
    for expected, row in zip(ids, routes):
        if module == "room":
            fields(row, "route rooms uniqueRooms knownCoordinates uniqueCoordinates roundTrips bossRooms")
            rooms = count(row["rooms"])
            known = count(row["knownCoordinates"])
            require(rooms > 0 and 0 < count(row["uniqueRooms"]) <= rooms)
            require(known <= rooms and count(row["uniqueCoordinates"]) <= known)
            require(count(row["roundTrips"]) <= known and count(row["bossRooms"]) <= rooms)
        else:
            fields(row, "route cases")
            require(type(row["cases"]) is list and len(row["cases"]) == len(cases))
            for name, case in zip(cases, row["cases"]):
                fields(case, "case observations unchanged pending pendingMatches")
                require(case["case"] == name)
                observations = count(case["observations"])
                pending = count(case["pending"])
                require(observations > 0 and count(case["unchanged"]) <= observations)
                require(pending <= observations and count(case["pendingMatches"]) <= pending)
        require(type(row["route"]) is int and row["route"] == expected)
except (OSError, ValueError, TypeError, KeyError):
    sys.exit(1)
PYTHON
    then
        fail_local 'Invalid or empty ordinary room aggregate' run.log
    fi
fi
check_source

# The optional Rust pass invokes only the matching, fixed offline pure
# target. Never run all tests or invoke an arbitrary supplied cargo filter.
if "$with_rust"; then
    command -v cargo >/dev/null
    command -v rustup >/dev/null
    rustup toolchain list | grep -qE '^1\.88\.0([-[:alnum:]_.]+)?([[:space:]]|$)' ||
        { printf '%s\n' 'The fixed Rust 1.88.0 toolchain must already be installed.' >&2; exit 1; }
    export CARGO_NET_OFFLINE=true
    rust=(cargo +1.88.0 test --offline --locked --manifest-path "$repo/apps/native-host/Cargo.toml")
    case "$module" in
        quest|skill)
            target="${module}_pure_preflight"
            if ! "${rust[@]}" --test "$target" -- --nocapture >"$out/rust.log" 2>&1 ||
               ! grep -qE '^test result: ok\. 1 passed; 0 failed;' "$out/rust.log" ||
               ! grep -oE "NATIVE_$marker" "$out/rust.log" >"$out/native-summary.txt" ||
               [[ "$(wc -l <"$out/native-summary.txt")" != 1 ]] ||
               ! cmp -s <(sed 's/^CSHARP_/NATIVE_/' "$response") "$out/native-summary.txt"; then
                fail_local 'Local Rust/source comparison failed' rust.log
            fi
            ;;
        room)
            if ! ORDINARY_ROOM_PREFLIGHT="$response" "${rust[@]}" --lib \
                ordinary3_room::pure_preflight::csharp_fixed_ordinary_rooms -- --ignored --exact --nocapture >"$out/rust.log" 2>&1 ||
               [[ "$(grep -oF 'ORDINARY_ROOM_PURE_PREFLIGHT_PASS routes=16 fields=6' "$out/rust.log" | wc -l)" != 1 ]] ||
               ! grep -qE '^test result: ok\. 1 passed; 0 failed;' "$out/rust.log"; then
                fail_local 'Local Rust/source room comparison failed' rust.log
            fi
            ;;
        room-visit)
            if ! ORDINARY_ROOM_VISIT_PREFLIGHT="$response" "${rust[@]}" --lib \
                ordinary3_room::pure_visit_preflight::csharp_fixed_ordinary_visits -- --ignored --exact --nocapture >"$out/rust.log" 2>&1 ||
               [[ "$(grep -oF 'ORDINARY_ROOM_VISIT_PREFLIGHT_PASS routes=16 cases=6 fields=4' "$out/rust.log" | wc -l)" != 1 ]] ||
               ! grep -qE '^test result: ok\. 1 passed; 0 failed;' "$out/rust.log"; then
                fail_local 'Local Rust/source room visit comparison failed' rust.log
            fi
            ;;
    esac
    check_source
    printf 'LOCAL_RUST_PURE_MATCH module=%s\n' "$module"
fi

# Print an artifact receipt, not the response or the full private build log.
printf 'LOCAL_CSHARP_PURE_PASS module=%s source=%s bytes=%s sha256=%s\n' \
    "$module" "$pin" "$(wc -c <"$response" | tr -d '[:space:]')" \
    "$(sha256sum -- "$response" | cut -d' ' -f1)"
if "$keep_private"; then
    printf 'Private synthetic source response/summary: %s\n' "$response"
fi
