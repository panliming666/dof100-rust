#requires -Version 7.0
[CmdletBinding()]
param(
    [string]$RepoRoot=(Join-Path $PSScriptRoot '../..'),
    [string]$ToolRoot='D:/dnf/rust-parity-audit/local-env',
    [string]$CSharpRepo='D:/dnf/rust-parity-audit/csharp-dev-20261229',
    [string]$DotnetExe='C:/Program Files/dotnet/dotnet.exe',
    [string]$SourceFixture,
    [string]$SourceFixtureSha256,
    [switch]$Execute,
    [switch]$Plan
)
Set-StrictMode -Version Latest
$ErrorActionPreference='Stop'
$pin='c1a8d2be81b08db83ca07f8595bc9188253f1f09'
$script:Secrets=[Collections.Generic.List[string]]::new()
$script:Environment=@{}; $script:LogRoot=$null; $script:Stage='preflight'
$script:Summary=[ordered]@{Suite='skill-command-bytes-source';SourceCommit=$pin;Status='not-run'}
$sourceLock=$null; $result=1
$tokens=$null; $parseErrors=$null
$helper=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot 'inventory.ps1'),[ref]$tokens,[ref]$parseErrors)
if($parseErrors.Count){throw 'Shared helper syntax'}
foreach($name in @('Fail','FullPath','RandomHex','Redact','PrivateDirectory','SafeDetails','InvokePrivate','PrepareOfflineNuget','RequirePass')){
    $definition=@($helper.FindAll({param($node)$node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -ceq $name},$false))
    if($definition.Count -ne 1){throw 'Shared helper changed'}
    Invoke-Expression $definition[0].Extent.Text
}
try{
    if($Plan -or -not $Execute){
        Write-Host "LOCAL_SKILL_COMMAND_BYTES_PLAN source=$pin cases=26 original-getter=true no-mysql=true"
        Write-Host 'LOCAL_SKILL_COMMAND_BYTES_PLAN no-processes-started no-credentials-read'
        exit 0
    }
    if(-not $IsWindows){Fail 'windows-required'}
    $script:RepoRoot=FullPath $RepoRoot; $ToolRoot=FullPath $ToolRoot; $CSharpRepo=FullPath $CSharpRepo
    $script:Dotnet=FullPath $DotnetExe
    if(-not $SourceFixture -or $SourceFixtureSha256 -cnotmatch '^[0-9a-f]{64}$'){Fail 'explicit-source-fixture-required'}
    $SourceFixture=FullPath $SourceFixture
    if((Get-Item -LiteralPath $SourceFixture).Length -gt 67108864 -or
        (Get-FileHash -LiteralPath $SourceFixture -Algorithm SHA256).Hash.ToLowerInvariant() -cne $SourceFixtureSha256){Fail 'source-fixture-hash'}
    PrivateDirectory (Join-Path $ToolRoot 'private-byte-readers')
    $script:LogRoot=Join-Path $ToolRoot ('private-byte-readers/'+[DateTime]::UtcNow.ToString('yyyyMMddHHmmssfff')+'-'+(RandomHex 4))
    PrivateDirectory $script:LogRoot
    $script:Environment=@{
        DOTNET_ROOT=[IO.Path]::GetDirectoryName($script:Dotnet);DOTNET_CLI_HOME=(Join-Path $script:LogRoot 'dotnet-home')
        DOTNET_CLI_TELEMETRY_OPTOUT='1';DOTNET_SKIP_FIRST_TIME_EXPERIENCE='1';DOTNET_NOLOGO='1';DOTNET_CLI_UI_LANGUAGE='en'
        DOTNET_GENERATE_ASPNET_CERTIFICATE='false';NUGET_PACKAGES=(Join-Path $script:LogRoot 'nuget-packages')
        NUGET_PLUGIN_PATHS='';NUGET_FALLBACK_PACKAGES='';NUGET_HTTP_CACHE_PATH=(Join-Path $script:LogRoot 'nuget-http');NUGET_SCRATCH=(Join-Path $script:LogRoot 'nuget-scratch')
    }
    $git=(Get-Command git.exe).Source
    foreach($pair in @(@('repo',$script:RepoRoot),@('source',$CSharpRepo))){
        $head=InvokePrivate $git @('-C',$pair[1],'rev-parse','HEAD') ($pair[0]+'-head')
        $clean=InvokePrivate $git @('-C',$pair[1],'status','--porcelain=v1','--untracked-files=all') ($pair[0]+'-clean')
        if($clean.Output.Trim()){Fail 'dirty-checkout'}
        if($pair[0] -eq 'source' -and $head.Output.Trim() -cne $pin){Fail 'source-pin'}
        if($pair[0] -eq 'repo'){$script:Summary['RepoCommit']=$head.Output.Trim()}
    }
    $version=InvokePrivate $script:Dotnet @('--version') 'dotnet-version'
    if($version.Output -notmatch '^10\.'){Fail 'dotnet-version'}
    PrepareOfflineNuget (Join-Path $CSharpRepo '100CN/构建支持/离线包')
    $null=[IO.Directory]::CreateDirectory((Join-Path $ToolRoot 'locks'))
    $script:Stage='source-lock'
    for($attempt=0;$attempt -lt 90;$attempt++){
        try{
            $sourceLock=[IO.File]::Open((Join-Path $ToolRoot 'locks/freshroot-c1-build.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
            break
        }catch [IO.IOException]{
            if($attempt -eq 89){Fail 'source-lock-busy'}
            Start-Sleep -Milliseconds 500
        }
    }
    $project=Join-Path $script:RepoRoot 'tools/csharp-skill-command-bytes-oracle/Oracle.csproj'
    $properties=@("-p:CSharpSourceRoot=$(Join-Path $CSharpRepo '100CN/02-开发源码/精灵的诗歌/src/FreshRoot')",'-p:UseArtifactsOutput=true',"-p:ArtifactsPath=$(Join-Path $script:LogRoot 'dotnet-artifacts')",'-p:NuGetAudit=false',"-p:RestoreConfigFile=$script:NugetConfig","-p:RestorePackagesPath=$($script:Environment.NUGET_PACKAGES)","-p:RestoreSources=$script:OfflineFeed",'-p:RestoreAdditionalProjectSources=','-p:RestoreFallbackFolders=')
    $null=InvokePrivate $script:Dotnet (@('restore',$project,'--disable-parallel','--configfile',$script:NugetConfig,'--packages',$script:Environment.NUGET_PACKAGES)+$properties) 'restore'
    $null=InvokePrivate $script:Dotnet (@('build',$project,'--no-restore','--nologo')+$properties) 'build'
    $output=Join-Path $script:LogRoot 'bytes.json'
    $actual=InvokePrivate $script:Dotnet (@('run','--project',$project,'--no-build','--no-restore')+$properties+@('--',$SourceFixture,$SourceFixtureSha256,$output)) 'source'
    RequirePass $actual.Output '^CSHARP_SKILL_COMMAND_BYTES_SOURCE_PASS cases=26 accepted=[0-9]+ original-getter=true no-mysql=true\r?$'
    $metadata=[IO.File]::ReadAllText($output)|ConvertFrom-Json
    if($metadata.SourceCommit -cne $pin -or $metadata.Checks.Count -ne 26){Fail 'source-metadata-contract'}
    $script:Summary['OutputSha256']=(Get-FileHash -LiteralPath $output -Algorithm SHA256).Hash.ToLowerInvariant()
    foreach($pair in @(@('repo',$script:RepoRoot),@('source',$CSharpRepo))){
        $clean=InvokePrivate $git @('-C',$pair[1],'status','--porcelain=v1','--untracked-files=all') ($pair[0]+'-after')
        if($clean.Output.Trim()){Fail 'checkout-changed'}
    }
    $script:Summary.Status='passed';$result=0
    Write-Host $actual.Output.Trim()
    Write-Host "LOCAL_SKILL_COMMAND_BYTES_PASS metadata-sha256=$($script:Summary.OutputSha256) source-only=true"
}catch{
    $category=if($_.Exception.Message -match '^LOCAL_PARITY_CATEGORY=([a-z0-9-]+)$'){$Matches[1]}else{'runner-exception'}
    $script:Summary.Status='failed';$script:Summary['Failure']=@{Category=$category;Stage=$script:Stage}
    if($script:LogRoot){[IO.File]::WriteAllText((Join-Path $script:LogRoot 'runner-error.log'),(Redact $_.Exception.ToString()))}
    Write-Host "LOCAL_SKILL_COMMAND_BYTES_FAIL category=$category stage=$script:Stage"
}finally{
    if($sourceLock){$sourceLock.Dispose()}
    if($script:LogRoot){[IO.File]::WriteAllText((Join-Path $script:LogRoot 'summary.json'),($script:Summary|ConvertTo-Json -Depth 8))}
}
exit $result
