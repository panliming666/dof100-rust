#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$HelperScript,
    [string]$ToolRoot = 'D:/dnf/rust-parity-audit/local-env',
    [string]$CSharpRepo = 'D:/dnf/rust-parity-audit/csharp-dev-20261229'
)
Set-StrictMode -Version Latest
$ErrorActionPreference='Stop'
$ToolRoot=[IO.Path]::GetFullPath($ToolRoot)
$CSharpRepo=[IO.Path]::GetFullPath($CSharpRepo)
$expectedHelper='0f8dc702d7eca504194d015b5bc03e576a58771684b21de32fc9906b37039446'
if ((Get-FileHash -LiteralPath $HelperScript -Algorithm SHA256).Hash.ToLowerInvariant() -ne $expectedHelper) { throw 'Frozen title helper integrity mismatch.' }
# Reuse only the reviewed helper definitions, never its SQL runner body.
$tokens=$null; $errors=$null
$ast=[Management.Automation.Language.Parser]::ParseFile($HelperScript,[ref]$tokens,[ref]$errors)
if ($errors.Count -ne 0) { throw 'Frozen helper parse failure.' }
$wanted=@('Fail','FullPath','RandomHex','Redact','PrivateDirectory','SafeDetails','InvokePrivate','RequirePass','PrepareOfflineNuget')
$definitions=@($ast.EndBlock.Statements | Where-Object { $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $_.Name -in $wanted })
if ($definitions.Count -ne $wanted.Count) { throw 'Frozen helper contract mismatch.' }
$helperFile=Join-Path $ToolRoot ('forest-helpers-'+[Guid]::NewGuid().ToString('N')+'.ps1')
[IO.File]::WriteAllText($helperFile,(($definitions | ForEach-Object { $_.Extent.Text }) -join "`n"),[Text.UTF8Encoding]::new($false))
. $helperFile
$script:RepoRoot=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$script:Secrets=[Collections.Generic.List[string]]::new()
$script:Environment=@{}
$script:Stage='forest-metadata-preflight'
$script:LogRoot=$null
$sourceLock=$null
$code=1
try {
    $privateRoot=Join-Path $ToolRoot 'private-forest-metadata'; PrivateDirectory $privateRoot
    $script:LogRoot=Join-Path $privateRoot ([DateTime]::UtcNow.ToString('yyyyMMddHHmmssfff')+'-'+(RandomHex 4)); PrivateDirectory $script:LogRoot
    $sourcePin='c1a8d2be81b08db83ca07f8595bc9188253f1f09'
    $script:SourceRoot=Join-Path $CSharpRepo '100CN/02-开发源码/精灵的诗歌/src/FreshRoot'
    $script:Dotnet=(Get-Command dotnet.exe -ErrorAction Stop).Source
    $script:Environment=@{
        DOTNET_ROOT=([IO.Path]::GetDirectoryName($script:Dotnet)); DOTNET_CLI_TELEMETRY_OPTOUT='1'; DOTNET_SKIP_FIRST_TIME_EXPERIENCE='1'
        DOTNET_NOLOGO='1'; DOTNET_CLI_UI_LANGUAGE='en'; DOTNET_CLI_HOME=(Join-Path $script:LogRoot 'dotnet-home')
        NUGET_PACKAGES=(Join-Path $script:LogRoot 'nuget-packages'); NUGET_HTTP_CACHE_PATH=(Join-Path $script:LogRoot 'nuget-http')
        NUGET_SCRATCH=(Join-Path $script:LogRoot 'nuget-scratch'); NUGET_PLUGIN_PATHS=''; NUGET_FALLBACK_PACKAGES=''; SOURCE_COMMIT=$sourcePin
    }
    $head=InvokePrivate git.exe @('-C',$CSharpRepo,'rev-parse','HEAD') 'source-head'
    if ($head.Output.Trim() -ne $sourcePin) { Fail 'source-pin' }
    $null=InvokePrivate git.exe @('-C',$CSharpRepo,'diff','--exit-code') 'source-clean'
    $null=InvokePrivate git.exe @('-C',$CSharpRepo,'diff','--cached','--exit-code') 'source-index-clean'
    $head=InvokePrivate git.exe @('rev-parse','HEAD') 'rust-head'; $script:Environment.RUST_COMMIT=$head.Output.Trim()
    $dotnetVersionResult=InvokePrivate $script:Dotnet @('--version') 'dotnet-version'
    if ($dotnetVersionResult.Output.Trim() -notmatch '^10\.[0-9]+\.[0-9]+$') { Fail 'dotnet-version' }
    PrepareOfflineNuget (Join-Path $CSharpRepo '100CN/构建支持/离线包')
    $null=[IO.Directory]::CreateDirectory((Join-Path $ToolRoot 'locks'))
    $lockPath=Join-Path $ToolRoot 'locks/freshroot-c1-build.lock'
    $deadline=[DateTime]::UtcNow.AddSeconds(55)
    while (-not $sourceLock) {
        try { $sourceLock=[IO.File]::Open($lockPath,[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None) }
        catch [IO.IOException] { if ([DateTime]::UtcNow -ge $deadline) { Fail 'freshroot-lock-busy' }; Start-Sleep -Milliseconds 500 }
    }
    $project=Join-Path $script:RepoRoot 'tools/csharp-forest-title-oracle/Oracle.csproj'
    $properties=@("-p:CSharpSourceRoot=$script:SourceRoot",'-p:UseArtifactsOutput=true',"-p:ArtifactsPath=$(Join-Path $script:LogRoot 'dotnet-artifacts')",'-p:NuGetAudit=false',"-p:RestoreSources=$script:OfflineFeed", "-p:RestoreConfigFile=$script:NugetConfig", "-p:RestorePackagesPath=$($script:Environment.NUGET_PACKAGES)",'-p:RestoreAdditionalProjectSources=','-p:RestoreFallbackFolders=')
    $null=InvokePrivate $script:Dotnet (@('restore',$project,'--configfile',$script:NugetConfig,'--packages',$script:Environment.NUGET_PACKAGES,'--disable-parallel')+$properties) 'forest-restore'
    $null=InvokePrivate $script:Dotnet (@('build',$project,'--no-restore','--nologo')+$properties) 'forest-build'
    $output=Join-Path $script:LogRoot 'forest-title-catalog.json'
    $result=InvokePrivate $script:Dotnet (@('run','--project',$project,'--no-build','--no-restore')+$properties+@('--','--metadata',$output)) 'forest-metadata'
    RequirePass $result.Output '^CSHARP_FOREST_TITLE_METADATA_PASS beads=65 projections=130 source=c1a8d2\r?$'
    Write-Host "FOREST_METADATA_OUTPUT $output"
    Write-Host "FOREST_METADATA_SHA256 $((Get-FileHash -LiteralPath $output -Algorithm SHA256).Hash.ToLowerInvariant())"
    $code=0
} catch {
    $category=if ($_.Exception.Message -match '^TITLE_LOCAL_CATEGORY=([a-z0-9-]+)$') { $Matches[1] } else { 'export-exception' }
    if ($script:LogRoot) { [IO.File]::WriteAllText((Join-Path $script:LogRoot 'export-error.log'),$_.Exception.ToString(),[Text.UTF8Encoding]::new($false)) }
    Write-Host "FOREST_METADATA_FAIL category=$category stage=$script:Stage"
} finally {
    if ($sourceLock) { $sourceLock.Dispose() }
    Remove-Item -LiteralPath $helperFile -Force
}
exit $code
