#requires -Version 7.0
[CmdletBinding()]
param(
    [string]$RepoRoot = (Join-Path $PSScriptRoot '../..'),
    [string]$MysqlBin,
    [string]$AdminDefaultsFile,
    [string]$ToolRoot = 'D:/dnf/rust-parity-audit/local-env',
    [string]$CSharpRepo = 'D:/dnf/rust-parity-audit/csharp-fd72-20261229',
    [string]$DotnetExe = 'C:/Program Files/dotnet/dotnet.exe',
    [string]$SourceFixture,
    [string]$SourceFixtureSha256,
    [string]$TargetDir='D:/dnf/rust-parity-audit/local-env/target-unique-avatar',
    [string]$LoginProof,
    [string]$LoginProofSha256,
    [string]$CategoryFixture,
    [string]$CategoryFixtureSha256,
    [switch]$IncludeTcp,
    [switch]$Execute,
    [switch]$Plan
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$SourcePin = 'fd72e69992bcdf9cf46257469944832420df8a28'
$Suite = 'protection-collection-native'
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
$prefix = 'protection_collections'
$oracle = 'protection-collection-cases'
$sourceMarker = 'NATIVE_PROTECTION_COLLECTION_CASES_SQL_PASS cases=17 saves=6 denied=5 noop=6 directories=4'
try {
    $script:RepoRoot = FullPath $RepoRoot; $ToolRoot = FullPath $ToolRoot; $CSharpRepo = FullPath $CSharpRepo
    $program = [IO.File]::ReadAllText((Join-Path $script:RepoRoot 'apps/native-host/tests/protection_collection_cases.rs'))
    $program += [IO.File]::ReadAllText((Join-Path $script:RepoRoot 'apps/native-host/tests/support/protection_collection_cases.rs'))
    if (-not $program.Contains($SourcePin) -or -not $program.Contains($sourceMarker)) {Fail 'changed-source-contract'}
    if ($Plan -or -not $Execute) {
        Write-Host "LOCAL_PROTECTION_COLLECTION_PLAN source=$SourcePin cases=17 saves=6 denied=5 noop=6 native-sql=true"
        Write-Host 'LOCAL_PROTECTION_COLLECTION_PLAN no-processes-started no-credentials-read no-schema-or-user-created'
        exit 0
    }
    if (-not $IsWindows) {Fail 'windows-required'}
    if (-not $MysqlBin -or -not $AdminDefaultsFile) {Fail 'mysql-admin-inputs-required'}
    PrivateDirectory (Join-Path $ToolRoot 'private-host-runs')
    $script:LogRoot = Join-Path $ToolRoot ('private-host-runs/'+[DateTime]::UtcNow.ToString('yyyyMMddHHmmssfff')+'-'+(RandomHex 4))
    PrivateDirectory $script:LogRoot
    $null=[IO.Directory]::CreateDirectory((Join-Path $ToolRoot 'locks'))
    $lock=[IO.File]::Open((Join-Path $ToolRoot 'locks/protection-collection-cases-source.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
    $script:Dotnet=FullPath $DotnetExe; $script:MysqlExe=Join-Path (FullPath $MysqlBin) 'mysql.exe'
    $script:SourceRoot=Join-Path $CSharpRepo '100CN/02-开发源码/精灵的诗歌/src/FreshRoot'
    $script:Environment=@{
        DOTNET_ROOT=[IO.Path]::GetDirectoryName($script:Dotnet); DOTNET_CLI_HOME=(Join-Path $script:LogRoot 'dotnet-home')
        DOTNET_CLI_TELEMETRY_OPTOUT='1'; DOTNET_SKIP_FIRST_TIME_EXPERIENCE='1'; DOTNET_NOLOGO='1'; DOTNET_CLI_UI_LANGUAGE='en'
        DOTNET_GENERATE_ASPNET_CERTIFICATE='false'; NUGET_PACKAGES=(Join-Path $script:LogRoot 'nuget-packages')
        NUGET_PLUGIN_PATHS=''; NUGET_FALLBACK_PACKAGES=''; NUGET_HTTP_CACHE_PATH=(Join-Path $script:LogRoot 'nuget-http'); NUGET_SCRATCH=(Join-Path $script:LogRoot 'nuget-scratch')
    }
    $script:Environment.SOURCE_COMMIT=$SourcePin
    $git=(Get-Command git.exe).Source
    foreach ($pair in @(@('repo',$script:RepoRoot),@('source',$CSharpRepo))) {
        $head=InvokePrivate $git @('-C',$pair[1],'rev-parse','HEAD') ($pair[0]+'-head')
        $clean=InvokePrivate $git @('-C',$pair[1],'status','--porcelain=v1','--untracked-files=all') ($pair[0]+'-clean')
        if ($clean.Output.Trim()) {Fail 'dirty-checkout'}
        if ($pair[0] -eq 'source' -and $head.Output.Trim() -cne $SourcePin) {Fail 'source-pin'}
        if ($pair[0] -eq 'repo') {$script:Summary['RepoCommit']=$head.Output.Trim()}
    }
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
    $suffix=[DateTime]::UtcNow.ToString('yyyyMMddHHmmssfff')+([Security.Cryptography.RandomNumberGenerator]::GetInt32(100000,1000000)).ToString()
    $auditUser='cn100_audit_'+(RandomHex 6)
    $script:Secrets.Add($auditUser)
    $sourceDb="dnf100_${prefix}_rust_$suffix"
    $password=RandomHex 24; $loginSecret=RandomHex 16
    $script:Secrets.Add($password);$script:Secrets.Add($loginSecret)
    $resource=[pscustomobject]@{Databases=@($sourceDb);CreatedSchemas=[Collections.Generic.List[string]]::new();CreatedUser=$false;User=$auditUser}
    $script:Owned.Add($resource)
    $ownershipFile=Join-Path $script:LogRoot 'owned-resources.json'
    foreach ($database in $resource.Databases) {
        if ($database -notmatch '^dnf100_protection_collections_rust_[0-9]{23}$') {Fail 'schema-name'}
        $null=Mysql "CREATE DATABASE $database;" ('create-'+$resource.CreatedSchemas.Count)
        $resource.CreatedSchemas.Add($database)
        [IO.File]::WriteAllText($ownershipFile,($resource | ConvertTo-Json -Depth 5))
    }
    $null=Mysql "CREATE USER '$auditUser'@'%' IDENTIFIED BY '$password';" 'create-user'
    $resource.CreatedUser=$true
    [IO.File]::WriteAllText($ownershipFile,($resource | ConvertTo-Json -Depth 5))
    foreach ($database in $resource.CreatedSchemas) {$null=Mysql "GRANT ALL ON $database.* TO '$auditUser'@'%';" ('grant-'+$resource.CreatedSchemas.IndexOf($database))}
    $fixture=Join-Path $script:LogRoot 'source.json'
    $fixtureEnvironment=@{CN100_MYSQL_CONNECTION="Server=127.0.0.1;Port=33360;User ID=$auditUser;Password=$password;Database=$sourceDb;SSL Mode=None;AllowPublicKeyRetrieval=true"; CN100_SYNTHETIC_LOGIN_SECRET=$loginSecret}

    if($SourceFixtureSha256 -cnotmatch '^[0-9a-f]{64}$' -or (Get-FileHash -LiteralPath $SourceFixture -Algorithm SHA256).Hash.ToLowerInvariant() -cne $SourceFixtureSha256){Fail 'source-fixture-hash'}
    $script:Summary['FixtureSha256']=$SourceFixtureSha256
    $bin=Join-Path $ToolRoot 'rustup/toolchains/1.88.0-x86_64-pc-windows-msvc/bin'
    $envs=@{RUSTC=(Join-Path $bin 'rustc.exe');RUSTDOC=(Join-Path $bin 'rustdoc.exe');RUSTUP_HOME=(Join-Path $ToolRoot 'rustup');RUSTUP_TOOLCHAIN='1.88.0-x86_64-pc-windows-msvc';CARGO_HOME=(Join-Path $ToolRoot 'cargo');CARGO_TARGET_DIR=(FullPath $TargetDir);CARGO_INCREMENTAL='0';CARGO_BUILD_JOBS='2';CARGO_PROFILE_DEV_DEBUG='0';CARGO_PROFILE_TEST_DEBUG='0';PATH=($bin+';'+$env:PATH);CSHARP_PROTECTION_COLLECTION_CASES_JSON=(FullPath $SourceFixture);RUST_PROTECTION_AUTHORITY_DATABASE=$sourceDb;RUST_PROTECTION_AUTHORITY_SQL_USER=$auditUser;RUST_AUTH_TEST_PASSWORD=$password}
    $envs.RUST_BAG_PROTECTION_SQL_USER=$auditUser
    $result=InvokePrivate (Join-Path $bin 'cargo.exe') @('test','--manifest-path','apps/native-host/Cargo.toml','--test','protection_collection_cases','--locked','--offline','actual_fd72_protection_collection_cases_sql','--','--ignored','--exact','--nocapture','--test-threads=1') 'native-sql' -ExtraEnvironment $envs
    RequirePass $result.Output '^test result: ok\. 1 passed; 0 failed;'
    RequirePass $result.Output ('^'+[regex]::Escape($sourceMarker)+'\r?$');Write-Host $sourceMarker
    if ($CategoryFixture) {
        if ($CategoryFixtureSha256 -cnotmatch '^[a-f0-9]{64}$' -or (Get-FileHash -LiteralPath $CategoryFixture -Algorithm SHA256).Hash.ToLowerInvariant() -cne $CategoryFixtureSha256) {Fail 'source-category-hash'}
        $envs.CSHARP_PROTECTION_CATEGORY_JSON=FullPath $CategoryFixture
        $category=InvokePrivate (Join-Path $bin 'cargo.exe') @('test','--manifest-path','apps/native-host/Cargo.toml','--test','protection_category_boundary','--locked','--offline','actual_fd72_protection_unimplemented_category_boundary','--','--ignored','--exact','--nocapture','--test-threads=1') 'native-category' -ExtraEnvironment $envs
        RequirePass $category.Output '^test result: ok\. 1 passed; 0 failed;'
        $categoryMarker='NATIVE_PROTECTION_CATEGORY_BOUNDARY_PASS cases=4 unmapped=3 clear=1 source-rejection-not-assumed=true'
        RequirePass $category.Output ('^'+[regex]::Escape($categoryMarker)+'\r?$');Write-Host $categoryMarker
        $script:Summary['CategoryFixtureSha256']=$CategoryFixtureSha256
    }
    if ($IncludeTcp) {
        if (-not $LoginProof -or $LoginProofSha256 -cnotmatch '^[a-f0-9]{64}$' -or (Get-FileHash -LiteralPath $LoginProof -Algorithm SHA256).Hash.ToLowerInvariant() -cne $LoginProofSha256) {Fail 'source-proof-hash'}
        $proof=Get-Content -LiteralPath $LoginProof -Raw | ConvertFrom-Json
        if ($proof.Account -cne 'protection_collections' -or $proof.LoginPassword -cnotmatch '^[a-f0-9]{32}$' -or $proof.Mac -cnotmatch '^[a-f0-9]{12}$') {Fail 'source-proof-shape'}
        $script:Secrets.Add($proof.LoginPassword);$script:Secrets.Add($proof.Mac)
        $envs.RUST_PROTECTION_AUTHORITY_LOGIN_PASSWORD=$proof.LoginPassword
        $envs.RUST_PROTECTION_AUTHORITY_MAC=$proof.Mac
        $tcp=InvokePrivate (Join-Path $bin 'cargo.exe') @('test','--manifest-path','apps/native-host/Cargo.toml','--test','protection_collection_cases_tcp','--locked','--offline','actual_fd72_protection_collection_cases_tcp','--','--ignored','--exact','--nocapture','--test-threads=1') 'native-tcp' -ExtraEnvironment $envs
        RequirePass $tcp.Output '^test result: ok\. 1 passed; 0 failed;'
        $tcpMarker='NATIVE_PROTECTION_COLLECTION_CASES_TCP_PASS cases=17 source-frames=true directories=4'
        RequirePass $tcp.Output ('^'+[regex]::Escape($tcpMarker)+'\r?$');Write-Host $tcpMarker
    }
    foreach ($pair in @(@('repo',$script:RepoRoot),@('source',$CSharpRepo))) {
        $clean=InvokePrivate $git @('-C',$pair[1],'status','--porcelain=v1','--untracked-files=all') ($pair[0]+'-after')
        if ($clean.Output.Trim()) {Fail 'checkout-changed'}
    }
    $script:Summary.Status='passed';$script:Summary['Tests']=@('directory-cases17','source-catalog-only','capacity-ownership-unchanged')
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
                    if ($database -notin $resource.Databases -or $database -notmatch '^dnf100_protection_collections_rust_[0-9]{23}$') {Fail 'cleanup-ownership'}
                    $null=Mysql "DROP DATABASE $database;" ('cleanup-'+$resource.CreatedSchemas.IndexOf($database))
                }
                if ($resource.CreatedUser) {if ($resource.User -notmatch '^cn100_audit_[a-f0-9]{12}$') {Fail 'cleanup-user-ownership'};$null=Mysql "DROP USER '$auditUser'@'%';" 'cleanup-user'}
            }
        } catch {$cleaned=$false;$resultCode=1;$script:Summary.Status='failed';Write-Host 'LOCAL_HOST_FAIL category=cleanup stage=owned-resources'}
    }
    $script:Summary['ResourcesCleaned']=$cleaned
    if ($script:LogRoot) {[IO.File]::WriteAllText((Join-Path $script:LogRoot 'summary.json'),($script:Summary | ConvertTo-Json -Depth 8))}
    if ($lock) {$lock.Dispose()}
}
exit $resultCode
