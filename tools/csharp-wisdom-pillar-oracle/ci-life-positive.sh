#!/usr/bin/env bash
set -Eeuo pipefail
umask 077
private="$(mktemp -d "${RUNNER_TEMP:-/tmp}/native-wisdom-life-positive-XXXXXX")"
cid=''; label="native-wisdom-life-positive-$GITHUB_RUN_ID-$GITHUB_RUN_ATTEMPT"
cleanup() {
  if [[ -n "$cid" ]] && [[ "$(docker inspect --format '{{index .Config.Labels "dof100-audit"}}' "$cid")" == "$label" ]]; then docker rm -f "$cid" >/dev/null; fi
  rm -rf -- "$private"
}
trap cleanup EXIT
fail() { printf 'WISDOM_LIFE_POSITIVE_CI_FAIL category=%s\n' "$1"; exit 1; }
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
run format rustfmt +1.88.0 --edition 2024 --config skip_children=true --check apps/native-host/src/game.rs apps/native-host/src/game_wisdom.rs apps/native-host/src/tutorial_life.rs apps/native-host/src/wisdom_pillar.rs apps/native-host/src/wisdom_pillar/life.rs apps/native-host/src/wisdom_pillar/dispatch.rs apps/native-host/tests/wisdom_life_sql.rs apps/native-host/tests/wisdom_life_tcp.rs
run fetch cargo +1.88.0 fetch --manifest-path apps/native-host/Cargo.toml --locked
run check-tests cargo +1.88.0 check --manifest-path apps/native-host/Cargo.toml --tests --locked --offline
run clippy cargo +1.88.0 clippy --manifest-path apps/native-host/Cargo.toml --lib --test wisdom_life_sql --test wisdom_life_tcp --locked --offline -- -D warnings
run whitespace git diff --check
echo 'WISDOM_LIFE_POSITIVE_CI_BUILD_PASS rust=1.88.0 all-tests-compile=true'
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
export RUST_AUTH_TEST_PASSWORD="$password"
new_database() {
  local role="$1" suffix
  suffix="$(date -u +%Y%m%d%H%M%S%3N)$(printf '%06d' "$RANDOM")"
  database="dnf100_wisdom_${role}_$suffix"
  printf "CREATE DATABASE %s; GRANT ALL ON %s.* TO '%s'@'%%';\n" "$database" "$database" "$RUST_WISDOM_SQL_USER" | sql >"$private/create-$database.log" 2>&1 || fail mysql-database
}
native() {
  local test="$1" exact="$2" marker="$3"
  new_database rust; export RUST_WISDOM_DATABASE="$database"
  run "native-$test-$exact" cargo +1.88.0 test --manifest-path apps/native-host/Cargo.toml --test "$test" --locked --offline "$exact" -- --ignored --exact --nocapture
  grep -Fx "$marker" "$private/native-$test-$exact.log" || fail native-marker
}
source_case() {
  local mode="$1" marker="$2"
  new_database source
  export CN100_MYSQL_CONNECTION="Server=127.0.0.1;Port=33360;User ID=$RUST_WISDOM_SQL_USER;Password=$password;Database=$database;SSL Mode=None;AllowPublicKeyRetrieval=true"
  export CSHARP_WISDOM_FLOW_JSON="$private/$mode.json"
  run "source-$mode" dotnet run --project "$project" --no-build --no-restore "${oracle_props[@]}" -- "--$mode" "$CSHARP_WISDOM_FLOW_JSON"
  grep -Fx "$marker" "$private/source-$mode.log" || fail source-marker
}
source_case life-positive 'CSHARP_FD72_WISDOM_LIFE_POSITIVE_PASS families=2 actual-pool-commit=true paid-reentry=true c7-reselect=true'
native wisdom_life_sql actual_fd72_wisdom_life_original_sql 'NATIVE_FD72_WISDOM_LIFE_POSITIVE_SQL_PASS families=2 commands=18 pool23=true full-raw-state=true repeat-zero-write=true'
native wisdom_life_tcp actual_fd72_wisdom_life_paid_reentry_tcp 'NATIVE_FD72_WISDOM_LIFE_POSITIVE_TCP_PASS families=2 paid-entries=4 life-commands=18 c7-reselect=true original13=true pool23=true'
echo 'WISDOM_LIFE_POSITIVE_CI_PASS source=2 sql=18 tcp=2 actual-shared-pool=true death-preserved=true'
