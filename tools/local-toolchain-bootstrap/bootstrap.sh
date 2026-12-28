#!/usr/bin/env bash
# Explicit local-only recovery of the pinned preflight toolchain.
set -euo pipefail
umask 077

rust_version=1.88.0
rustup_version=1.29.4
rustup_sha=dd881cd289f588cae10e098b675fe77e2dc66cba7246a2ef2381f33a0f363c13
dotnet_version=10.0.405
dotnet_sha=04194d97c08e371b9a91fa0617ad23dc6b228d3f7c776201c01af1433d569f95f3f30c88c6617c3bbc70f54eb8b4c4333a8b02bdb3ec80fb684dce54e2a37da5
source_commit=68d38fbd5e2a26e6cbef6a500325a27299ddac1f

packages=(
    'npgsql|9.0.3|nOuOWgxLAM+FR5cjROLgOaxY9P/FifQTYY8/yEc/CSd+Bppg1hAjVR959uZCjXRjAz2tM0uy6D8oFXdJqUxW+A=='
    'mysqlconnector|3.0.0|FGVX3nevLZo2gfTRVwKBmldhDam9OewwBP0Y8sXKHSquKcE7BDHfs8CRVkcWrW+rxAE8b1l/t3dYcm4cfIMYRg=='
    'microsoft.extensions.logging.abstractions|10.0.15|BxDcU6n0HWlprUFwWrpkNocsSmojQT9hb+mwDqKdk3CtwTuynGPM0zmRLoWXrE7Z/6QYK5TAVcGLPRp/qukYBg=='
    'microsoft.extensions.dependencyinjection.abstractions|10.0.15|/BgAnpJqGZShUhmN819eO638XinCiSfAhd6msE/Wa3Hp18bj+9YpV7PQiZRXtUYlEWy+fuR8dKCGDxuTtmG1Tw=='
)

die() { printf 'Local bootstrap: %s\n' "$1" >&2; exit 1; }
usage() {
    printf '%s\n' 'usage: bootstrap.sh plan|rust|dotnet|nuget|verify /path/to/local-toolchains' \
        '       bootstrap.sh verify-source /path/to/authorized/csharp-checkout' >&2
    exit 2
}
[[ $# == 2 ]] || usage
step=$1
case "$step" in plan|rust|dotnet|nuget|verify|verify-source) ;; *) usage ;; esac
[[ "$(uname -s)" == Linux && "$(uname -m)" == x86_64 ]] || die 'Only Linux x86_64 is supported.'
if [[ "$step" == verify-source ]]; then
    checkout=$(cd -- "$2" && pwd -P)
    top=$(GIT_OPTIONAL_LOCKS=0 git -C "$checkout" rev-parse --show-toplevel) || die 'Invalid C# checkout.'
    head=$(GIT_OPTIONAL_LOCKS=0 git -C "$checkout" rev-parse HEAD) || die 'Invalid C# checkout.'
    status=$(GIT_OPTIONAL_LOCKS=0 git -C "$checkout" status --porcelain --untracked-files=normal) || die 'Cannot check source.'
    [[ "$top" == "$checkout" && "$head" == "$source_commit" && -z "$status" &&
       -f "$checkout/100CN/02-开发源码/精灵的诗歌/src/FreshRoot/FreshRoot.csproj" ]] || die 'C# checkout must be the exact clean pinned source.'
    printf 'LOCAL_CSHARP_SOURCE_PASS commit=%s\n' "$source_commit"
    exit 0
fi

