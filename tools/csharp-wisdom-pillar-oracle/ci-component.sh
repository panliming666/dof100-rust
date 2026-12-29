#!/usr/bin/env bash
set -Eeuo pipefail
umask 077
private="$(mktemp -d "${RUNNER_TEMP:-/tmp}/native-wisdom-XXXXXX")"
cleanup() { rm -rf -- "$private"; }
trap cleanup EXIT
fail() { printf 'WISDOM_COMPONENT_CI_FAIL category=%s\n' "$1"; exit 1; }
run() {
  local stage="$1"; shift
  if ! "$@" >"$private/$stage.log" 2>&1; then
    grep -oE 'error (CS[0-9]+|E[0-9]+)' "$private/$stage.log" | sort -u | head -4 || true
    fail "$stage"
  fi
}
source_pin=fd72e69992bcdf9cf46257469944832420df8a28
test "$(git -C .csharp-reference rev-parse HEAD)" = "$source_pin" || fail source-pin
export SOURCE_COMMIT="$source_pin"
run rust-toolchain rustup toolchain install 1.88.0 --profile minimal --component rustfmt --component clippy
run rust-format rustfmt +1.88.0 --edition 2024 --config skip_children=true --check apps/native-host/src/lib.rs apps/native-host/src/wisdom_pillar.rs apps/native-host/src/wisdom_pillar/rewards.rs apps/native-host/tests/wisdom_pillar.rs apps/native-host/tests/wisdom_rewards.rs
run locked-fetch cargo +1.88.0 fetch --manifest-path apps/native-host/Cargo.toml --locked
run native-clippy cargo +1.88.0 clippy --manifest-path apps/native-host/Cargo.toml --lib --test wisdom_pillar --test wisdom_rewards --locked --offline -- -D warnings
run whitespace git diff --check
printf 'WISDOM_COMPONENT_CI_BUILD_PASS rust=1.88.0\n'
source_root="$GITHUB_WORKSPACE/.csharp-reference/100CN/02-开发源码/精灵的诗歌/src/FreshRoot"
feed="$GITHUB_WORKSPACE/.csharp-reference/100CN/构建支持/离线包"
printf '<configuration><packageSources><clear/><add key="offline" value="%s"/></packageSources></configuration>\n' "$feed" >"$private/NuGet.Config"
props=("-p:RestoreConfigFile=$private/NuGet.Config" "-p:RestoreSources=$feed" '-p:NuGetAudit=false' '-p:RestoreAdditionalProjectSources=' '-p:RestoreFallbackFolders=')
run original-build dotnet build "$source_root/FreshRoot.csproj" --nologo -o "$private/original" "${props[@]}"
oracle_props=("-p:CSharpReferenceAssembly=$private/original/FreshRoot.dll" "${props[@]}")
run oracle-build dotnet build tools/csharp-wisdom-pillar-oracle/Oracle.csproj --nologo "${oracle_props[@]}"
run source-metadata dotnet run --project tools/csharp-wisdom-pillar-oracle/Oracle.csproj --no-build --no-restore "${oracle_props[@]}" -- --metadata "$private/source.json"
grep -Fx 'CSHARP_FD72_WISDOM_METADATA_PASS maps=4 plans=12 clears=119 ground=48 no-mysql=true' "$private/source-metadata.log" || fail source-marker
export CSHARP_WISDOM_METADATA_JSON="$private/source.json"
run native-component cargo +1.88.0 test --manifest-path apps/native-host/Cargo.toml --test wisdom_pillar --locked --offline -- --nocapture --test-threads=1
grep -oE 'NATIVE_FD72_WISDOM_COMPONENT_PASS rooms=4 clears=119 ground=48 host=false$' "$private/native-component.log" || fail native-marker
grep -q '^test result: ok. 1 passed; 0 failed;' "$private/native-component.log" || fail native-count
printf 'WISDOM_COMPONENT_CI_PASS source=fd72 maps=4 clear=119 ground=48 host=false\n'
run source-rewards dotnet run --project tools/csharp-wisdom-pillar-oracle/Oracle.csproj --no-build --no-restore "${oracle_props[@]}" -- --rewards "$private/rewards.json"
grep -Fx 'CSHARP_FD72_WISDOM_REWARDS_PASS cases=192 counts=36 no-mysql=true' "$private/source-rewards.log" || fail source-rewards-marker
export CSHARP_WISDOM_REWARDS_JSON="$private/rewards.json"
run native-rewards cargo +1.88.0 test --manifest-path apps/native-host/Cargo.toml --test wisdom_rewards --locked --offline -- --nocapture --test-threads=1
grep -oE 'NATIVE_FD72_WISDOM_REWARDS_PASS cases=192 counts=36 host=false$' "$private/native-rewards.log" || fail native-rewards-marker
grep -q '^test result: ok. 2 passed; 0 failed;' "$private/native-rewards.log" || fail native-rewards-count
printf 'WISDOM_REWARDS_CI_PASS source=fd72 plans=192 binomial=36 host=false\n'
