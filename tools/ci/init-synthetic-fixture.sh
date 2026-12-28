#!/usr/bin/env bash
# Generates a job-scoped synthetic login secret. No checked-in fallback and
# no reuse of database or production credentials.
set -euo pipefail
set +x
umask 077
test "${GITHUB_ACTIONS:-}" = true
: "${GITHUB_ENV:?runner environment file required}"
fixture_secret="$(openssl rand -hex 16)"
[[ "$fixture_secret" =~ ^[0-9a-f]{32}$ ]]
printf '::add-mask::%s\n' "$fixture_secret"
printf 'CN100_SYNTHETIC_LOGIN_SECRET=%s\n' "$fixture_secret" >> "$GITHUB_ENV"
unset fixture_secret
