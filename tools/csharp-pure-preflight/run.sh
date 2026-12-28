#!/usr/bin/env bash
set -euo pipefail
umask 077

usage() {
    printf '%s\n' 'usage: run.sh activity|social|guild /path/to/authorized/csharp-checkout' >&2
    exit 2
}

[[ $# == 2 ]] || usage
module=$1
case "$module" in
    activity) project_name=csharp-activity-control-oracle ;;
    social) project_name=csharp-pure-social-oracle ;;
    guild) project_name=csharp-pure-guild-oracle ;;
    *) usage ;;
esac

pin=68d38fbd5e2a26e6cbef6a500325a27299ddac1f
repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd -P)
checkout=$(cd -- "$2" && pwd -P)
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
export DOTNET_CLI_TELEMETRY_OPTOUT=1
export DOTNET_SKIP_FIRST_TIME_EXPERIENCE=1
export DOTNET_NOLOGO=1
export DOTNET_CLI_WORKLOAD_UPDATE_NOTIFY_DISABLE=true
export SOURCE_COMMIT="$pin"
if ! dotnet build "$project" --no-restore -p:CSharpSourceRoot="$source_root" >"$out/build.log" 2>&1; then
    printf 'Local build failed; private log: %s\n' "$out/build.log" >&2
    exit 1
fi

if [[ "$module" == activity ]]; then
    # Existing ActivityControl oracle writes a fixture JSON into the supplied
    # private output file and removes its own synthetic temp config.
    if ! dotnet run --project "$project" --no-build --no-restore \
        -p:CSharpSourceRoot="$source_root" -- "$out/response.json" >"$out/run.log" 2>&1 ||
       ! grep -qx 'ACTIVITY_CONTROL_SOURCE_PASS' "$out/run.log"; then
        printf 'Local source precheck failed; private log: %s\n' "$out/run.log" >&2
        exit 1
    fi
else
    if ! dotnet run --project "$project" --no-build --no-restore \
        -p:CSharpSourceRoot="$source_root" -- --pure >"$out/response.json" 2>"$out/run.log"; then
        printf 'Local source precheck failed; private log: %s\n' "$out/run.log" >&2
        exit 1
    fi
fi
[[ -s "$out/response.json" ]] || { printf '%s\n' 'No source response generated.' >&2; exit 1; }
check_source

# Print an artifact receipt, not the response or the full private build log.
printf 'LOCAL_CSHARP_PURE_PASS module=%s source=%s bytes=%s sha256=%s\n' \
    "$module" "$pin" "$(wc -c <"$out/response.json" | tr -d '[:space:]')" \
    "$(sha256sum -- "$out/response.json" | cut -d' ' -f1)"
printf 'Private synthetic source response: %s\n' "$out/response.json"
