#requires -Version 7.0
[CmdletBinding()]
param(
    [string]$RepoRoot = (Join-Path $PSScriptRoot '../..'),
    [string]$MysqlBin,
    [string]$AdminDefaultsFile,
    [string]$ToolRoot = 'D:/dnf/rust-parity-audit/local-env',
    [string]$CSharpRepo = 'D:/dnf/rust-parity-audit/csharp-dev-20261229',
    [string]$DotnetExe = 'C:/Program Files/dotnet/dotnet.exe',
    [string]$CargoTargetDir,
    [string]$SourceFixture,
    [string]$SourceFixtureSha256,
    [switch]$Execute,
    [switch]$Plan
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$SourcePin = 'c1a8d2be81b08db83ca07f8595bc9188253f1f09'
$Suite = 'skill-command-whitespace'
$script:Secrets = [Collections.Generic.List[string]]::new()
$script:LogRoot = $null; $script:Stage = 'preflight'; $script:Environment = @{}
$script:Summary = [ordered]@{Schema=1; Suite=$Suite; SourceCommit=$SourcePin; Status='not-run'}
$script:Owned = [Collections.Generic.List[object]]::new()
$script:ServerUuid = $null; $script:AdminArguments = @(); $script:MysqlExe = $null
$script:NugetConfig = $null; $script:OfflineFeed = $null
$lock = $null; $sourceLock = $null; $resultCode = 1

# Import only the audited, shared leaf helpers, never the inventory entry point.
$helperFile = Join-Path $PSScriptRoot 'inventory.ps1'
$tokens = $null; $parseErrors = $null
$helperAst = [Management.Automation.Language.Parser]::ParseFile($helperFile,[ref]$tokens,[ref]$parseErrors)
if ($parseErrors.Count) { throw 'Invalid shared inventory helpers' }
$helperNames = @('Fail','FullPath','RandomHex','Redact','PrivateDirectory','SafeDetails','InvokePrivate','Mysql','VerifyServer','RequirePass','PrepareOfflineNuget')
foreach ($helperName in $helperNames) {
    $definitions = @($helperAst.FindAll({param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -ceq $helperName},$false))
    if ($definitions.Count -ne 1) { throw 'Shared helper contract changed' }
    Invoke-Expression $definitions[0].Extent.Text
}
$prefix = 'skill_command_whitespace'
$target = 'skill_command_whitespace'
$oracle = 'skill-command-whitespace'
$sourceVariable = 'CSHARP_SKILL_COMMAND_WHITESPACE_JSON'
$dbVariable = 'RUST_SKILL_COMMAND_WHITESPACE_DATABASE'
$tcpVariable = 'RUST_SKILL_COMMAND_WHITESPACE_TCP_DATABASE'
$sourceMarker = 'CSHARP_SKILL_COMMAND_WHITESPACE_PASS cases=14 writes=7 rejected=2 send-failures=1 original-c4=true ascii-whitespace=true'
$tests = @(
    @{Exact='actual_csharp_whitespace_command_replacement_sql_and_ack_failure'; Marker='NATIVE_SKILL_COMMAND_WHITESPACE_SQL_PASS cases=14 writes=7 rejected=2 send-failures=1 ascii-whitespace=true conserved=true'},
    @{Exact='actual_native_whitespace_command_replacement_tcp'; Marker='NATIVE_SKILL_COMMAND_WHITESPACE_TCP_PASS owners=8 requests=13 reselect=6 ascii-whitespace=true repeats=true rollback=true'}
)
try {
    $script:RepoRoot = FullPath $RepoRoot; $ToolRoot = FullPath $ToolRoot; $CSharpRepo = FullPath $CSharpRepo
    if ([bool]$SourceFixture -ne [bool]$SourceFixtureSha256) {Fail 'paired-source-fixture-required'}
    if ($SourceFixture) {
        $SourceFixture=FullPath $SourceFixture
        if ($SourceFixtureSha256 -cnotmatch '^[0-9a-f]{64}$' -or
            (Get-Item -LiteralPath $SourceFixture).Length -gt 67108864 -or
            (Get-FileHash -LiteralPath $SourceFixture -Algorithm SHA256).Hash.ToLowerInvariant() -cne $SourceFixtureSha256) {Fail 'source-fixture-hash'}
        $sourceInput=[IO.File]::ReadAllText($SourceFixture) | ConvertFrom-Json
        if ($sourceInput.SourceCommit -cne $SourcePin -or $sourceInput.Cases.Count -ne 14 -or
            @($sourceInput.Cases | Where-Object Write).Count -ne 7 -or
            @($sourceInput.Cases | Where-Object {-not $_.Success}).Count -ne 2 -or
            @($sourceInput.Cases | Where-Object SendFault).Count -ne 1) {Fail 'source-fixture-contract'}
        $script:Summary['SourceFixtureSha256']=$SourceFixtureSha256
    }
    $workflow = Join-Path $script:RepoRoot ".github/workflows/rust-native-$Suite.yml"
    $workflowText = [IO.File]::ReadAllText($workflow)
    if ($workflowText -notmatch ('(?m)^\s*ref: '+[regex]::Escape($SourcePin)+'\s*$')) {Fail 'suite-source-pin'}
    $loop = [regex]::Matches($workflowText,'for exact in ([a-z0-9_ ]+); do')
    if ($loop.Count -ne 1) {Fail 'changed-host-contract'}
    $exacts = @($loop[0].Groups[1].Value.Split(' ',[StringSplitOptions]::RemoveEmptyEntries))
    if ($exacts.Count -ne $tests.Count) {Fail 'changed-host-contract'}
    $testText = [IO.File]::ReadAllText((Join-Path $script:RepoRoot "apps/native-host/tests/$target.rs"))
    foreach ($test in $tests) {
        if (@($exacts | Where-Object {$_ -ceq $test.Exact}).Count -ne 1 -or
            -not [regex]::IsMatch($testText,('\bfn\s+'+[regex]::Escape($test.Exact)+'\s*\(')) -or
            -not $workflowText.Contains($test.Marker)) {Fail 'changed-host-contract'}
    }
    if (-not $workflowText.Contains($sourceMarker)) {Fail 'changed-source-contract'}
    if ($Plan -or -not $Execute) {
        Write-Host "LOCAL_SKILL_COMMAND_WHITESPACE_PLAN source=$SourcePin cases=14 writes=7 rejected=2 ack-failures=1 tcp-requests=13 reselect=6"
        foreach ($test in $tests) {Write-Host "LOCAL_HOST_PLAN suite=$Suite target=$target exact=$($test.Exact)"}
        Write-Host 'LOCAL_SKILL_COMMAND_WHITESPACE_PLAN no-processes-started no-credentials-read no-schema-or-user-created'
        exit 0
    }
    if (-not $IsWindows) {Fail 'windows-required'}
    if (-not $MysqlBin -or -not $AdminDefaultsFile) {Fail 'mysql-admin-inputs-required'}
    PrivateDirectory (Join-Path $ToolRoot 'private-host-runs')
    $script:LogRoot = Join-Path $ToolRoot ('private-host-runs/'+[DateTime]::UtcNow.ToString('yyyyMMddHHmmssfff')+'-'+(RandomHex 4))
    PrivateDirectory $script:LogRoot
    $null=[IO.Directory]::CreateDirectory((Join-Path $ToolRoot 'locks'))
    $lock=[IO.File]::Open((Join-Path $ToolRoot 'host-parity.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
    $bin = Join-Path $ToolRoot 'rustup/toolchains/1.88.0-x86_64-pc-windows-msvc/bin'
    $script:Cargo=Join-Path $bin 'cargo.exe'; $script:Rustfmt=Join-Path $bin 'rustfmt.exe'
    $script:Dotnet=FullPath $DotnetExe; $script:MysqlExe=Join-Path (FullPath $MysqlBin) 'mysql.exe'
    $script:SourceRoot=Join-Path $CSharpRepo '100CN/02-开发源码/精灵的诗歌/src/FreshRoot'
    if (-not $CargoTargetDir) {$CargoTargetDir=Join-Path $ToolRoot 'target-skill-command-whitespace'}
    $script:Environment=@{
        RUSTUP_HOME=(Join-Path $ToolRoot 'rustup'); CARGO_HOME=(Join-Path $ToolRoot 'cargo'); CARGO_TARGET_DIR=(FullPath $CargoTargetDir)
        RUSTC=(Join-Path $bin 'rustc.exe'); RUSTDOC=(Join-Path $bin 'rustdoc.exe'); PATH=($bin+[IO.Path]::PathSeparator+$env:PATH)
        CARGO_BUILD_TARGET='x86_64-pc-windows-msvc'; CARGO_NET_OFFLINE='true'; CARGO_INCREMENTAL='0'; CARGO_BUILD_JOBS='2'; CARGO_PROFILE_DEV_DEBUG='0'; CARGO_PROFILE_TEST_DEBUG='0'; CARGO_TERM_COLOR='never'
        DOTNET_ROOT=[IO.Path]::GetDirectoryName($script:Dotnet); DOTNET_CLI_HOME=(Join-Path $script:LogRoot 'dotnet-home')
        DOTNET_CLI_TELEMETRY_OPTOUT='1'; DOTNET_SKIP_FIRST_TIME_EXPERIENCE='1'; DOTNET_NOLOGO='1'; DOTNET_CLI_UI_LANGUAGE='en'
        DOTNET_GENERATE_ASPNET_CERTIFICATE='false'; NUGET_PACKAGES=(Join-Path $script:LogRoot 'nuget-packages')
        NUGET_PLUGIN_PATHS=''; NUGET_FALLBACK_PACKAGES=''; NUGET_HTTP_CACHE_PATH=(Join-Path $script:LogRoot 'nuget-http'); NUGET_SCRATCH=(Join-Path $script:LogRoot 'nuget-scratch')
    }
    $git=(Get-Command git.exe).Source
    foreach ($pair in @(@('repo',$script:RepoRoot),@('source',$CSharpRepo))) {
        $head=InvokePrivate $git @('-C',$pair[1],'rev-parse','HEAD') ($pair[0]+'-head')
        $clean=InvokePrivate $git @('-C',$pair[1],'status','--porcelain=v1','--untracked-files=all') ($pair[0]+'-clean')
        if ($clean.Output.Trim()) {Fail 'dirty-checkout'}
        if ($pair[0] -eq 'source' -and $head.Output.Trim() -cne $SourcePin) {Fail 'source-pin'}
        if ($pair[0] -eq 'repo') {$script:Summary['RepoCommit']=$head.Output.Trim()}
    }
    $rustVersion=InvokePrivate (Join-Path $bin 'rustc.exe') @('--version') 'rust-version'
    if ($rustVersion.Output -notmatch '^rustc 1\.88\.0 ') {Fail 'rust-version'}
    $dotnetVersion=InvokePrivate $script:Dotnet @('--version') 'dotnet-version'
    if ($dotnetVersion.Output -notmatch '^10\.') {Fail 'dotnet-version'}
    PrepareOfflineNuget (Join-Path $CSharpRepo '100CN/构建支持/离线包')
    $section=$false; $hasUser=$false
    foreach ($line in [IO.File]::ReadAllLines((FullPath $AdminDefaultsFile))) {
        $line=$line.Trim(); if (-not $line -or $line.StartsWith('#') -or $line.StartsWith(';')) {continue}
        if ($line -ceq '[client]') {$section=$true;continue}
        if (-not $section -or $line -notmatch '^(user|password|host|port|protocol)\s*=(.*)$') {Fail 'admin-defaults-format'}
        $key=$Matches[1];$entry=$Matches[2].Trim()
        if ($key -eq 'user') {$hasUser=$entry.Length -gt 0}
        if ($key -eq 'password' -and $entry) {$script:Secrets.Add($entry)}
        if (($key -eq 'host' -and $entry -notin @('127.0.0.1','localhost','::1')) -or ($key -eq 'port' -and $entry -ne '33360') -or ($key -eq 'protocol' -and $entry -cne 'TCP')) {Fail 'admin-defaults-endpoint'}
    }
    if (-not $hasUser) {Fail 'admin-defaults-user'}
    $script:AdminArguments=@("--defaults-file=$(FullPath $AdminDefaultsFile)",'--no-login-paths','--protocol=TCP','--host=127.0.0.1','--port=33360','--connect-timeout=5','--batch','--raw','--skip-column-names','--default-character-set=utf8mb4','--local-infile=0','--skip-reconnect')
    VerifyServer
    Write-Host "LOCAL_HOST_BEGIN suite=$Suite"
    $formats=@('apps/native-host/src/skill_edit.rs','apps/native-host/tests/skill_command_whitespace.rs')
    $null=InvokePrivate $script:Rustfmt (@('--edition','2024','--check')+$formats) 'format'
    $null=InvokePrivate $script:Cargo @('clippy','--manifest-path','apps/native-host/Cargo.toml','--locked','--offline','--test',$target,'--','-D','warnings') 'clippy'
    $getter=InvokePrivate $script:Cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--locked','--offline','--lib','skill_edit::display_command_getter_tests','--','--nocapture') 'getter'
    RequirePass $getter.Output '^test result: ok\. 3 passed; 0 failed;'
    Write-Host 'NATIVE_SKILL_COMMAND_WHITESPACE_GETTER_PASS cases=3 original-signed=2 positive-null-guard=true'
    $suffix=[DateTime]::UtcNow.ToString('yyyyMMddHHmmssfff')+([Security.Cryptography.RandomNumberGenerator]::GetInt32(100000,1000000)).ToString()
    $sourceDb="dnf100_${prefix}_source_$suffix"; $rustDb="dnf100_${prefix}_rust_$suffix"; $tcpDb="dnf100_${prefix}_tcp_$suffix"
    $password=RandomHex 24; $loginSecret=RandomHex 16
    $script:Secrets.Add($password);$script:Secrets.Add($loginSecret)
    $resource=[pscustomobject]@{Databases=@($sourceDb,$rustDb,$tcpDb);CreatedSchemas=[Collections.Generic.List[string]]::new();CreatedUser=$false;User='cn100_audit'}
    $script:Owned.Add($resource)
    $ownershipFile=Join-Path $script:LogRoot 'owned-resources.json'
    foreach ($database in $resource.Databases) {
        if ($database -notmatch '^dnf100_skill_command_whitespace_(source|rust|tcp)_[0-9]{23}$') {Fail 'schema-name'}
        $null=Mysql "CREATE DATABASE $database;" ('create-'+$resource.CreatedSchemas.Count)
        $resource.CreatedSchemas.Add($database)
        [IO.File]::WriteAllText($ownershipFile,($resource | ConvertTo-Json -Depth 5))
    }
    $null=Mysql "CREATE USER 'cn100_audit'@'%' IDENTIFIED BY '$password';" 'create-user'
    $resource.CreatedUser=$true
    [IO.File]::WriteAllText($ownershipFile,($resource | ConvertTo-Json -Depth 5))
    foreach ($database in $resource.CreatedSchemas) {$null=Mysql "GRANT ALL ON $database.* TO 'cn100_audit'@'%';" ('grant-'+$resource.CreatedSchemas.IndexOf($database))}
    $fixture=if ($SourceFixture) {$SourceFixture} else {Join-Path $script:LogRoot 'source.json'}
    $fixtureEnvironment=@{CN100_MYSQL_CONNECTION="Server=127.0.0.1;Port=33360;User ID=cn100_audit;Password=$password;Database=$sourceDb;SSL Mode=None;AllowPublicKeyRetrieval=true"; RUST_AUTH_TEST_PASSWORD=$password; CN100_SYNTHETIC_LOGIN_SECRET=$loginSecret}
    $fixtureEnvironment[$sourceVariable]=$fixture;$fixtureEnvironment[$dbVariable]=$rustDb;$fixtureEnvironment[$tcpVariable]=$tcpDb
    $project=Join-Path $script:RepoRoot "tools/csharp-$oracle-oracle/Oracle.csproj"
    $properties=@("-p:CSharpSourceRoot=$script:SourceRoot",'-p:UseArtifactsOutput=true',"-p:ArtifactsPath=$(Join-Path $script:LogRoot 'dotnet-artifacts')",'-p:NuGetAudit=false',"-p:RestoreConfigFile=$script:NugetConfig","-p:RestorePackagesPath=$($script:Environment.NUGET_PACKAGES)","-p:RestoreSources=$script:OfflineFeed",'-p:RestoreAdditionalProjectSources=','-p:RestoreFallbackFolders=')
    if (-not $SourceFixture) {
    $sourceLock=[IO.File]::Open((Join-Path $ToolRoot 'locks/freshroot-c1-build.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
    $null=InvokePrivate $script:Dotnet (@('restore',$project,'--disable-parallel','--configfile',$script:NugetConfig,'--packages',$script:Environment.NUGET_PACKAGES)+$properties) 'source-restore' -ExtraEnvironment $fixtureEnvironment
    $null=InvokePrivate $script:Dotnet (@('build',$project,'--no-restore','--nologo')+$properties) 'source-build' -ExtraEnvironment $fixtureEnvironment
    $sourceResult=InvokePrivate $script:Dotnet (@('run','--project',$project,'--no-build','--no-restore')+$properties+@('--',$fixture)) 'source' -ExtraEnvironment $fixtureEnvironment
    $sourceLock.Dispose();$sourceLock=$null
    RequirePass $sourceResult.Output ('^'+[regex]::Escape($sourceMarker)+'\r?$');Write-Host $sourceMarker
    } else {Write-Host "LOCAL_SKILL_COMMAND_WHITESPACE_SOURCE_REUSE sha256=$SourceFixtureSha256 cases=14"}
    $testIndex=0
    foreach ($test in $tests) {
        $testResult=InvokePrivate $script:Cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--locked','--offline','--test',$target,$test.Exact,'--','--ignored','--exact','--nocapture','--test-threads=1') ('test-'+$testIndex) -ExtraEnvironment $fixtureEnvironment
        RequirePass $testResult.Output '^test result: ok\. 1 passed; 0 failed;'
        RequirePass $testResult.Output ('^'+[regex]::Escape($test.Marker)+'\r?$');Write-Host $test.Marker
        $testIndex++
    }
    foreach ($pair in @(@('repo',$script:RepoRoot),@('source',$CSharpRepo))) {
        $clean=InvokePrivate $git @('-C',$pair[1],'status','--porcelain=v1','--untracked-files=all') ($pair[0]+'-after')
        if ($clean.Output.Trim()) {Fail 'checkout-changed'}
    }
    $script:Summary.Status='passed';$script:Summary['Tests']=@($tests | ForEach-Object Exact)
    $resultCode=0;Write-Host "LOCAL_HOST_END suite=$Suite status=passed"
} catch {
    $category=if ($_.Exception.Message -match '^LOCAL_PARITY_CATEGORY=([a-z0-9-]+)$') {$Matches[1]} else {'runner-exception'}
    if ($script:LogRoot) {[IO.File]::WriteAllText((Join-Path $script:LogRoot 'runner-error.log'),(Redact $_.Exception.ToString()))}
    $script:Summary.Status='failed';$script:Summary['Failure']=@{Category=$category;Stage=$script:Stage}
    Write-Host "LOCAL_HOST_FAIL category=$category stage=$script:Stage"
} finally {
    if ($sourceLock) {$sourceLock.Dispose()}
    $cleaned=$true
    if ($script:Owned.Count) {
        try {
            VerifyServer
            foreach ($resource in $script:Owned) {
                foreach ($database in $resource.CreatedSchemas) {
                    if ($database -notin $resource.Databases -or $database -notmatch '^dnf100_skill_command_whitespace_(source|rust|tcp)_[0-9]{23}$') {Fail 'cleanup-ownership'}
                    $null=Mysql "DROP DATABASE $database;" ('cleanup-'+$resource.CreatedSchemas.IndexOf($database))
                }
                if ($resource.CreatedUser) {if ($resource.User -cne 'cn100_audit') {Fail 'cleanup-user-ownership'};$null=Mysql "DROP USER 'cn100_audit'@'%';" 'cleanup-user'}
            }
        } catch {$cleaned=$false;$resultCode=1;$script:Summary.Status='failed';Write-Host 'LOCAL_HOST_FAIL category=cleanup stage=owned-resources'}
    }
    $script:Summary['ResourcesCleaned']=$cleaned
    if ($script:LogRoot) {[IO.File]::WriteAllText((Join-Path $script:LogRoot 'summary.json'),($script:Summary | ConvertTo-Json -Depth 8))}
    if ($lock) {$lock.Dispose()}
}
exit $resultCode
