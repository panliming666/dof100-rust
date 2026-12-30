#requires -Version 7.0
[CmdletBinding()]
param(
    [string]$ToolRoot='D:/dnf/rust-parity-audit/local-env',
    [string]$RepoRoot=(Join-Path $PSScriptRoot '../..'),
    [string]$CSharpRepo='D:/dnf/rust-parity-audit/csharp-fd72-20261229',
    [string]$MysqlBin,[string]$AdminDefaultsFile,[string]$DotnetExe,
    [string]$PublicNugetFeed,[string]$CSharpReferenceAssembly,[string]$TargetDirectory,
    [ValidateRange(1,600)][int]$SourceLockWaitSeconds=180,
    [switch]$Execute,[switch]$Plan,[switch]$Native,[switch]$Publication,[switch]$RoomPublication,[switch]$HostFlow,[switch]$FullDispatch,[switch]$SettlementPublication,[switch]$SettlementFaults,[switch]$Settlement,[switch]$Tcp,[switch]$PetProgress,[switch]$PetFlow,[switch]$GuildMetadata,[switch]$GuildFlow,[switch]$GuildFaults,[switch]$PickupMetadata,[switch]$PickupReceipts,[switch]$PickupFlow,[switch]$PickupFaults,[switch]$PickupPublication,[switch]$InventoryBoundary,[switch]$LifeFlow,[switch]$LifeFaults,[switch]$LifePublication,[switch]$LifePositive,[switch]$ReconnectFlow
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

function Fail([string]$Category) { throw [InvalidOperationException]::new("WISDOM_SOURCE_LOCAL_CATEGORY=$Category") }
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
        Write-Host "WISDOM_SOURCE_LOCAL_COMPILER code=$code"
    }
    foreach ($match in @([regex]::Matches($Text, '\bpanicked at ([A-Za-z0-9_./\\-]+\.rs:[0-9]+:[0-9]+):') | Select-Object -First 10)) { Write-Host "WISDOM_SOURCE_LOCAL_ASSERT location=$($match.Groups[1].Value)" }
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
    $script:RepoRoot=FullPath $RepoRoot; $ToolRoot=FullPath $ToolRoot; $CSharpRepo=FullPath $CSharpRepo
    if($Plan -or -not $Execute){Write-Host "WISDOM_SOURCE_PLAN source=$SourcePin mysql=127.0.0.1:33360 families=2 actual-entry-and-kills=true native=false";exit 0}
    if(-not $IsWindows -or -not $MysqlBin -or -not $AdminDefaultsFile){Fail 'explicit-local-inputs'}
    $privateRoot=Join-Path $ToolRoot 'private-wisdom-runs';PrivateDirectory $privateRoot
    $script:LogRoot=Join-Path $privateRoot ([DateTime]::UtcNow.ToString('yyyyMMddHHmmssfff')+'-'+(RandomHex 4));PrivateDirectory $script:LogRoot
    $null=[IO.Directory]::CreateDirectory((Join-Path $ToolRoot 'locks'))
    $suiteLock=[IO.File]::Open((Join-Path $ToolRoot 'locks/wisdom-source-parity.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
    $script:MysqlExe=Join-Path (FullPath $MysqlBin) 'mysql.exe'
    if(-not $DotnetExe){$DotnetExe=(Get-Command dotnet.exe -ErrorAction Stop).Source};$script:Dotnet=FullPath $DotnetExe
    foreach($path in @($script:MysqlExe,$script:Dotnet,(FullPath $AdminDefaultsFile),$CSharpReferenceAssembly)){if(-not (Test-Path -LiteralPath $path -PathType Leaf)){Fail 'tool-or-assembly-input'}}
    $script:Environment=@{SOURCE_COMMIT=$SourcePin;DOTNET_CLI_TELEMETRY_OPTOUT='1';DOTNET_SKIP_FIRST_TIME_EXPERIENCE='1';DOTNET_NOLOGO='1';DOTNET_CLI_UI_LANGUAGE='en';DOTNET_ROOT=([IO.Path]::GetDirectoryName($script:Dotnet));DOTNET_CLI_HOME=(Join-Path $script:LogRoot 'dotnet-home');NUGET_PACKAGES=(Join-Path $script:LogRoot 'nuget-packages');NUGET_PLUGIN_PATHS='';NUGET_FALLBACK_PACKAGES='';NUGET_HTTP_CACHE_PATH=(Join-Path $script:LogRoot 'nuget-http');NUGET_SCRATCH=(Join-Path $script:LogRoot 'nuget-scratch')}
    $head=InvokePrivate git.exe @('-C',$CSharpRepo,'rev-parse','HEAD') 'source-pin';if($head.Output.Trim() -cne $SourcePin){Fail 'source-pin'}
    foreach($spec in @(@('-C',$CSharpRepo,'diff','--exit-code'),@('-C',$CSharpRepo,'diff','--cached','--exit-code'),@('diff','--exit-code'),@('diff','--cached','--exit-code'))){$null=InvokePrivate git.exe $spec ('clean-'+(RandomHex 2))}
    foreach($tree in @($CSharpRepo,$script:RepoRoot)){$status=InvokePrivate git.exe @('-C',$tree,'status','--porcelain=v1','--untracked-files=normal') ('status-'+(RandomHex 2));if($status.Output.Trim()){Fail 'worktree-dirty'}}
    $head=InvokePrivate git.exe @('rev-parse','HEAD') 'repo-head';$script:Environment.RUST_COMMIT=$head.Output.Trim();$script:Summary.RepoCommit=$head.Output.Trim()
    if((Get-FileHash -LiteralPath $CSharpReferenceAssembly -Algorithm SHA256).Hash.ToLowerInvariant() -cne 'fd27c3c166af4068ee899009ab6e31ba0c367eacc70bfc1cdc70fa79e881e806'){Fail 'original-assembly-sha256'}
    $version=InvokePrivate $script:Dotnet @('--version') 'dotnet-version';if($version.Output.Trim() -notmatch '^10\.[0-9]+\.[0-9]+$'){Fail 'dotnet-version'}
    if(-not $PublicNugetFeed){$PublicNugetFeed=Join-Path $CSharpRepo '100CN/构建支持/离线包'};PrepareOfflineNuget $PublicNugetFeed
    $script:AdminArguments=@("--defaults-file=$(FullPath $AdminDefaultsFile)",'--no-login-paths','--protocol=TCP','--host=127.0.0.1','--port=33360','--connect-timeout=5','--batch','--raw','--skip-column-names','--default-character-set=utf8mb4','--binary-mode','--local-infile=0','--skip-reconnect')
    $section='';$hasUser=$false
    foreach($line in [IO.File]::ReadAllLines((FullPath $AdminDefaultsFile))){$value=$line.Trim();if(-not $value -or $value.StartsWith('#') -or $value.StartsWith(';')){continue};if($value -match '^\[([^\]]+)\]$'){$section=$Matches[1];if($section -ne 'client'){Fail 'admin-defaults-section'};continue};if($section -ne 'client' -or $value -notmatch '^(user|password|host|port|protocol)\s*=\s*(.*)$'){Fail 'admin-defaults-option'};$key=$Matches[1];$entry=$Matches[2].Trim().Trim('"').Trim("'");if($key -eq 'user'){$hasUser=$entry.Length -gt 0};if($key -eq 'password' -and $entry){$script:Secrets.Add($entry)};if($key -eq 'host' -and $entry -notin @('127.0.0.1','localhost','::1')){Fail 'admin-defaults-endpoint'};if($key -eq 'port' -and $entry -ne '33360'){Fail 'admin-defaults-endpoint'};if($key -eq 'protocol' -and $entry -ne 'TCP'){Fail 'admin-defaults-protocol'}}
    if(-not $hasUser){Fail 'admin-defaults-user'};VerifyServer
    $suffix=[DateTime]::UtcNow.ToString('yyyyMMddHHmmssfff')+([Security.Cryptography.RandomNumberGenerator]::GetInt32(100000,1000000)).ToString()
    $script:SourceDb="dnf100_wisdom_source_$suffix";if($Native){$script:RustDb="dnf100_wisdom_rust_$suffix"};$script:AuditUser='cn100_wisdom_'+(RandomHex 6);$password=RandomHex 24
    foreach($secret in @($script:AuditUser,$password)){$script:Secrets.Add($secret)};RecordOwnership
    if($script:SourceDb -notmatch '^dnf100_wisdom_source_[0-9]{23}$'){Fail 'schema-name'}
    $null=Mysql "CREATE DATABASE $script:SourceDb;" 'create-db';$script:CreatedSchemas.Add($script:SourceDb);RecordOwnership
    $null=Mysql "CREATE USER '$script:AuditUser'@'%' IDENTIFIED BY '$password';" 'create-user';$script:CreatedUser=$true;RecordOwnership
    $null=Mysql "GRANT ALL ON $script:SourceDb.* TO '$script:AuditUser'@'%';" 'grant-source'
    if($Native){
        if($script:RustDb -notmatch '^dnf100_wisdom_rust_[0-9]{23}$'){Fail 'rust-schema-name'}
        $null=Mysql "CREATE DATABASE $script:RustDb;" 'create-rust-db';$script:CreatedSchemas.Add($script:RustDb);RecordOwnership
        $null=Mysql "GRANT ALL ON $script:RustDb.* TO '$script:AuditUser'@'%';" 'grant-rust'
        $bin=Join-Path $ToolRoot 'rustup/toolchains/1.88.0-x86_64-pc-windows-msvc/bin'
        $script:Environment.RUSTUP_HOME=Join-Path $ToolRoot 'rustup';$script:Environment.CARGO_HOME=Join-Path $ToolRoot 'cargo';$script:Environment.CARGO_TARGET_DIR=Join-Path $ToolRoot 'target-wisdom-pillar';$script:Environment.RUSTUP_TOOLCHAIN='1.88.0-x86_64-pc-windows-msvc';$script:Environment.RUSTC=Join-Path $bin 'rustc.exe';$script:Environment.RUSTDOC=Join-Path $bin 'rustdoc.exe';$script:Environment.PATH=$bin+[IO.Path]::PathSeparator+$env:PATH;$script:Environment.CARGO_BUILD_JOBS='2';$script:Environment.CARGO_PROFILE_DEV_DEBUG='0';$script:Environment.CARGO_PROFILE_TEST_DEBUG='0';$script:Environment.CARGO_TERM_COLOR='never'
        $script:Environment.RUST_WISDOM_DATABASE=$script:RustDb;$script:Environment.RUST_WISDOM_SQL_USER=$script:AuditUser;$script:Environment.RUST_AUTH_TEST_PASSWORD=$password
    }
    $script:Environment.CN100_MYSQL_CONNECTION="Server=127.0.0.1;Port=33360;User ID=$script:AuditUser;Password=$password;Database=$script:SourceDb;SSL Mode=None;AllowPublicKeyRetrieval=true"
    $freshRootLock=Join-Path $ToolRoot 'locks/freshroot-c1-build.lock';$wait=[Diagnostics.Stopwatch]::StartNew()
    while($null -eq $sourceLock){try{$sourceLock=[IO.File]::Open($freshRootLock,[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)}catch [IO.IOException]{if($wait.Elapsed.TotalSeconds -ge $SourceLockWaitSeconds){Fail 'freshroot-lock-timeout'};Start-Sleep -Milliseconds 500}}
    $project=Join-Path $script:RepoRoot 'tools/csharp-wisdom-pillar-oracle/Oracle.csproj'
    $properties=@("-p:CSharpReferenceAssembly=$CSharpReferenceAssembly",'-p:UseArtifactsOutput=true',"-p:ArtifactsPath=$(Join-Path $script:LogRoot 'dotnet-artifacts')",'-p:NuGetAudit=false',"-p:RestoreSources=$script:OfflineFeed","-p:RestoreConfigFile=$script:NugetConfig","-p:RestorePackagesPath=$($script:Environment.NUGET_PACKAGES)",'-p:RestoreAdditionalProjectSources=','-p:RestoreFallbackFolders=')
    $null=InvokePrivate $script:Dotnet (@('restore',$project,'--configfile',$script:NugetConfig,'--packages',$script:Environment.NUGET_PACKAGES,'--disable-parallel')+$properties) 'source-restore'
    $null=InvokePrivate $script:Dotnet (@('build',$project,'--no-restore','--nologo')+$properties) 'source-build'
    VerifyServer
    $source=InvokePrivate $script:Dotnet (@('run','--project',$project,'--no-build','--no-restore')+$properties+@('--',$(if($ReconnectFlow){'--reconnect-flow'}elseif($LifePositive){'--life-positive'}elseif($LifePublication){'--life-io'}elseif($LifeFaults){'--life-faults'}elseif($LifeFlow){'--life-flow'}elseif($InventoryBoundary){'--pickup-boundaries'}elseif($PickupFaults){'--pickup-faults'}elseif($PickupPublication){'--pickup-io'}elseif($PickupFlow){'--pickup-flow'}elseif($PickupReceipts){'--pickup-receipts'}elseif($PickupMetadata){'--pickup-metadata'}elseif($GuildFaults){'--guild-faults'}elseif($GuildFlow){'--guild-flow'}elseif($GuildMetadata){'--guild-metadata'}elseif($PetFlow -and $SettlementPublication){'--pet-io'}elseif($PetFlow -and $SettlementFaults){'--pet-faults'}elseif($PetFlow){'--pet-flow'}elseif($PetProgress){'--pet-progress'}elseif($SettlementFaults){'--settlement-faults'}elseif($SettlementPublication){'--settlement-io'}elseif($HostFlow -or $Settlement -or $Tcp){'--host-flow'}elseif($RoomPublication){'--room-io'}elseif($Publication){'--flow-io'}else{'--flow'}),(Join-Path $script:LogRoot 'source.json'))) 'source-flow'
    RequirePass $source.Output $(if($ReconnectFlow){'^CSHARP_FD72_WISDOM_RECONNECT_PASS connections=3 actual-http=true actual-socket=true disconnects=2 paid-entries=3 coin-saves=1\r?$'}elseif($LifePositive){'^CSHARP_FD72_WISDOM_LIFE_POSITIVE_PASS families=2 actual-pool-commit=true paid-reentry=true c7-reselect=true\r?$'}elseif($LifePublication){'^CSHARP_FD72_WISDOM_LIFE_IO_PASS families=5 original-caught32=true committed-prefix=true\r?$'}elseif($LifeFaults){'^CSHARP_FD72_WISDOM_LIFE_FAULT_PASS families=3 actual-trigger=true raw-cas=true retry=true\r?$'}elseif($LifeFlow){'^CSHARP_FD72_WISDOM_LIFE_FLOW_PASS families=3 actual-paid-entry=true actual-death=true actual-revival=true actual-reenter=true\r?$'}elseif($InventoryBoundary){'^CSHARP_FD72_WISDOM_INVENTORY_BOUNDARY_PASS cases=2 original-positive-pool=true original-full-materials=true\r?$'}elseif($PickupFaults){'^CSHARP_FD72_WISDOM_PICKUP_FAULT_PASS cases=3 actual-trigger=true literal-cas=true retry=true\r?$'}elseif($PickupPublication){'^CSHARP_FD72_WISDOM_PICKUP_IO_PASS cases=4 actual-paid-ground=true committed-prefix=true\r?$'}elseif($PickupFlow){'^CSHARP_FD72_WISDOM_PICKUP_FLOW_PASS families=2 actual-pillar-ground=true actual-repeat=true old-map=true\r?$'}elseif($PickupReceipts){'^CSHARP_FD72_WISDOM_RECEIPT_PASS items=246 myth=35 cases=773 no-mysql=true\r?$'}elseif($PickupMetadata){'^CSHARP_FD72_WISDOM_PICKUP_METADATA_PASS items=[0-9]+ myth=35 no-mysql=true\r?$'}elseif($GuildFaults){'^CSHARP_FD72_WISDOM_GUILD_FAULT_PASS cases=3 actual-trigger=true actual-feedback=true\r?$'}elseif($GuildFlow){'^CSHARP_FD72_WISDOM_GUILD_FLOW_PASS families=3 actual-create=true actual-clear=true\r?$'}elseif($GuildMetadata){'^CSHARP_FD72_WISDOM_GUILD_METADATA_PASS levels=100 no-mysql=true\r?$'}elseif($PetFlow -and $SettlementPublication){'^CSHARP_FD72_WISDOM_PET_IO_PASS cases=15 actual-entry=true actual-prefix=true\r?$'}elseif($PetFlow -and $SettlementFaults){'^CSHARP_FD72_WISDOM_PET_SQL_FAULT_PASS cases=3 actual-trigger=true retry=true\r?$'}elseif($PetFlow){'^CSHARP_FD72_WISDOM_PET_FLOW_PASS families=4 actual-entry=true actual-pet-fatigue=true\r?$'}elseif($PetProgress){'^CSHARP_FD72_PET_PROGRESS_PASS forms=[0-9]+ cases=[0-9]+ no-mysql=true\r?$'}elseif($SettlementFaults){'^CSHARP_FD72_WISDOM_SETTLEMENT_SQL_FAULT_PASS cases=3 actual-trigger=true retry=true\r?$'}elseif($SettlementPublication){'^CSHARP_FD72_WISDOM_SETTLEMENT_IO_PASS cases=7 actual-entry=true actual-prefix=true\r?$'}elseif($HostFlow -or $Settlement -or $Tcp){'^CSHARP_FD72_WISDOM_HOST_FLOW_PASS families=2 actual-entry=true publication-observed=true\r?$'}elseif($RoomPublication){'^CSHARP_FD72_WISDOM_ROOM_IO_PASS cases=9 actual-entry=true actual-prefix=true\r?$'}elseif($Publication){'^CSHARP_FD72_WISDOM_ENTRY_IO_PASS cases=6 actual-paid-prefix=true\r?$'}else{'^CSHARP_FD72_WISDOM_FLOW_PASS families=2 actual-entry=true actual-kills=true\r?$'})
    if($sourceLock){$sourceLock.Dispose();$sourceLock=$null}
    if($Native){
        if($TargetDirectory){$script:Environment.CARGO_TARGET_DIR=FullPath $TargetDirectory}
        $script:Environment.CSHARP_WISDOM_FLOW_JSON=Join-Path $script:LogRoot 'source.json'
        $cargo=Join-Path $bin 'cargo.exe'
        if($ReconnectFlow){
            $reconnect=InvokePrivate $cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--test','wisdom_reconnect_tcp','--locked','--offline','actual_fd72_wisdom_abrupt_disconnect_relogin_and_reentry','--','--ignored','--exact','--nocapture') 'native-reconnect-tcp'
            RequirePass $reconnect.Output '^NATIVE_FD72_WISDOM_RECONNECT_PASS connections=3 actual-http=true disconnects=2 paid-entries=3 coin-saves=1 original-life-frames=true\r?$'
        }elseif($LifeFlow -and $Tcp){
            $life=InvokePrivate $cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--test','wisdom_life_tcp','--locked','--offline','actual_fd72_wisdom_life_paid_reentry_tcp','--','--ignored','--exact','--nocapture') 'native-life-tcp'
            RequirePass $life.Output $(if($LifePositive){'^NATIVE_FD72_WISDOM_LIFE_POSITIVE_TCP_PASS families=2 paid-entries=4 life-commands=18 c7-reselect=true original13=true pool23=true\r?$'}else{'^NATIVE_FD72_WISDOM_LIFE_TCP_PASS families=3 commands=27 paid-entries=6 full-life-frames=true coin-delta=true repeat-zero-write=true\r?$'})
        }elseif($LifeFlow){
            $life=InvokePrivate $cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--test','wisdom_life_sql','--locked','--offline','actual_fd72_wisdom_life_original_sql','--','--ignored','--exact','--nocapture') 'native-life-sql'
            RequirePass $life.Output $(if($LifePositive){'^NATIVE_FD72_WISDOM_LIFE_POSITIVE_SQL_PASS families=2 commands=18 pool23=true full-raw-state=true repeat-zero-write=true\r?$'}elseif($LifePublication){'^NATIVE_FD72_WISDOM_LIFE_IO_PASS families=5 commands=19 caught32=true committed-prefix=true full-frames=true full-state=true\r?$'}elseif($LifeFaults){'^NATIVE_FD72_WISDOM_LIFE_FAULT_PASS families=3 commands=15 raw-cas=true real-rollback=true retry-once=true\r?$'}else{'^NATIVE_FD72_WISDOM_LIFE_SQL_PASS families=3 commands=27 saves=2 full-frames=true full-state=true canonical-coins=true\r?$'})
        }elseif($InventoryBoundary -and $Settlement){
            $settle=InvokePrivate $cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--test','wisdom_settlement_sql','--locked','--offline','actual_fd72_wisdom_settlement_sql_and_original_failures','--','--ignored','--exact','--nocapture') 'native-inventory-settlement'
            RequirePass $settle.Output '^NATIVE_FD72_WISDOM_SETTLEMENT_SQL_PASS cases=6 full-frames=true full-sql=true original-failures=true host=false\r?$'
        }elseif(($InventoryBoundary -or $PickupFlow -or $PickupFaults -or $PickupPublication) -and -not $Tcp){
            $pickup=InvokePrivate $cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--test','wisdom_pickup_sql','--locked','--offline','actual_fd72_wisdom_pickup_full_source_sql','--','--ignored','--exact','--nocapture') 'native-pickup-sql'
            RequirePass $pickup.Output $(if($InventoryBoundary){'^NATIVE_FD72_WISDOM_INVENTORY_BOUNDARY_PASS cases=4 positive-pool=true full-materials=true exact-native-cas=true\r?$'}elseif($PickupFaults){'^NATIVE_FD72_WISDOM_PICKUP_FAULT_PASS cases=6 full-state=true full-frames=true raw-cas=true retry=true\r?$'}elseif($PickupPublication){'^NATIVE_FD72_WISDOM_PICKUP_IO_PASS cases=4 committed-prefix=true full-state=true full-frames=true\r?$'}else{'^NATIVE_FD72_WISDOM_PICKUP_SQL_PASS families=2 all-source-c43=true full-state=true full-frames=true returned-instance=true\r?$'})
        }elseif($PickupReceipts){
            $script:Environment.CSHARP_WISDOM_RECEIPTS_JSON=Join-Path $script:LogRoot 'source.json'
            $receipts=InvokePrivate $cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--test','wisdom_pickup','--locked','--offline','actual_fd72_wisdom_received_copy_and_retained_metadata','--','--ignored','--exact','--nocapture') 'native-receipts'
            RequirePass $receipts.Output '^NATIVE_FD72_WISDOM_RECEIPT_PASS cases=773 myth=35 full-state=true retained-no-roll=true host=false\r?$'
        }elseif($PetProgress){
            $script:Environment.CSHARP_WISDOM_PET_JSON=Join-Path $script:LogRoot 'source.json'
            $petResult=InvokePrivate $cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--test','wisdom_pet_progress','--locked','--offline','actual_fd72_complete_pet_progress','--','--ignored','--exact','--nocapture') 'native-pet-progress'
            RequirePass $petResult.Output '^NATIVE_FD72_PET_PROGRESS_PASS forms=1999 cases=6834 raw-state=true\r?$'
        }elseif($Tcp){
            $tcpResult=InvokePrivate $cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--test','wisdom_tcp','--locked','--offline','actual_fd72_wisdom_paid_host_tcp','--','--ignored','--exact','--nocapture') 'native-wisdom-tcp'
            if(-not $InventoryBoundary){RequirePass $tcpResult.Output $(if($GuildFlow){'^NATIVE_FD72_WISDOM_TCP_PASS families=3 actual-c4-entry=true original-room-bodies=true one-pillar=true explicit46=true direct42-no-fragments=true rng-independent=true\r?$'}elseif($PetFlow){'^NATIVE_FD72_WISDOM_TCP_PASS families=4 actual-c4-entry=true original-room-bodies=true one-pillar=true explicit46=true direct42-no-fragments=true rng-independent=true\r?$'}else{'^NATIVE_FD72_WISDOM_TCP_PASS families=2 actual-c4-entry=true original-room-bodies=true one-pillar=true explicit46=true direct42-no-fragments=true rng-independent=true\r?$'})}
            if($InventoryBoundary){RequirePass $tcpResult.Output '^NATIVE_FD72_WISDOM_INVENTORY_TCP_PASS families=2 positive-pool=true full-materials=true actual-c4-entry=true duplicate-zero-write=true\r?$'}elseif($PickupFlow){RequirePass $tcpResult.Output '^NATIVE_FD72_WISDOM_PICKUP_TCP_PASS families=2 source-pool=true exact-delta=true duplicate-zero-write=true old-instance-rejected=true\r?$'}
        }elseif($GuildFaults -or $GuildFlow -or $PetFlow -or $Settlement -or $SettlementPublication -or $SettlementFaults){
            $settlementResult=InvokePrivate $cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--test','wisdom_settlement_sql','--locked','--offline','actual_fd72_wisdom_settlement_sql_and_original_failures','--','--ignored','--exact','--nocapture') 'native-settlement-sql'
            RequirePass $settlementResult.Output $(if($GuildFaults){'^NATIVE_FD72_WISDOM_SETTLEMENT_SQL_PASS cases=5 full-frames=true full-sql=true original-failures=true host=false\r?$'}elseif($GuildFlow){'^NATIVE_FD72_WISDOM_SETTLEMENT_SQL_PASS cases=9 full-frames=true full-sql=true original-failures=true host=false\r?$'}elseif($PetFlow -and $SettlementPublication){'^NATIVE_FD72_WISDOM_SETTLEMENT_SQL_PASS cases=15 full-frames=true full-sql=true original-failures=true host=false\r?$'}elseif($PetFlow -and $SettlementFaults){'^NATIVE_FD72_WISDOM_SETTLEMENT_SQL_PASS cases=6 full-frames=true full-sql=true original-failures=true host=false\r?$'}elseif($PetFlow){'^NATIVE_FD72_WISDOM_SETTLEMENT_SQL_PASS cases=12 full-frames=true full-sql=true original-failures=true host=false\r?$'}elseif($SettlementPublication){'^NATIVE_FD72_WISDOM_SETTLEMENT_SQL_PASS cases=7 full-frames=true full-sql=true original-failures=true host=false\r?$'}elseif($SettlementFaults){'^NATIVE_FD72_WISDOM_SETTLEMENT_SQL_PASS cases=6 full-frames=true full-sql=true original-failures=true host=false\r?$'}else{'^NATIVE_FD72_WISDOM_SETTLEMENT_SQL_PASS cases=4 full-frames=true full-sql=true original-failures=true host=false\r?$'})
        }elseif($HostFlow -and $FullDispatch){
            $dispatchResult=InvokePrivate $cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--test','wisdom_dispatch_sql','--locked','--offline','actual_fd72_wisdom_full_kill_dispatch_sql_and_frames','--','--ignored','--exact','--nocapture') 'native-dispatch-sql'
            RequirePass $dispatchResult.Output '^NATIVE_FD72_WISDOM_DISPATCH_SQL_PASS families=2 full-frames=true full-sql=true cached-hud=true host=false\r?$'
        }elseif($HostFlow){
            $battleResult=InvokePrivate $cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--test','wisdom_battle_sql','--locked','--offline','actual_fd72_wisdom_kill_sql_and_source_publication_stages','--','--ignored','--exact','--nocapture') 'native-battle-sql'
            RequirePass $battleResult.Output '^NATIVE_FD72_WISDOM_BATTLE_SQL_PASS families=2 source-publication=true source-sql=true independent-xp-wear=true host=false\r?$'
        }elseif($RoomPublication){
            $roomResult=InvokePrivate $cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--test','wisdom_rooms','--locked','--offline','actual_fd72_wisdom_room_original_send_failures','--','--ignored','--exact','--nocapture') 'native-room-io'
            RequirePass $roomResult.Output '^NATIVE_FD72_WISDOM_ROOM_IO_PASS cases=9 actual-prefix=true volatile=true\r?$'
        }elseif($Publication){
            $ioResult=InvokePrivate $cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--test','wisdom_entry_io','--locked','--offline','actual_fd72_wisdom_entry_original_send_failures_and_volatile_stages','--','--ignored','--exact','--nocapture','--test-threads=1') 'native-entry-io'
            RequirePass $ioResult.Output '^NATIVE_FD72_WISDOM_ENTRY_IO_PASS cases=6 actual-source-prefix=true source-bodies-except-rng=true host=false\r?$'
        }else{
        $pure=InvokePrivate $cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--test','wisdom_entry','--locked','--offline','actual_fd72_wisdom_paid_entry_state_and_complete_packets','--','--ignored','--exact','--nocapture') 'native-entry'
        RequirePass $pure.Output '^NATIVE_FD72_WISDOM_ENTRY_PASS families=2 frames=86 source-candidate=true host=false\r?$'
        $sqlResult=InvokePrivate $cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--test','wisdom_entry_sql','--locked','--offline','actual_fd72_wisdom_entry_sql_and_publication_prefixes','--','--ignored','--exact','--nocapture','--test-threads=1') 'native-entry-sql'
        RequirePass $sqlResult.Output '^NATIVE_FD72_WISDOM_ENTRY_SQL_PASS cases=14 original-debit=true source-bodies-except-rng=true host=false\r?$'
        }
    }
    $script:Summary.Status='passed';$script:Summary.SourceFixtureSha256=(Get-FileHash -LiteralPath (Join-Path $script:LogRoot 'source.json') -Algorithm SHA256).Hash.ToLowerInvariant();$exitCode=0
    if($ReconnectFlow){Write-Host ("WISDOM_RECONNECT_LOCAL_PASS source-connections=3 native="+[bool]$Native)}elseif($LifeFlow){Write-Host ("WISDOM_LIFE_FLOW_LOCAL_PASS native="+[bool]$Native)}elseif($InventoryBoundary){Write-Host ("WISDOM_INVENTORY_BOUNDARY_LOCAL_PASS native="+[bool]$Native)}elseif($PickupFaults -or $PickupPublication){Write-Host ("WISDOM_PICKUP_BOUNDARY_LOCAL_PASS native="+[bool]$Native)}elseif($PickupFlow){Write-Host ("WISDOM_PICKUP_FLOW_LOCAL_PASS source=2 native="+[bool]$Native)}elseif($PickupReceipts){Write-Host ("WISDOM_RECEIPT_LOCAL_PASS source=773 native="+[bool]$Native)}elseif($PickupMetadata){Write-Host 'WISDOM_PICKUP_METADATA_SOURCE_PASS'}elseif($GuildFaults){Write-Host ("WISDOM_GUILD_FAULT_LOCAL_PASS source=3 native="+[bool]$Native)}elseif($GuildFlow){Write-Host ("WISDOM_GUILD_FLOW_LOCAL_PASS source=3 native="+[bool]$Native+" tcp="+[bool]$Tcp)}elseif($GuildMetadata){Write-Host 'WISDOM_GUILD_METADATA_SOURCE_PASS levels=100'}elseif($PetFlow){Write-Host ("WISDOM_PET_FLOW_LOCAL_PASS source=4 native="+[bool]$Native+" tcp="+[bool]$Tcp)}elseif($PetProgress){Write-Host 'WISDOM_PET_PROGRESS_SOURCE_PASS'}elseif($Tcp){Write-Host 'WISDOM_TCP_LOCAL_PASS source=2 native-tcp=2 independent-rng=true'}elseif($Settlement -or $SettlementFaults -or $SettlementPublication){Write-Host ("WISDOM_SETTLEMENT_LOCAL_PASS source=true native="+[bool]$Native)}elseif($SettlementPublication){Write-Host 'WISDOM_SETTLEMENT_SOURCE_IO_PASS cases=7 native=false'}elseif($HostFlow){Write-Host $(if($Native){'WISDOM_BATTLE_LOCAL_PASS source=2 native-sql=2 host=false'}else{'WISDOM_HOST_SOURCE_PASS families=2 native=false'})}elseif($RoomPublication){Write-Host $(if($Native){'WISDOM_ROOM_LOCAL_IO_PASS source=9 native=9 host=false'}else{'WISDOM_SOURCE_ROOM_IO_PASS cases=9 native=false'})}elseif($Publication){Write-Host $(if($Native){'WISDOM_ENTRY_LOCAL_IO_PASS source=6 native=6 host=false'}else{'WISDOM_SOURCE_LOCAL_IO_PASS cases=6 native=false'})}elseif($Native){Write-Host 'WISDOM_ENTRY_LOCAL_PASS source=2 entry=2 sql=14 host=false'}else{Write-Host 'WISDOM_SOURCE_LOCAL_PASS families=2 native=false'}
} catch {
    $category=if($_.Exception.Message -match '^WISDOM_SOURCE_LOCAL_CATEGORY=([a-z0-9-]+)$'){$Matches[1]}else{'runner-exception'}
    $script:Summary.Status='failed';$script:Summary.Failure=[ordered]@{Category=$category;Stage=$script:Stage}
    if($script:LogRoot){[IO.File]::WriteAllText((Join-Path $script:LogRoot 'runner-error.log'),(Redact $_.Exception.ToString()),[Text.UTF8Encoding]::new($false))}
    Write-Host "WISDOM_SOURCE_LOCAL_FAIL category=$category stage=$script:Stage"
    Write-Host "WISDOM_SOURCE_LOCAL_ERROR type=$($_.Exception.GetType().Name) line=$($_.InvocationInfo.ScriptLineNumber)"
} finally {
    if($sourceLock){$sourceLock.Dispose()};$cleanup=$true
    if($script:CreatedSchemas.Count -gt 0 -or $script:CreatedUser){try{VerifyServer;foreach($database in $script:CreatedSchemas){if($database -notin @($script:SourceDb,$script:RustDb) -or $database -notmatch '^dnf100_wisdom_(source|rust)_[0-9]{23}$'){Fail 'cleanup-ownership'};$null=Mysql "DROP DATABASE $database;" 'cleanup-db'};if($script:CreatedUser){if($script:AuditUser -notmatch '^cn100_wisdom_[a-f0-9]{12}$'){Fail 'cleanup-user'};$null=Mysql "DROP USER '$script:AuditUser'@'%';" 'cleanup-user'}}catch{$cleanup=$false;$exitCode=1;$script:Summary.Status='failed';Write-Host 'WISDOM_SOURCE_LOCAL_FAIL category=cleanup stage=owned-resources'}}
    $script:Summary.ResourcesCleaned=$cleanup;if($script:LogRoot){[IO.File]::WriteAllText((Join-Path $script:LogRoot 'summary.json'),($script:Summary|ConvertTo-Json -Depth 8),[Text.UTF8Encoding]::new($false))};if($suiteLock){$suiteLock.Dispose()}
}
exit $exitCode
