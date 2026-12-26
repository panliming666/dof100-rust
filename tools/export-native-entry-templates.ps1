param(
    [Parameter(Mandatory=$true)][string]$CSharpRepository,
    [Parameter(Mandatory=$true)][string]$OutputDirectory
)
$ErrorActionPreference='Stop'
$expected='68d38fbd5e2a26e6cbef6a500325a27299ddac1f'
$actual=(& git -C $CSharpRepository rev-parse HEAD).Trim()
if($LASTEXITCODE -ne 0 -or $actual -ne $expected){throw 'Expected pinned C# dev source'}
$relative='100CN/02-开发源码/精灵的诗歌/src/FreshRoot/S100LogBytes.cs'
$source=[System.IO.File]::ReadAllText((Join-Path $CSharpRepository $relative))
[System.IO.Directory]::CreateDirectory($OutputDirectory)|Out-Null
$assets=@()
foreach($name in @('TownUserInfo637','TownUserInfo549','DungeonOp2_549')){
    $pattern='(?s)public\s+static\s+readonly\s+byte\[\]\s+'+[regex]::Escape($name)+'\s*=\s*new\s+byte\[(?<size>\d+)\]\s*\{(?<bytes>[^}]*)\};'
    $match=[regex]::Match($source,$pattern)
    if($match.Success){
        $content=[regex]::Replace($match.Groups['bytes'].Value,'//[^\r\n]*','')
        [byte[]]$bytes=@($content.Split(',',[System.StringSplitOptions]::RemoveEmptyEntries)|ForEach-Object{[byte]::Parse($_.Trim(),[System.Globalization.CultureInfo]::InvariantCulture)})
        if($bytes.Length -ne [int]$match.Groups['size'].Value){throw "Template length mismatch: $name"}
    }else{
        $hex=[regex]::Match($source,'public\s+static\s+readonly\s+byte\[\]\s+'+[regex]::Escape($name)+'\s*=\s*Convert\.FromHexString\("(?<hex>[0-9A-Fa-f]+)"\);')
        if(!$hex.Success){throw "Literal template missing: $name"}
        [byte[]]$bytes=[System.Convert]::FromHexString($hex.Groups['hex'].Value)
    }
    $path=Join-Path $OutputDirectory ($name+'.bin')
    [System.IO.File]::WriteAllBytes($path,$bytes)
    $assets+=@{name=$name;size=$bytes.Length;sha256=[System.Convert]::ToHexString([System.Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()}
}
$manifest=@{repository='panliming666/dof100';branch='dev';commit=$actual;source=$relative;purpose='Original C# literal actor templates. Dynamic role fields must be rendered from committed native records.';assets=$assets}
[System.IO.File]::WriteAllText((Join-Path $OutputDirectory 'manifest.json'),($manifest|ConvertTo-Json -Depth 5)+"`n",[System.Text.UTF8Encoding]::new($false))
Write-Output ('Exported literal actor templates: '+$assets.Count)
