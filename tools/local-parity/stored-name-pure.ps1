#requires -Version 7.0
[CmdletBinding()]
param(
    [string]$RepoRoot = (Join-Path $PSScriptRoot '../..'),
    [string]$ToolRoot = 'D:/dnf/rust-parity-audit/local-env',
    [string]$DotnetExe = 'C:/Program Files/dotnet/dotnet.exe',
    [string]$OriginalAssembly,
    [string]$OriginalAssemblySha256,
    [string]$PrototypeFixture,
    [string]$PrototypeFixtureSha256,
    [string]$TargetDir = 'D:/dnf/rust-parity-audit/local-env/target-unique-avatar',
    [switch]$Execute
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$pin = 'fd72e69992bcdf9cf46257469944832420df8a28'
if (-not $Execute) {
    Write-Host "LOCAL_STORED_NAME_PLAN source=$pin cases=19 scalar=17 no-mysql=true no-processes-started=true"
    exit 0
}
$exitCode = 1; $lock = $null; $logRoot = $null
$saved = @{}
try {
    $pairs = @(,@($OriginalAssembly,$OriginalAssemblySha256)); if($PrototypeFixture) {$pairs += ,@($PrototypeFixture,$PrototypeFixtureSha256)}
    foreach ($pair in $pairs) {
        if ($pair[1] -cnotmatch '^[a-f0-9]{64}$' -or (Get-FileHash -LiteralPath $pair[0] -Algorithm SHA256).Hash.ToLowerInvariant() -cne $pair[1]) {throw 'Fixture hash'}
    }
    $repo = [IO.Path]::GetFullPath($RepoRoot)
    $logRoot = Join-Path $ToolRoot ('private-stored-name-runs/'+[DateTime]::UtcNow.ToString('yyyyMMddHHmmssfff')+'-'+[Guid]::NewGuid().ToString('N').Substring(0,8))
    $null = [IO.Directory]::CreateDirectory($logRoot)
    $lockRoot = Join-Path $ToolRoot 'locks'; $null = [IO.Directory]::CreateDirectory($lockRoot)
    $lock = [IO.File]::Open((Join-Path $lockRoot 'stored-name-pure.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
    $config = Join-Path $logRoot 'NuGet.Config'
    [IO.File]::WriteAllText($config,'<configuration><packageSources><clear /></packageSources></configuration>')
    $bin = Join-Path $ToolRoot 'rustup/toolchains/1.88.0-x86_64-pc-windows-msvc/bin'
    $envs = @{
        SOURCE_COMMIT=$pin; DOTNET_CLI_HOME=(Join-Path $logRoot 'dotnet-home'); NUGET_PACKAGES=(Join-Path $logRoot 'packages')
        DOTNET_CLI_TELEMETRY_OPTOUT='1'; DOTNET_SKIP_FIRST_TIME_EXPERIENCE='1'; DOTNET_NOLOGO='1'
        RUSTUP_HOME=(Join-Path $ToolRoot 'rustup'); RUSTUP_TOOLCHAIN='1.88.0-x86_64-pc-windows-msvc'
        RUSTC=(Join-Path $bin 'rustc.exe'); RUSTDOC=(Join-Path $bin 'rustdoc.exe'); CARGO_HOME=(Join-Path $ToolRoot 'cargo')
        CARGO_TARGET_DIR=$TargetDir; CARGO_INCREMENTAL='0'; CARGO_BUILD_JOBS='2'; CARGO_PROFILE_DEV_DEBUG='0'; CARGO_PROFILE_TEST_DEBUG='0'
        CSHARP_STORED_NAME_JSON=(Join-Path $logRoot 'source.json'); PATH=($bin+';'+$env:PATH)
    }
    foreach($key in $envs.Keys) {$saved[$key]=[Environment]::GetEnvironmentVariable($key);[Environment]::SetEnvironmentVariable($key,$envs[$key])}
    if ((& $DotnetExe --version) -notmatch '^10\.') {throw 'Pinned .NET10 required'}
    $project = Join-Path $repo 'tools/csharp-stored-name-oracle/Oracle.csproj'
    $properties = @(("-p:CSharpReferenceAssembly=$OriginalAssembly"),'-p:NuGetAudit=false','-p:UseArtifactsOutput=true',('-p:ArtifactsPath='+(Join-Path $logRoot 'artifacts')))
    & $DotnetExe restore $project --configfile $config @properties *> (Join-Path $logRoot 'restore.log')
    if ($LASTEXITCODE) {throw 'Original oracle restore'}
    $inputArgument=if($PrototypeFixture){$PrototypeFixture}else{'--pure'}
    & $DotnetExe run --project $project --no-restore @properties -- $inputArgument $env:CSHARP_STORED_NAME_JSON *> (Join-Path $logRoot 'source.log')
    if ($LASTEXITCODE -or -not (Select-String -LiteralPath (Join-Path $logRoot 'source.log') -SimpleMatch 'CSHARP_STORED_NAME_PURE_PASS cases=19 source-roster=true actor-bound128=true write-admission12=true' -Quiet)) {throw 'Original oracle parity'}
    Push-Location $repo
    try {
        & (Join-Path $bin 'cargo.exe') test --manifest-path apps/native-host/Cargo.toml --test stored_name --locked --offline actual_fd72_stored_name_display_and_write_admission -- --ignored --exact --nocapture --test-threads=1 *> (Join-Path $logRoot 'native.log')
    } finally {Pop-Location}
    if ($LASTEXITCODE -or -not (Select-String -LiteralPath (Join-Path $logRoot 'native.log') -SimpleMatch 'NATIVE_STORED_NAME_PURE_PASS source=19 scalar=17 invalid-utf16=2 roster=true actor-bound128=true write-admission12=true' -Quiet)) {throw 'Native display parity'}
    [IO.File]::WriteAllText((Join-Path $logRoot 'summary.json'),(@{Status='passed';SourceCommit=$pin;SourceCases=19;NativeScalarCases=17;InvalidUtf16Evidence=2;SourceSha256=(Get-FileHash -LiteralPath $env:CSHARP_STORED_NAME_JSON -Algorithm SHA256).Hash.ToLowerInvariant();OriginalAssemblySha256=$OriginalAssemblySha256;PrototypeFixtureSha256=$PrototypeFixtureSha256;NoMysql=$true} | ConvertTo-Json))
    Write-Host 'LOCAL_STORED_NAME_PASS source=19 scalar=17 invalid-utf16=2 no-mysql=true'
    $exitCode=0
} catch {
    if($logRoot) {[IO.File]::WriteAllText((Join-Path $logRoot 'failure.txt'),$_.Exception.GetType().Name)}
    Write-Host ('LOCAL_STORED_NAME_FAIL type='+$_.Exception.GetType().Name)
} finally {
    foreach($key in $saved.Keys) {[Environment]::SetEnvironmentVariable($key,$saved[$key])}
    if($lock) {$lock.Dispose()}
}
exit $exitCode
