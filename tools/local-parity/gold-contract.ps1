#requires -Version 7.0
[CmdletBinding()]
param(
    [ValidateSet('gold-contract','bag-cash-expansion','coin-cash','stack-cash','avatar-cash-expansion','avatar-expansion-coupon','personal-cargo-cash','account-cargo-box-fd72','myth-light-fd72','myth-light-repair-fd72','clone-visual-fd72','clone-visual-network-fd72','temporary-relic-sale-fd72','temporary-relic-publication-fd72','temporary-relic-network-fd72','monthly-capsule-feedback-fd72','monthly-capsule-network-fd72','stale-ground-fd72','stale-ground-network-fd72','selection-gift-authority-fd72','random-gift-late-bag-fd72','random-gift-fd72','nested-selection-chain-fd72','nested-selection-gift-fd72','selection-gift-fd72','golden-capsule-fd72','golden-capsule-network-fd72','golden-capsule-peers-fd72','golden-capsule-dungeon-peers-fd72','golden-capsule-progress-peers-fd72','blade-delete-network-fd72','blade-delete-save-fd72','blade-delete-storage-fd72','golden-capsule-peer-send-1331-fd72','golden-capsule-peer-send-1878-fd72','golden-capsule-peer-send-2-fd72','golden-capsule-peer-send-1337-fd72','blade-delete-registered-off-fd72')][string]$Suite = 'gold-contract',
    [string]$ToolRoot = 'D:/dnf/rust-parity-audit/local-env',
    [string]$MysqlBin,
    [string]$AdminDefaultsFile,
    [string]$RepoRoot = (Join-Path $PSScriptRoot '../..'),
    [string]$CSharpRepo = 'D:/dnf/rust-parity-audit/csharp-dev-20261229',
    [string]$DotnetExe,
    [string]$CSharpReferenceAssembly,
    [Alias('NugetFeed')][string]$PublicNugetFeed,
    [string]$CargoHome,
    [string]$CargoTargetDir,
    [string]$ReuseSourceConfiguration,
    [ValidateRange(30,3600)][int]$MaxStageSeconds = 900,
    [switch]$Offline = $true,
    [switch]$Execute,
    [switch]$LegacyRoleDeleteRegression,
    [switch]$Plan
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$SourcePin = if($Suite -in @('account-cargo-box-fd72','myth-light-fd72','myth-light-repair-fd72','clone-visual-fd72','clone-visual-network-fd72','temporary-relic-sale-fd72','temporary-relic-publication-fd72','temporary-relic-network-fd72','monthly-capsule-feedback-fd72','monthly-capsule-network-fd72','stale-ground-fd72','stale-ground-network-fd72','selection-gift-authority-fd72','random-gift-late-bag-fd72','random-gift-fd72','nested-selection-chain-fd72','nested-selection-gift-fd72','selection-gift-fd72','golden-capsule-fd72','golden-capsule-network-fd72','golden-capsule-peers-fd72','golden-capsule-dungeon-peers-fd72','golden-capsule-progress-peers-fd72','blade-delete-network-fd72','blade-delete-save-fd72','blade-delete-storage-fd72','golden-capsule-peer-send-1331-fd72','golden-capsule-peer-send-1878-fd72','golden-capsule-peer-send-2-fd72','golden-capsule-peer-send-1337-fd72','blade-delete-registered-off-fd72')){'fd72e69992bcdf9cf46257469944832420df8a28'}else{'c1a8d2be81b08db83ca07f8595bc9188253f1f09'}
if($Suite -in @('account-cargo-box-fd72','myth-light-fd72','myth-light-repair-fd72','clone-visual-fd72','clone-visual-network-fd72','temporary-relic-sale-fd72','temporary-relic-publication-fd72','temporary-relic-network-fd72','monthly-capsule-feedback-fd72','monthly-capsule-network-fd72','stale-ground-fd72','stale-ground-network-fd72','selection-gift-authority-fd72','random-gift-late-bag-fd72','random-gift-fd72','nested-selection-chain-fd72','nested-selection-gift-fd72','selection-gift-fd72','golden-capsule-fd72','golden-capsule-network-fd72','golden-capsule-peers-fd72','golden-capsule-dungeon-peers-fd72','golden-capsule-progress-peers-fd72','blade-delete-network-fd72','blade-delete-save-fd72','blade-delete-storage-fd72','golden-capsule-peer-send-1331-fd72','golden-capsule-peer-send-1878-fd72','golden-capsule-peer-send-2-fd72','golden-capsule-peer-send-1337-fd72','blade-delete-registered-off-fd72') -and -not $PSBoundParameters.ContainsKey('CSharpRepo')){$CSharpRepo='D:/dnf/rust-parity-audit/csharp-fd72-20261229'}
$Toolchain = '1.88.0-x86_64-pc-windows-msvc'
$script:Secrets = [System.Collections.Generic.List[string]]::new()
$script:LogRoot = $null
$script:Stage = 'preflight'
$script:Environment = @{}
$script:Summary = [ordered]@{ Schema = 1; SourceCommit = $SourcePin; SourceVerified = $false; Rust = '1.88.0'; Status = 'not-run'; Suites = @() }
$script:Owned = [System.Collections.Generic.List[object]]::new()
$script:ServerUuid = $null
$script:AdminArguments = @()
$script:MysqlExe = $null
$script:NugetConfig = $null
$script:OfflineFeed = $null
$script:FreshRootLock = $null
$lock = $null
$exitCode = 1

function Fail([string]$Category) { throw [System.InvalidOperationException]::new("LOCAL_PARITY_CATEGORY=$Category") }
function FullPath([string]$Value) { [System.IO.Path]::GetFullPath($Value) }
function RandomHex([int]$Bytes) {
    $value = [byte[]]::new($Bytes)
    [System.Security.Cryptography.RandomNumberGenerator]::Fill($value)
    [Convert]::ToHexString($value).ToLowerInvariant()
}
function Redact([string]$Text) {
    foreach ($secret in $script:Secrets) { if ($secret.Length -gt 0) { $Text = $Text.Replace($secret, '[redacted]') } }
    $Text
}
function PrivateDirectory([string]$Path) {
    $null = [System.IO.Directory]::CreateDirectory($Path)
    $directory = [System.IO.DirectoryInfo]::new($Path)
    # Read and persist only DACL access information. Constructing a new
    # multi-section descriptor can request SeSecurityPrivilege on re-entry.
    $acl = [System.IO.FileSystemAclExtensions]::GetAccessControl($directory, [System.Security.AccessControl.AccessControlSections]::Access)
    $inherit = [System.Security.AccessControl.InheritanceFlags]'ContainerInherit,ObjectInherit'
    $propagate = [System.Security.AccessControl.PropagationFlags]::None
    $allow = [System.Security.AccessControl.AccessControlType]::Allow
    $rights = [System.Security.AccessControl.FileSystemRights]::FullControl
    $sids = @([System.Security.Principal.WindowsIdentity]::GetCurrent().User, [System.Security.Principal.SecurityIdentifier]::new('S-1-5-18'))
    $wanted = @($sids | ForEach-Object Value | Select-Object -Unique)
    $rules = @($acl.GetAccessRules($true, $true, [System.Security.Principal.SecurityIdentifier]))
    $present = @($rules | ForEach-Object { $_.IdentityReference.Value } | Select-Object -Unique)
    $exact = $acl.AreAccessRulesProtected -and $rules.Count -eq $wanted.Count -and $present.Count -eq $wanted.Count
    foreach ($rule in $rules) {
        if ($rule.IsInherited -or $rule.IdentityReference.Value -notin $wanted -or $rule.AccessControlType -ne $allow -or $rule.FileSystemRights -ne $rights -or $rule.InheritanceFlags -ne $inherit -or $rule.PropagationFlags -ne $propagate) { $exact = $false }
    }
    if ($exact) { return }
    $acl.SetAccessRuleProtection($true, $false)
    foreach ($rule in @($acl.GetAccessRules($true, $false, [System.Security.Principal.SecurityIdentifier]))) { $acl.RemoveAccessRuleSpecific($rule) }
    foreach ($sid in $sids) {
        $rule = [System.Security.AccessControl.FileSystemAccessRule]::new($sid, 'FullControl', $inherit, $propagate, $allow)
        $acl.AddAccessRule($rule)
    }
    [System.IO.FileSystemAclExtensions]::SetAccessControl($directory, $acl)
}
function SafeDetails([string]$Text) {
    $codes = [regex]::Matches($Text, '\berror(?:\[(E[0-9]{4})\]| (CS[0-9]{4})):?') |
        ForEach-Object { if ($_.Groups[1].Success) { $_.Groups[1].Value } else { $_.Groups[2].Value } } | Sort-Object -Unique
    foreach ($code in @($codes | Select-Object -First 20)) { Write-Host "LOCAL_PARITY_COMPILER code=$code" }
    $locations = [regex]::Matches($Text, 'apps[/\\]native-host[/\\][A-Za-z0-9_./\\-]+\.rs:[0-9]+:[0-9]+') |
        ForEach-Object Value | Sort-Object -Unique
    foreach ($location in @($locations | Select-Object -First 10)) { Write-Host "LOCAL_PARITY_ASSERT location=$location" }
    foreach ($match in @([regex]::Matches($Text, '(?m)^FIXTURE_CHECKPOINT [a-z0-9_]{1,40} index=[0-9]{1,6}\r?$') | Select-Object -Last 5)) { Write-Host $match.Value.Trim() }
    foreach ($match in @([regex]::Matches($Text, '(?m)^(?:GOLD_CONTRACT|BAG_CASH|COIN_CASH|STACK_CASH|AVATAR_CASH|AVATAR_COUPON|PERSONAL_CARGO_CASH|ACCOUNT_BOXES_FD72|MYTH_LIGHT_FD72)_(?:TCP_)?CASE [a-z0-9-]{1,80}\r?$') | Select-Object -Last 1)) { Write-Host $match.Value.Trim() }
    foreach ($match in @([regex]::Matches($Text, '(?m)^CSHARP_(?:GOLD_CONTRACT|BAG_CASH|COIN_CASH|STACK_CASH|AVATAR_CASH|AVATAR_COUPON|PERSONAL_CARGO_CASH|ACCOUNT_BOXES_FD72|MYTH_LIGHT_FD72)_ORACLE_FAILURE type=[A-Za-z0-9]{1,64}\r?$') | Select-Object -Last 1)) { Write-Host $match.Value.Trim() }
}
function InvokePrivate {
    param([string]$Exe, [string[]]$Arguments, [ValidatePattern('^[a-z0-9-]+$')][string]$Name,
        [string]$InputText = '', [hashtable]$ExtraEnvironment = @{}, [switch]$AllowFailure)
    $script:Stage = $Name
    $start = [System.Diagnostics.ProcessStartInfo]::new()
    $start.FileName = $Exe
    $start.WorkingDirectory = $script:RepoRoot
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.RedirectStandardInput = $true
    $start.StandardOutputEncoding = [System.Text.UTF8Encoding]::new($false)
    $start.StandardErrorEncoding = [System.Text.UTF8Encoding]::new($false)
    foreach ($argument in $Arguments) { $start.ArgumentList.Add($argument) }
    foreach ($inheritedName in @('MYSQL_PWD', 'MYSQL_HOST', 'MYSQL_TCP_PORT', 'MYSQL_UNIX_PORT', 'MYSQL_TEST_LOGIN_FILE')) { $null = $start.Environment.Remove($inheritedName) }
    foreach ($key in $script:Environment.Keys) { $start.Environment[$key] = [string]$script:Environment[$key] }
    foreach ($key in $ExtraEnvironment.Keys) { $start.Environment[$key] = [string]$ExtraEnvironment[$key] }
    $process = [System.Diagnostics.Process]::new()
    try {
        $process.StartInfo = $start
        $null = $process.Start()
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        if ($InputText.Length -gt 0) { $process.StandardInput.Write($InputText) }
        $process.StandardInput.Close()
        $timedOut = -not $process.WaitForExit($MaxStageSeconds * 1000)
        if ($timedOut) {
            # This Process object owns the child launched above, not a PID
            # supplied by a caller or discovered from the machine inventory.
            if (-not $process.HasExited) { $process.Kill($true) }
            $process.WaitForExit()
        }
        $result = [pscustomobject]@{ Code = $process.ExitCode; Output = $stdout.GetAwaiter().GetResult(); Error = $stderr.GetAwaiter().GetResult() }
        $text = Redact ($result.Output + "`n" + $result.Error)
        [System.IO.File]::WriteAllText((Join-Path $script:LogRoot "$Name.log"), $text, [System.Text.UTF8Encoding]::new($false))
        if ($timedOut) { SafeDetails $text; Fail 'owned-child-timeout' }
        if ($result.Code -ne 0 -and -not $AllowFailure) { SafeDetails $text; Fail 'child-process' }
        $result
    } finally { $process.Dispose() }
}
function Mysql([string]$Sql, [string]$Name, [switch]$AllowFailure) {
    InvokePrivate -Exe $script:MysqlExe -Arguments $script:AdminArguments -Name $Name -InputText ($Sql + "`n") -AllowFailure:$AllowFailure
}
function VerifyServer {
    $result = Mysql 'SELECT @@port,@@global.local_infile,@@global.bind_address,@@server_uuid;' 'admin-endpoint'
    $fields = $result.Output.Trim() -split "`t"
    if ($fields.Count -ne 4 -or $fields[0] -ne '33360' -or $fields[1] -ne '0' -or $fields[2] -notin @('127.0.0.1', '::1', 'localhost') -or $fields[3] -notmatch '^[0-9a-fA-F-]{36}$') { Fail 'mysql-endpoint' }
    if ($script:ServerUuid -and $fields[3] -ne $script:ServerUuid) { Fail 'mysql-instance-changed' }
    $script:ServerUuid = $fields[3]
}
function RequirePass([string]$Text, [string]$Pattern) {
    if (-not [regex]::IsMatch($Text, $Pattern, [System.Text.RegularExpressions.RegexOptions]::Multiline)) { SafeDetails $Text; Fail 'missing-pass-marker' }
}
function PrepareOfflineNuget([string]$Feed) {
    $feedPath = FullPath $Feed
    if ($feedPath -notmatch '^[A-Za-z]:[\\/]' -or -not (Test-Path -LiteralPath $feedPath -PathType Container)) { Fail 'offline-feed-directory' }
    # Same four public SHA512 pins as csharp-switch-c1-oracle/run-pure.ps1
    # and tools/local-toolchain-bootstrap; no user feed/cache fallback.
    $packages = @(
        @('npgsql.9.0.3.nupkg', 'nOuOWgxLAM+FR5cjROLgOaxY9P/FifQTYY8/yEc/CSd+Bppg1hAjVR959uZCjXRjAz2tM0uy6D8oFXdJqUxW+A=='),
        @('mysqlconnector.3.0.0.nupkg', 'FGVX3nevLZo2gfTRVwKBmldhDam9OewwBP0Y8sXKHSquKcE7BDHfs8CRVkcWrW+rxAE8b1l/t3dYcm4cfIMYRg=='),
        @('microsoft.extensions.logging.abstractions.10.0.15.nupkg', 'BxDcU6n0HWlprUFwWrpkNocsSmojQT9hb+mwDqKdk3CtwTuynGPM0zmRLoWXrE7Z/6QYK5TAVcGLPRp/qukYBg=='),
        @('microsoft.extensions.dependencyinjection.abstractions.10.0.15.nupkg', '/BgAnpJqGZShUhmN819eO638XinCiSfAhd6msE/Wa3Hp18bj+9YpV7PQiZRXtUYlEWy+fuR8dKCGDxuTtmG1Tw==')
    )
    $isolated = Join-Path $script:LogRoot 'public-offline-feed'
    PrivateDirectory $isolated
    foreach ($package in $packages) {
        $path = Join-Path $feedPath $package[0]
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { Fail 'offline-package-missing' }
        $hasher = [System.Security.Cryptography.SHA512]::Create()
        $inputFile = [System.IO.File]::OpenRead($path)
        try { $actual = [Convert]::ToBase64String($hasher.ComputeHash($inputFile)) }
        finally { $inputFile.Dispose(); $hasher.Dispose() }
        if ($actual -cne $package[1]) { Fail 'offline-package-integrity' }
        [System.IO.File]::Copy($path, (Join-Path $isolated $package[0]), $false)
    }
    $escaped = [System.Security.SecurityElement]::Escape($isolated)
    $script:OfflineFeed = $isolated
    $script:NugetConfig = Join-Path $script:LogRoot 'NuGet.Config'
    [System.IO.File]::WriteAllText($script:NugetConfig, "<configuration><packageSources><clear/><add key=`"public-offline`" value=`"$escaped`"/></packageSources><fallbackPackageFolders><clear/></fallbackPackageFolders></configuration>", [System.Text.UTF8Encoding]::new($false))
    $script:Summary['OfflineNugetPackages'] = 4
}
function DiscoverSuite([string]$Name) {
    if($Name -eq 'selection-gift-authority-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-ordinary-selection-scope';PureCheck=$null;Formats=@('apps/native-host/src/selection_gift.rs','apps/native-host/src/game_selection_gift.rs','apps/native-host/src/dark_remodel.rs','apps/native-host/src/dark_remodel/service.rs','apps/native-host/src/dark_remodel/receipt.rs','apps/native-host/tests/selection_gift.rs','apps/native-host/tests/selection_gift_transaction.rs','apps/native-host/tests/selection_gift_tcp.rs');SourceMarkers=@('CSHARP_FD72_ORDINARY_SELECTION_AUTHORITY_PASS cases=3 options=6 positivePool=true original-entry=true');Tests=@([pscustomobject]@{Target='selection_gift_transaction';Exact='actual_fd72_ordinary_selection_retained_authority_store';Marker='^NATIVE_FD72_ORDINARY_SELECTION_AUTHORITY_SQL_PASS cases=3 frames=[0-9]+ raw=true hidden=true sibling=true\r?$'},[pscustomobject]@{Target='selection_gift_tcp';Exact='actual_fd72_ordinary_selection_retained_authority_tcp';Marker='^NATIVE_FD72_ORDINARY_SELECTION_AUTHORITY_TCP_PASS cases=3 frames=[0-9]+ raw=true hidden=true sibling=true\r?$'})}
    }
    if($Name -eq 'random-gift-late-bag-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-ordinary-selection-scope';PureCheck=$null;Formats=@('apps/native-host/src/random_gift.rs','apps/native-host/src/random_gift/service.rs','apps/native-host/tests/support/random_gift_observed.rs','apps/native-host/src/game_random_gift.rs','apps/native-host/src/dark_remodel.rs','apps/native-host/src/dark_remodel/service.rs','apps/native-host/src/dark_remodel/receipt.rs','apps/native-host/tests/random_gift.rs','apps/native-host/tests/random_gift_transaction.rs','apps/native-host/tests/random_gift_tcp.rs');SourceMarkers=@('CSHARP_FD72_RANDOM_GIFT_LATE_BAG_PASS firstFits=true lateRejected=true rollback=true');Tests=@([pscustomobject]@{Target='random_gift_transaction';Exact='actual_fd72_random_gift_late_batch_store';Marker='^NATIVE_FD72_RANDOM_GIFT_LATE_SQL_PASS firstFits=true lateRejected=true rollback=true cases=[0-9]+ frames=[0-9]+\r?$'},[pscustomobject]@{Target='random_gift_tcp';Exact='actual_fd72_random_gift_late_batch_tcp';Marker='^NATIVE_FD72_RANDOM_GIFT_LATE_TCP_PASS firstFits=true lateRejected=true rollback=true cases=[0-9]+ frames=[0-9]+\r?$'})}
    }
    if($Name -eq 'random-gift-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-ordinary-selection-scope';PureCheck=$null;Formats=@('apps/native-host/src/random_gift.rs','apps/native-host/src/random_gift/service.rs','apps/native-host/tests/support/random_gift_observed.rs','apps/native-host/src/game_random_gift.rs','apps/native-host/src/dark_remodel.rs','apps/native-host/src/dark_remodel/service.rs','apps/native-host/src/dark_remodel/receipt.rs','apps/native-host/tests/random_gift.rs','apps/native-host/tests/random_gift_transaction.rs','apps/native-host/tests/random_gift_tcp.rs');SourceMarkers=@('CSHARP_FD72_RANDOM_GIFT_PROBE_PASS source=8111 cases=8 outcomes=2 batch100=true host=false store=false','CSHARP_FD72_RANDOM_GIFT_HOST_PASS cases=29 source=8111 positivePool=true original-entry=true');Tests=@([pscustomobject]@{Target='random_gift';Exact='actual_fd72_random_gift_8111_plan_and_receipt';Marker='^NATIVE_FD72_RANDOM_GIFT_PROBE_PASS source=8111 cases=8 outcomes=2 batch100=true host=false store=false\r?$'},[pscustomobject]@{Target='random_gift_transaction';Exact='actual_fd72_random_gift_atomic_store_and_publication';Marker='^NATIVE_FD72_RANDOM_GIFT_SQL_PASS cases=29 frames=[0-9]+ raw-state=true current-cache-only=true\r?$'},[pscustomobject]@{Target='random_gift_tcp';Exact='actual_fd72_random_gift_native_tcp';Marker='^NATIVE_FD72_RANDOM_GIFT_TCP_PASS cases=26 frames=[0-9]+ positivePool=true original-entry=true sqlFailure=true\r?$'})}
    }
    if($Name -eq 'nested-selection-chain-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-ordinary-selection-scope';PureCheck=$null;Formats=@('apps/native-host/src/nested_selection_gift.rs','apps/native-host/src/nested_selection_gift/service.rs','apps/native-host/src/game_nested_selection_gift.rs','apps/native-host/src/dark_remodel.rs','apps/native-host/src/dark_remodel/service.rs','apps/native-host/src/dark_remodel/receipt.rs','apps/native-host/tests/nested_selection_gift.rs','apps/native-host/tests/nested_selection_gift_transaction.rs','apps/native-host/tests/nested_selection_gift_tcp.rs');SourceMarkers=@('CSHARP_FD72_NESTED_SELECTION_CHAIN_PASS commands=2 parentToChild=true childToGear=true coldRelogin=true');Tests=@([pscustomobject]@{Target='nested_selection_gift_transaction';Exact='actual_fd72_nested_selection_parent_chain_store';Marker='^NATIVE_FD72_NESTED_SELECTION_CHAIN_SQL_PASS commands=2 frames=[0-9]+ parentToChild=true childToGear=true\r?$'},[pscustomobject]@{Target='nested_selection_gift_tcp';Exact='actual_fd72_nested_selection_parent_chain_tcp';Marker='^NATIVE_FD72_NESTED_SELECTION_CHAIN_TCP_PASS commands=2 frames=[0-9]+ parentToChild=true childToGear=true coldRelogin=true\r?$'})}
    }
    if($Name -eq 'nested-selection-gift-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-ordinary-selection-scope';PureCheck=$null;Formats=@('apps/native-host/src/nested_selection_gift.rs','apps/native-host/src/nested_selection_gift/service.rs','apps/native-host/src/game_nested_selection_gift.rs','apps/native-host/src/dark_remodel.rs','apps/native-host/src/dark_remodel/service.rs','apps/native-host/src/dark_remodel/receipt.rs','apps/native-host/tests/nested_selection_gift.rs','apps/native-host/tests/nested_selection_gift_transaction.rs','apps/native-host/tests/nested_selection_gift_tcp.rs');SourceMarkers=@('CSHARP_FD72_NESTED_SELECTION_PLAN_PASS cases=76 boxes=2 products=5 host=false store=false','CSHARP_FD72_NESTED_SELECTION_HOST_PASS cases=34 boxes=2 products=5 positivePool=true coldRelogin=true');Tests=@([pscustomobject]@{Target='nested_selection_gift';Exact='actual_fd72_nested_selection_plan_and_receipt';Marker='^NATIVE_FD72_NESTED_SELECTION_PLAN_PASS cases=76 accepted=65 products=5 host=false store=false\r?$'},[pscustomobject]@{Target='nested_selection_gift_transaction';Exact='actual_fd72_nested_selection_atomic_store_and_publication';Marker='^NATIVE_FD72_NESTED_SELECTION_SQL_PASS cases=34 frames=[0-9]+ raw-state=true current-cache-only=true\r?$'},[pscustomobject]@{Target='nested_selection_gift_tcp';Exact='actual_fd72_nested_selection_native_tcp';Marker='^NATIVE_FD72_NESTED_SELECTION_TCP_PASS cases=31 frames=[0-9]+ positivePool=true coldRelogin=true\r?$'})}
    }
    if($Name -eq 'selection-gift-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-ordinary-selection-scope';PureCheck=$null;Formats=@('apps/native-host/src/selection_gift.rs','apps/native-host/src/game_selection_gift.rs','apps/native-host/src/dark_remodel.rs','apps/native-host/src/dark_remodel/service.rs','apps/native-host/src/dark_remodel/receipt.rs','apps/native-host/tests/selection_gift.rs','apps/native-host/tests/selection_gift_transaction.rs','apps/native-host/tests/selection_gift_tcp.rs');SourceMarkers=@('CSHARP_ORDINARY_SELECTION_PLAN_PASS cases=45 host=false store=false','CSHARP_FD72_ORDINARY_SELECTION_HOST_PASS cases=34 options=6 positivePool=true original-entry=true');Tests=@([pscustomobject]@{Target='selection_gift';Exact='actual_fd72_ordinary_selection_plan_and_receipt';Marker='^NATIVE_FD72_ORDINARY_SELECTION_PLAN_PASS cases=45 accepted=30 host=false store=false\r?$'},[pscustomobject]@{Target='selection_gift_transaction';Exact='actual_fd72_ordinary_selection_atomic_store_and_publication';Marker='^NATIVE_FD72_ORDINARY_SELECTION_SQL_PASS cases=34 frames=[0-9]+ raw-state=true current-cache-only=true\r?$'},[pscustomobject]@{Target='selection_gift_tcp';Exact='actual_fd72_ordinary_selection_native_tcp';Marker='^NATIVE_FD72_ORDINARY_SELECTION_TCP_PASS cases=31 frames=[0-9]+ positivePool=true original-entry=true sqlFailure=true\r?$'})}
    }
    if($Name -match '^golden-capsule-peer-send-(1331|1878|2|1337)-fd72$'){
        $op=$Matches[1]
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-golden-capsule-peer-send-prefix';PureCheck=$null;Formats=@('apps/native-host/src/game_golden_peer_send_proof.rs','apps/native-host/src/game_golden_capsule.rs','apps/native-host/src/online_delivery/adventure_share.rs');SourceMarkers=@("CSHARP_GOLDEN_CAPSULE_PEER_SEND_PASS connections=2 commands=4 opcode=$op retired=true originAlive=true");Tests=@([pscustomobject]@{Target='@lib';Exact='game::golden_peer_send_proof::actual_fd72_golden_capsule_peer_send_failure_host_prefix';Marker="^NATIVE_GOLDEN_CAPSULE_PEER_SEND_PASS connections=2 commands=4 opcode=$op retired=1 originAlive=1 frames=\d+\r?`$"})}
    }
    if($Name -eq 'blade-delete-registered-off-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-actual-c681-registration-closed-c6';PureCheck=$null;Formats=@('apps/native-host/src/blade_delete.rs','apps/native-host/src/store/role_delete.rs','apps/native-host/tests/blade_delete_tcp.rs');SourceMarkers=@('CSHARP_FD72_BLADE_DELETE_GUARD_PASS cases=217 host=false store=false','CSHARP_BLADE_DELETE_REGISTERED_OFF_PASS commands=3 enrollment=actual681 openBlocked=true closedSaved=1');Tests=@([pscustomobject]@{Target='@lib';Exact='blade_delete::tests::actual_fd72_blade_deletion_restriction_matches_original_api';Marker='^NATIVE_FD72_BLADE_DELETE_GUARD_PASS cases=217 host=false store=false\r?$'},[pscustomobject]@{Target='blade_delete_tcp';Exact='actual_fd72_blade_legacy_delete_native_tcp_and_complete_physical_state';Marker='^NATIVE_FD72_BLADE_DELETE_REGISTERED_OFF_PASS commands=3 enrollment=source681 closedSaved=1 frames=\d+ fullPhysical=true\r?$'})}
    }
    if($Name -eq 'blade-delete-storage-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-original-c6-storage-rollback-close-reconnect';PureCheck=$null;Formats=@('apps/native-host/src/blade_delete.rs','apps/native-host/src/store/role_delete.rs','apps/native-host/tests/blade_delete_tcp.rs');SourceMarkers=@('CSHARP_FD72_BLADE_DELETE_GUARD_PASS cases=217 host=false store=false','CSHARP_BLADE_DELETE_STORAGE_PASS commands=2 rollback=true noAck=true reconnect=true saved=1');Tests=@([pscustomobject]@{Target='@lib';Exact='blade_delete::tests::actual_fd72_blade_deletion_restriction_matches_original_api';Marker='^NATIVE_FD72_BLADE_DELETE_GUARD_PASS cases=217 host=false store=false\r?$'},[pscustomobject]@{Target='blade_delete_tcp';Exact='actual_fd72_blade_legacy_delete_native_tcp_and_complete_physical_state';Marker='^NATIVE_FD72_BLADE_DELETE_STORAGE_PASS commands=2 rollback=1 noAck=1 reconnect=1 saved=1 frames=\d+ fullPhysical=true\r?$'})}
    }
    if($Name -eq 'blade-delete-save-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-blade-roster-independent-conversion-failure';PureCheck=$null;Formats=@('apps/native-host/src/blade_delete.rs','apps/native-host/src/store/role_delete.rs','apps/native-host/tests/blade_delete_tcp.rs');SourceMarkers=@('CSHARP_FD72_BLADE_DELETE_GUARD_PASS cases=217 host=false store=false','CSHARP_BLADE_DELETE_SAVE_FAILURE_PASS variants=2 commands=5 saved=2 conversions=2 faultHits=1 independent=true');Tests=@([pscustomobject]@{Target='@lib';Exact='blade_delete::tests::actual_fd72_blade_deletion_restriction_matches_original_api';Marker='^NATIVE_FD72_BLADE_DELETE_GUARD_PASS cases=217 host=false store=false\r?$'},[pscustomobject]@{Target='blade_delete_tcp';Exact='actual_fd72_blade_legacy_delete_native_tcp_and_complete_physical_state';Marker='^NATIVE_FD72_BLADE_DELETE_SAVE_FAILURE_PASS variants=2 commands=5 saved=2 conversions=2 faultHits=1 frames=\d+ fullPhysical=true\r?$'})}
    }
    if($Name -eq 'blade-delete-network-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-blade-legacy-delete-full-native-socket';PureCheck=$null;Formats=@('apps/native-host/src/blade_delete.rs','apps/native-host/src/store/role_delete.rs','apps/native-host/tests/blade_delete_tcp.rs');SourceMarkers=@('CSHARP_FD72_BLADE_DELETE_GUARD_PASS cases=217 host=false store=false','CSHARP_BLADE_DELETE_NETWORK_PASS variants=16 commands=33 saved=10 conversions=5 identity=true activity=factory-off');Tests=@([pscustomobject]@{Target='@lib';Exact='blade_delete::tests::actual_fd72_blade_deletion_restriction_matches_original_api';Marker='^NATIVE_FD72_BLADE_DELETE_GUARD_PASS cases=217 host=false store=false\r?$'},[pscustomobject]@{Target='blade_delete_tcp';Exact='actual_fd72_blade_legacy_delete_native_tcp_and_complete_physical_state';Marker='^NATIVE_FD72_BLADE_DELETE_TCP_PASS variants=16 commands=33 saved=10 conversions=5 frames=\d+ fullPhysical=true\r?$'})}
    }
    if($Name -eq 'golden-capsule-progress-peers-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-golden-capsule-capped-team-progress-two-sockets';PureCheck=$null;Formats=@('apps/native-host/src/game_golden_capsule.rs','apps/native-host/src/online_delivery/adventure_share.rs','apps/native-host/tests/golden_growth_capsule_peers_tcp.rs');SourceMarkers=@('CSHARP_GOLDEN_CAPSULE_PROGRESS_PEERS_PASS connections=2 commands=9 actualSocket=true only1337=true retired=true');Tests=@([pscustomobject]@{Target='golden_growth_capsule_peers_tcp';Exact='actual_fd72_golden_capsule_two_connections_share_skills_and_cached_actor';Marker='^NATIVE_GOLDEN_CAPSULE_PROGRESS_PEERS_PASS connections=2 commands=9 only1337=1 noActor=1 retired=1 frames=\d+\r?$'})}
    }
    if($Name -eq 'golden-capsule-dungeon-peers-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-golden-capsule-dungeon-two-real-sockets';PureCheck=$null;Formats=@('apps/native-host/src/game_golden_capsule.rs','apps/native-host/src/online_delivery/adventure_share.rs','apps/native-host/tests/golden_growth_capsule_peers_tcp.rs');SourceMarkers=@('CSHARP_GOLDEN_CAPSULE_DUNGEON_PEERS_PASS connections=2 commands=12 actualSocket=true staleActor=true retired=true');Tests=@([pscustomobject]@{Target='golden_growth_capsule_peers_tcp';Exact='actual_fd72_golden_capsule_two_connections_share_skills_and_cached_actor';Marker='^NATIVE_GOLDEN_CAPSULE_DUNGEON_PEERS_PASS connections=2 commands=12 staleActor=1 skills=1 retired=1 frames=\d+\r?$'})}
    }
    if($Name -eq 'golden-capsule-peers-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-golden-capsule-two-real-sockets';PureCheck=$null;Formats=@('apps/native-host/src/game_golden_capsule.rs','apps/native-host/src/online_delivery/adventure_share.rs','apps/native-host/tests/golden_growth_capsule_peers_tcp.rs');SourceMarkers=@('CSHARP_GOLDEN_CAPSULE_PEERS_PASS connections=2 commands=9 actualSocket=true staleActor=true retired=true');Tests=@([pscustomobject]@{Target='golden_growth_capsule_peers_tcp';Exact='actual_fd72_golden_capsule_two_connections_share_skills_and_cached_actor';Marker='^NATIVE_GOLDEN_CAPSULE_PEERS_PASS connections=2 commands=9 staleActor=1 skills=1 retired=1 frames=\d+\r?$'})}
    }
    if($Name -eq 'golden-capsule-network-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-golden-capsule-network-source';PureCheck=$null;Formats=@('apps/native-host/src/game_golden_capsule.rs','apps/native-host/tests/golden_growth_capsule_tcp.rs');SourceMarkers=@('CSHARP_GOLDEN_CAPSULE_TCP_SOURCE_PASS commands=22 uses=10 successes=3');Tests=@([pscustomobject]@{Target='golden_growth_capsule_tcp';Exact='actual_fd72_golden_capsule_complete_growth_old_tokens_and_reselect_tcp';Marker='^NATIVE_GOLDEN_CAPSULE_TCP_PASS commands=22 uses=10 successes=3 feedback=5 frames=\d+\r?$'})}
    }
    if($Name -eq 'golden-capsule-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-golden-capsule-core-source';PureCheck=$null;Formats=@('apps/native-host/src/golden_growth_capsule.rs','apps/native-host/src/golden_growth_capsule/service.rs','apps/native-host/src/golden_growth_capsule/challenge_claims.rs','apps/native-host/src/golden_growth_capsule/adventure.rs','apps/native-host/tests/golden_growth_capsule_transaction.rs','apps/native-host/src/jar_contract.rs','apps/native-host/src/jar_contract/service.rs');SourceMarkers=@('CSHARP_GOLDEN_CAPSULE_CORE_PASS cases=20 complete=8 fault=12','CSHARP_GOLDEN_CAPSULE_AWARDS_PASS cases=5 earned=214 originalHistory=true','CSHARP_GOLDEN_CAPSULE_STORAGE_PASS cases=3 independentStages=true');Tests=@([pscustomobject]@{Target='@lib';Exact='golden_growth_capsule::service::tests::actual_fd72_golden_capsule_source_roles_and_lazy_prefixes';Marker='^NATIVE_GOLDEN_CAPSULE_ROLE_PREFIX_PASS cases=20 completePrefix=13 interruptedPrefix=7\r?$'},[pscustomobject]@{Target='golden_growth_capsule_transaction';Exact='actual_fd72_golden_capsule_sql_and_every_publication_boundary';Marker='^NATIVE_GOLDEN_CAPSULE_SQL_PASS cases=28 original=20 awards=5 storage=3 frames=\d+ roleRace=1\r?$'})}
    }
    if($Name -eq 'stale-ground-network-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-real-ground-native-network-scope';PureCheck=$null;Formats=@('apps/native-host/src/game.rs','apps/native-host/src/stale_ground_pickup.rs','apps/native-host/tests/stale_ground_pickup_tcp.rs');SourceMarkers=@('CSHARP_STALE_GROUND_NETWORK_PASS rejected=4 retry=actual-room-return source-ground=actual39');Tests=@([pscustomobject]@{Target='stale_ground_pickup_tcp';Exact='actual_fd72_stale_ground_socket_preserves_and_retries_native_published_instance';Marker='^NATIVE_STALE_GROUND_TCP_PASS rejected=4 retry=actual-room-return source-ground=actual39 native-ground=actual39\r?$'})}
    }
    if($Name -eq 'stale-ground-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-published-ground-rejection-scope';PureCheck=$null;Formats=@('apps/native-host/src/game.rs','apps/native-host/src/stale_ground_pickup.rs','apps/native-host/tests/stale_ground_pickup.rs');SourceMarkers=@('CSHARP_STALE_GROUND_PASS cases=19 rejected=15 published=actual39 retry=original-instance');Tests=@([pscustomobject]@{Target='stale_ground_pickup';Exact='actual_fd72_stale_ground_rejections_preserve_original_instance_and_assets';Marker='^NATIVE_STALE_GROUND_PASS cases=19 rejected=15 outer20=2 published=actual39 retry=original-instance\r?$'})}
    }
    if($Name -eq 'monthly-capsule-network-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-capsule-rejected-network-scope';PureCheck=$null;Formats=@('apps/native-host/src/game.rs','apps/native-host/src/monthly_capsule_feedback.rs','apps/native-host/tests/monthly_capsule_feedback_tcp.rs');SourceMarkers=@('CSHARP_MONTHLY_CAPSULE_FEEDBACK_TCP_SOURCE_PASS commands=17 uses=10 feedback=6');Tests=@([pscustomobject]@{Target='monthly_capsule_feedback_tcp';Exact='actual_fd72_monthly_capsule_rejections_full_login_and_reselect_tcp';Marker='^NATIVE_MONTHLY_CAPSULE_FEEDBACK_TCP_PASS commands=17 uses=10 feedback=6 frames=[0-9]+\r?$'})}
    }
    if($Name -eq 'monthly-capsule-feedback-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-capsule-rejected-core-scope';PureCheck=$null;Formats=@('apps/native-host/src/monthly_capsule_feedback.rs','apps/native-host/tests/monthly_capsule_feedback.rs');SourceMarkers=@('CSHARP_MONTHLY_CAPSULE_FEEDBACK_PASS cases=21 feedback=13 successControls=1');Tests=@([pscustomobject]@{Target='monthly_capsule_feedback';Exact='actual_fd72_monthly_capsule_failure_feedback_matches_source';Marker='^NATIVE_MONTHLY_CAPSULE_FEEDBACK_PASS cases=21 handled=20 feedback=13 successControls=1\r?$'})}
    }
    if($Name -eq 'temporary-relic-network-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-sale-full-network-scope';PureCheck=$null;Formats=@('apps/native-host/src/game.rs','apps/native-host/src/sale.rs','apps/native-host/tests/temporary_relic_sale_tcp.rs');SourceMarkers=@('CSHARP_TEMPORARY_RELIC_SALE_FD72_TCP_SOURCE_PASS commands=15 sales=9 success=4');Tests=@([pscustomobject]@{Target='temporary_relic_sale_tcp';Exact='actual_fd72_temporary_relic_sale_full_login_fresh_reads_and_reselect_tcp';Marker='^NATIVE_TEMPORARY_RELIC_SALE_FD72_TCP_PASS commands=15 sales=9 success=4 frames=[0-9]+\r?$'})}
    }
    if($Name -eq 'temporary-relic-publication-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-sale-publication-scope';PureCheck=$null;Formats=@('apps/native-host/src/temporary_relic_sale.rs','apps/native-host/src/temporary_relic_sale/store_tests.rs','apps/native-host/src/temporary_relic_sale/publication_tests.rs');SourceMarkers=@('CSHARP_TEMPORARY_RELIC_SALE_FD72_PUBLICATION_PASS cases=7 saves=4 frames=9');Tests=@([pscustomobject]@{Target='@lib';Exact='temporary_relic_sale::publication_tests::actual_fd72_temporary_relic_sale_publication_prefixes_and_concurrency';Marker='^NATIVE_TEMPORARY_RELIC_SALE_FD72_PUBLICATION_PASS cases=7 saves=4 frames=9 concurrent_winners=1\r?$'})}
    }
    if($Name -eq 'temporary-relic-sale-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-sale-core-scope';PureCheck='temporary_relic_sale::tests::original_fd72_relic_catalog_and_strict_instance_predicate';Formats=@('apps/native-host/src/game.rs','apps/native-host/src/sale.rs','apps/native-host/src/temporary_relic_sale.rs','apps/native-host/src/temporary_relic_sale/store_tests.rs');SourceMarkers=@('CSHARP_TEMPORARY_RELIC_SALE_FD72_STORE_PASS commands=51 saved=29 frames=114 setupRejected=0');Tests=@([pscustomobject]@{Target='@lib';Exact='temporary_relic_sale::store_tests::actual_fd72_temporary_relic_sale_sql_and_core_packets_match_source';Marker='^NATIVE_TEMPORARY_RELIC_SALE_FD72_SQL_PASS commands=51 saved=29 frames=114 setupRejected=0\r?$'})}
    }
    if($Name -eq 'clone-visual-network-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-complete-network-scope';PureCheck=$null;Formats=@('apps/native-host/src/game.rs','apps/native-host/tests/clone_visual_tcp.rs');SourceMarkers=@('CSHARP_CLONE_VISUAL_FD72_TCP_SOURCE_PASS commands=21 moves=11 success=8');Tests=@([pscustomobject]@{Target='clone_visual_tcp';Exact='actual_fd72_clone_visual_full_login_wear_and_reselect_tcp';Marker='^NATIVE_CLONE_VISUAL_FD72_TCP_PASS commands=21 moves=11 success=8 frames=[0-9]+\r?$'})}
    }
    if($Name -eq 'clone-visual-fd72'){
        return [pscustomobject]@{Name=$Name;WorkflowSha256='explicit-fd72-core-scope';PureCheck=$null;Formats=@('apps/native-host/src/clone_visual.rs','apps/native-host/src/clone_visual/store_tests.rs','apps/native-host/src/avatar_moves.rs','apps/native-host/src/entry_actor.rs');SourceMarkers=@('CSHARP_CLONE_VISUAL_FD72_STORE_PASS commands=31 saved=26 frames=135');Tests=@([pscustomobject]@{Target='@lib';Exact='clone_visual::store_tests::actual_fd72_clone_visual_wear_sql_and_core_packets_match_source';Marker='^NATIVE_CLONE_VISUAL_FD72_SQL_PASS commands=31 saved=26 frames=135\r?$'})}
    }
    $file = Join-Path $script:RepoRoot ".github/workflows/rust-native-$Name.yml"
    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { Fail 'missing-suite-workflow' }
    $lines = [System.IO.File]::ReadAllLines($file)
    if (($lines -join "`n") -notmatch ('(?m)^\s*ref: ' + [regex]::Escape($SourcePin) + '\s*$')) { Fail 'suite-source-pin' }
    $tests = [System.Collections.Generic.List[object]]::new()
    $formats = [System.Collections.Generic.List[string]]::new()
    $sourceMarkers = [System.Collections.Generic.List[string]]::new()
    $loopTargets = @()
    foreach ($line in $lines) {
        if ($line -match 'for target in ([a-z0-9_ ]+); do') { $loopTargets = @($Matches[1] -split ' ' | Where-Object Length) }
        if ($line -match '^\s*done\s*$') { $loopTargets = @() }
        if ($line -match 'rustfmt .*--edition 2024') {
            foreach ($match in [regex]::Matches($line, 'apps/native-host/[A-Za-z0-9_./-]+\.rs')) { $formats.Add($match.Value) }
        }
        if ($line -match '--test ([a-z0-9_]+) ("?\$target"?|[a-z0-9_:]+) -- --ignored --exact') {
            $target = $Matches[1]; $exact = $Matches[2]
            $functions = if ($exact.Contains('$target')) { $loopTargets } else { @($exact) }
            if (@($functions).Count -eq 0) { Fail 'unresolved-ci-loop' }
            foreach ($function in $functions) { $tests.Add([pscustomobject]@{ Target = $target; Exact = $function }) }
        }
        if ($line -match "grep -q '\^(CSHARP_[A-Z0-9_]+_PASS [a-z0-9_= ]+)\$'") { $sourceMarkers.Add($Matches[1]) }
    }
    if ($tests.Count -eq 0 -or $formats.Count -eq 0 -or $sourceMarkers.Count -eq 0) { Fail 'unrecognized-ci-contract' }
    $known = @{
        actual_fd72_selected_equipment_actor_source = '^RUST_SELECTED_EQUIPMENT_FD72_PASS cases=3\r?$'
        actual_fd72_myth_light_repair_native_tcp = '^RUST_MYTH_LIGHT_REPAIR_FD72_TCP_PASS selections=2 frames=[0-9]+\r?$'
        actual_fd72_myth_light_repair_source_sql = '^RUST_MYTH_LIGHT_REPAIR_FD72_SQL_PASS cases=18 attempted=12 saved=10 concurrent_winners=1\r?$'
        actual_fd72_myth_light_material_classification = '^RUST_MYTH_LIGHT_FD72_METADATA_PASS items=1\r?$'
        actual_fd72_myth_light_custody_source_sql = '^RUST_MYTH_LIGHT_FD72_SQL_PASS cases=43 frames=82 concurrent_winners=1\r?$'
        actual_fd72_myth_light_custody_native_tcp = '^RUST_MYTH_LIGHT_FD72_TCP_PASS commands=12 success=8 rejected=4 frames=28\r?$'
        actual_fd72_account_cargo_three_boxes_binding_policy = '^RUST_ACCOUNT_BOXES_FD72_POLICY_PASS boxes=3 bindings=54 mysql=false tcp=false\r?$'
        actual_fd72_account_cargo_three_boxes_source_plan = '^RUST_ACCOUNT_BOXES_FD72_PLAN_PASS cases=60 success=24\r?$'
        actual_fd72_account_cargo_three_boxes_source_sql = '^RUST_ACCOUNT_BOXES_FD72_SQL_PASS cases=60 frames=114 concurrent_winners=1\r?$'
        actual_fd72_account_cargo_three_boxes_native_tcp = '^RUST_ACCOUNT_BOXES_FD72_TCP_PASS commands=12 success=7 rejected=5 frames=28\r?$'
        actual_csharp_gold_contract_native_front_parser_boundaries = '^RUST_GOLD_CONTRACT_PARSER_SOURCE_PASS cases=19 supported=5\r?$'
        actual_csharp_gold_contract_catalog_plan_and_packets = '^RUST_GOLD_CONTRACT_SOURCE_PASS commands=33 successes=28 frames=488\r?$'
        actual_csharp_gold_contract_sql_atomicity_and_repeated_purchase = '^RUST_GOLD_CONTRACT_SQL_SOURCE_PASS commands=33 concurrent_winners=1\r?$'
        actual_csharp_gold_contract_late_publication_failure_keeps_commit_and_prefix = '^RUST_GOLD_CONTRACT_PREFIX_SOURCE_PASS cases=1 frames=3\r?$'
        actual_csharp_gold_contract_positive_pool_repeats_and_late_prefix_through_tcp = '^RUST_GOLD_CONTRACT_TCP_SOURCE_PASS commands=9 success=6 rejected=3 late=1 frames=[0-9]+\r?$'
        actual_csharp_bag_cash_expansion_catalog_and_legacy_stage_plan = '^RUST_BAG_CASH_SOURCE_PASS commands=33 successes=13 offers=3\r?$'
        actual_csharp_bag_cash_expansion_sql_cera_mirror_faults_and_concurrency = '^RUST_BAG_CASH_SQL_SOURCE_PASS commands=33 frames=79 concurrent_winners=1\r?$'
        actual_csharp_bag_cash_expansion_positive_pool_repeats_and_sibling_cache_through_tcp = '^RUST_BAG_CASH_TCP_SOURCE_PASS commands=10 success=4 rejected=6 frames=[0-9]+\r?$'
        actual_csharp_coin_cash_purchase_catalog_and_legacy_coin_rows = '^RUST_COIN_CASH_SOURCE_PASS commands=48 successes=37 offers=5\r?$'
        actual_csharp_coin_cash_purchase_sql_cera_mirror_faults_and_concurrency = '^RUST_COIN_CASH_SQL_SOURCE_PASS commands=48 frames=463 concurrent_winners=1\r?$'
        actual_csharp_coin_cash_purchase_positive_pool_repeats_and_sibling_cache_through_tcp = '^RUST_COIN_CASH_TCP_SOURCE_PASS commands=10 success=6 rejected=4 frames=[0-9]+\r?$'
        actual_csharp_personal_cargo_cash_catalog_and_legacy_stage_plan = '^RUST_PERSONAL_CARGO_CASH_SOURCE_PASS commands=64 successes=24 offers=16\r?$'
        actual_csharp_personal_cargo_cash_sql_cera_mirror_faults_and_concurrency = '^RUST_PERSONAL_CARGO_CASH_SQL_SOURCE_PASS commands=64 frames=152 concurrent_winners=1\r?$'
        actual_csharp_personal_cargo_cash_positive_pool_repeats_and_sibling_cache_through_tcp = '^RUST_PERSONAL_CARGO_CASH_TCP_SOURCE_PASS commands=11 success=6 rejected=5 frames=[0-9]+\r?$'
        actual_csharp_avatar_expansion_coupon_catalog_and_legacy_stage_plan = '^RUST_AVATAR_COUPON_SOURCE_PASS commands=120 successes=58 coupons=45\r?$'
        actual_csharp_avatar_expansion_coupon_sql_capacity_inventory_atomicity_and_concurrency = '^RUST_AVATAR_COUPON_SQL_SOURCE_PASS commands=120 frames=236 concurrent_winners=1\r?$'
        actual_csharp_avatar_expansion_coupon_positive_pool_repeats_and_sibling_cache_through_tcp = '^RUST_AVATAR_COUPON_TCP_SOURCE_PASS commands=10 success=5 rejected=5 frames=[0-9]+\r?$'
        actual_csharp_avatar_cash_expansion_catalog_and_legacy_stage_plan = '^RUST_AVATAR_CASH_SOURCE_PASS commands=114 successes=52 offers=45\r?$'
        actual_csharp_avatar_cash_expansion_sql_cera_mirror_faults_and_concurrency = '^RUST_AVATAR_CASH_SQL_SOURCE_PASS commands=114 frames=166 concurrent_winners=1\r?$'
        actual_csharp_avatar_cash_expansion_positive_pool_repeats_and_sibling_cache_through_tcp = '^RUST_AVATAR_CASH_TCP_SOURCE_PASS commands=10 success=5 rejected=5 frames=[0-9]+\r?$'
        actual_csharp_stack_cash_purchase_catalog_and_quickbar_and_locked_stack_plan = '^RUST_STACK_CASH_SOURCE_PASS commands=76 successes=61 offers=8\r?$'
        actual_csharp_stack_cash_purchase_sql_cera_mirror_faults_and_concurrency = '^RUST_STACK_CASH_SQL_SOURCE_PASS commands=76 frames=741 concurrent_winners=1\r?$'
        actual_csharp_stack_cash_purchase_positive_pool_repeats_and_sibling_cache_through_tcp = '^RUST_STACK_CASH_TCP_SOURCE_PASS commands=10 success=6 rejected=4 frames=[0-9]+\r?$'
    }
    foreach ($test in $tests) {
        if (-not $known.ContainsKey($test.Exact)) { Fail 'unregistered-ci-exact' }
        $test | Add-Member -NotePropertyName Marker -NotePropertyValue $known[$test.Exact]
        $testFile = Join-Path $script:RepoRoot "apps/native-host/tests/$($test.Target).rs"
        if (-not (Test-Path -LiteralPath $testFile -PathType Leaf)) { Fail 'missing-suite-test' }
        if (-not [regex]::IsMatch([System.IO.File]::ReadAllText($testFile), ('\bfn\s+' + [regex]::Escape($test.Exact) + '\s*\('))) { Fail 'missing-ci-exact-function' }
    }
    $required = if($Name -eq 'myth-light-repair-fd72') { @('actual_fd72_selected_equipment_actor_source','actual_fd72_myth_light_repair_source_sql','actual_fd72_myth_light_repair_native_tcp') } elseif($Name -eq 'gold-contract') {
        @('actual_csharp_gold_contract_native_front_parser_boundaries', 'actual_csharp_gold_contract_catalog_plan_and_packets', 'actual_csharp_gold_contract_sql_atomicity_and_repeated_purchase', 'actual_csharp_gold_contract_late_publication_failure_keeps_commit_and_prefix', 'actual_csharp_gold_contract_positive_pool_repeats_and_late_prefix_through_tcp')
    } elseif($Name -eq 'bag-cash-expansion') {
        @('actual_csharp_bag_cash_expansion_catalog_and_legacy_stage_plan','actual_csharp_bag_cash_expansion_sql_cera_mirror_faults_and_concurrency','actual_csharp_bag_cash_expansion_positive_pool_repeats_and_sibling_cache_through_tcp')
    } elseif($Name -eq 'coin-cash') {
        @('actual_csharp_coin_cash_purchase_catalog_and_legacy_coin_rows','actual_csharp_coin_cash_purchase_sql_cera_mirror_faults_and_concurrency','actual_csharp_coin_cash_purchase_positive_pool_repeats_and_sibling_cache_through_tcp')
    } elseif($Name -eq 'myth-light-fd72') {
        @('actual_fd72_myth_light_material_classification','actual_fd72_myth_light_custody_source_sql','actual_fd72_myth_light_custody_native_tcp')
    } elseif($Name -eq 'account-cargo-box-fd72') {
        @('actual_fd72_account_cargo_three_boxes_binding_policy','actual_fd72_account_cargo_three_boxes_source_plan','actual_fd72_account_cargo_three_boxes_source_sql','actual_fd72_account_cargo_three_boxes_native_tcp')
    } elseif($Name -eq 'personal-cargo-cash') {
        @('actual_csharp_personal_cargo_cash_catalog_and_legacy_stage_plan','actual_csharp_personal_cargo_cash_sql_cera_mirror_faults_and_concurrency','actual_csharp_personal_cargo_cash_positive_pool_repeats_and_sibling_cache_through_tcp')
    } elseif($Name -eq 'avatar-expansion-coupon') {
        @('actual_csharp_avatar_expansion_coupon_catalog_and_legacy_stage_plan','actual_csharp_avatar_expansion_coupon_sql_capacity_inventory_atomicity_and_concurrency','actual_csharp_avatar_expansion_coupon_positive_pool_repeats_and_sibling_cache_through_tcp')
    } elseif($Name -eq 'avatar-cash-expansion') {
        @('actual_csharp_avatar_cash_expansion_catalog_and_legacy_stage_plan','actual_csharp_avatar_cash_expansion_sql_cera_mirror_faults_and_concurrency','actual_csharp_avatar_cash_expansion_positive_pool_repeats_and_sibling_cache_through_tcp')
    } else {
        @('actual_csharp_stack_cash_purchase_catalog_and_quickbar_and_locked_stack_plan','actual_csharp_stack_cash_purchase_sql_cera_mirror_faults_and_concurrency','actual_csharp_stack_cash_purchase_positive_pool_repeats_and_sibling_cache_through_tcp')
    }
    if($Name -eq 'myth-light-fd72' -and ($lines -join "`n").Contains('actual_fd72_myth_light_repair_source_sql')){$required += 'actual_fd72_myth_light_repair_source_sql'}
    foreach ($exact in $required) {
        if (@($tests | Where-Object Exact -CEQ $exact).Count -ne 1) { Fail 'incomplete-suite-contract' }
    }
    if ($tests.Count -ne $required.Count) { Fail 'unexpected-suite-contract' }
    $requiredSource = if($Name -eq 'myth-light-repair-fd72') { @('CSHARP_SELECTED_EQUIPMENT_FD72_PASS cases=3','CSHARP_MYTH_LIGHT_REPAIR_FD72_PASS cases=18','CSHARP_MYTH_LIGHT_REPAIR_FD72_TCP_SOURCE_PASS selections=2') } elseif($Name -eq 'gold-contract') {
        @('CSHARP_GOLD_CONTRACT_SOURCE_PASS commands=33 offers=4', 'CSHARP_GOLD_CONTRACT_PARSER_SOURCE_PASS cases=19', 'CSHARP_GOLD_CONTRACT_PREFIX_SOURCE_PASS cases=1 frames=3', 'CSHARP_GOLD_CONTRACT_TCP_SOURCE_PASS commands=9')
    } elseif($Name -eq 'bag-cash-expansion') {
        @('CSHARP_BAG_CASH_SOURCE_PASS commands=33 offers=3','CSHARP_BAG_CASH_TCP_SOURCE_PASS commands=10')
    } elseif($Name -eq 'coin-cash') {
        @('CSHARP_COIN_CASH_SOURCE_PASS commands=48 offers=5','CSHARP_COIN_CASH_TCP_SOURCE_PASS commands=10')
    } elseif($Name -eq 'myth-light-fd72') {
        @('CSHARP_MYTH_LIGHT_FD72_STORE_PASS cases=43 template=1','CSHARP_MYTH_LIGHT_FD72_TCP_SOURCE_PASS commands=12')
    } elseif($Name -eq 'account-cargo-box-fd72') {
        @('CSHARP_ACCOUNT_BOXES_FD72_STORE_PASS cases=60 boxes=3','CSHARP_ACCOUNT_BOXES_FD72_TCP_SOURCE_PASS commands=12')
    } elseif($Name -eq 'personal-cargo-cash') {
        @('CSHARP_PERSONAL_CARGO_CASH_SOURCE_PASS commands=64 offers=16','CSHARP_PERSONAL_CARGO_CASH_TCP_SOURCE_PASS commands=11')
    } elseif($Name -eq 'avatar-expansion-coupon') {
        @('CSHARP_AVATAR_COUPON_SOURCE_PASS commands=120 coupons=45','CSHARP_AVATAR_COUPON_TCP_SOURCE_PASS commands=10')
    } elseif($Name -eq 'avatar-cash-expansion') {
        @('CSHARP_AVATAR_CASH_SOURCE_PASS commands=114 offers=45','CSHARP_AVATAR_CASH_TCP_SOURCE_PASS commands=10')
    } else {
        @('CSHARP_STACK_CASH_SOURCE_PASS commands=76 offers=8','CSHARP_STACK_CASH_TCP_SOURCE_PASS commands=10')
    }
    if($Name -eq 'myth-light-fd72' -and ($lines -join "`n").Contains('actual_fd72_myth_light_repair_source_sql')){$requiredSource += 'CSHARP_MYTH_LIGHT_REPAIR_FD72_PASS cases=18'}
    foreach ($marker in $requiredSource) { if ($sourceMarkers -cnotcontains $marker) { Fail 'incomplete-source-contract' } }
    $pureCheck = $null
    if($Name -eq 'coin-cash') {
        $pureCheck = 'tutorial_flags::cash_coin_writer_tests::strict_received_items_stays_strict_while_cash_coin_scope_preserves_legacy_rows'
        if(($lines -join "`n") -notmatch ('--lib '+[regex]::Escape($pureCheck)+' --locked --offline -- --exact')) { Fail 'missing-coin-strict-api-contract' }
        $writerFile=Join-Path $script:RepoRoot 'apps/native-host/src/tutorial_flags.rs'
        if(-not [regex]::IsMatch([System.IO.File]::ReadAllText($writerFile),'\bfn\s+strict_received_items_stays_strict_while_cash_coin_scope_preserves_legacy_rows\s*\(')){Fail 'missing-coin-strict-api-function'}
    }
    [pscustomobject]@{ Name = $Name; Tests = $tests; PureCheck = $pureCheck; Formats = @($formats | Select-Object -Unique); SourceMarkers = $sourceMarkers; WorkflowSha256 = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant() }
}
function RunSuite($Configuration, [int]$Index) {
    $name = $Configuration.Name
    Write-Host "LOCAL_PARITY_BEGIN suite=$name"
    $suiteDir = Join-Path $script:LogRoot $name
    PrivateDirectory $suiteDir
    $suffix = [DateTime]::UtcNow.ToString('yyyyMMddHHmmssfff') + ([System.Security.Cryptography.RandomNumberGenerator]::GetInt32(100000, 1000000)).ToString()
    $schemaKind = switch($name){'gold-contract'{'gold'}'bag-cash-expansion'{'bagcash'}'coin-cash'{'coincash'}'stack-cash'{'stackcash'}'avatar-cash-expansion'{'avatarcash'}'avatar-expansion-coupon'{'avatarcoupon'}'personal-cargo-cash'{'personalcash'}'account-cargo-box-fd72'{'boxfd72'}'myth-light-fd72'{'mythfd72'}'myth-light-repair-fd72'{'mythfd72'}'clone-visual-fd72'{'clonefd72'}'clone-visual-network-fd72'{'clonefd72'}'temporary-relic-sale-fd72'{'relicfd72'}'temporary-relic-publication-fd72'{'relicfd72'}'temporary-relic-network-fd72'{'relicfd72'}'monthly-capsule-feedback-fd72'{'capsulefb'}'monthly-capsule-network-fd72'{'capsulefb'}'stale-ground-fd72'{'groundfd72'}'stale-ground-network-fd72'{'groundfd72'}'selection-gift-authority-fd72'{'golden'}'random-gift-late-bag-fd72'{'golden'}'random-gift-fd72'{'golden'}'nested-selection-chain-fd72'{'golden'}'nested-selection-gift-fd72'{'golden'}'selection-gift-fd72'{'golden'}'golden-capsule-fd72'{'golden'}'golden-capsule-network-fd72'{'golden'}'golden-capsule-peers-fd72'{'golden'}'golden-capsule-dungeon-peers-fd72'{'golden'}'golden-capsule-peer-send-1331-fd72'{'golden'}'golden-capsule-peer-send-1878-fd72'{'golden'}'golden-capsule-peer-send-2-fd72'{'golden'}'golden-capsule-peer-send-1337-fd72'{'golden'}'blade-delete-registered-off-fd72'{'golden'}'blade-delete-storage-fd72'{'golden'}'blade-delete-save-fd72'{'golden'}'blade-delete-network-fd72'{'golden'}'golden-capsule-progress-peers-fd72'{'golden'}default{Fail 'unknown-suite'}}
    $sourceDb = "dnf100_${schemaKind}_source_$suffix"; $rustDb = "dnf100_${schemaKind}_rust_$suffix"
    $user = 'cn100_audit_' + (RandomHex 6); $password = RandomHex 24
    $account = $(switch($name){'gold-contract'{'contract_'}'bag-cash-expansion'{'bagcash_'}'coin-cash'{'coincash_'}'stack-cash'{'stackcash_'}'avatar-cash-expansion'{'avatarcash_'}'avatar-expansion-coupon'{'avatarcoupon_'}'personal-cargo-cash'{'personalcash_'}'account-cargo-box-fd72'{'boxfd72_'}'myth-light-fd72'{'mythfd72_'}'myth-light-repair-fd72'{'mythfd72_'}'clone-visual-fd72'{'clonefd72_'}'clone-visual-network-fd72'{'clonefd72_'}'temporary-relic-sale-fd72'{'relicfd72_'}'temporary-relic-publication-fd72'{'relicfd72_'}'temporary-relic-network-fd72'{'relicfd72_'}'monthly-capsule-feedback-fd72'{'capsulefb_'}'monthly-capsule-network-fd72'{'capsulefb_'}'stale-ground-fd72'{'groundfd72_'}'stale-ground-network-fd72'{'groundfd72_'}'selection-gift-authority-fd72'{'goldenfd72_'}'random-gift-late-bag-fd72'{'goldenfd72_'}'random-gift-fd72'{'goldenfd72_'}'nested-selection-chain-fd72'{'goldenfd72_'}'nested-selection-gift-fd72'{'goldenfd72_'}'selection-gift-fd72'{'goldenfd72_'}'golden-capsule-fd72'{'goldenfd72_'}'golden-capsule-network-fd72'{'goldenfd72_'}'golden-capsule-peers-fd72'{'goldenfd72_'}'golden-capsule-dungeon-peers-fd72'{'goldenfd72_'}'golden-capsule-peer-send-1331-fd72'{'goldenfd72_'}'golden-capsule-peer-send-1878-fd72'{'goldenfd72_'}'golden-capsule-peer-send-2-fd72'{'goldenfd72_'}'golden-capsule-peer-send-1337-fd72'{'goldenfd72_'}'blade-delete-registered-off-fd72'{'goldenfd72_'}'blade-delete-storage-fd72'{'goldenfd72_'}'blade-delete-save-fd72'{'goldenfd72_'}'blade-delete-network-fd72'{'goldenfd72_'}'golden-capsule-progress-peers-fd72'{'goldenfd72_'}}) + (RandomHex 4); $loginPassword = RandomHex 24; $mac = RandomHex 6
    $reuse = $null
    if($ReuseSourceConfiguration){
        $reuse = Get-Content -LiteralPath (FullPath $ReuseSourceConfiguration) -Raw | ConvertFrom-Json -Depth 8
        if($reuse.Schema -ne 1 -or $reuse.SourceCommit -cne $SourcePin -or $reuse.Suite -cne $name -or $reuse.Verified -ne $true -or $reuse.FixtureSha256 -notmatch '^[0-9a-f]{64}$'){Fail 'reuse-source-contract'}
        $original=FullPath $reuse.Fixture
        if((Get-FileHash -LiteralPath $original -Algorithm SHA256).Hash.ToLowerInvariant() -cne $reuse.FixtureSha256){Fail 'reuse-source-hash'}
        if($reuse.Account -notmatch '^(contract|bagcash|coincash|stackcash|avatarcash|avatarcoupon|personalcash|boxfd72|mythfd72|clonefd72|relicfd72|capsulefb|groundfd72|goldenfd72)_[0-9a-f]{8}$' -or $reuse.LoginPassword -notmatch '^[0-9a-f]{48}$' -or $reuse.Mac -notmatch '^[0-9a-f]{12}$'){Fail 'reuse-synthetic-identity'}
        if(@($reuse.SourceMarkers).Count -ne @($Configuration.SourceMarkers).Count){Fail 'reuse-source-markers'}
        foreach($marker in $Configuration.SourceMarkers){if(@($reuse.SourceMarkers) -cnotcontains $marker){Fail 'reuse-source-markers'}}
        $account=[string]$reuse.Account;$loginPassword=[string]$reuse.LoginPassword;$mac=[string]$reuse.Mac
        $script:Summary['SourceReused']=$true
    }
    foreach ($secret in @($user, $password, $account, $loginPassword, $mac)) { $script:Secrets.Add($secret) }
    $resource = [pscustomobject]@{ Source = $sourceDb; Rust = $rustDb; User = $user; ServerUuid = $script:ServerUuid; CreatedSchemas = [System.Collections.Generic.List[string]]::new(); CreatedUser = $false }
    $environment = if($name -in @('selection-gift-authority-fd72','random-gift-late-bag-fd72','random-gift-fd72','nested-selection-chain-fd72','nested-selection-gift-fd72','selection-gift-fd72','golden-capsule-fd72','golden-capsule-network-fd72','golden-capsule-peers-fd72','golden-capsule-dungeon-peers-fd72','golden-capsule-progress-peers-fd72','blade-delete-network-fd72','blade-delete-save-fd72','blade-delete-storage-fd72','golden-capsule-peer-send-1331-fd72','golden-capsule-peer-send-1878-fd72','golden-capsule-peer-send-2-fd72','golden-capsule-peer-send-1337-fd72','blade-delete-registered-off-fd72')){@{
        SOURCE_COMMIT=$SourcePin
        CN100_MYSQL_CONNECTION="Server=127.0.0.1;Port=33360;User ID=$user;Password=$password;Database=$sourceDb;SSL Mode=None;AllowPublicKeyRetrieval=true"
        RUST_GOLDEN_CAPSULE_SQL_USER=$user;RUST_GOLDEN_CAPSULE_ACCOUNT=$account;RUST_GOLDEN_CAPSULE_LOGIN_PASSWORD=$loginPassword;RUST_GOLDEN_CAPSULE_MAC=$mac;RUST_GOLDEN_CAPSULE_TEST_DATABASE=$rustDb;RUST_AUTH_TEST_PASSWORD=$password
    }}elseif($name -in @('stale-ground-fd72','stale-ground-network-fd72')){@{
        SOURCE_COMMIT=$SourcePin
        CN100_MYSQL_CONNECTION="Server=127.0.0.1;Port=33360;User ID=$user;Password=$password;Database=$sourceDb;SSL Mode=None;AllowPublicKeyRetrieval=true"
        RUST_STALE_GROUND_SQL_USER=$user;RUST_STALE_GROUND_ACCOUNT=$account;RUST_STALE_GROUND_LOGIN_PASSWORD=$loginPassword;RUST_STALE_GROUND_MAC=$mac;RUST_STALE_GROUND_TEST_DATABASE=$rustDb;RUST_AUTH_TEST_PASSWORD=$password
    }}elseif($name -in @('monthly-capsule-feedback-fd72','monthly-capsule-network-fd72')){@{
        SOURCE_COMMIT=$SourcePin
        CN100_MYSQL_CONNECTION="Server=127.0.0.1;Port=33360;User ID=$user;Password=$password;Database=$sourceDb;SSL Mode=None;AllowPublicKeyRetrieval=true"
        RUST_CAPSULE_FEEDBACK_SQL_USER=$user;RUST_CAPSULE_FEEDBACK_ACCOUNT=$account;RUST_CAPSULE_FEEDBACK_LOGIN_PASSWORD=$loginPassword;RUST_CAPSULE_FEEDBACK_MAC=$mac;RUST_CAPSULE_FEEDBACK_TEST_DATABASE=$rustDb;RUST_AUTH_TEST_PASSWORD=$password
    }}elseif($name -eq 'gold-contract'){@{
        CN100_MYSQL_CONNECTION = "Server=127.0.0.1;Port=33360;User ID=$user;Password=$password;Database=$sourceDb;SSL Mode=None;AllowPublicKeyRetrieval=true"
        RUST_GOLD_CONTRACT_SQL_USER = $user; RUST_GOLD_CONTRACT_ACCOUNT = $account
        RUST_GOLD_CONTRACT_LOGIN_PASSWORD = $loginPassword; RUST_GOLD_CONTRACT_MAC = $mac
        RUST_GOLD_CONTRACT_DATABASE = $rustDb; RUST_AUTH_TEST_PASSWORD = $password
    }}elseif($name -eq 'bag-cash-expansion'){@{
        CN100_MYSQL_CONNECTION = "Server=127.0.0.1;Port=33360;User ID=$user;Password=$password;Database=$sourceDb;SSL Mode=None;AllowPublicKeyRetrieval=true"
        RUST_BAG_CASH_SQL_USER = $user; RUST_BAG_CASH_ACCOUNT = $account
        RUST_BAG_CASH_LOGIN_PASSWORD = $loginPassword; RUST_BAG_CASH_MAC = $mac
        RUST_BAG_CASH_DATABASE = $rustDb; RUST_AUTH_TEST_PASSWORD = $password
    }}elseif($name -eq 'coin-cash'){@{
        CN100_MYSQL_CONNECTION = "Server=127.0.0.1;Port=33360;User ID=$user;Password=$password;Database=$sourceDb;SSL Mode=None;AllowPublicKeyRetrieval=true"
        RUST_COIN_CASH_SQL_USER = $user; RUST_COIN_CASH_ACCOUNT = $account
        RUST_COIN_CASH_LOGIN_PASSWORD = $loginPassword; RUST_COIN_CASH_MAC = $mac
        RUST_COIN_CASH_DATABASE = $rustDb; RUST_AUTH_TEST_PASSWORD = $password
    }}elseif($name -eq 'avatar-cash-expansion'){@{
        CN100_MYSQL_CONNECTION = "Server=127.0.0.1;Port=33360;User ID=$user;Password=$password;Database=$sourceDb;SSL Mode=None;AllowPublicKeyRetrieval=true"
        RUST_AVATAR_CASH_SQL_USER = $user; RUST_AVATAR_CASH_ACCOUNT = $account
        RUST_AVATAR_CASH_LOGIN_PASSWORD = $loginPassword; RUST_AVATAR_CASH_MAC = $mac
        RUST_AVATAR_CASH_DATABASE = $rustDb; RUST_AUTH_TEST_PASSWORD = $password
    }}elseif($name -eq 'avatar-expansion-coupon'){@{
        CN100_MYSQL_CONNECTION = "Server=127.0.0.1;Port=33360;User ID=$user;Password=$password;Database=$sourceDb;SSL Mode=None;AllowPublicKeyRetrieval=true"
        RUST_AVATAR_COUPON_SQL_USER = $user; RUST_AVATAR_COUPON_ACCOUNT = $account
        RUST_AVATAR_COUPON_LOGIN_PASSWORD = $loginPassword; RUST_AVATAR_COUPON_MAC = $mac
        RUST_AVATAR_COUPON_DATABASE = $rustDb; RUST_AUTH_TEST_PASSWORD = $password
    }}elseif($name -in @('myth-light-fd72','myth-light-repair-fd72')){@{
        CN100_MYSQL_CONNECTION = "Server=127.0.0.1;Port=33360;User ID=$user;Password=$password;Database=$sourceDb;SSL Mode=None;AllowPublicKeyRetrieval=true"
        RUST_MYTH_LIGHT_FD72_SQL_USER=$user; RUST_MYTH_LIGHT_FD72_ACCOUNT=$account
        RUST_MYTH_LIGHT_FD72_LOGIN_PASSWORD=$loginPassword; RUST_MYTH_LIGHT_FD72_MAC=$mac
        RUST_MYTH_LIGHT_FD72_DATABASE=$rustDb; RUST_AUTH_TEST_PASSWORD=$password
    }}elseif($name -in @('clone-visual-fd72','clone-visual-network-fd72')){@{
        SOURCE_COMMIT=$SourcePin
        CN100_MYSQL_CONNECTION = "Server=127.0.0.1;Port=33360;User ID=$user;Password=$password;Database=$sourceDb;SSL Mode=None;AllowPublicKeyRetrieval=true"
        RUST_CLONE_VISUAL_SQL_USER=$user;RUST_CLONE_VISUAL_ACCOUNT=$account;RUST_CLONE_VISUAL_LOGIN_PASSWORD=$loginPassword;RUST_CLONE_VISUAL_MAC=$mac;RUST_CLONE_VISUAL_TEST_DATABASE=$rustDb;RUST_AUTH_TEST_PASSWORD=$password
    }}elseif($name -in @('temporary-relic-sale-fd72','temporary-relic-publication-fd72','temporary-relic-network-fd72')){@{
        SOURCE_COMMIT=$SourcePin
        CN100_MYSQL_CONNECTION = "Server=127.0.0.1;Port=33360;User ID=$user;Password=$password;Database=$sourceDb;SSL Mode=None;AllowPublicKeyRetrieval=true"
        RUST_RELIC_SALE_SQL_USER=$user;RUST_RELIC_SALE_ACCOUNT=$account;RUST_RELIC_SALE_LOGIN_PASSWORD=$loginPassword;RUST_RELIC_SALE_MAC=$mac;RUST_RELIC_SALE_TEST_DATABASE=$rustDb;RUST_AUTH_TEST_PASSWORD=$password
    }}elseif($name -eq 'account-cargo-box-fd72'){@{
        CN100_MYSQL_CONNECTION = "Server=127.0.0.1;Port=33360;User ID=$user;Password=$password;Database=$sourceDb;SSL Mode=None;AllowPublicKeyRetrieval=true"
        RUST_ACCOUNT_BOXES_FD72_SQL_USER=$user; RUST_ACCOUNT_BOXES_FD72_ACCOUNT=$account
        RUST_ACCOUNT_BOXES_FD72_LOGIN_PASSWORD=$loginPassword; RUST_ACCOUNT_BOXES_FD72_MAC=$mac
        RUST_ACCOUNT_BOXES_FD72_DATABASE=$rustDb; RUST_AUTH_TEST_PASSWORD=$password
    }}elseif($name -eq 'personal-cargo-cash'){@{
        CN100_MYSQL_CONNECTION = "Server=127.0.0.1;Port=33360;User ID=$user;Password=$password;Database=$sourceDb;SSL Mode=None;AllowPublicKeyRetrieval=true"
        RUST_PERSONAL_CARGO_CASH_SQL_USER = $user; RUST_PERSONAL_CARGO_CASH_ACCOUNT = $account
        RUST_PERSONAL_CARGO_CASH_LOGIN_PASSWORD = $loginPassword; RUST_PERSONAL_CARGO_CASH_MAC = $mac
        RUST_PERSONAL_CARGO_CASH_DATABASE = $rustDb; RUST_AUTH_TEST_PASSWORD = $password
    }}else{@{
        CN100_MYSQL_CONNECTION = "Server=127.0.0.1;Port=33360;User ID=$user;Password=$password;Database=$sourceDb;SSL Mode=None;AllowPublicKeyRetrieval=true"
        RUST_STACK_CASH_SQL_USER = $user; RUST_STACK_CASH_ACCOUNT = $account
        RUST_STACK_CASH_LOGIN_PASSWORD = $loginPassword; RUST_STACK_CASH_MAC = $mac
        RUST_STACK_CASH_DATABASE = $rustDb; RUST_AUTH_TEST_PASSWORD = $password
    }}
    $fixture = if($reuse){FullPath $reuse.Fixture}else{Join-Path $suiteDir 'source.json'}
    $sourceVariable = switch($name){'gold-contract'{'CSHARP_GOLD_CONTRACT_SOURCE_JSON'}'bag-cash-expansion'{'CSHARP_BAG_CASH_SOURCE_JSON'}'coin-cash'{'CSHARP_COIN_CASH_SOURCE_JSON'}'stack-cash'{'CSHARP_STACK_CASH_SOURCE_JSON'}'avatar-cash-expansion'{'CSHARP_AVATAR_CASH_SOURCE_JSON'}'avatar-expansion-coupon'{'CSHARP_AVATAR_COUPON_SOURCE_JSON'}'personal-cargo-cash'{'CSHARP_PERSONAL_CARGO_CASH_SOURCE_JSON'}'account-cargo-box-fd72'{'CSHARP_ACCOUNT_BOXES_FD72_SOURCE_JSON'}'myth-light-fd72'{'CSHARP_MYTH_LIGHT_FD72_SOURCE_JSON'}'myth-light-repair-fd72'{'CSHARP_MYTH_LIGHT_FD72_SOURCE_JSON'}'clone-visual-fd72'{'CSHARP_CLONE_VISUAL_STORE_JSON'}'clone-visual-network-fd72'{'CSHARP_CLONE_VISUAL_NETWORK_JSON'}'temporary-relic-sale-fd72'{'CSHARP_RELIC_SALE_STORE_JSON'}'temporary-relic-publication-fd72'{'CSHARP_RELIC_SALE_PUBLICATION_JSON'}'temporary-relic-network-fd72'{'CSHARP_RELIC_SALE_NETWORK_JSON'}'monthly-capsule-feedback-fd72'{'CSHARP_CAPSULE_FEEDBACK_SOURCE_JSON'}'monthly-capsule-network-fd72'{'CSHARP_CAPSULE_FEEDBACK_NETWORK_JSON'}'stale-ground-fd72'{'CSHARP_STALE_GROUND_SOURCE_JSON'}'stale-ground-network-fd72'{'CSHARP_STALE_GROUND_NETWORK_JSON'}'selection-gift-authority-fd72'{'CSHARP_SELECTION_GIFT_AUTHORITY_JSON'}'random-gift-late-bag-fd72'{'CSHARP_RANDOM_GIFT_LATE_JSON'}'random-gift-fd72'{'CSHARP_RANDOM_GIFT_HOST_JSON'}'nested-selection-chain-fd72'{'CSHARP_NESTED_SELECTION_CHAIN_JSON'}'nested-selection-gift-fd72'{'CSHARP_NESTED_SELECTION_HOST_JSON'}'selection-gift-fd72'{'CSHARP_SELECTION_GIFT_HOST_JSON'}'golden-capsule-fd72'{'CSHARP_GOLDEN_CAPSULE_SOURCE_JSON'}'golden-capsule-network-fd72'{'CSHARP_GOLDEN_CAPSULE_NETWORK_JSON'}'golden-capsule-peers-fd72'{'CSHARP_GOLDEN_CAPSULE_PEERS_JSON'}'golden-capsule-dungeon-peers-fd72'{'CSHARP_GOLDEN_CAPSULE_PEERS_JSON'}'golden-capsule-peer-send-1331-fd72'{'CSHARP_GOLDEN_CAPSULE_PEERS_JSON'}'golden-capsule-peer-send-1878-fd72'{'CSHARP_GOLDEN_CAPSULE_PEERS_JSON'}'golden-capsule-peer-send-2-fd72'{'CSHARP_GOLDEN_CAPSULE_PEERS_JSON'}'golden-capsule-peer-send-1337-fd72'{'CSHARP_GOLDEN_CAPSULE_PEERS_JSON'}'blade-delete-registered-off-fd72'{'CSHARP_BLADE_DELETE_NETWORK_JSON'}'blade-delete-storage-fd72'{'CSHARP_BLADE_DELETE_NETWORK_JSON'}'blade-delete-save-fd72'{'CSHARP_BLADE_DELETE_NETWORK_JSON'}'blade-delete-network-fd72'{'CSHARP_BLADE_DELETE_NETWORK_JSON'}'golden-capsule-progress-peers-fd72'{'CSHARP_GOLDEN_CAPSULE_PEERS_JSON'}}
    $environment[$sourceVariable] = $fixture
    if($name -eq 'blade-delete-storage-fd72'){$environment.RUST_ROLE_DELETE_TCP_DATABASE=$rustDb;$environment.RUST_ROLE_DELETE_SQL_USER=$user}
    if($name -in @('blade-delete-network-fd72','blade-delete-save-fd72','blade-delete-storage-fd72','blade-delete-registered-off-fd72')){$environment['CSHARP_BLADE_DELETE_JSON']=$fixture+'.guard.json'}
    if($name -eq 'account-cargo-box-fd72'){$environment.CSHARP_ACCOUNT_BOXES_FD72_METADATA_JSON=$fixture}
    $null = InvokePrivate $script:Rustfmt (@('--edition', '2024', '--check') + $Configuration.Formats) "format-$Index"
    $testTargets = @($Configuration.Tests | ForEach-Object Target | Select-Object -Unique)
    $clippy = @('clippy', '--manifest-path', 'apps/native-host/Cargo.toml', '--locked', '--offline')
    foreach ($target in $testTargets) { if($target -eq '@lib'){$clippy+='--lib'}else{$clippy += @('--test', $target)} }
    $null = InvokePrivate $script:Cargo ($clippy + @('--', '-D', 'warnings')) "clippy-$Index"
    if($Configuration.PureCheck){
        $pure=InvokePrivate $script:Cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--lib',$Configuration.PureCheck,'--locked','--offline','--','--exact','--nocapture') "strict-api-$Index"
        RequirePass $pure.Output '^test result: ok\. 1 passed; 0 failed;'
        if($name -eq 'coin-cash'){Write-Host 'LOCAL_PARITY_COIN_STRICT_API_PASS tests=1'}else{Write-Host 'LOCAL_PARITY_STRICT_API_PASS tests=1'}
    }
    $project = if($name -in @('nested-selection-chain-fd72','nested-selection-gift-fd72')){Join-Path $script:RepoRoot 'tools/csharp-nested-selection-gift-oracle/Oracle.csproj'}elseif($name -in @('random-gift-late-bag-fd72','random-gift-fd72')){Join-Path $script:RepoRoot 'tools/csharp-random-gift-oracle/Oracle.csproj'}elseif($name -in @('selection-gift-authority-fd72','selection-gift-fd72')){Join-Path $script:RepoRoot 'tools/csharp-selection-gift-oracle/Oracle.csproj'}elseif($name -in @('blade-delete-network-fd72','blade-delete-save-fd72','blade-delete-storage-fd72','blade-delete-registered-off-fd72')){Join-Path $script:RepoRoot 'tools/csharp-blade-delete-oracle/Oracle.csproj'}elseif($name -in @('selection-gift-authority-fd72','random-gift-late-bag-fd72','random-gift-fd72','nested-selection-chain-fd72','nested-selection-gift-fd72','selection-gift-fd72','golden-capsule-fd72','golden-capsule-network-fd72','golden-capsule-peers-fd72','golden-capsule-dungeon-peers-fd72','golden-capsule-progress-peers-fd72','blade-delete-network-fd72','blade-delete-save-fd72','blade-delete-storage-fd72','golden-capsule-peer-send-1331-fd72','golden-capsule-peer-send-1878-fd72','golden-capsule-peer-send-2-fd72','golden-capsule-peer-send-1337-fd72','blade-delete-registered-off-fd72')){Join-Path $script:RepoRoot 'tools/csharp-golden-growth-capsule-oracle/Oracle.csproj'}elseif($name -in @('stale-ground-fd72','stale-ground-network-fd72')){Join-Path $script:RepoRoot 'tools/csharp-stale-ground-oracle/Oracle.csproj'}elseif($name -in @('monthly-capsule-feedback-fd72','monthly-capsule-network-fd72')){Join-Path $script:RepoRoot 'tools/csharp-monthly-capsule-feedback-oracle/Oracle.csproj'}elseif($name -in @('temporary-relic-sale-fd72','temporary-relic-publication-fd72','temporary-relic-network-fd72')){Join-Path $script:RepoRoot 'tools/csharp-temporary-relic-sale-oracle/Oracle.csproj'}elseif($name -in @('clone-visual-fd72','clone-visual-network-fd72')){Join-Path $script:RepoRoot 'tools/csharp-clone-visual-oracle/Oracle.csproj'}elseif($name -eq 'myth-light-repair-fd72'){Join-Path $script:RepoRoot 'tools/csharp-myth-light-fd72-oracle/Oracle.csproj'}elseif($name -eq 'account-cargo-box-fd72'){Join-Path $script:RepoRoot 'tools/csharp-account-cargo-box-oracle/Oracle.csproj'}else{Join-Path $script:RepoRoot "tools/csharp-$name-oracle/Oracle.csproj"}
    if (-not (Test-Path -LiteralPath $project -PathType Leaf)) { Fail 'missing-source-oracle' }
    VerifyServer
    $script:Owned.Add($resource)
    $ownershipFile = Join-Path $suiteDir 'owned-resources.json'
    [System.IO.File]::WriteAllText($ownershipFile, ($resource | ConvertTo-Json -Depth 4), [System.Text.UTF8Encoding]::new($false))
    foreach ($database in @($sourceDb, $rustDb)) {
        if ($database -notmatch '^dnf100_(gold|bagcash|coincash|stackcash|avatarcash|avatarcoupon|personalcash|boxfd72|mythfd72|clonefd72|relicfd72|capsulefb|groundfd72|golden)_(source|rust)_[0-9]{23}$') { Fail 'schema-name' }
        $null = Mysql "CREATE DATABASE $database;" "create-schema-$Index-$($resource.CreatedSchemas.Count)"
        $resource.CreatedSchemas.Add($database)
        [System.IO.File]::WriteAllText($ownershipFile, ($resource | ConvertTo-Json -Depth 4), [System.Text.UTF8Encoding]::new($false))
    }
    $null = Mysql "CREATE USER '$user'@'%' IDENTIFIED BY '$password';" "create-user-$Index"
    $resource.CreatedUser = $true
    [System.IO.File]::WriteAllText($ownershipFile, ($resource | ConvertTo-Json -Depth 4), [System.Text.UTF8Encoding]::new($false))
    foreach ($database in $resource.CreatedSchemas) { $null = Mysql "GRANT ALL ON $database.* TO '$user'@'%';" "grant-$Index-$([array]::IndexOf(@($sourceDb, $rustDb), $database))" }
    # No ownership table is inserted: initialize_empty intentionally requires
    # a completely empty Rust schema. Only confirmed CREATE results are owned.
    $artifacts = Join-Path $suiteDir 'dotnet-artifacts'
    $sourceProperties = @("-p:CSharpSourceRoot=$script:SourceRoot", '-p:UseArtifactsOutput=true', "-p:ArtifactsPath=$artifacts", '-p:NuGetAudit=false', "-p:RestoreSources=$script:OfflineFeed", "-p:RestoreConfigFile=$script:NugetConfig", "-p:RestorePackagesPath=$($script:Environment.NUGET_PACKAGES)", '-p:RestoreAdditionalProjectSources=', '-p:RestoreFallbackFolders=')
    $sourceLock = $null
    if($CSharpReferenceAssembly){
        if($name -notin @('selection-gift-authority-fd72','random-gift-late-bag-fd72','random-gift-fd72','nested-selection-chain-fd72','nested-selection-gift-fd72','selection-gift-fd72','golden-capsule-fd72','golden-capsule-network-fd72','golden-capsule-peers-fd72','golden-capsule-dungeon-peers-fd72','golden-capsule-progress-peers-fd72','blade-delete-network-fd72','blade-delete-save-fd72','blade-delete-storage-fd72','golden-capsule-peer-send-1331-fd72','golden-capsule-peer-send-1878-fd72','golden-capsule-peer-send-2-fd72','golden-capsule-peer-send-1337-fd72','blade-delete-registered-off-fd72') -or $SourcePin -cne 'fd72e69992bcdf9cf46257469944832420df8a28'){Fail 'reference-suite-scope'}
        $reference=FullPath $CSharpReferenceAssembly
        if((Get-FileHash -LiteralPath $reference -Algorithm SHA256).Hash.ToLowerInvariant() -cne '05146a9e9e767a53fef809ceb43fafd24a27571b5d8a7da7b7d789a6decf98df'){Fail 'reference-sha256'}
        $sourceProperties+="-p:CSharpReferenceAssembly=$reference"
        $environment.SOURCE_REFERENCE_SHA256='05146a9e9e767a53fef809ceb43fafd24a27571b5d8a7da7b7d789a6decf98df'
        $script:Summary['ReferenceVerified']=$true
    }
    if($reuse){
        $source=[pscustomobject]@{Output=(@($reuse.SourceMarkers)-join "`n")};Write-Host "LOCAL_PARITY_SOURCE_REUSED suite=$name sha256=$($reuse.FixtureSha256)"
    }else{
    try {
        $script:Stage = 'freshroot-build-lock'
        $sourceWait=[Diagnostics.Stopwatch]::StartNew()
        while(!$sourceLock -and !$CSharpReferenceAssembly){
            try{$sourceLock = [System.IO.File]::Open($script:FreshRootLock, [System.IO.FileMode]::OpenOrCreate, [System.IO.FileAccess]::ReadWrite, [System.IO.FileShare]::None)}
            catch [IO.IOException]{if($sourceWait.Elapsed.TotalSeconds -ge 120){Fail 'source-lock-wait-expired'};Start-Sleep -Milliseconds 250}
        }
        $null = InvokePrivate $script:Dotnet (@('restore', $project, '--configfile', $script:NugetConfig, '--packages', $script:Environment.NUGET_PACKAGES, '--disable-parallel') + $sourceProperties) "source-restore-$Index" -ExtraEnvironment $environment
        $null = InvokePrivate $script:Dotnet (@('build', $project, '--no-restore', '--nologo') + $sourceProperties) "source-build-$Index" -ExtraEnvironment $environment
        $source = InvokePrivate $script:Dotnet (@('run', '--project', $project, '--no-build', '--no-restore') + $sourceProperties + $(if($name -in @('selection-gift-authority-fd72','random-gift-late-bag-fd72','random-gift-fd72','nested-selection-chain-fd72','nested-selection-gift-fd72','selection-gift-fd72','golden-capsule-fd72','golden-capsule-network-fd72','golden-capsule-peers-fd72','golden-capsule-dungeon-peers-fd72','golden-capsule-progress-peers-fd72','blade-delete-network-fd72','blade-delete-save-fd72','blade-delete-storage-fd72','golden-capsule-peer-send-1331-fd72','golden-capsule-peer-send-1878-fd72','golden-capsule-peer-send-2-fd72','golden-capsule-peer-send-1337-fd72','blade-delete-registered-off-fd72')){if($name -eq 'nested-selection-chain-fd72'){@('--','--chain',$fixture)}elseif($name -eq 'nested-selection-gift-fd72'){@('--','--host',$fixture)}elseif($name -eq 'random-gift-late-bag-fd72'){@('--','--late-bag',$fixture)}elseif($name -eq 'random-gift-fd72'){@('--','--host',$fixture)}elseif($name -eq 'selection-gift-authority-fd72'){@('--','--authority',$fixture)}elseif($name -eq 'selection-gift-fd72'){@('--','--host',$fixture)}elseif($name -match '^golden-capsule-peer-send-(1331|1878|2|1337)-fd72$'){@('--',('--peer-send-'+$Matches[1]),$fixture)}elseif($name -eq 'blade-delete-registered-off-fd72'){@('--','--registered-off',$fixture)}elseif($name -eq 'blade-delete-storage-fd72'){@('--','--delete-failure',$fixture)}elseif($name -eq 'blade-delete-save-fd72'){@('--','--conversion-failure',$fixture)}elseif($name -eq 'blade-delete-network-fd72'){@('--','--network',$fixture)}elseif($name -eq 'golden-capsule-progress-peers-fd72'){@('--','--peers-progress',$fixture)}elseif($name -eq 'golden-capsule-dungeon-peers-fd72'){@('--','--peers-dungeon',$fixture)}elseif($name -eq 'golden-capsule-peers-fd72'){@('--','--peers',$fixture)}elseif($name -eq 'golden-capsule-network-fd72'){@('--','--network',$fixture)}else{@('--','--core',$fixture)}}elseif($name -in @('monthly-capsule-network-fd72','stale-ground-network-fd72')){@('--','--network',$fixture)}elseif($name -eq 'myth-light-repair-fd72'){@('--','--repair',$fixture)}elseif($name -in @('clone-visual-fd72','temporary-relic-sale-fd72')){@('--','--store',$fixture)}elseif($name -eq 'temporary-relic-network-fd72'){@('--','--network',$fixture)}elseif($name -eq 'temporary-relic-publication-fd72'){@('--','--publication',$fixture)}elseif($name -eq 'clone-visual-network-fd72'){@('--','--network',$fixture)}else{@('--',$fixture)})) "source-$Index" -ExtraEnvironment $environment
    } finally { if ($sourceLock) { $sourceLock.Dispose() } }
    }
    foreach ($marker in $Configuration.SourceMarkers) { RequirePass $source.Output ('^' + [regex]::Escape($marker) + '\r?$'); Write-Host $marker }
    # This file contains only this run's synthetic proof and stays beneath
    # the current-SID/SYSTEM private DACL. No database/admin credential is kept.
    $replay = [ordered]@{Schema=1; SourceCommit=$SourcePin; Suite=$name; Fixture=$fixture; FixtureSha256=(Get-FileHash -LiteralPath $fixture -Algorithm SHA256).Hash.ToLowerInvariant(); Account=$account; LoginPassword=$loginPassword; Mac=$mac; Verified=$true; SourceMarkers=@($Configuration.SourceMarkers)}
    [System.IO.File]::WriteAllText((Join-Path $suiteDir 'synthetic-replay.json'),($replay|ConvertTo-Json -Depth 4),[System.Text.UTF8Encoding]::new($false))
    if($name -eq 'selection-gift-fd72'){
        $environment.CSHARP_SELECTION_GIFT_HOST_SHA256=(Get-FileHash -LiteralPath $fixture -Algorithm SHA256).Hash.ToLowerInvariant()
        $environment.CSHARP_SELECTION_GIFT_JSON=$fixture+'.plan.json'
        $environment.CSHARP_SELECTION_GIFT_SHA256=(Get-FileHash -LiteralPath ($fixture+'.plan.json') -Algorithm SHA256).Hash.ToLowerInvariant()
        $environment.RUST_BAG_PROTECTION_SQL_USER=$user
    }
    if($name -eq 'selection-gift-authority-fd72'){
        $environment.CSHARP_SELECTION_GIFT_AUTHORITY_SHA256=(Get-FileHash -LiteralPath $fixture -Algorithm SHA256).Hash.ToLowerInvariant()
    }
    if($name -eq 'random-gift-fd72'){
        $environment.CSHARP_RANDOM_GIFT_HOST_SHA256=(Get-FileHash -LiteralPath $fixture -Algorithm SHA256).Hash.ToLowerInvariant()
        $environment.CSHARP_RANDOM_GIFT_PROBE_JSON=$fixture+'.probe.json'
        $environment.CSHARP_RANDOM_GIFT_PROBE_SHA256=(Get-FileHash -LiteralPath ($fixture+'.probe.json') -Algorithm SHA256).Hash.ToLowerInvariant()
        $environment.RUST_BAG_PROTECTION_SQL_USER=$user
    }
    if($name -eq 'random-gift-late-bag-fd72'){
        $environment.CSHARP_RANDOM_GIFT_LATE_SHA256=(Get-FileHash -LiteralPath $fixture -Algorithm SHA256).Hash.ToLowerInvariant()
        $environment.RUST_BAG_PROTECTION_SQL_USER=$user
    }
    if($name -eq 'nested-selection-gift-fd72'){
        $environment.CSHARP_NESTED_SELECTION_HOST_SHA256=(Get-FileHash -LiteralPath $fixture -Algorithm SHA256).Hash.ToLowerInvariant()
        $environment.CSHARP_NESTED_SELECTION_PLAN_JSON=$fixture+'.plan.json'
        $environment.CSHARP_NESTED_SELECTION_PLAN_SHA256=(Get-FileHash -LiteralPath ($fixture+'.plan.json') -Algorithm SHA256).Hash.ToLowerInvariant()
        $environment.RUST_BAG_PROTECTION_SQL_USER=$user
    }
    if($name -eq 'nested-selection-chain-fd72'){
        $environment.CSHARP_NESTED_SELECTION_CHAIN_SHA256=(Get-FileHash -LiteralPath $fixture -Algorithm SHA256).Hash.ToLowerInvariant()
        $environment.RUST_BAG_PROTECTION_SQL_USER=$user
    }
    foreach ($test in $Configuration.Tests) {
        $arguments = @('test', '--manifest-path', 'apps/native-host/Cargo.toml', '--locked', '--offline')
        $arguments += $(if($test.Target -eq '@lib'){@('--lib',$test.Exact,'--','--ignored','--exact','--nocapture')}else{@('--test', $test.Target, $test.Exact, '--', '--ignored', '--exact', '--nocapture')})
        $result = InvokePrivate $script:Cargo $arguments "test-$Index-$($Configuration.Tests.IndexOf($test))" -ExtraEnvironment $environment
        RequirePass $result.Output '^test result: ok\. 1 passed; 0 failed;'
        RequirePass $result.Output $test.Marker
        Write-Host ([regex]::Match($result.Output, $test.Marker, [System.Text.RegularExpressions.RegexOptions]::Multiline).Value.Trim())
    }
    $script:Summary.Suites += [ordered]@{ Name = $name; WorkflowSha256 = $Configuration.WorkflowSha256; Tests = @($Configuration.Tests | ForEach-Object Exact); PureCheck=$Configuration.PureCheck; Status = 'passed' }
    Write-Host "LOCAL_PARITY_END suite=$name status=passed"
}

