#requires -Version 7.0
[CmdletBinding()]
param(
    [string]$ToolRoot = 'D:/dnf/rust-parity-audit/local-env',
    [string]$RepoRoot = (Join-Path $PSScriptRoot '../..'),
    [string]$CSharpRepo = 'D:/dnf/rust-parity-audit/csharp-fd72-20261229',
    [string]$MysqlBin,
    [string]$AdminDefaultsFile,
    [string]$DotnetExe,
    [string]$PublicNugetFeed,
    [string]$CargoTargetDir,
    [ValidateRange(1,600)][int]$SourceLockWaitSeconds=180,
    [string]$CSharpReferenceAssembly,
    [string]$SourceFixture,
    [string]$SourceFixtureSha256,
    [string]$SourceFixtureProducer,
    [switch]$SourceOnly,
    [switch]$Publication,
    [switch]$Legacy,
    [switch]$Execute,
    [switch]$Plan
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$SourcePin = 'fd72e69992bcdf9cf46257469944832420df8a28'
$script:Secrets = [Collections.Generic.List[string]]::new()
$script:Environment = @{}
$script:LogRoot = $null
$script:Stage = 'plan'
$script:ServerUuid = $null
$script:AdminArguments = @()
$script:CreatedSchemas = [Collections.Generic.List[string]]::new()
$script:CreatedUser = $false
$script:SourceDb = $null
$script:RustDb = $null
$script:AuditUser = $null
$script:Summary = [ordered]@{ Schema = 1; SourceCommit = $SourcePin; Status = 'not-run'; ResourcesCleaned = $false }
$suiteLock = $null
$sourceLock = $null
$exitCode = 1

function Fail([string]$Category) { throw [InvalidOperationException]::new("CLASSIC_LOCAL_CATEGORY=$Category") }
function FullPath([string]$Value) { [IO.Path]::GetFullPath($Value) }
function RandomHex([int]$Bytes) {
    $value = [byte[]]::new($Bytes)
    [Security.Cryptography.RandomNumberGenerator]::Fill($value)
    [Convert]::ToHexString($value).ToLowerInvariant()
}
function Redact([string]$Text) {
    foreach ($secret in $script:Secrets) { if ($secret.Length -gt 0) { $Text = $Text.Replace($secret, '[redacted]') } }
    $Text
}
function PrivateDirectory([string]$Path) {
    $null = [IO.Directory]::CreateDirectory($Path)
    $directory = [IO.DirectoryInfo]::new($Path)
    # Persist Access/DACL only; do not request SeSecurityPrivilege on re-entry.
    $acl = [IO.FileSystemAclExtensions]::GetAccessControl($directory, [Security.AccessControl.AccessControlSections]::Access)
    $inherit = [Security.AccessControl.InheritanceFlags]'ContainerInherit,ObjectInherit'
    $propagate = [Security.AccessControl.PropagationFlags]::None
    $allow = [Security.AccessControl.AccessControlType]::Allow
    $rights = [Security.AccessControl.FileSystemRights]::FullControl
    $sids = @([Security.Principal.WindowsIdentity]::GetCurrent().User, [Security.Principal.SecurityIdentifier]::new('S-1-5-18'))
    $wanted = @($sids | ForEach-Object Value | Select-Object -Unique)
    $rules = @($acl.GetAccessRules($true, $true, [Security.Principal.SecurityIdentifier]))
    $present = @($rules | ForEach-Object { $_.IdentityReference.Value } | Select-Object -Unique)
    $exact = $acl.AreAccessRulesProtected -and $rules.Count -eq $wanted.Count -and $present.Count -eq $wanted.Count
    foreach ($rule in $rules) {
        if ($rule.IsInherited -or $rule.IdentityReference.Value -notin $wanted -or $rule.AccessControlType -ne $allow -or $rule.FileSystemRights -ne $rights -or $rule.InheritanceFlags -ne $inherit -or $rule.PropagationFlags -ne $propagate) { $exact = $false }
    }
    if ($exact) { return }
    $acl.SetAccessRuleProtection($true, $false)
    foreach ($rule in @($acl.GetAccessRules($true, $false, [Security.Principal.SecurityIdentifier]))) { $acl.RemoveAccessRuleSpecific($rule) }
    foreach ($sid in $sids) { $acl.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new($sid, 'FullControl', $inherit, $propagate, $allow)) }
    [IO.FileSystemAclExtensions]::SetAccessControl($directory, $acl)
}
function SafeDetails([string]$Text) {
    foreach ($match in @([regex]::Matches($Text, '\berror(?:\[(E[0-9]{4})\]| (CS[0-9]{4})):?') | Select-Object -First 10)) {
        $code = if ($match.Groups[1].Success) { $match.Groups[1].Value } else { $match.Groups[2].Value }
        Write-Host "CLASSIC_LOCAL_COMPILER code=$code"
    }
    foreach ($match in @([regex]::Matches($Text, '\bpanicked at ([A-Za-z0-9_./\\-]+\.rs:[0-9]+:[0-9]+):') | Select-Object -First 10)) { Write-Host "CLASSIC_LOCAL_ASSERT location=$($match.Groups[1].Value)" }
    foreach ($match in @([regex]::Matches($Text, '(?m)^FIXTURE_CHECKPOINT [a-z0-9_]{1,40} index=[0-9]{1,6}\r?$') | Select-Object -Last 5)) { Write-Host $match.Value.Trim() }
    foreach ($match in @([regex]::Matches($Text, '(?m)^Source exception type: [A-Za-z][A-Za-z0-9]{0,60}\r?$') | Select-Object -First 2)) { Write-Host $match.Value.Trim() }
}
function InvokePrivate {
    param([string]$Exe, [string[]]$Arguments, [ValidatePattern('^[a-z0-9-]+$')][string]$Name, [string]$InputText = '')
    $script:Stage = $Name
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = $Exe; $start.WorkingDirectory = $script:RepoRoot
    $start.UseShellExecute = $false; $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true; $start.RedirectStandardError = $true; $start.RedirectStandardInput = $true
    $start.StandardOutputEncoding = [Text.UTF8Encoding]::new($false); $start.StandardErrorEncoding = [Text.UTF8Encoding]::new($false)
    foreach ($argument in $Arguments) { $start.ArgumentList.Add($argument) }
    foreach ($key in @('MYSQL_PWD','MYSQL_HOST','MYSQL_TCP_PORT','MYSQL_UNIX_PORT','MYSQL_TEST_LOGIN_FILE')) { $null = $start.Environment.Remove($key) }
    foreach ($key in $script:Environment.Keys) { $start.Environment[$key] = [string]$script:Environment[$key] }
    $process = [Diagnostics.Process]::new()
    try {
        $process.StartInfo = $start; $null = $process.Start()
        $stdout = $process.StandardOutput.ReadToEndAsync(); $stderr = $process.StandardError.ReadToEndAsync()
        if ($InputText.Length -gt 0) { $process.StandardInput.Write($InputText) }
        $process.StandardInput.Close(); $process.WaitForExit()
        $result = [pscustomobject]@{ Code = $process.ExitCode; Output = $stdout.GetAwaiter().GetResult(); Error = $stderr.GetAwaiter().GetResult() }
        $text = Redact ($result.Output + "`n" + $result.Error)
        [IO.File]::WriteAllText((Join-Path $script:LogRoot "$Name.log"), $text, [Text.UTF8Encoding]::new($false))
        if ($result.Code -ne 0) { SafeDetails $text; Fail 'child-process' }
        $result
    } finally { $process.Dispose() }
}
function Mysql([string]$Sql, [string]$Name) { InvokePrivate $script:MysqlExe $script:AdminArguments $Name ($Sql + "`n") }
function VerifyServer {
    $result = Mysql 'SELECT @@port,@@global.local_infile,@@global.bind_address,@@server_uuid;' 'mysql-endpoint'
    $fields = $result.Output.Trim() -split "`t"
    if ($fields.Count -ne 4 -or $fields[0] -ne '33360' -or $fields[1] -ne '0' -or $fields[2] -notin @('127.0.0.1','::1','localhost') -or $fields[3] -notmatch '^[0-9a-fA-F-]{36}$') { Fail 'mysql-endpoint' }
    if ($script:ServerUuid -and $fields[3] -ne $script:ServerUuid) { Fail 'mysql-instance-changed' }
    $script:ServerUuid = $fields[3]
}
function RequirePass([string]$Text, [string]$Pattern) {
    if (-not [regex]::IsMatch($Text, $Pattern, [Text.RegularExpressions.RegexOptions]::Multiline)) { SafeDetails $Text; Fail 'missing-pass-marker' }
    Write-Host ([regex]::Match($Text, $Pattern, [Text.RegularExpressions.RegexOptions]::Multiline).Value.Trim())
}
function RecordOwnership {
    $owned = [ordered]@{ ServerUuid = $script:ServerUuid; Source = $script:SourceDb; Rust = $script:RustDb; User = $script:AuditUser;
        CreatedSchemas = @($script:CreatedSchemas); CreatedUser = $script:CreatedUser }
    [IO.File]::WriteAllText((Join-Path $script:LogRoot 'owned-resources.json'), ($owned | ConvertTo-Json -Depth 4), [Text.UTF8Encoding]::new($false))
}
function PrepareOfflineNuget([string]$Feed) {
    $Feed = FullPath $Feed
    $packages = @(
        @('npgsql.9.0.3.nupkg','nOuOWgxLAM+FR5cjROLgOaxY9P/FifQTYY8/yEc/CSd+Bppg1hAjVR959uZCjXRjAz2tM0uy6D8oFXdJqUxW+A=='),
        @('mysqlconnector.3.0.0.nupkg','FGVX3nevLZo2gfTRVwKBmldhDam9OewwBP0Y8sXKHSquKcE7BDHfs8CRVkcWrW+rxAE8b1l/t3dYcm4cfIMYRg=='),
        @('microsoft.extensions.logging.abstractions.10.0.15.nupkg','BxDcU6n0HWlprUFwWrpkNocsSmojQT9hb+mwDqKdk3CtwTuynGPM0zmRLoWXrE7Z/6QYK5TAVcGLPRp/qukYBg=='),
        @('microsoft.extensions.dependencyinjection.abstractions.10.0.15.nupkg','/BgAnpJqGZShUhmN819eO638XinCiSfAhd6msE/Wa3Hp18bj+9YpV7PQiZRXtUYlEWy+fuR8dKCGDxuTtmG1Tw==')
    )
    $script:OfflineFeed = Join-Path $script:LogRoot 'public-offline-feed'; PrivateDirectory $script:OfflineFeed
    foreach ($package in $packages) {
        $path = Join-Path $Feed $package[0]
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { Fail 'offline-package-missing' }
        $hasher = [Security.Cryptography.SHA512]::Create(); $inputFile = [IO.File]::OpenRead($path)
        try { $actual = [Convert]::ToBase64String($hasher.ComputeHash($inputFile)) } finally { $inputFile.Dispose(); $hasher.Dispose() }
        if ($actual -cne $package[1]) { Fail 'offline-package-integrity' }
        [IO.File]::Copy($path, (Join-Path $script:OfflineFeed $package[0]), $false)
    }
    $escaped = [Security.SecurityElement]::Escape($script:OfflineFeed)
    $script:NugetConfig = Join-Path $script:LogRoot 'NuGet.Config'
    [IO.File]::WriteAllText($script:NugetConfig, "<configuration><packageSources><clear/><add key=`"public-offline`" value=`"$escaped`"/></packageSources><fallbackPackageFolders><clear/></fallbackPackageFolders></configuration>", [Text.UTF8Encoding]::new($false))
}

try {
    $script:RepoRoot = FullPath $RepoRoot; $ToolRoot = FullPath $ToolRoot; $CSharpRepo = FullPath $CSharpRepo
    $script:SourceRoot = Join-Path $CSharpRepo '100CN/02-开发源码/精灵的诗歌/src/FreshRoot'
    if ($Plan -or -not $Execute) {
        Write-Host "CLASSIC_LOCAL_PLAN source=$SourcePin rust=1.88.0 mysql=127.0.0.1:33360 source=18 recovery=2 reminder=1"
        Write-Host 'CLASSIC_LOCAL_PLAN source=18 recovery=2 reminder=1 no-native-claim'
        Write-Host 'CLASSIC_LOCAL_PLAN no-processes-started no-schema-or-user-created'
        exit 0
    }
    if (-not $IsWindows) { Fail 'windows-required' }
    if (-not $MysqlBin -or -not $AdminDefaultsFile) { Fail 'mysql-admin-inputs-required' }
    $privateRoot = Join-Path $ToolRoot 'private-classic-runs'; PrivateDirectory $privateRoot
    $script:LogRoot = Join-Path $privateRoot ([DateTime]::UtcNow.ToString('yyyyMMddHHmmssfff') + '-' + (RandomHex 4)); PrivateDirectory $script:LogRoot
    $null = [IO.Directory]::CreateDirectory((Join-Path $ToolRoot 'locks'))
    $suiteLockName='locks/classic-jar-source-parity.lock'
    $suiteLock = [IO.File]::Open((Join-Path $ToolRoot $suiteLockName), [IO.FileMode]::OpenOrCreate, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)
    $freshRootLock = Join-Path $ToolRoot 'locks/freshroot-c1-build.lock'
    if (-not $CargoTargetDir) { $CargoTargetDir = Join-Path $ToolRoot 'target-classic-jar-source' }
    $bin = Join-Path $ToolRoot 'rustup/toolchains/1.88.0-x86_64-pc-windows-msvc/bin'
    $script:Cargo = Join-Path $bin 'cargo.exe'; $script:Rustfmt = Join-Path $bin 'rustfmt.exe'
    $script:MysqlExe = Join-Path (FullPath $MysqlBin) 'mysql.exe'
    if (-not $DotnetExe) { $DotnetExe = (Get-Command dotnet.exe -ErrorAction Stop).Source }
    $script:Dotnet = FullPath $DotnetExe
    foreach ($path in @($script:Cargo,$script:Rustfmt,(Join-Path $bin 'rustc.exe'),(Join-Path $bin 'cargo-clippy.exe'),$script:MysqlExe,$script:Dotnet,(FullPath $AdminDefaultsFile))) {
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { Fail 'tool-or-admin-input-missing' }
    }
    $script:Environment = @{
        RUSTUP_HOME=(Join-Path $ToolRoot 'rustup'); CARGO_HOME=(Join-Path $ToolRoot 'cargo'); CARGO_TARGET_DIR=(FullPath $CargoTargetDir)
        RUSTUP_TOOLCHAIN='1.88.0-x86_64-pc-windows-msvc'
        RUSTC=(Join-Path $bin 'rustc.exe'); RUSTDOC=(Join-Path $bin 'rustdoc.exe'); PATH=($bin+[IO.Path]::PathSeparator+$env:PATH)
        CARGO_BUILD_JOBS='2'; CARGO_PROFILE_DEV_DEBUG='0'; CARGO_PROFILE_TEST_DEBUG='0'; CARGO_TERM_COLOR='never'
        DOTNET_CLI_TELEMETRY_OPTOUT='1'; DOTNET_SKIP_FIRST_TIME_EXPERIENCE='1'; DOTNET_NOLOGO='1'; DOTNET_CLI_UI_LANGUAGE='en'
        DOTNET_ROOT=([IO.Path]::GetDirectoryName($script:Dotnet)); DOTNET_CLI_HOME=(Join-Path $script:LogRoot 'dotnet-home')
        NUGET_PACKAGES=(Join-Path $script:LogRoot 'nuget-packages'); NUGET_PLUGIN_PATHS=''; NUGET_FALLBACK_PACKAGES=''
        NUGET_HTTP_CACHE_PATH=(Join-Path $script:LogRoot 'nuget-http'); NUGET_SCRATCH=(Join-Path $script:LogRoot 'nuget-scratch')
        SOURCE_COMMIT=$SourcePin
    }
    $sourceHead = InvokePrivate git.exe @('-C',$CSharpRepo,'rev-parse','HEAD') 'source-pin'
    if ($sourceHead.Output.Trim() -ne $SourcePin) { Fail 'source-pin' }
    $null = InvokePrivate git.exe @('-C',$CSharpRepo,'diff','--exit-code') 'source-clean'
    $null = InvokePrivate git.exe @('-C',$CSharpRepo,'diff','--cached','--exit-code') 'source-index-clean'
    $status = InvokePrivate git.exe @('-C',$CSharpRepo,'status','--porcelain=v1','--untracked-files=normal') 'source-status'
    if ($status.Output.Trim().Length -ne 0) { Fail 'source-worktree-dirty' }
    $null = InvokePrivate git.exe @('diff','--exit-code') 'repo-clean'
    $null = InvokePrivate git.exe @('diff','--cached','--exit-code') 'repo-index-clean'
    $status = InvokePrivate git.exe @('status','--porcelain=v1','--untracked-files=normal') 'repo-status'
    if ($status.Output.Trim().Length -ne 0) { Fail 'repo-worktree-dirty' }
    $head = InvokePrivate git.exe @('rev-parse','HEAD') 'repo-head'; $script:Environment.RUST_COMMIT = $head.Output.Trim(); $script:Summary.RepoCommit = $head.Output.Trim()
    $rustVersionResult = InvokePrivate (Join-Path $bin 'rustc.exe') @('--version') 'rust-version'
    if ($rustVersionResult.Output -notmatch '^rustc 1\.88\.0 ') { Fail 'rust-version' }
    $dotnetVersionResult = InvokePrivate $script:Dotnet @('--version') 'dotnet-version'
    if ($dotnetVersionResult.Output.Trim() -notmatch '^10\.[0-9]+\.[0-9]+$') { Fail 'dotnet-version' }
    if (-not $PublicNugetFeed) { $PublicNugetFeed = Join-Path $CSharpRepo '100CN/构建支持/离线包' }
    PrepareOfflineNuget $PublicNugetFeed
    $section = ''; $hasUser = $false
    foreach ($line in [IO.File]::ReadAllLines((FullPath $AdminDefaultsFile))) {
        $value = $line.Trim(); if (-not $value -or $value.StartsWith('#') -or $value.StartsWith(';')) { continue }
        if ($value -match '^\[([^\]]+)\]$') { $section=$Matches[1]; if ($section -ne 'client') { Fail 'admin-defaults-section' }; continue }
        if ($section -ne 'client' -or $value -notmatch '^(user|password|host|port|protocol)\s*=\s*(.*)$') { Fail 'admin-defaults-option' }
        $key=$Matches[1]; $entry=$Matches[2].Trim().Trim('"').Trim("'")
        if ($key -eq 'user') { $hasUser=$entry.Length -gt 0 }
        if ($key -eq 'password' -and $entry.Length -gt 0) { $script:Secrets.Add($entry) }
        if ($key -eq 'host' -and $entry -notin @('127.0.0.1','localhost','::1')) { Fail 'admin-defaults-endpoint' }
        if ($key -eq 'port' -and $entry -ne '33360') { Fail 'admin-defaults-endpoint' }
        if ($key -eq 'protocol' -and $entry -ne 'TCP') { Fail 'admin-defaults-protocol' }
    }
    if (-not $hasUser) { Fail 'admin-defaults-user' }
    $script:AdminArguments=@("--defaults-file=$(FullPath $AdminDefaultsFile)",'--no-login-paths','--protocol=TCP','--host=127.0.0.1','--port=33360','--connect-timeout=5','--batch','--raw','--skip-column-names','--default-character-set=utf8mb4','--binary-mode','--local-infile=0','--skip-reconnect')
    VerifyServer
    $reuse=-not [string]::IsNullOrEmpty($SourceFixture)
    if($reuse){
        if($SourceFixtureSha256 -notmatch '^[a-f0-9]{64}$' -or $SourceFixtureProducer -notmatch '^[a-f0-9]{40}$' -or -not (Test-Path -LiteralPath $SourceFixture -PathType Leaf)){Fail 'source-fixture-input'}
        if((Get-FileHash -LiteralPath $SourceFixture -Algorithm SHA256).Hash.ToLowerInvariant() -cne $SourceFixtureSha256){Fail 'source-fixture-integrity'}
        $fixture=Get-Content -LiteralPath $SourceFixture -Raw|ConvertFrom-Json -AsHashtable
        if($fixture.Schema -ne 1 -or $fixture.SourceCommit -cne $SourcePin -or $fixture.RustCommit -cne $SourceFixtureProducer){Fail 'source-fixture-authority'}
        if($Legacy){if(-not $fixture.Classic.ContainsKey('GraveFrames') -or -not $fixture.Classic.ContainsKey('SelectAfter')){Fail 'source-fixture-authority'}}
        elseif($fixture.Classic.Cases.Count -ne $(if($Publication){6}else{18}) -or (-not $Publication -and -not $fixture.Classic.ContainsKey('UnpaidRecovery'))){Fail 'source-fixture-authority'}
        $script:Environment.RUST_COMMIT=$SourceFixtureProducer;$script:Summary.SourceFixtureSha256=$SourceFixtureSha256;$script:Summary.SourceFixtureProducer=$SourceFixtureProducer
    }else{
        if($SourceFixtureSha256 -or $SourceFixtureProducer){Fail 'source-fixture-input'}
        if(-not $CSharpReferenceAssembly -or -not (Test-Path -LiteralPath $CSharpReferenceAssembly -PathType Leaf)){Fail 'original-source-assembly-required'}
        $catalog=Get-Content (Join-Path $script:RepoRoot 'apps/native-host/resources/native-entry/jar-request-catalog.json') -Raw|ConvertFrom-Json -AsHashtable
        if((Get-FileHash -LiteralPath $CSharpReferenceAssembly -Algorithm SHA256).Hash.ToLowerInvariant() -ne $catalog.AssemblySha256){Fail 'original-source-assembly-hash'}
    }
    $formats=@('apps/native-host/src/classic_jar.rs','apps/native-host/src/game_classic_jar.rs','apps/native-host/src/classic_jar/journal.rs','apps/native-host/src/classic_jar/publication.rs','apps/native-host/src/classic_jar/session.rs','apps/native-host/src/classic_jar/transport.rs','apps/native-host/tests/classic_jar.rs','apps/native-host/tests/classic_jar_transaction.rs','apps/native-host/tests/classic_jar_tcp.rs')
    $formats+=@('apps/native-host/tests/classic_jar_publication.rs','apps/native-host/tests/classic_jar_legacy.rs')
    $null=InvokePrivate $script:Rustfmt (@('--edition','2024','--check')+$formats) 'owned-format'
    $null=InvokePrivate $script:Cargo @('clippy','--manifest-path','apps/native-host/Cargo.toml','--lib','--test','classic_jar','--test','classic_jar_transaction','--test','classic_jar_tcp','--test','classic_jar_publication','--test','classic_jar_legacy','--locked','--offline','--','-D','warnings') 'owned-clippy'
    $suffix=[DateTime]::UtcNow.ToString('yyyyMMddHHmmssfff')+([Security.Cryptography.RandomNumberGenerator]::GetInt32(100000,1000000)).ToString()
    $script:SourceDb="dnf100_classic_source_$suffix"; $script:RustDb="dnf100_classic_rust_$suffix"
    $script:AuditUser='cn100_classic_'+(RandomHex 6); $password=RandomHex 24; $loginSecret=RandomHex 16
    foreach ($secret in @($script:AuditUser,$password,$loginSecret)) { $script:Secrets.Add($secret) }
    RecordOwnership
    foreach ($database in @($script:SourceDb,$script:RustDb)) {
        if ($database -notmatch '^dnf100_(classic_(source|rust))_[0-9]{23}$') { Fail 'schema-name' }
        VerifyServer; $null = Mysql "CREATE DATABASE $database;" ("create-db-"+$script:CreatedSchemas.Count)
        $script:CreatedSchemas.Add($database); RecordOwnership
    }
    $null = Mysql "CREATE USER '$script:AuditUser'@'%' IDENTIFIED BY '$password';" 'create-user'
    $script:CreatedUser=$true; RecordOwnership
    for ($index=0; $index -lt $script:CreatedSchemas.Count; $index++) { $null = Mysql "GRANT ALL ON $($script:CreatedSchemas[$index]).* TO '$script:AuditUser'@'%';" "grant-$index" }
    $script:Environment.CN100_MYSQL_CONNECTION="Server=127.0.0.1;Port=33360;User ID=$script:AuditUser;Password=$password;Database=$script:SourceDb;SSL Mode=None;AllowPublicKeyRetrieval=true"
    $script:Environment.RUST_CLASSIC_SQL_USER=$script:AuditUser; $script:Environment.RUST_AUTH_TEST_PASSWORD=$password
    $script:Environment.RUST_CLASSIC_DATABASE=$script:RustDb; $script:Environment.CN100_SYNTHETIC_LOGIN_SECRET=$loginSecret
    $script:Environment.CSHARP_CLASSIC_SOURCE_JSON=Join-Path $script:LogRoot 'source.json'
    $project=Join-Path $script:RepoRoot 'tools/csharp-classic-jar-oracle/Oracle.csproj'
    $properties=@("-p:CSharpReferenceAssembly=$CSharpReferenceAssembly",'-p:UseArtifactsOutput=true',"-p:ArtifactsPath=$(Join-Path $script:LogRoot 'dotnet-artifacts')",'-p:NuGetAudit=false',"-p:RestoreSources=$script:OfflineFeed", "-p:RestoreConfigFile=$script:NugetConfig", "-p:RestorePackagesPath=$($script:Environment.NUGET_PACKAGES)",'-p:RestoreAdditionalProjectSources=','-p:RestoreFallbackFolders=')
    if($reuse){
        [IO.File]::Copy((FullPath $SourceFixture),$script:Environment.CSHARP_CLASSIC_SOURCE_JSON,$false)
        Write-Host ('CLASSIC_LOCAL_SOURCE_REUSED mode='+$(if($Legacy){'legacy'}elseif($Publication){'publication6'}else{'source18'})+' integrity=sha256 producer=verified')
    }else{
    $script:Stage='freshroot-c1-lock'
    $lockWait=[Diagnostics.Stopwatch]::StartNew()
    while($null -eq $sourceLock) {
        try { $sourceLock=[IO.File]::Open($freshRootLock,[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None) }
        catch [IO.IOException] {
            if($lockWait.Elapsed.TotalSeconds -ge $SourceLockWaitSeconds) { Fail 'freshroot-lock-timeout' }
            Start-Sleep -Milliseconds 500
        }
    }
    try {
        $null = InvokePrivate $script:Dotnet (@('restore',$project,'--configfile',$script:NugetConfig,'--packages',$script:Environment.NUGET_PACKAGES,'--disable-parallel')+$properties) 'source-restore'
        $null = InvokePrivate $script:Dotnet (@('build',$project,'--no-restore','--nologo')+$properties) 'source-build'
        VerifyServer
        $sourceMode=if($Legacy){'--legacy'}elseif($Publication){'--publication'}else{'--source'}
        $source=InvokePrivate $script:Dotnet (@('run','--project',$project,'--no-build','--no-restore')+$properties+@('--',$sourceMode,$script:Environment.CSHARP_CLASSIC_SOURCE_JSON)) 'source-requests'
        RequirePass $source.Output $(if($Legacy){'^CSHARP_FD72_CLASSIC_JAR_LEGACY_PASS grave=1 c4=1 prior-classic=true\r?$'}elseif($Publication){'^CSHARP_FD72_CLASSIC_JAR_PUBLICATION_PASS cases=6 source-io=5\r?$'}else{'^CSHARP_FD72_CLASSIC_JAR_SOURCE_PASS cases=18 recovery=2 reminder=1\r?$'})
    } finally { if ($sourceLock) { $sourceLock.Dispose(); $sourceLock=$null } }
    }
    VerifyServer
    if($Legacy -and -not $SourceOnly){
        $legacyResult=InvokePrivate $script:Cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--test','classic_jar_legacy','--locked','--offline','actual_fd72_classic_jar_existing_batch_level100_grave_and_c4_tcp','--','--ignored','--exact','--nocapture','--test-threads=1') 'native-legacy'
        RequirePass $legacyResult.Output '^NATIVE_FD72_CLASSIC_JAR_LEGACY_PASS grave=1 c4=1 full-frames=true\r?$'
    }
    if(-not $SourceOnly -and $Publication){
        $faults=InvokePrivate $script:Cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--test','classic_jar_publication','--locked','--offline','actual_fd72_classic_jar_source_io_committed_prefixes','--','--ignored','--exact','--nocapture','--test-threads=1') 'native-publication'
        RequirePass $faults.Output '^NATIVE_FD72_CLASSIC_JAR_PUBLICATION_PASS cases=6 source-io=5 commits=6\r?$'
    }
    if(-not $SourceOnly -and -not $Publication -and -not $Legacy){
        $sql=InvokePrivate $script:Cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--test','classic_jar_transaction','--locked','--offline','actual_fd72_classic_jar_pending_receipt_flatten_and_reopened_recovery','--','--ignored','--exact','--nocapture','--test-threads=1') 'native-sql'
        RequirePass $sql.Output '^NATIVE_FD72_CLASSIC_JAR_SQL_PASS cases=18 commits=5 recovery=2 zero-repeat=3\r?$'
        $tcp=InvokePrivate $script:Cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--test','classic_jar_tcp','--locked','--offline','actual_fd72_classic_jar_production_random_fifo_repeat_and_c4_recovery_tcp','--','--ignored','--exact','--nocapture','--test-threads=1') 'native-tcp'
        RequirePass $tcp.Output '^NATIVE_FD72_CLASSIC_JAR_TCP_PASS paid=4 queued-reject=1 repeat-reject=1 c4-recoveries=2 real-system-rng=true\r?$'
    }
    $script:Summary.Status='passed'; $exitCode=0
    if($SourceOnly){Write-Host $(if($Legacy){'CLASSIC_LOCAL_LEGACY_SOURCE_PASS grave=1 c4=1 no-native-claim'}elseif($Publication){'CLASSIC_LOCAL_PUBLICATION_SOURCE_PASS cases=6 source-io=5 no-native-claim'}else{'CLASSIC_LOCAL_SOURCE_PASS cases=18 recovery=2 reminder=1 no-native-claim'})}elseif($Legacy){Write-Host 'CLASSIC_LOCAL_LEGACY_PASS source-grave=1 source-c4=1 native-grave=1 tcp-c4=1'}elseif($Publication){Write-Host 'CLASSIC_LOCAL_PUBLICATION_PASS source=6 sql-prefix=6 source-io=5'}else{Write-Host 'CLASSIC_LOCAL_PASS source=18 sql=18 commits=5 recovery=2 tcp-paid=4 tcp-recovery=2 real-system-rng=true'}
} catch {
    $category=if ($_.Exception.Message -match '^CLASSIC_LOCAL_CATEGORY=([a-z0-9-]+)$') { $Matches[1] } else { 'runner-exception' }
    $script:Summary.Status='failed'; $script:Summary.Failure=[ordered]@{ Category=$category; Stage=$script:Stage }
    if ($script:LogRoot) { [IO.File]::WriteAllText((Join-Path $script:LogRoot 'runner-error.log'),(Redact $_.Exception.ToString()),[Text.UTF8Encoding]::new($false)) }
    Write-Host "CLASSIC_LOCAL_FAIL category=$category stage=$script:Stage"
    Write-Host "CLASSIC_LOCAL_ERROR type=$($_.Exception.GetType().Name) line=$($_.InvocationInfo.ScriptLineNumber)"
} finally {
    if ($sourceLock) { $sourceLock.Dispose() }
    $cleanup=$true
    if ($script:CreatedSchemas.Count -gt 0 -or $script:CreatedUser) {
        try {
            VerifyServer
            foreach ($database in $script:CreatedSchemas) {
                if ($database -notin @($script:SourceDb,$script:RustDb) -or $database -notmatch '^dnf100_(classic_(source|rust))_[0-9]{23}$') { Fail 'cleanup-ownership' }
                $null = Mysql "DROP DATABASE $database;" ("cleanup-db-"+$script:CreatedSchemas.IndexOf($database))
            }
            if ($script:CreatedUser) {
                if ($script:AuditUser -notmatch '^cn100_classic_[a-f0-9]{12}$') { Fail 'cleanup-user-ownership' }
                $null = Mysql "DROP USER '$script:AuditUser'@'%';" 'cleanup-user'
            }
        } catch { $cleanup=$false; $exitCode=1; $script:Summary.Status='failed'; Write-Host 'CLASSIC_LOCAL_FAIL category=cleanup stage=owned-resources' }
    }
    $script:Summary.ResourcesCleaned=$cleanup
    if ($script:LogRoot) { [IO.File]::WriteAllText((Join-Path $script:LogRoot 'summary.json'),($script:Summary|ConvertTo-Json -Depth 8),[Text.UTF8Encoding]::new($false)) }
    if ($suiteLock) { $suiteLock.Dispose() }
}
exit $exitCode