[[ ! -L "$2" ]] || die 'Tool directory must not be a symlink.'
root=$(realpath -m -- "$2")
case "$root" in
    /|/usr|/usr/*|/etc|/etc/*|/bin|/bin/*|/sbin|/sbin/*|/lib|/lib/*|/lib64|/lib64/*|/boot|/boot/*|/sys|/sys/*|/proc|/proc/*|/dev|/dev/*|/var|/var/*|/opt|/opt/*|/root|/root/*)
        die 'Select a local workspace tool directory, not a system directory.'
        ;;
esac
if [[ "$step" == plan ]]; then
    printf 'Local explicit steps only: rust=%s rustup=%s dotnet=%s nuget=%s csharp=%s\n' \
        "$rust_version" "$rustup_version" "$dotnet_version" "${#packages[@]}" "$source_commit"
    printf '%s\n' 'plan makes no changes; choose rust, dotnet, nuget, verify, or verify-source explicitly.'
    exit 0
fi

marker="$root/.dof100-local-bootstrap-v1"
lock="$root/.bootstrap-lock"
partial=
stage=
locked=false
cleanup() {
    local rc=$?
    trap - EXIT
    if [[ -n "$partial" && -f "$partial" ]]; then rm -f -- "$partial" || rc=1; fi
    if [[ -n "$stage" && -d "$stage" ]]; then rm -rf -- "$stage" || rc=1; fi
    if "$locked"; then rmdir -- "$lock" || rc=1; fi
    exit "$rc"
}
trap cleanup EXIT

ensure_dir() {
    [[ ! -L "$1" ]] || die 'A tool subdirectory is a symlink.'
    if [[ ! -e "$1" ]]; then mkdir -- "$1"; fi
    [[ -d "$1" ]] || die 'A tool subdirectory is not a directory.'
}
prepare_managed_root() {
    if [[ ! -e "$root" ]]; then
        [[ -d "$(dirname -- "$root")" ]] || die 'Parent directory must already exist.'
        mkdir -- "$root"
    fi
    [[ -d "$root" && ! -L "$root" && -O "$root" ]] || die 'Tool directory must be a local directory owned by this user.'
    if [[ -e "$marker" || -L "$marker" ]]; then
        [[ -f "$marker" && ! -L "$marker" && "$(cat -- "$marker")" == 'dof100-local-bootstrap-v1' ]] ||
            die 'Unrecognized tool directory marker.'
    else
        [[ -z "$(find "$root" -mindepth 1 -maxdepth 1 -print -quit)" ]] ||
            die 'Non-empty unmarked directory: refuse to install or overwrite. Use verify for a trusted existing installation.'
        (set -o noclobber; printf '%s\n' 'dof100-local-bootstrap-v1' >"$marker") ||
            die 'Could not create ownership marker.'
    fi
    mkdir -- "$lock" || die 'Another bootstrap step is running or left a lock; inspect locally before removing it.'
    locked=true
}
checksum() {
    local type=$1 file=$2
    case "$type" in
        sha256) sha256sum -- "$file" | cut -d' ' -f1 ;;
        sha512) sha512sum -- "$file" | cut -d' ' -f1 ;;
        sha512b64) openssl dgst -sha512 -binary "$file" | base64 -w0 ;;
        *) return 1 ;;
    esac
}
require_hash() {
    local type=$1 file=$2 expected=$3
    [[ -f "$file" && ! -L "$file" ]] || die "Missing regular verified file: $(basename -- "$file")"
    [[ "$(checksum "$type" "$file")" == "$expected" ]] ||
        die "Checksum mismatch (not overwritten): $(basename -- "$file")"
}
download_verified() {
    local url=$1 file=$2 type=$3 expected=$4
    if [[ -e "$file" || -L "$file" ]]; then
        require_hash "$type" "$file" "$expected"
        printf 'LOCAL_CACHE_VERIFIED %s\n' "$(basename -- "$file")"
        return
    fi
    partial=$(mktemp "$(dirname -- "$file")/.download.XXXXXXXX")
    curl -q --proto '=https' --proto-redir '=https' --fail --location --silent --show-error \
        --connect-timeout 20 --retry 2 --max-time 1800 --output "$partial" "$url"
    require_hash "$type" "$partial" "$expected"
    [[ ! -e "$file" && ! -L "$file" ]] || die 'Destination changed during download.'
    mv -T -- "$partial" "$file"
    partial=
    printf 'LOCAL_DOWNLOAD_VERIFIED %s\n' "$(basename -- "$file")"
}

rustup_init="$root/download/rustup-init"
sdk_archive="$root/download/dotnet-sdk-$dotnet_version-linux-x64.tar.gz"
rust_bin="$root/rustup/toolchains/$rust_version-x86_64-unknown-linux-gnu/bin"
dotnet_bin="$root/dotnet/dotnet"
export RUSTUP_HOME="$root/rustup" CARGO_HOME="$root/cargo"
export RUSTUP_DIST_SERVER=https://static.rust-lang.org RUSTUP_UPDATE_ROOT=https://static.rust-lang.org/rustup
export DOTNET_ROOT="$root/dotnet" DOTNET_CLI_HOME="$root/dotnet-home"
export DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_SKIP_FIRST_TIME_EXPERIENCE=1 DOTNET_NOLOGO=1
export DOTNET_CLI_WORKLOAD_UPDATE_NOTIFY_DISABLE=true DOTNET_MULTILEVEL_LOOKUP=0
export NUGET_PACKAGES="$root/nuget"

verify_rust() {
    local actual
    [[ -x "$rust_bin/rustc" && -x "$rust_bin/cargo" && -x "$rust_bin/rustfmt" && -x "$rust_bin/clippy-driver" ]] ||
        die 'Rust toolchain/components missing; install the explicit rust step.'
    actual=$("$rust_bin/rustc" --version)
    [[ "$actual" == "rustc $rust_version "* ]] || die 'Rust version mismatch.'
    actual=$("$rust_bin/cargo" --version)
    [[ "$actual" == "cargo $rust_version "* ]] || die 'Cargo version mismatch.'
    actual=$("$rust_bin/rustfmt" --version)
    [[ "$actual" == "rustfmt 1.8.0-stable "* ]] || die 'Rustfmt version mismatch.'
    actual=$("$rust_bin/clippy-driver" --version)
    [[ "$actual" == "clippy 0.1.88 "* ]] || die 'Clippy version mismatch.'
    printf 'LOCAL_RUST_PASS version=%s components=rustfmt,clippy\n' "$rust_version"
}
verify_dotnet() {
    [[ -x "$dotnet_bin" && -d "$root/dotnet-home" && ! -L "$root/dotnet-home" ]] ||
        die '.NET SDK/local CLI home missing; install the explicit dotnet step.'
    local actual
    actual=$(cd -- "$root" && "$dotnet_bin" --version)
    [[ "$actual" == "$dotnet_version" ]] || die '.NET SDK version mismatch.'
    printf 'LOCAL_DOTNET_PASS version=%s\n' "$dotnet_version"
}
nuget_step() {
    local row id ver hash file url
    for row in "${packages[@]}"; do
        IFS='|' read -r id ver hash <<<"$row"
        file="$root/nuget-feed/$id.$ver.nupkg"
        if [[ "$step" == verify ]]; then
            require_hash sha512b64 "$file" "$hash"
        else
            url="https://api.nuget.org/v3-flatcontainer/$id/$ver/$id.$ver.nupkg"
            download_verified "$url" "$file" sha512b64 "$hash"
        fi
    done
    printf 'LOCAL_NUGET_PASS packages=%s\n' "${#packages[@]}"
}

if [[ "$step" == verify ]]; then
    # Explicit read-only check of a trusted local install, even if the
    # previous recovery predates this script's ownership marker.
    [[ -d "$root" && -O "$root" && ! -L "$root" ]] || die 'Select a trusted existing local installation.'
    for dir in download rustup rustup/toolchains dotnet dotnet-home nuget-feed; do
        [[ -d "$root/$dir" && ! -L "$root/$dir" ]] || die 'Trusted tool layout is missing or linked.'
    done
    require_hash sha256 "$rustup_init" "$rustup_sha"
    require_hash sha512 "$sdk_archive" "$dotnet_sha"
    verify_rust
    verify_dotnet
    nuget_step
    exit 0
fi

prepare_managed_root
ensure_dir "$root/download"
case "$step" in
    rust)
        ensure_dir "$root/rustup"
        ensure_dir "$root/cargo"
        ensure_dir "$root/cargo/bin"
        ensure_dir "$root/rustup/toolchains"
        download_verified "https://static.rust-lang.org/rustup/archive/$rustup_version/x86_64-unknown-linux-gnu/rustup-init" \
            "$rustup_init" sha256 "$rustup_sha"
        if [[ -d "$(dirname -- "$rust_bin")" ]]; then
            verify_rust
            exit 0
        fi
        if [[ -e "$root/cargo/bin/rustup" || -L "$root/cargo/bin/rustup" ]]; then
            require_hash sha256 "$root/cargo/bin/rustup" "$rustup_sha"
        else
            chmod 700 -- "$rustup_init"
            "$rustup_init" -y --no-modify-path --default-toolchain none --profile minimal
            require_hash sha256 "$root/cargo/bin/rustup" "$rustup_sha"
        fi
        "$root/cargo/bin/rustup" toolchain install "$rust_version" --profile minimal \
            --component rustfmt --component clippy --no-self-update --no-update
        verify_rust
        ;;
    dotnet)
        ensure_dir "$root/dotnet-home"
        download_verified "https://builds.dotnet.microsoft.com/dotnet/Sdk/$dotnet_version/dotnet-sdk-$dotnet_version-linux-x64.tar.gz" \
            "$sdk_archive" sha512 "$dotnet_sha"
        if [[ -e "$root/dotnet" || -L "$root/dotnet" ]]; then
            [[ -d "$root/dotnet" && ! -L "$root/dotnet" ]] || die 'Existing .NET path is not a regular directory.'
            verify_dotnet
            exit 0
        fi
        stage=$(mktemp -d "$root/.dotnet-stage.XXXXXXXX")
        tar -xzf "$sdk_archive" -C "$stage"
        [[ -x "$stage/dotnet" && ! -e "$root/dotnet" && ! -L "$root/dotnet" ]] ||
            die 'SDK extract failed or destination changed.'
        mv -T -- "$stage" "$root/dotnet"
        stage=
        verify_dotnet
        ;;
    nuget)
        ensure_dir "$root/nuget"
        ensure_dir "$root/nuget-feed"
        nuget_step
        ;;
esac
