#requires -Version 7.0
[CmdletBinding()]
param(
    [string] $CSharpCheckout = 'D:/dnf/rust-parity-audit/csharp-dev-20261229',
    [string] $LocalEnvironmentRoot = 'D:/dnf/rust-parity-audit/local-env',
    [string] $PublicNugetFeed,
    [string] $DotnetExecutable,
    [string] $RustToolchainDirectory,
    [string] $CargoCacheDirectory,
    [string] $CargoTargetDirectory
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if (-not $IsWindows) { throw 'This entry point requires Windows PowerShell 7.' }
$sourcePin = 'c1a8d2be81b08db83ca07f8595bc9188253f1f09'
$repository = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$sourceCheckout = (Resolve-Path -LiteralPath $CSharpCheckout).Path
$toolRoot = (Resolve-Path -LiteralPath $LocalEnvironmentRoot).Path
if (-not $PublicNugetFeed) { $PublicNugetFeed = Join-Path $toolRoot 'nuget-feed' }
if (-not $DotnetExecutable) { $DotnetExecutable = Join-Path $toolRoot 'dotnet/dotnet.exe' }
if (-not $RustToolchainDirectory) { $RustToolchainDirectory = Join-Path $toolRoot 'rustup/toolchains/1.88.0-x86_64-pc-windows-msvc/bin' }
if (-not $CargoCacheDirectory) { $CargoCacheDirectory = Join-Path $toolRoot 'cargo' }
if (-not $CargoTargetDirectory) { $CargoTargetDirectory = Join-Path $toolRoot 'target' }
$dotnet = (Resolve-Path -LiteralPath $DotnetExecutable).Path
$cargo = (Resolve-Path -LiteralPath (Join-Path $RustToolchainDirectory 'cargo.exe')).Path
$rustc = (Resolve-Path -LiteralPath (Join-Path $RustToolchainDirectory 'rustc.exe')).Path
$feed = (Resolve-Path -LiteralPath $PublicNugetFeed).Path
$project = Join-Path $PSScriptRoot 'Oracle.csproj'
$sourceRoot = Join-Path $sourceCheckout '100CN/02-开发源码/精灵的诗歌/src/FreshRoot'
$manifest = Join-Path $repository 'apps/native-host/Cargo.toml'
$sourceProperty = "-p:CSharpSourceRoot=$sourceRoot"
$phase = 'prepare'
$lock = $null
$previousEnvironment = @{}
$work = Join-Path $toolRoot ('runs/switch-c1-pure-' + [Guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($work) | Out-Null
$log = Join-Path $work 'private.log'
$metadata = Join-Path $work 'switch-c1-pure.json'

function Assert-SourcePin {
    $head = & git -C $sourceCheckout rev-parse HEAD 2>> $log
    if ($LASTEXITCODE -ne 0 -or $head -ne $sourcePin) { throw 'Pinned CSharp checkout required.' }
    $dirty = & git -C $sourceCheckout status --porcelain --untracked-files=normal 2>> $log
    if ($LASTEXITCODE -ne 0 -or $dirty) { throw 'Clean pinned CSharp checkout required.' }
}
function Invoke-Private([string] $File, [string[]] $Arguments) {
    & $File @Arguments >> $log 2>&1
    if ($LASTEXITCODE -ne 0) { throw 'Focused pure command failed; inspect the local private log.' }
}
function Set-ProcessEnvironment([string] $Name, [string] $Value) {
    if (-not $previousEnvironment.ContainsKey($Name)) { $previousEnvironment[$Name] = [Environment]::GetEnvironmentVariable($Name, 'Process') }
    [Environment]::SetEnvironmentVariable($Name, $Value, 'Process')
}

try {
    Assert-SourcePin
    # Reuse only the four public, hash-pinned packages already documented in
    # tools/local-toolchain-bootstrap. No user NuGet config/cache is copied.
    $packages = @(
        @('npgsql', '9.0.3', 'nOuOWgxLAM+FR5cjROLgOaxY9P/FifQTYY8/yEc/CSd+Bppg1hAjVR959uZCjXRjAz2tM0uy6D8oFXdJqUxW+A=='),
        @('mysqlconnector', '3.0.0', 'FGVX3nevLZo2gfTRVwKBmldhDam9OewwBP0Y8sXKHSquKcE7BDHfs8CRVkcWrW+rxAE8b1l/t3dYcm4cfIMYRg=='),
        @('microsoft.extensions.logging.abstractions', '10.0.15', 'BxDcU6n0HWlprUFwWrpkNocsSmojQT9hb+mwDqKdk3CtwTuynGPM0zmRLoWXrE7Z/6QYK5TAVcGLPRp/qukYBg=='),
        @('microsoft.extensions.dependencyinjection.abstractions', '10.0.15', '/BgAnpJqGZShUhmN819eO638XinCiSfAhd6msE/Wa3Hp18bj+9YpV7PQiZRXtUYlEWy+fuR8dKCGDxuTtmG1Tw==')
    )
    $isolatedFeed = Join-Path $work 'public-feed'
    [IO.Directory]::CreateDirectory($isolatedFeed) | Out-Null
    foreach ($package in $packages) {
        $name = "$($package[0]).$($package[1]).nupkg"
        $path = Join-Path $feed $name
        $packageHasher = [Security.Cryptography.SHA512]::Create()
        try { $actualHash = [Convert]::ToBase64String($packageHasher.ComputeHash([IO.File]::ReadAllBytes($path))) }
        finally { $packageHasher.Dispose() }
        if ($actualHash -cne $package[2]) { throw 'Public offline package hash mismatch.' }
        Copy-Item -LiteralPath $path -Destination (Join-Path $isolatedFeed $name)
    }
    $nugetConfig = Join-Path $work 'NuGet.Config'
    $escapedFeed = [Security.SecurityElement]::Escape($isolatedFeed)
    [IO.File]::WriteAllText($nugetConfig, "<configuration><packageSources><clear/><add key=`"project-public-offline`" value=`"$escapedFeed`"/></packageSources><fallbackPackageFolders><clear/></fallbackPackageFolders></configuration>", [Text.UTF8Encoding]::new($false))
    $cache = Join-Path $work 'nuget-packages'
    Set-ProcessEnvironment 'NUGET_PACKAGES' $cache
    Set-ProcessEnvironment 'NUGET_PLUGIN_PATHS' ''
    Set-ProcessEnvironment 'NUGET_FALLBACK_PACKAGES' ''
    Set-ProcessEnvironment 'NUGET_HTTP_CACHE_PATH' (Join-Path $work 'nuget-http')
    Set-ProcessEnvironment 'NUGET_SCRATCH' (Join-Path $work 'nuget-scratch')
    Set-ProcessEnvironment 'DOTNET_ROOT' (Split-Path -Parent $dotnet)
    Set-ProcessEnvironment 'DOTNET_CLI_HOME' (Join-Path $work 'dotnet-home')
    Set-ProcessEnvironment 'DOTNET_CLI_TELEMETRY_OPTOUT' '1'
    Set-ProcessEnvironment 'DOTNET_SKIP_FIRST_TIME_EXPERIENCE' '1'
    Set-ProcessEnvironment 'DOTNET_NOLOGO' '1'
    Set-ProcessEnvironment 'CARGO_HOME' ([IO.Path]::GetFullPath($CargoCacheDirectory))
    Set-ProcessEnvironment 'CARGO_TARGET_DIR' ([IO.Path]::GetFullPath($CargoTargetDirectory))
    Set-ProcessEnvironment 'RUSTC' $rustc
    $sdkVersion = (& $dotnet --version 2>> $log).Trim()
    if ($LASTEXITCODE -ne 0 -or $sdkVersion -notmatch '^10\.0\.[0-9]+$') { throw 'Local .NET 10 SDK required.' }
    $rustVersion = (& $rustc --version 2>> $log).Trim()
    if ($LASTEXITCODE -ne 0 -or $rustVersion -notmatch '^rustc 1\.88\.0 ') { throw 'Local Rust 1.88.0 required.' }
    $lockDirectory = Join-Path $toolRoot 'locks'
    [IO.Directory]::CreateDirectory($lockDirectory) | Out-Null
    $lock = [IO.File]::Open((Join-Path $lockDirectory 'freshroot-c1-build.lock'), [IO.FileMode]::OpenOrCreate, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)
    $phase = 'offline_restore'
    Invoke-Private $dotnet @('restore', $project, '--configfile', $nugetConfig, '--packages', $cache, '--disable-parallel', '-p:NuGetAudit=false', $sourceProperty)
    $phase = 'source_build'
    Invoke-Private $dotnet @('build', $project, '--no-restore', '--configuration', 'Release', '--nologo', $sourceProperty)
    $phase = 'source_pure'
    Invoke-Private $dotnet @('run', '--project', $project, '--no-build', '--no-restore', '--configuration', 'Release', $sourceProperty, '--', '--pure', $metadata)
    Assert-SourcePin
    $lock.Dispose();$lock = $null
    $data = [IO.File]::ReadAllText($metadata) | ConvertFrom-Json
    if ($data.SourceCommit -ne $sourcePin -or $data.Pure -ne $true -or $data.Full.Count -ne 43) { throw 'Original pure metadata shape mismatch.' }
    if (-not (Select-String -LiteralPath $log -SimpleMatch 'CSHARP_SWITCH_C1_PURE_PASS full=43 targets=38 original-switch-packet=true mysql=false' -Quiet)) { throw 'Original pure marker missing.' }
    $hash = (Get-FileHash -LiteralPath $metadata -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText((Join-Path $work 'switch-c1-pure.sha256'), "$hash  switch-c1-pure.json`n", [Text.UTF8Encoding]::new($false))
    Write-Output "LOCAL_SWITCH_C1_SOURCE_PURE_PASS full=43 source=$sourcePin sha256=$hash"
    $phase = 'rust_pure'
    Set-ProcessEnvironment 'CSHARP_SWITCH_C1_PURE_JSON' $metadata
    Invoke-Private $cargo @('test', '--manifest-path', $manifest, '--locked', '--offline', '--test', 'skill_switch_c1_pure', 'actual_csharp_c1_switch_pure_serialization', '--', '--ignored', '--exact', '--nocapture', '--test-threads=1')
    if (-not (Select-String -LiteralPath $log -SimpleMatch 'NATIVE_SWITCH_C1_PURE_PASS full=43 targets=38 legacy-upgrade=true original-deltas=true mysql=false tcp=false' -Quiet)) { throw 'Rust pure marker missing.' }
    if (-not (Select-String -LiteralPath $log -SimpleMatch 'test result: ok. 1 passed; 0 failed; 0 ignored;' -Quiet)) { throw 'One exact Rust pure result required.' }
    Assert-SourcePin
    $rustCommit = (& git -C $repository rev-parse HEAD 2>> $log).Trim()
    if ($LASTEXITCODE -ne 0) { throw 'Rust commit identity required.' }
    [IO.File]::WriteAllText((Join-Path $work 'summary.txt'), "mode=pure`nfull=43`nsource_commit=$sourcePin`nrust_commit=$rustCommit`nsha256=$hash`nmysql=false`ntcp=false`nwhole_flow_verified=false`n", [Text.UTF8Encoding]::new($false))
    Write-Output "LOCAL_SWITCH_C1_RUST_PURE_PASS full=43 sha256=$hash mysql=false tcp=false"
    Write-Output "Pure metadata and integrity receipt: $work"
}
catch {
    Write-Output "LOCAL_SWITCH_C1_PURE_FAIL phase=$phase"
    Write-Output "Local diagnostics directory: $work"
    throw 'Focused pure preflight failed; the local run directory retains bounded diagnostics.'
}
finally {
    if ($lock) { $lock.Dispose() }
    foreach ($name in $previousEnvironment.Keys) { [Environment]::SetEnvironmentVariable($name, $previousEnvironment[$name], 'Process') }
}
