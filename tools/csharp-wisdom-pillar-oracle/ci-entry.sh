#!/usr/bin/env bash
set -Eeuo pipefail
umask 077
private="$(mktemp -d "${RUNNER_TEMP:-/tmp}/native-wisdom-entry-XXXXXX")"
cid=''; label="native-wisdom-entry-$GITHUB_RUN_ID-$GITHUB_RUN_ATTEMPT"
cleanup() {
  if [[ -n "$cid" ]] && [[ "$(docker inspect --format '{{index .Config.Labels "dof100-audit"}}' "$cid")" == "$label" ]]; then docker rm -f "$cid" >/dev/null; fi
  rm -rf -- "$private"
}
trap cleanup EXIT
fail() { printf 'WISDOM_ENTRY_CI_FAIL category=%s\n' "$1"; exit 1; }
run() {
  local stage="$1"; shift
  if ! "$@" >"$private/$stage.log" 2>&1; then
    grep -oE 'error (CS[0-9]+|E[0-9]+)|Source exception type: [A-Za-z0-9]+' "$private/$stage.log" | sort -u | head -4 || true
    fail "$stage"
  fi
}
pin=fd72e69992bcdf9cf46257469944832420df8a28
test "$(git -C .csharp-reference rev-parse HEAD)" = "$pin" || fail source-pin
export SOURCE_COMMIT="$pin" RUST_COMMIT="$GITHUB_SHA"
run toolchain rustup toolchain install 1.88.0 --profile minimal --component rustfmt --component clippy
run format rustfmt +1.88.0 --edition 2024 --config skip_children=true --check apps/native-host/src/room_loading.rs apps/native-host/src/wisdom_pillar.rs apps/native-host/src/wisdom_pillar/entry.rs apps/native-host/src/wisdom_pillar/session.rs apps/native-host/tests/wisdom_entry.rs apps/native-host/tests/wisdom_entry_sql.rs apps/native-host/tests/wisdom_entry_io.rs
run fetch cargo +1.88.0 fetch --manifest-path apps/native-host/Cargo.toml --locked
run check-tests cargo +1.88.0 check --manifest-path apps/native-host/Cargo.toml --tests --locked --offline
run clippy cargo +1.88.0 clippy --manifest-path apps/native-host/Cargo.toml --lib --test wisdom_entry --test wisdom_entry_sql --test wisdom_entry_io --locked --offline -- -D warnings
run whitespace git diff --check
echo 'WISDOM_ENTRY_CI_BUILD_PASS rust=1.88.0 all-tests-compile=true'
export MYSQL_ROOT_PASSWORD="$(openssl rand -hex 24)" RUST_WISDOM_SQL_USER="cn100_wisdom_$(openssl rand -hex 6)"
password="$(openssl rand -hex 24)"
for secret in "$MYSQL_ROOT_PASSWORD" "$RUST_WISDOM_SQL_USER" "$password"; do echo "::add-mask::$secret"; done
cid="$(docker run -d --name "$label" --label "dof100-audit=$label" -e MYSQL_ROOT_PASSWORD -p 127.0.0.1:33360:3306 docker.io/library/mysql@sha256:40cbe63f35f4ebcf8261d4bf3eceabce8a7d0043fef38b36315206a0c91a60ea --local-infile=OFF --skip-log-bin)"
sql() { docker exec -i "$cid" sh -c 'MYSQL_PWD="$MYSQL_ROOT_PASSWORD" exec mysql -uroot --batch --skip-column-names'; }
ready=0; for _ in $(seq 1 90); do if echo 'SELECT 1;' | sql >/dev/null 2>&1; then ready=1; break; fi; sleep 1; done
test "$ready" = 1 || fail mysql-start
printf "CREATE USER '%s'@'%%' IDENTIFIED BY '%s';\n" "$RUST_WISDOM_SQL_USER" "$password" | sql >"$private/user.log" 2>&1 || fail mysql-user
source_root="$GITHUB_WORKSPACE/.csharp-reference/100CN/02-开发源码/精灵的诗歌/src/FreshRoot"
feed="$GITHUB_WORKSPACE/.csharp-reference/100CN/构建支持/离线包"
printf '<configuration><packageSources><clear/><add key="offline" value="%s"/></packageSources></configuration>\n' "$feed" >"$private/NuGet.Config"
props=("-p:RestoreConfigFile=$private/NuGet.Config" "-p:RestoreSources=$feed" '-p:NuGetAudit=false' '-p:RestoreAdditionalProjectSources=' '-p:RestoreFallbackFolders=')
run original-build dotnet build "$source_root/FreshRoot.csproj" --nologo -o "$private/original" "${props[@]}"
oracle_props=("-p:CSharpReferenceAssembly=$private/original/FreshRoot.dll" "${props[@]}")
project=tools/csharp-wisdom-pillar-oracle/Oracle.csproj
run oracle-build dotnet build "$project" --nologo "${oracle_props[@]}"
run entry-metadata dotnet run --project "$project" --no-build --no-restore "${oracle_props[@]}" -- --entry-metadata "$private/entry-metadata.json"
grep -Fx 'CSHARP_FD72_WISDOM_ENTRY_METADATA_PASS maps=5 ranges=8 types=3 no-mysql=true' "$private/entry-metadata.log" || fail metadata-marker
cmp "$private/entry-metadata.json" apps/native-host/resources/native-entry/wisdom-entry-catalog.json || fail metadata-bytes
export RUST_AUTH_TEST_PASSWORD="$password"
for mode in flow flow-io; do
  suffix="$(date -u +%Y%m%d%H%M%S%3N)$(printf '%06d' "$RANDOM")"
  source_db="dnf100_wisdom_source_$suffix"; export RUST_WISDOM_DATABASE="dnf100_wisdom_rust_$suffix"
  for database in "$source_db" "$RUST_WISDOM_DATABASE"; do printf "CREATE DATABASE %s; GRANT ALL ON %s.* TO '%s'@'%%';\n" "$database" "$database" "$RUST_WISDOM_SQL_USER"; done | sql >"$private/$mode-db.log" 2>&1 || fail mysql-databases
  export CN100_MYSQL_CONNECTION="Server=127.0.0.1;Port=33360;User ID=$RUST_WISDOM_SQL_USER;Password=$password;Database=$source_db;SSL Mode=None;AllowPublicKeyRetrieval=true"
  export CSHARP_WISDOM_FLOW_JSON="$private/$mode.json"
  run "source-$mode" dotnet run --project "$project" --no-build --no-restore "${oracle_props[@]}" -- "--$mode" "$CSHARP_WISDOM_FLOW_JSON"
  if [[ "$mode" == flow ]]; then
    grep -Fx 'CSHARP_FD72_WISDOM_FLOW_PASS families=2 actual-entry=true actual-kills=true' "$private/source-$mode.log" || fail source-flow-marker
    run native-entry cargo +1.88.0 test --manifest-path apps/native-host/Cargo.toml --test wisdom_entry --locked --offline actual_fd72_wisdom_paid_entry_state_and_complete_packets -- --ignored --exact --nocapture
    grep -Fx 'NATIVE_FD72_WISDOM_ENTRY_PASS families=2 frames=86 source-candidate=true host=false' "$private/native-entry.log" || fail entry-marker
    run native-sql cargo +1.88.0 test --manifest-path apps/native-host/Cargo.toml --test wisdom_entry_sql --locked --offline actual_fd72_wisdom_entry_sql_and_publication_prefixes -- --ignored --exact --nocapture --test-threads=1
    grep -Fx 'NATIVE_FD72_WISDOM_ENTRY_SQL_PASS cases=14 original-debit=true source-bodies-except-rng=true host=false' "$private/native-sql.log" || fail sql-marker
  else
    grep -Fx 'CSHARP_FD72_WISDOM_ENTRY_IO_PASS cases=6 actual-paid-prefix=true' "$private/source-$mode.log" || fail source-io-marker
    run native-io cargo +1.88.0 test --manifest-path apps/native-host/Cargo.toml --test wisdom_entry_io --locked --offline actual_fd72_wisdom_entry_original_send_failures_and_volatile_stages -- --ignored --exact --nocapture --test-threads=1
    grep -Fx 'NATIVE_FD72_WISDOM_ENTRY_IO_PASS cases=6 actual-source-prefix=true source-bodies-except-rng=true host=false' "$private/native-io.log" || fail io-marker
  fi
done
echo 'WISDOM_ENTRY_CI_PASS source=2 source-io=6 entry-frames=86 sql=14 io=6 host=false'
