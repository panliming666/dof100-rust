#requires -Version 7.0
[CmdletBinding()]
param(
    [string]$CSharpCheckout='D:/dnf/rust-parity-audit/csharp-fd72-20261229',
    [string]$ToolRoot='D:/dnf/rust-parity-audit/local-env',
    [string]$PublicNugetFeed,
    [string]$OutputCatalog,
    [string]$CargoTargetDirectory,
    [switch]$VerifyNative,
    [switch]$Execute
)
Set-StrictMode -Version Latest
$ErrorActionPreference='Stop'
$pin='fd72e69992bcdf9cf46257469944832420df8a28'
if(!$Execute){Write-Output "CLONE_VISUAL_SOURCE_PLAN components=getter+exchange+scene source=$pin mysql=false tcp=false";exit 0}
if(!$IsWindows){throw 'Windows PowerShell 7 required'}
$checkout=(Resolve-Path -LiteralPath $CSharpCheckout).Path
$tools=(Resolve-Path -LiteralPath $ToolRoot).Path
$root=Join-Path $checkout '100CN/02-开发源码/精灵的诗歌/src/FreshRoot'
if(!$PublicNugetFeed){$PublicNugetFeed=Join-Path $checkout '100CN/构建支持/离线包'}
$dotnet=(Get-Command dotnet.exe -ErrorAction Stop).Source
$work=Join-Path $tools ('private-clone-visual-source/'+[Guid]::NewGuid().ToString('N'))
$phase='preflight';$lock=$null;$previous=@{};$status='failed'
function PrivateDirectory([string]$Path){
    $null=[IO.Directory]::CreateDirectory($Path);$directory=[IO.DirectoryInfo]::new($Path)
    $acl=[IO.FileSystemAclExtensions]::GetAccessControl($directory,[Security.AccessControl.AccessControlSections]::Access)
    $inherit=[Security.AccessControl.InheritanceFlags]'ContainerInherit,ObjectInherit'
    $propagate=[Security.AccessControl.PropagationFlags]::None;$allow=[Security.AccessControl.AccessControlType]::Allow
    $acl.SetAccessRuleProtection($true,$false)
    foreach($rule in @($acl.GetAccessRules($true,$false,[Security.Principal.SecurityIdentifier]))){$acl.RemoveAccessRuleSpecific($rule)}
    foreach($sid in @([Security.Principal.WindowsIdentity]::GetCurrent().User,[Security.Principal.SecurityIdentifier]::new('S-1-5-18'))){$acl.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new($sid,'FullControl',$inherit,$propagate,$allow))}
    [IO.FileSystemAclExtensions]::SetAccessControl($directory,$acl)
}
PrivateDirectory $work
$log=Join-Path $work 'private.log';$metadata=Join-Path $work 'metadata.json'
function Run([string]$File,[string[]]$Arguments){
    $info=[Diagnostics.ProcessStartInfo]::new($File);$info.UseShellExecute=$false;$info.CreateNoWindow=$true
    $info.RedirectStandardOutput=$true;$info.RedirectStandardError=$true
    foreach($argument in $Arguments){$info.ArgumentList.Add($argument)}
    $process=[Diagnostics.Process]::new();$process.StartInfo=$info
    try{
        if(!$process.Start()){throw 'owned child start failed'}
        $stdout=$process.StandardOutput.ReadToEndAsync();$stderr=$process.StandardError.ReadToEndAsync()
        if(!$process.WaitForExit(300000)){try{$process.Kill($true)}catch{};$process.WaitForExit();throw 'owned child timeout'}
        $text=$stdout.GetAwaiter().GetResult()+$stderr.GetAwaiter().GetResult()
        [IO.File]::AppendAllText($log,$text,[Text.UTF8Encoding]::new($false))
        if($process.ExitCode -ne 0){throw 'owned child failure'}
        return $text
    }finally{$process.Dispose()}
}
function Pin{
    if((Run 'git.exe' @('-C',$checkout,'rev-parse','HEAD')).Trim() -cne $pin){throw 'source pin mismatch'}
    if((Run 'git.exe' @('-C',$checkout,'status','--porcelain=v1','--untracked-files=normal')).Trim().Length){throw 'source checkout dirty'}
}
try{
    Pin
    if((Run $dotnet @('--version')).Trim() -notmatch '^10\.0\.[0-9]+$'){throw 'dotnet version'}
    $feed=Join-Path $work 'public-feed';PrivateDirectory $feed
    $packages=@(
        @('npgsql.9.0.3.nupkg','nOuOWgxLAM+FR5cjROLgOaxY9P/FifQTYY8/yEc/CSd+Bppg1hAjVR959uZCjXRjAz2tM0uy6D8oFXdJqUxW+A=='),
        @('mysqlconnector.3.0.0.nupkg','FGVX3nevLZo2gfTRVwKBmldhDam9OewwBP0Y8sXKHSquKcE7BDHfs8CRVkcWrW+rxAE8b1l/t3dYcm4cfIMYRg=='),
        @('microsoft.extensions.logging.abstractions.10.0.15.nupkg','BxDcU6n0HWlprUFwWrpkNocsSmojQT9hb+mwDqKdk3CtwTuynGPM0zmRLoWXrE7Z/6QYK5TAVcGLPRp/qukYBg=='),
        @('microsoft.extensions.dependencyinjection.abstractions.10.0.15.nupkg','/BgAnpJqGZShUhmN819eO638XinCiSfAhd6msE/Wa3Hp18bj+9YpV7PQiZRXtUYlEWy+fuR8dKCGDxuTtmG1Tw==')
    )
    foreach($package in $packages){
        $file=Join-Path $PublicNugetFeed $package[0];$hash=[Security.Cryptography.SHA512]::Create();$inputFile=[IO.File]::OpenRead($file)
        try{$actual=[Convert]::ToBase64String($hash.ComputeHash($inputFile))}finally{$inputFile.Dispose();$hash.Dispose()}
        if($actual -cne $package[1]){throw 'public package integrity'}
        [IO.File]::Copy($file,(Join-Path $feed $package[0]),$false)
    }
    $config=Join-Path $work 'NuGet.Config';$escaped=[Security.SecurityElement]::Escape($feed)
    [IO.File]::WriteAllText($config,"<configuration><packageSources><clear/><add key=`"public-offline`" value=`"$escaped`"/></packageSources><fallbackPackageFolders><clear/></fallbackPackageFolders></configuration>",[Text.UTF8Encoding]::new($false))
    $environment=@{SOURCE_COMMIT=$pin;DOTNET_CLI_HOME=(Join-Path $work 'dotnet-home');DOTNET_CLI_TELEMETRY_OPTOUT='1';DOTNET_NOLOGO='1';DOTNET_SKIP_FIRST_TIME_EXPERIENCE='1';NUGET_PACKAGES=(Join-Path $work 'nuget-packages');NUGET_PLUGIN_PATHS='';NUGET_FALLBACK_PACKAGES='';NUGET_HTTP_CACHE_PATH=(Join-Path $work 'nuget-http');NUGET_SCRATCH=(Join-Path $work 'nuget-scratch')}
    foreach($key in $environment.Keys){$previous[$key]=[Environment]::GetEnvironmentVariable($key,'Process');[Environment]::SetEnvironmentVariable($key,$environment[$key],'Process')}
    $project=Join-Path $PSScriptRoot 'Oracle.csproj'
    $properties=@("-p:CSharpSourceRoot=$root",'-p:UseArtifactsOutput=true',"-p:ArtifactsPath=$(Join-Path $work 'dotnet-artifacts')",'-p:NuGetAudit=false',"-p:RestoreSources=$feed","-p:RestoreConfigFile=$config","-p:RestorePackagesPath=$($environment.NUGET_PACKAGES)",'-p:RestoreAdditionalProjectSources=','-p:RestoreFallbackFolders=')
    $phase='source-lock';$null=[IO.Directory]::CreateDirectory((Join-Path $tools 'locks'))
    $waiting=[Diagnostics.Stopwatch]::StartNew()
    while(!$lock){
        try{$lock=[IO.File]::Open((Join-Path $tools 'locks/freshroot-c1-build.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)}
        catch [IO.IOException]{if($waiting.Elapsed.TotalSeconds -ge 120){throw 'bounded source lock wait exceeded'};Start-Sleep -Milliseconds 250}
    }
    $phase='restore';$null=Run $dotnet (@('restore',$project,'--configfile',$config,'--packages',$environment.NUGET_PACKAGES,'--disable-parallel')+$properties)
    $phase='build';$null=Run $dotnet (@('build',$project,'--no-restore','--nologo')+$properties)
    $phase='metadata';$text=Run $dotnet (@('run','--project',$project,'--no-build','--no-restore')+$properties+@('--','--source',$metadata))
    Pin
    if($text -notmatch '(?m)^CSHARP_CLONE_VISUAL_FD72_PASS getters=[0-9]+ exchanges=[0-9]+ scenes=12 mysql=false tcp=false\r?$'){throw 'source marker'}
    $data=Get-Content -LiteralPath $metadata -Raw|ConvertFrom-Json
    if($data.SourceCommit -cne $pin -or $data.Catalog.Clones.Count -eq 0 -or $data.Catalog.WornRanges.Count -eq 0 -or $data.Scenes.Count -ne 12){throw 'source component shape'}
    $digest=(Get-FileHash -LiteralPath $metadata -Algorithm SHA256).Hash.ToLowerInvariant()
    if($OutputCatalog){[IO.File]::WriteAllText([IO.Path]::GetFullPath($OutputCatalog),($data.Catalog|ConvertTo-Json -Depth 10 -Compress),[Text.UTF8Encoding]::new($false))}
    Write-Output "CLONE_VISUAL_SOURCE_PASS getters=$($data.Getters.Count) exchanges=$($data.Exchanges.Count) scenes=$($data.Scenes.Count) source=$pin sha256=$digest mysql=false tcp=false"
    $lock.Dispose();$lock=$null
    if($VerifyNative){
        $repo=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
        if(!$CargoTargetDirectory){$CargoTargetDirectory=Join-Path $tools 'target-clone-visual'}
        $rust=Join-Path $tools 'rustup/toolchains/1.88.0-x86_64-pc-windows-msvc/bin'
        $nativeEnvironment=@{CARGO_HOME=(Join-Path $tools 'cargo');CARGO_TARGET_DIR=$CargoTargetDirectory;CARGO_INCREMENTAL='0';CARGO_BUILD_TARGET='x86_64-pc-windows-msvc';CSHARP_CLONE_VISUAL_SOURCE_JSON=$metadata;PATH=($rust+';'+$env:PATH)}
        foreach($key in $nativeEnvironment.Keys){$previous[$key]=[Environment]::GetEnvironmentVariable($key,'Process');[Environment]::SetEnvironmentVariable($key,$nativeEnvironment[$key],'Process')}
        $cargo=Join-Path $rust 'cargo.exe';$rustfmt=Join-Path $rust 'rustfmt.exe'
        $phase='native-version';if((Run (Join-Path $rust 'rustc.exe') @('--version')).Trim() -notmatch '^rustc 1\.88\.0 '){throw 'rust version'}
        $phase='native-format';$null=Run $rustfmt @('--edition','2024','--check',(Join-Path $repo 'apps/native-host/src/clone_visual.rs'),(Join-Path $repo 'apps/native-host/tests/clone_visual.rs'))
        $manifest=Join-Path $repo 'apps/native-host/Cargo.toml'
        $phase='native-component';$component=Run $cargo @('test','--offline','--manifest-path',$manifest,'--test','clone_visual','actual_fd72_clone_visual_component_matches_source','--','--ignored','--exact','--nocapture')
        if($component -notmatch '(?m)^NATIVE_CLONE_VISUAL_FD72_COMPONENT_PASS getters=188 exchanges=418 scenes=12 direct=128 chain=128 mysql=false tcp=false\r?$'){throw 'native component marker'}
        $phase='native-dyed-summary';$dyed=Run $cargo @('test','--offline','--manifest-path',$manifest,'--lib','clone_visual::tests::actual_fd72_clone_visual_dyed_summary_matches_source','--','--ignored','--exact','--nocapture')
        if($dyed -notmatch '(?m)^NATIVE_CLONE_VISUAL_FD72_DYED_SUMMARY_PASS scenes=12 expanded=2 mysql=false tcp=false\r?$'){throw 'native dyed summary marker'}
        $phase='native-clippy';$null=Run $cargo @('clippy','--offline','--manifest-path',$manifest,'--lib','--test','clone_visual','--','-D','warnings')
        Write-Output 'CLONE_VISUAL_NATIVE_PASS getters=188 exchanges=418 scenes=12 dyed=2 strictClippy=true mysql=false tcp=false'
    }
    $status='passed'
}catch{
    Write-Output "CLONE_VISUAL_SOURCE_FAIL phase=$phase"
    [IO.File]::AppendAllText($log,$_.Exception.ToString(),[Text.UTF8Encoding]::new($false));exit 1
}finally{
    if($lock){$lock.Dispose()}
    foreach($key in $previous.Keys){[Environment]::SetEnvironmentVariable($key,$previous[$key],'Process')}
    [IO.File]::WriteAllText((Join-Path $work 'summary.json'),(@{Status=$status;SourceCommit=$pin;Mysql=$false;Tcp=$false;Metadata=$metadata;NativeRequested=[bool]$VerifyNative}|ConvertTo-Json),[Text.UTF8Encoding]::new($false))
}
