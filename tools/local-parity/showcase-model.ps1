#requires -Version 7.0
[CmdletBinding()]
param(
    [string]$RepoRoot=(Join-Path $PSScriptRoot '../..'),
    [string]$ToolRoot='D:/dnf/rust-parity-audit/local-env',
    [string]$CSharpRepo='D:/dnf/rust-parity-audit/csharp-fd72-20261229',
    [string]$DotnetExe='C:/Program Files/dotnet/dotnet.exe',
    [string]$CargoTargetDir,
    [switch]$Execute,
    [switch]$Plan
)
Set-StrictMode -Version Latest
$ErrorActionPreference='Stop'
$pin='fd72e69992bcdf9cf46257469944832420df8a28'
$script:Secrets=[Collections.Generic.List[string]]::new()
$script:Environment=@{}; $script:LogRoot=$null; $script:Stage='preflight'
$script:Summary=[ordered]@{Suite='avatar-showcase-model-source';SourceCommit=$pin;Status='not-run'}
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
        Write-Host "LOCAL_SHOWCASE_MODEL_PLAN source=$pin cases=35 observations=96 no-asset-operations=true no-mysql=true"
        Write-Host 'LOCAL_SHOWCASE_MODEL_PLAN no-processes-started no-credentials-read'
        exit 0
    }
    if(-not $IsWindows){Fail 'windows-required'}
    $script:RepoRoot=FullPath $RepoRoot; $ToolRoot=FullPath $ToolRoot; $CSharpRepo=FullPath $CSharpRepo
    $script:Dotnet=FullPath $DotnetExe
    PrivateDirectory (Join-Path $ToolRoot 'private-showcase-model')
    $script:LogRoot=Join-Path $ToolRoot ('private-showcase-model/'+[DateTime]::UtcNow.ToString('yyyyMMddHHmmssfff')+'-'+(RandomHex 4))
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
    $script:Environment.SOURCE_COMMIT=$pin
    $script:Environment.RUST_COMMIT=$script:Summary.RepoCommit
    $bin=Join-Path $ToolRoot 'rustup/toolchains/1.88.0-x86_64-pc-windows-msvc/bin'
    $script:Cargo=Join-Path $bin 'cargo.exe'
    $script:Rustfmt=Join-Path $bin 'rustfmt.exe'
    if(-not $CargoTargetDir){$CargoTargetDir=Join-Path $ToolRoot 'target-avatar-gauge'}
    $rustEnvironment=@{
        CARGO_HOME=(Join-Path $ToolRoot 'cargo');RUSTUP_HOME=(Join-Path $ToolRoot 'rustup')
        RUSTUP_TOOLCHAIN='1.88.0-x86_64-pc-windows-msvc';CARGO_BUILD_TARGET='x86_64-pc-windows-msvc'
        CARGO_TARGET_DIR=(FullPath $CargoTargetDir);RUSTC=(Join-Path $bin 'rustc.exe');RUSTDOC=(Join-Path $bin 'rustdoc.exe')
        PATH=($bin+';'+$env:PATH);CARGO_BUILD_JOBS='2';CARGO_INCREMENTAL='0';CARGO_PROFILE_DEV_DEBUG='0';CARGO_PROFILE_TEST_DEBUG='0'
    }
    foreach($entry in $rustEnvironment.GetEnumerator()){$script:Environment[$entry.Key]=$entry.Value}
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
    $project=Join-Path $script:RepoRoot 'tools/csharp-avatar-showcase-oracle/Oracle.csproj'
    $properties=@("-p:CSharpSourceRoot=$(Join-Path $CSharpRepo '100CN/02-开发源码/精灵的诗歌/src/FreshRoot')",'-p:UseArtifactsOutput=true',"-p:ArtifactsPath=$(Join-Path $script:LogRoot 'dotnet-artifacts')",'-p:NuGetAudit=false',"-p:RestoreConfigFile=$script:NugetConfig","-p:RestorePackagesPath=$($script:Environment.NUGET_PACKAGES)","-p:RestoreSources=$script:OfflineFeed",'-p:RestoreAdditionalProjectSources=','-p:RestoreFallbackFolders=')
    $null=InvokePrivate $script:Dotnet (@('restore',$project,'--disable-parallel','--configfile',$script:NugetConfig,'--packages',$script:Environment.NUGET_PACKAGES)+$properties) 'restore'
    $null=InvokePrivate $script:Dotnet (@('build',$project,'--no-restore','--nologo')+$properties) 'build'
    $output=Join-Path $script:LogRoot 'source.json'
    $actual=InvokePrivate $script:Dotnet (@('run','--project',$project,'--no-build','--no-restore')+$properties+@('--',$output)) 'source'
    RequirePass $actual.Output '^CSHARP_FD72_SHOWCASE_MODEL_PASS cases=35 no-mysql=true no-asset-operations=true\r?$'
    RequirePass $actual.Output '^CSHARP_FD72_SHOWCASE_OBSERVATION_PASS cases=96 jobs=16 pandas=42 no-mysql=true\r?$'
    $sourceLock.Dispose();$sourceLock=$null
    $metadata=[IO.File]::ReadAllText($output)|ConvertFrom-Json
    if($metadata.SourceCommit -cne $pin -or $metadata.Cases.Count -ne 35){Fail 'source-metadata-contract'}
    $script:Summary['OutputSha256']=(Get-FileHash -LiteralPath $output -Algorithm SHA256).Hash.ToLowerInvariant()
    $script:Environment.CSHARP_SHOWCASE_MODEL_JSON=$output
    $null=InvokePrivate $script:Rustfmt @('--edition','2024','--config','skip_children=true','--check','apps/native-host/src/avatar_showcase.rs','apps/native-host/src/skill_switch_projection.rs','apps/native-host/src/lib.rs','apps/native-host/tests/avatar_showcase_model.rs') 'format'
    $null=InvokePrivate $script:Cargo @('clippy','--manifest-path','apps/native-host/Cargo.toml','--locked','--offline','--lib','--test','avatar_showcase_model','--','-D','warnings') 'clippy'
    $native=InvokePrivate $script:Cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--test','avatar_showcase_model','--locked','--offline','actual_csharp_fd72_showcase_read_project_and_metadata_plan','--','--ignored','--exact','--nocapture') 'native'
    RequirePass $native.Output '^test result: ok\. 1 passed; 0 failed;'
    RequirePass $native.Output '^NATIVE_FD72_SHOWCASE_MODEL_PASS cases=35 no-mysql=true no-asset-operations=true\r?$'
    Write-Host 'NATIVE_FD72_SHOWCASE_MODEL_PASS cases=35 no-mysql=true no-asset-operations=true'
    $observation=InvokePrivate $script:Cargo @('test','--manifest-path','apps/native-host/Cargo.toml','--test','avatar_showcase_model','--locked','--offline','actual_csharp_fd72_showcase_owned_observation_reader','--','--ignored','--exact','--nocapture') 'native-observation'
    RequirePass $observation.Output '^test result: ok\. 1 passed; 0 failed;'
    RequirePass $observation.Output '^NATIVE_FD72_SHOWCASE_OBSERVATION_PASS cases=96 jobs=16 pandas=42 no-mysql=true\r?$'
    Write-Host 'NATIVE_FD72_SHOWCASE_OBSERVATION_PASS cases=96 jobs=16 pandas=42 no-mysql=true'
    foreach($pair in @(@('repo',$script:RepoRoot),@('source',$CSharpRepo))){
        $clean=InvokePrivate $git @('-C',$pair[1],'status','--porcelain=v1','--untracked-files=all') ($pair[0]+'-after')
        if($clean.Output.Trim()){Fail 'checkout-changed'}
    }
    $script:Summary.Status='passed';$result=0
    Write-Host $actual.Output.Trim()
    Write-Host "LOCAL_SHOWCASE_MODEL_PASS metadata-sha256=$($script:Summary.OutputSha256) source-native=true"
}catch{
    $category=if($_.Exception.Message -match '^LOCAL_PARITY_CATEGORY=([a-z0-9-]+)$'){$Matches[1]}else{'runner-exception'}
    $script:Summary.Status='failed';$script:Summary['Failure']=@{Category=$category;Stage=$script:Stage}
    if($script:LogRoot){[IO.File]::WriteAllText((Join-Path $script:LogRoot 'runner-error.log'),(Redact $_.Exception.ToString()))}
    Write-Host "LOCAL_SHOWCASE_MODEL_FAIL category=$category stage=$script:Stage"
}finally{
    if($sourceLock){$sourceLock.Dispose()}
    if($script:LogRoot){[IO.File]::WriteAllText((Join-Path $script:LogRoot 'summary.json'),($script:Summary|ConvertTo-Json -Depth 8))}
}
exit $result
