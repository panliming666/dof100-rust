#requires -Version 7.0
[CmdletBinding()]
param(
    [ValidateSet('switch-c1','town-ready')][string]$Suite = 'switch-c1',
    [Parameter(Mandatory)][string]$RepoRoot,
    [Parameter(Mandatory)][string]$MysqlBin,
    [Parameter(Mandatory)][string]$AdminDefaultsFile,
    [string]$ToolRoot = 'D:/dnf/rust-parity-audit/local-env',
    [string]$CSharpRepo = 'D:/dnf/rust-parity-audit/csharp-dev-20261229',
    [string]$DotnetExe = 'C:/Program Files/dotnet/dotnet.exe',
    [string]$CargoTargetDir,
    [switch]$Plan
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$SourcePin = 'c1a8d2be81b08db83ca07f8595bc9188253f1f09'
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
$isSwitch = $Suite -eq 'switch-c1'
$prefix = if ($isSwitch) {'switch_c1'} else {'town_ready'}
$target = if ($isSwitch) {'skill_switch_c1'} else {'town_login_ready'}
$oracle = if ($isSwitch) {'switch-c1'} else {'town-login-ready'}
$sourceVariable = if ($isSwitch) {'CSHARP_SWITCH_C1_JSON'} else {'CSHARP_TOWN_LOGIN_READY_JSON'}
$dbVariable = if ($isSwitch) {'RUST_SWITCH_C1_DATABASE'} else {'RUST_TOWN_READY_DATABASE'}
$tcpVariable = if ($isSwitch) {'RUST_SWITCH_C1_TCP_DATABASE'} else {'RUST_TOWN_READY_TCP_DATABASE'}
$sourceMarker = if ($isSwitch) {
    'CSHARP_SWITCH_C1_PASS full=43 steps=17 faults=5 targets=38 clear-replay=true actual-dispatch=true'
} else {'CSHARP_TOWN_LOGIN_READY_PASS cases=21 zero-sql=true marker-from-townburst=true full-targets=38'}
$tests = if ($isSwitch) {@(
    @{Exact='actual_csharp_c1_switch_full_and_change_sequences'; Marker='NATIVE_SWITCH_C1_PROJECTION_PASS full=43 steps=17 snapshots=22 targets=38 clear-replay=true legacy-encoder-preserved=true'},
    @{Exact='actual_csharp_c1_switch_commands_sql_and_send_prefixes'; Marker='NATIVE_SWITCH_C1_SQL_PASS commands=7 writes=4 suffixes=7 send-failures=5 ack-before-replay=true unchanged=true rollback=true'},
    @{Exact='actual_native_c1_switch_sequences_tcp'; Marker='NATIVE_SWITCH_C1_TCP_PASS commands=17 c4=2 c1421=7 suffixes=7 targets=38 repeat=true rollback=true'},
    @{Exact='actual_csharp_c1_dense38_sender_rejects_saved_archives'; Marker='NATIVE_SWITCH_C1_DENSE_SEND_PASS cases=2 original-send-empty=true saved-max=25 active38=false'},
    @{Exact='actual_csharp_c1_dense38_producer_boundaries'; Target='skill_switch_c1_pure'; Marker='NATIVE_SWITCH_C1_DENSE_PURE_PASS cases=2 explicit-producer=true saved-max=25 active38=false'}
)} else {@(
    @{Exact='actual_csharp_first_town_ready_zero_sql_and_send_boundaries'; Marker='NATIVE_TOWN_LOGIN_READY_SOURCE_SQL_PASS cases=21 eligible=14 send-failures=10 zero-sql=true full-targets=38'},
    @{Exact='actual_native_first_town_ready_tcp_and_repeat'; Marker='NATIVE_TOWN_LOGIN_READY_TCP_PASS cases=4 marker-from-c4=true repeat=true unselected=true zero-sql=true full-targets=38'}
)}
try {
    $script:RepoRoot = FullPath $RepoRoot; $ToolRoot = FullPath $ToolRoot; $CSharpRepo = FullPath $CSharpRepo
    $workflow = Join-Path $script:RepoRoot ".github/workflows/rust-native-$Suite.yml"
    $workflowText = [IO.File]::ReadAllText($workflow)
    if ($workflowText -notmatch ('(?m)^\s*ref: '+[regex]::Escape($SourcePin)+'\s*$')) {Fail 'suite-source-pin'}
    $loop = [regex]::Matches($workflowText,'for exact in ([a-z0-9_ ]+); do')
    if ($loop.Count -ne 1) {Fail 'changed-host-contract'}
    $exacts = @($loop[0].Groups[1].Value.Split(' ',[StringSplitOptions]::RemoveEmptyEntries))
    $loopTests = @($tests | Where-Object {-not $_.ContainsKey('Target')})
    if ($exacts.Count -ne $loopTests.Count) {Fail 'changed-host-contract'}
    foreach ($test in $tests) {
        $testTarget = if ($test.ContainsKey('Target')) {$test.Target} else {$target}
        $testText = [IO.File]::ReadAllText((Join-Path $script:RepoRoot "apps/native-host/tests/$testTarget.rs"))
        $listed = if ($test.ContainsKey('Target')) {$workflowText.Contains($test.Exact) -and $workflowText.Contains("--test $testTarget")} else {@($exacts | Where-Object {$_ -ceq $test.Exact}).Count -eq 1}
        if (-not $listed -or
            -not [regex]::IsMatch($testText,('\bfn\s+'+[regex]::Escape($test.Exact)+'\s*\(')) -or
            -not $workflowText.Contains($test.Marker)) {Fail 'changed-host-contract'}
    }
    if (-not $workflowText.Contains($sourceMarker)) {Fail 'changed-source-contract'}
    if ($Plan) {
        foreach ($test in $tests) {
            $testTarget = if ($test.ContainsKey('Target')) {$test.Target} else {$target}
            Write-Host "LOCAL_HOST_PLAN suite=$Suite target=$testTarget exact=$($test.Exact)"
        }
        exit 0
    }
    PrivateDirectory (Join-Path $ToolRoot 'private-host-runs')
    $script:LogRoot = Join-Path $ToolRoot ('private-host-runs/'+[DateTime]::UtcNow.ToString('yyyyMMddHHmmssfff')+'-'+(RandomHex 4))
    PrivateDirectory $script:LogRoot
    $null=[IO.Directory]::CreateDirectory((Join-Path $ToolRoot 'locks'))
    $lock=[IO.File]::Open((Join-Path $ToolRoot 'host-parity.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
    $bin = Join-Path $ToolRoot 'rustup/toolchains/1.88.0-x86_64-pc-windows-msvc/bin'
    $script:Cargo=Join-Path $bin 'cargo.exe'; $script:Rustfmt=Join-Path $bin 'rustfmt.exe'
    $script:Dotnet=FullPath $DotnetExe; $script:MysqlExe=Join-Path (FullPath $MysqlBin) 'mysql.exe'
    $script:SourceRoot=Join-Path $CSharpRepo '100CN/02-开发源码/精灵的诗歌/src/FreshRoot'
    if (-not $CargoTargetDir) {$CargoTargetDir=Join-Path $ToolRoot 'target'}
    $script:Environment=@{
        RUSTUP_HOME=(Join-Path $ToolRoot 'rustup'); CARGO_HOME=(Join-Path $ToolRoot 'cargo'); CARGO_TARGET_DIR=(FullPath $CargoTargetDir)
        RUSTC=(Join-Path $bin 'rustc.exe'); RUSTDOC=(Join-Path $bin 'rustdoc.exe'); PATH=($bin+[IO.Path]::PathSeparator+$env:PATH)
        CARGO_BUILD_TARGET='x86_64-pc-windows-msvc'; CARGO_NET_OFFLINE='true'; CARGO_BUILD_JOBS='4'; CARGO_PROFILE_DEV_DEBUG='0'; CARGO_PROFILE_TEST_DEBUG='0'; CARGO_TERM_COLOR='never'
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
        if ($key -eq 'user') {$hasUser=$true}
        if ($key -eq 'password' -and $entry) {$script:Secrets.Add($entry)}
        if (($key -eq 'host' -and $entry -notin @('127.0.0.1','localhost','::1')) -or ($key -eq 'port' -and $entry -ne '33360') -or ($key -eq 'protocol' -and $entry -cne 'TCP')) {Fail 'admin-defaults-endpoint'}
    }
    if (-not $hasUser) {Fail 'admin-defaults-user'}
    $script:AdminArguments=@("--defaults-file=$(FullPath $AdminDefaultsFile)",'--no-login-paths','--protocol=TCP','--host=127.0.0.1','--port=33360','--connect-timeout=5','--batch','--raw','--skip-column-names','--default-character-set=utf8mb4','--local-infile=0','--skip-reconnect')
    VerifyServer
    Write-Host "LOCAL_HOST_BEGIN suite=$Suite"
    $formats=@('src/game.rs','src/lib.rs','src/online_delivery.rs','src/town_login_ready.rs','src/skill_switch_c1.rs','src/switch_commands.rs','tests/town_login_ready.rs','tests/skill_switch_c1.rs','tests/skill_switch_c1_pure.rs') | ForEach-Object {"apps/native-host/$_"}
    $null=InvokePrivate $script:Rustfmt (@('--edition','2024','--check')+$formats) 'format'
    $clippyArguments=@('clippy','--manifest-path','apps/native-host/Cargo.toml','--locked','--offline','--test',$target)
    if ($isSwitch) {$clippyArguments+=@('--test','skill_switch_c1_pure')}
    $null=InvokePrivate $script:Cargo ($clippyArguments+@('--','-D','warnings')) 'clippy'
    $suffix=[DateTime]::UtcNow.ToString('yyyyMMddHHmmssfff')+([Security.Cryptography.RandomNumberGenerator]::GetInt32(100000,1000000)).ToString()
    $sourceDb="dnf100_${prefix}_source_$suffix"; $rustDb="dnf100_${prefix}_rust_$suffix"; $tcpDb="dnf100_${prefix}_tcp_$suffix"
    $password=RandomHex 24; $loginSecret=RandomHex 16
    $script:Secrets.Add($password);$script:Secrets.Add($loginSecret)
    $resource=[pscustomobject]@{Databases=@($sourceDb,$rustDb,$tcpDb);CreatedSchemas=[Collections.Generic.List[string]]::new();CreatedUser=$false}
    $script:Owned.Add($resource)
    $ownershipFile=Join-Path $script:LogRoot 'owned-resources.json'
    foreach ($database in $resource.Databases) {
        if ($database -notmatch '^dnf100_(switch_c1|town_ready)_(source|rust|tcp)_[0-9]{23}$') {Fail 'schema-name'}
        $null=Mysql "CREATE DATABASE $database;" ('create-'+$resource.CreatedSchemas.Count)
        $resource.CreatedSchemas.Add($database)
        [IO.File]::WriteAllText($ownershipFile,($resource | ConvertTo-Json -Depth 5))
    }
    $null=Mysql "CREATE USER 'cn100_audit'@'%' IDENTIFIED BY '$password';" 'create-user'
    $resource.CreatedUser=$true
    [IO.File]::WriteAllText($ownershipFile,($resource | ConvertTo-Json -Depth 5))
    foreach ($database in $resource.CreatedSchemas) {$null=Mysql "GRANT ALL ON $database.* TO 'cn100_audit'@'%';" ('grant-'+$resource.CreatedSchemas.IndexOf($database))}
    $fixture=Join-Path $script:LogRoot 'source.json'
    $fixtureEnvironment=@{CN100_MYSQL_CONNECTION="Server=127.0.0.1;Port=33360;User ID=cn100_audit;Password=$password;Database=$sourceDb;SSL Mode=None;AllowPublicKeyRetrieval=true"; RUST_AUTH_TEST_PASSWORD=$password; CN100_SYNTHETIC_LOGIN_SECRET=$loginSecret}
    $fixtureEnvironment[$sourceVariable]=$fixture;$fixtureEnvironment[$dbVariable]=$rustDb;$fixtureEnvironment[$tcpVariable]=$tcpDb
    if ($isSwitch) {$fixtureEnvironment.CSHARP_SWITCH_C1_DENSE_JSON=Join-Path $script:LogRoot 'dense-source.json'}
    $project=Join-Path $script:RepoRoot "tools/csharp-$oracle-oracle/Oracle.csproj"
    $properties=@("-p:CSharpSourceRoot=$script:SourceRoot",'-p:UseArtifactsOutput=true',"-p:ArtifactsPath=$(Join-Path $script:LogRoot 'dotnet-artifacts')",'-p:NuGetAudit=false',"-p:RestoreConfigFile=$script:NugetConfig","-p:RestorePackagesPath=$($script:Environment.NUGET_PACKAGES)","-p:RestoreSources=$script:OfflineFeed",'-p:RestoreAdditionalProjectSources=','-p:RestoreFallbackFolders=')
    $sourceLock=[IO.File]::Open((Join-Path $ToolRoot 'locks/freshroot-c1-build.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
    $null=InvokePrivate $script:Dotnet (@('restore',$project,'--disable-parallel','--configfile',$script:NugetConfig,'--packages',$script:Environment.NUGET_PACKAGES)+$properties) 'source-restore' -ExtraEnvironment $fixtureEnvironment
    $null=InvokePrivate $script:Dotnet (@('build',$project,'--no-restore','--nologo')+$properties) 'source-build' -ExtraEnvironment $fixtureEnvironment
    if ($isSwitch) {
        $denseResult=InvokePrivate $script:Dotnet (@('run','--project',$project,'--no-build','--no-restore')+$properties+@('--','--dense-pure',$fixtureEnvironment.CSHARP_SWITCH_C1_DENSE_JSON)) 'source-dense' -ExtraEnvironment $fixtureEnvironment
        $denseMarker='CSHARP_SWITCH_C1_DENSE_PURE_PASS cases=2 parts=38 saved-reader-rejected=true mysql=false'
        RequirePass $denseResult.Output ('^'+[regex]::Escape($denseMarker)+'\r?$');Write-Host $denseMarker
    }
    $sourceResult=InvokePrivate $script:Dotnet (@('run','--project',$project,'--no-build','--no-restore')+$properties+@('--',$fixture)) 'source' -ExtraEnvironment $fixtureEnvironment
    $sourceLock.Dispose();$sourceLock=$null
    RequirePass $sourceResult.Output ('^'+[regex]::Escape($sourceMarker)+'\r?$');Write-Host $sourceMarker
    if ($isSwitch) {
        $denseMarker='CSHARP_SWITCH_C1_DENSE_SEND_PASS cases=2 saved-reader-rejected=true actual-send-empty=true'
        RequirePass $sourceResult.Output ('^'+[regex]::Escape($denseMarker)+'\r?$');Write-Host $denseMarker
    }
    $testIndex=0
    foreach ($test in $tests) {
        $testTarget = if ($test.ContainsKey('Target')) {$test.Target} else {$target}
        $testResult=InvokePrivate $script:Cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--locked','--offline','--test',$testTarget,$test.Exact,'--','--ignored','--exact','--nocapture','--test-threads=1') ('test-'+$testIndex) -ExtraEnvironment $fixtureEnvironment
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
                    if ($database -notin $resource.Databases -or $database -notmatch '^dnf100_(switch_c1|town_ready)_(source|rust|tcp)_[0-9]{23}$') {Fail 'cleanup-ownership'}
                    $null=Mysql "DROP DATABASE $database;" ('cleanup-'+$resource.CreatedSchemas.IndexOf($database))
                }
                if ($resource.CreatedUser) {$null=Mysql "DROP USER 'cn100_audit'@'%';" 'cleanup-user'}
            }
        } catch {$cleaned=$false;$resultCode=1;$script:Summary.Status='failed';Write-Host 'LOCAL_HOST_FAIL category=cleanup stage=owned-resources'}
    }
    $script:Summary['ResourcesCleaned']=$cleaned
    if ($script:LogRoot) {[IO.File]::WriteAllText((Join-Path $script:LogRoot 'summary.json'),($script:Summary | ConvertTo-Json -Depth 8))}
    if ($lock) {$lock.Dispose()}
}
exit $resultCode