try {
    if (-not $IsWindows) { Fail 'windows-required' }
    if (-not $Offline) { Fail 'offline-required' }
    $script:RepoRoot = FullPath $RepoRoot; $ToolRoot = FullPath $ToolRoot; $CSharpRepo = FullPath $CSharpRepo
    $script:SourceRoot = Join-Path $CSharpRepo '100CN/02-开发源码/精灵的诗歌/src/FreshRoot'
    $names = @($Suite)
    $configurations = @($names | ForEach-Object { DiscoverSuite $_ })
    if($LegacyRoleDeleteRegression){
        $script:Summary['LegacyRoleDeleteRegression']=$true
        if($Suite -cne 'blade-delete-storage-fd72' -or !$ReuseSourceConfiguration){Fail 'legacy-delete-requires-fixed-storage-source'}
        $configurations[0].Tests=@([pscustomobject]@{Target='@lib';Exact='game::game_role_delete_proof::native_role_delete_tcp';Marker='^NATIVE_ROLE_DELETE_SQL_CLOSE_PASS noAck=true reconnect=true fullRollback=true\r?$'})
        $configurations[0].Formats=@('apps/native-host/src/game_role_delete_proof.rs')
    }
    if ($Plan -or -not $Execute) {
        foreach ($configuration in $configurations) {
            Write-Host "LOCAL_PARITY_PLAN suite=$($configuration.Name) exacts=$($configuration.Tests.Count) source=$SourcePin rust=1.88.0 mysql=127.0.0.1:33360"
            foreach ($test in $configuration.Tests) { Write-Host "LOCAL_PARITY_PLAN_EXACT suite=$($configuration.Name) target=$($test.Target) exact=$($test.Exact)" }
            if($configuration.PureCheck){Write-Host "LOCAL_PARITY_PLAN_PURE suite=$($configuration.Name) exact=$($configuration.PureCheck)"}
        }
        exit 0
    }
    if (-not $MysqlBin) { $MysqlBin = Join-Path $ToolRoot 'mysql/mysql-8.4.13.1-winx64/bin' }
    if (-not $AdminDefaultsFile) { $AdminDefaultsFile = Join-Path $ToolRoot 'private/mysql-admin.cnf' }
    $privateRuns = 'private-'+$Suite+'-runs'
    PrivateDirectory (Join-Path $ToolRoot $privateRuns)
    $script:LogRoot = Join-Path $ToolRoot ($privateRuns+'/' + [DateTime]::UtcNow.ToString('yyyyMMddHHmmssfff') + '-' + (RandomHex 4))
    PrivateDirectory $script:LogRoot
    if (-not $PublicNugetFeed) { $PublicNugetFeed = Join-Path $CSharpRepo '100CN/构建支持/离线包' }
    PrepareOfflineNuget $PublicNugetFeed
    $null = [System.IO.Directory]::CreateDirectory((Join-Path $ToolRoot 'locks'))
    $script:FreshRootLock = Join-Path $ToolRoot 'locks/freshroot-c1-build.lock'
    $lock = [System.IO.File]::Open((Join-Path $ToolRoot ($Suite+'-parity.lock')), [System.IO.FileMode]::OpenOrCreate, [System.IO.FileAccess]::ReadWrite, [System.IO.FileShare]::None)
    $bin = Join-Path $ToolRoot "rustup/toolchains/$Toolchain/bin"
    $script:Cargo = Join-Path $bin 'cargo.exe'; $script:Rustfmt = Join-Path $bin 'rustfmt.exe'
    foreach ($file in @($script:Cargo, $script:Rustfmt, (Join-Path $bin 'rustc.exe'), (Join-Path $bin 'cargo-clippy.exe'), (Join-Path (FullPath $MysqlBin) 'mysql.exe'), (FullPath $AdminDefaultsFile))) { if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { Fail 'missing-tool-or-defaults' } }
    if (-not $DotnetExe) { $DotnetExe = (Get-Command dotnet.exe -ErrorAction Stop).Source }
    $script:Dotnet = FullPath $DotnetExe
    $script:MysqlExe = Join-Path (FullPath $MysqlBin) 'mysql.exe'
    if (-not $CargoHome) { $CargoHome = Join-Path $ToolRoot 'cargo' }
    if (-not $CargoTargetDir) { $CargoTargetDir = Join-Path $ToolRoot ('targets/'+$Suite+'-parity') }
    $script:Environment = @{
        RUSTUP_HOME = (Join-Path $ToolRoot 'rustup'); CARGO_HOME = (FullPath $CargoHome)
        RUSTUP_TOOLCHAIN = $Toolchain; CARGO_BUILD_TARGET = 'x86_64-pc-windows-msvc'
        CARGO_TARGET_DIR = (FullPath $CargoTargetDir); CARGO_INCREMENTAL = '0'; RUSTC = (Join-Path $bin 'rustc.exe'); RUSTDOC = (Join-Path $bin 'rustdoc.exe')
        PATH = ($bin + [System.IO.Path]::PathSeparator + $env:PATH); CARGO_TERM_COLOR = 'never'
        DOTNET_CLI_TELEMETRY_OPTOUT = '1'; DOTNET_SKIP_FIRST_TIME_EXPERIENCE = '1'; DOTNET_NOLOGO = '1'; DOTNET_CLI_UI_LANGUAGE = 'en'
        DOTNET_ROOT = [System.IO.Path]::GetDirectoryName($script:Dotnet)
        DOTNET_CLI_HOME = (Join-Path $script:LogRoot 'dotnet-home'); NUGET_PACKAGES = (Join-Path $script:LogRoot 'nuget-packages')
        NUGET_PLUGIN_PATHS = ''; NUGET_FALLBACK_PACKAGES = ''
        NUGET_HTTP_CACHE_PATH = (Join-Path $script:LogRoot 'nuget-http'); NUGET_SCRATCH = (Join-Path $script:LogRoot 'nuget-scratch')
    }
    $sourceHead = InvokePrivate 'git.exe' @('-C', $CSharpRepo, 'rev-parse', 'HEAD') 'source-pin'
    if ($sourceHead.Output.Trim() -ne $SourcePin) { Fail 'source-pin' }
    $null = InvokePrivate 'git.exe' @('-C', $CSharpRepo, 'diff', '--exit-code') 'source-clean'
    $null = InvokePrivate 'git.exe' @('-C', $CSharpRepo, 'diff', '--cached', '--exit-code') 'source-index-clean'
    $sourceStatus = InvokePrivate 'git.exe' @('-C', $CSharpRepo, 'status', '--porcelain=v1', '--untracked-files=normal') 'source-status'
    if ($sourceStatus.Output.Trim().Length -ne 0) { Fail 'source-worktree-dirty' }
    $script:Summary.SourceVerified = $true
    $null = InvokePrivate 'git.exe' @('diff', '--exit-code') 'repo-clean'
    $null = InvokePrivate 'git.exe' @('diff', '--cached', '--exit-code') 'repo-index-clean'
    $repoStatus = InvokePrivate 'git.exe' @('status', '--porcelain=v1', '--untracked-files=normal') 'repo-status'
    if ($repoStatus.Output.Trim().Length -ne 0) { Fail 'repo-worktree-dirty' }
    $head = InvokePrivate 'git.exe' @('rev-parse', 'HEAD') 'repo-head'; $script:Summary.RepoCommit = $head.Output.Trim()
    $rust = InvokePrivate (Join-Path $bin 'rustc.exe') @('--version') 'rust-version'
    if ($rust.Output -notmatch '^rustc 1\.88\.0 ') { Fail 'rust-version' }
    $dotnetVersionResult = InvokePrivate $script:Dotnet @('--version') 'dotnet-version'
    if ($dotnetVersionResult.Output.Trim() -notmatch '^10\.[0-9]+\.[0-9]+$') { Fail 'dotnet-version' }
    $script:Summary.Dotnet = $dotnetVersionResult.Output.Trim()
    $defaults = [System.IO.File]::ReadAllLines((FullPath $AdminDefaultsFile)); $section = ''; $hasUser = $false
    foreach ($line in $defaults) {
        $value = $line.Trim(); if (-not $value -or $value.StartsWith('#') -or $value.StartsWith(';')) { continue }
        if ($value -match '^\[([^\]]+)\]$') { $section = $Matches[1]; if ($section -ne 'client') { Fail 'admin-defaults-section' }; continue }
        if ($section -ne 'client' -or $value -notmatch '^(user|password|host|port|protocol)\s*=\s*(.*)$') { Fail 'admin-defaults-option' }
        $key = $Matches[1]; $entry = $Matches[2].Trim().Trim('"').Trim("'")
        if ($key -eq 'user') { $hasUser = $entry.Length -gt 0 }
        if ($key -eq 'password' -and $entry.Length -gt 0) { $script:Secrets.Add($entry) }
        if ($key -eq 'host' -and $entry -notin @('127.0.0.1', 'localhost', '::1')) { Fail 'admin-defaults-endpoint' }
        if ($key -eq 'port' -and $entry -ne '33360') { Fail 'admin-defaults-endpoint' }
        if ($key -eq 'protocol' -and $entry -ne 'TCP') { Fail 'admin-defaults-protocol' }
    }
    if (-not $hasUser) { Fail 'admin-defaults-user' }
    $script:AdminArguments = @("--defaults-file=$(FullPath $AdminDefaultsFile)", '--no-login-paths', '--protocol=TCP', '--host=127.0.0.1', '--port=33360', '--connect-timeout=5', '--batch', '--raw', '--skip-column-names', '--default-character-set=utf8mb4', '--binary-mode', '--local-infile=0', '--skip-reconnect')
    VerifyServer
    $fetch = @('fetch', '--manifest-path', 'apps/native-host/Cargo.toml', '--locked', '--offline')
    $null = InvokePrivate $script:Cargo $fetch 'cargo-fetch'
    for ($index = 0; $index -lt $configurations.Count; $index++) { RunSuite $configurations[$index] $index }
    $script:Summary.Status = 'passed'; $exitCode = 0
} catch {
    $category = if ($_.Exception.Message -match '^LOCAL_PARITY_CATEGORY=([a-z0-9-]+)$') { $Matches[1] } else { 'runner-exception' }
    if ($script:LogRoot) { [System.IO.File]::WriteAllText((Join-Path $script:LogRoot 'runner-error.log'), (Redact $_.Exception.ToString()), [System.Text.UTF8Encoding]::new($false)) }
    $script:Summary.Status = 'failed'; $script:Summary.Failure = [ordered]@{ Category = $category; Stage = $script:Stage }
    Write-Host "LOCAL_PARITY_FAIL category=$category stage=$script:Stage"
} finally {
    $cleanup = $true
    if ($script:Owned.Count -gt 0) {
        try {
            VerifyServer
            foreach ($resource in $script:Owned) {
                if ($resource.ServerUuid -cne $script:ServerUuid) { Fail 'cleanup-instance-identity' }
                foreach ($database in $resource.CreatedSchemas) {
                    if ($database -notin @($resource.Source, $resource.Rust) -or $database -notmatch '^dnf100_(gold|bagcash|coincash|stackcash|avatarcash|avatarcoupon|personalcash|boxfd72|mythfd72|clonefd72|relicfd72|capsulefb|groundfd72|golden)_(source|rust)_[0-9]{23}$') { Fail 'cleanup-ownership' }
                    $null = Mysql "DROP DATABASE $database;" ('cleanup-db-' + $script:Owned.IndexOf($resource) + '-' + $resource.CreatedSchemas.IndexOf($database))
                }
                if ($resource.CreatedUser) {
                    if ($resource.User -notmatch '^cn100_audit_[0-9a-f]{12}$') { Fail 'cleanup-ownership' }
                    $null = Mysql "DROP USER '$($resource.User)'@'%';" ('cleanup-user-' + $script:Owned.IndexOf($resource))
                }
            }
        } catch { $cleanup = $false; $exitCode = 1; $script:Summary.Status = 'failed'; Write-Host 'LOCAL_PARITY_FAIL category=cleanup stage=owned-resources' }
    }
    $script:Summary.ResourcesCleaned = $cleanup
    if ($script:LogRoot) { [System.IO.File]::WriteAllText((Join-Path $script:LogRoot 'summary.json'), ($script:Summary | ConvertTo-Json -Depth 8), [System.Text.UTF8Encoding]::new($false)) }
    if ($lock) { $lock.Dispose() }
}
exit $exitCode
