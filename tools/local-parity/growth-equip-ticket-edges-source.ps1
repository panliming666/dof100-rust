#requires -Version 7.0
[CmdletBinding()]
param(
    [string]$RepoRoot = (Join-Path $PSScriptRoot '../..'),
    [string]$MysqlBin,
    [string]$AdminDefaultsFile,
    [string]$ToolRoot = 'D:/dnf/rust-parity-audit/local-env',
    [string]$CSharpRepo = 'D:/dnf/rust-parity-audit/csharp-fd72-20261229',
    [string]$DotnetExe = 'C:/Program Files/dotnet/dotnet.exe',
    [string]$OriginalAssembly,
    [string]$OriginalAssemblySha256,
    [switch]$PrecedeManagedPass,
    [switch]$Execute,
    [switch]$Plan
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$SourcePin = 'fd72e69992bcdf9cf46257469944832420df8a28'
$Suite = 'growth-equip-edges'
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
$prefix = 'growth_equip'
$oracle = 'growth-equip-ticket'
$sourceMarker = 'CSHARP_FD72_GROWTH_EQUIP_EDGES_PASS positive=1 boundary=35 io=10 fresh507=2 original-entry=true'
try {
    $script:RepoRoot = FullPath $RepoRoot; $ToolRoot = FullPath $ToolRoot; $CSharpRepo = FullPath $CSharpRepo
    $program = [IO.File]::ReadAllText((Join-Path $script:RepoRoot 'tools/csharp-growth-equip-ticket-oracle/Program.cs'))
    $program += [IO.File]::ReadAllText((Join-Path $script:RepoRoot 'tools/csharp-growth-equip-ticket-oracle/Host.cs'))
    if (-not $program.Contains($SourcePin) -or -not $program.Contains($sourceMarker)) {Fail 'changed-source-contract'}
    if ($Plan -or -not $Execute) {
        Write-Host "LOCAL_GROWTH_EQUIP_PLAN suite=$Suite source=$SourcePin expected-marker=$sourceMarker"
        Write-Host 'LOCAL_GROWTH_EQUIP_HOST_PLAN no-processes-started no-credentials-read no-schema-or-user-created'
        exit 0
    }
    if (-not $IsWindows) {Fail 'windows-required'}
    if (-not $MysqlBin -or -not $AdminDefaultsFile) {Fail 'mysql-admin-inputs-required'}
    PrivateDirectory (Join-Path $ToolRoot 'private-host-runs')
    $script:LogRoot = Join-Path $ToolRoot ('private-host-runs/'+[DateTime]::UtcNow.ToString('yyyyMMddHHmmssfff')+'-'+(RandomHex 4))
    PrivateDirectory $script:LogRoot
    $null=[IO.Directory]::CreateDirectory((Join-Path $ToolRoot 'locks'))
    $lock=[IO.File]::Open((Join-Path $ToolRoot 'growth-equip-source.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
    $script:Dotnet=FullPath $DotnetExe; $script:MysqlExe=Join-Path (FullPath $MysqlBin) 'mysql.exe'
    $script:SourceRoot=Join-Path $CSharpRepo '100CN/02-开发源码/精灵的诗歌/src/FreshRoot'
    $script:Environment=@{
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
    $sourceDb="dnf100_${prefix}_source_$suffix"
    $passDb="dnf100_${prefix}_source_$($suffix.Substring(0,22))$(([int]::Parse($suffix.Substring(22))+1)%10)"
    $password=RandomHex 24; $loginSecret=RandomHex 16; $auditUser="cn100_audit_$(RandomHex 6)"; $mac=RandomHex 6
    $script:Secrets.Add($password);$script:Secrets.Add($loginSecret);$script:Secrets.Add($mac)
    $resource=[pscustomobject]@{Databases=$(if($PrecedeManagedPass){@($sourceDb,$passDb)}else{@($sourceDb)});CreatedSchemas=[Collections.Generic.List[string]]::new();CreatedUser=$false;User=$auditUser}
    $script:Owned.Add($resource)
    $ownershipFile=Join-Path $script:LogRoot 'owned-resources.json'
    foreach ($database in $resource.Databases) {
        if ($database -notmatch '^dnf100_growth_equip_source_[0-9]{23}$') {Fail 'schema-name'}
        $null=Mysql "CREATE DATABASE $database;" ('create-'+$resource.CreatedSchemas.Count)
        $resource.CreatedSchemas.Add($database)
        [IO.File]::WriteAllText($ownershipFile,($resource | ConvertTo-Json -Depth 5))
    }
    $null=Mysql "CREATE USER '$auditUser'@'%' IDENTIFIED BY '$password';" 'create-user'
    $resource.CreatedUser=$true
    [IO.File]::WriteAllText($ownershipFile,($resource | ConvertTo-Json -Depth 5))
    foreach ($database in $resource.CreatedSchemas) {$null=Mysql "GRANT ALL ON $database.* TO '$auditUser'@'%';" ('grant-'+$resource.CreatedSchemas.IndexOf($database))}
    $fixture=Join-Path $script:LogRoot 'source.json'
    $fixtureEnvironment=@{CN100_MYSQL_CONNECTION="Server=127.0.0.1;Port=33360;User ID=$auditUser;Password=$password;Database=$sourceDb;SSL Mode=None;AllowPublicKeyRetrieval=true"; CN100_SYNTHETIC_LOGIN_SECRET=$loginSecret;CN100_BAG_PROTECTION_MAC=$mac;SOURCE_COMMIT=$SourcePin}

    $project=Join-Path $script:RepoRoot "tools/csharp-$oracle-oracle/Oracle.csproj"
    $properties=@("-p:CSharpSourceRoot=$script:SourceRoot",'-p:UseArtifactsOutput=true',"-p:ArtifactsPath=$(Join-Path $script:LogRoot 'dotnet-artifacts')",'-p:NuGetAudit=false',"-p:RestoreConfigFile=$script:NugetConfig","-p:RestorePackagesPath=$($script:Environment.NUGET_PACKAGES)","-p:RestoreSources=$script:OfflineFeed",'-p:RestoreAdditionalProjectSources=','-p:RestoreFallbackFolders=')
    if ($OriginalAssembly) {
        $OriginalAssembly=FullPath $OriginalAssembly
        if ($OriginalAssemblySha256 -cnotmatch '^[0-9a-f]{64}$' -or (Get-FileHash -LiteralPath $OriginalAssembly -Algorithm SHA256).Hash.ToLowerInvariant() -cne $OriginalAssemblySha256) {Fail 'original-assembly-hash'}
        $script:Summary['OriginalAssemblySha256']=$OriginalAssemblySha256
        $properties += "-p:CSharpReferenceAssembly=$OriginalAssembly"
    } else {
        $sourceLock=[IO.File]::Open((Join-Path $ToolRoot 'locks/freshroot-c1-build.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
    }
    $null=InvokePrivate $script:Dotnet (@('restore',$project,'--disable-parallel','--configfile',$script:NugetConfig,'--packages',$script:Environment.NUGET_PACKAGES)+$properties) 'source-restore' -ExtraEnvironment $fixtureEnvironment
    $null=InvokePrivate $script:Dotnet (@('build',$project,'--no-restore','--nologo')+$properties) 'source-build' -ExtraEnvironment $fixtureEnvironment
    if($PrecedeManagedPass){
        $passEnvironment=$fixtureEnvironment.Clone();$passEnvironment.CN100_MYSQL_CONNECTION=$passEnvironment.CN100_MYSQL_CONNECTION.Replace("Database=$sourceDb;","Database=$passDb;")
        $passResult=InvokePrivate $script:Dotnet (@('run','--project',$project,'--no-build','--no-restore')+$properties+@('--','--pass-host',(Join-Path $script:LogRoot 'preceding-pass.json'))) 'preceding-pass' -ExtraEnvironment $passEnvironment
        RequirePass $passResult.Output '^CSHARP_FD72_GROWTH_EQUIP_PASS_HOST_PASS cases=2 saves=2 repeats=2 opcodes=44,507 managed-after-entry=true\r?$'
        Write-Host 'FIXTURE_PRECEDING_PASS_COMPLETED same-parent=true separate-schema=true'
    }
    $sourceResult=InvokePrivate $script:Dotnet (@('run','--project',$project,'--no-build','--no-restore')+$properties+@('--','--edges',$fixture)) 'source' -ExtraEnvironment $fixtureEnvironment
    if ($sourceLock) {$sourceLock.Dispose();$sourceLock=$null}
    RequirePass $sourceResult.Output ('^'+[regex]::Escape($sourceMarker)+'\r?$');Write-Host $sourceMarker
    foreach($line in ($sourceResult.Output -split "`n")){if($line -match '^FIXTURE_ACTIVITY_PRECONDITION master=[01] pass=[01]\r?$'){Write-Host $line.Trim()}}
    foreach ($pair in @(@('repo',$script:RepoRoot),@('source',$CSharpRepo))) {
        $clean=InvokePrivate $git @('-C',$pair[1],'status','--porcelain=v1','--untracked-files=all') ($pair[0]+'-after')
        if ($clean.Output.Trim()) {Fail 'checkout-changed'}
    }
    $script:Summary.Status='passed';$script:Summary['Tests']=@($sourceMarker)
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
                    if ($database -notin $resource.Databases -or $database -notmatch '^dnf100_growth_equip_source_[0-9]{23}$') {Fail 'cleanup-ownership'}
                    $null=Mysql "DROP DATABASE $database;" ('cleanup-'+$resource.CreatedSchemas.IndexOf($database))
                }
                if ($resource.CreatedUser) {if ($resource.User -cnotmatch '^cn100_audit_[a-f0-9]{12}$') {Fail 'cleanup-user-ownership'};$null=Mysql "DROP USER '$($resource.User)'@'%';" 'cleanup-user'}
            }
        } catch {$cleaned=$false;$resultCode=1;$script:Summary.Status='failed';Write-Host 'LOCAL_HOST_FAIL category=cleanup stage=owned-resources'}
    }
    $script:Summary['ResourcesCleaned']=$cleaned
    if ($script:LogRoot) {[IO.File]::WriteAllText((Join-Path $script:LogRoot 'summary.json'),($script:Summary | ConvertTo-Json -Depth 8))}
    if ($lock) {$lock.Dispose()}
}
exit $resultCode
