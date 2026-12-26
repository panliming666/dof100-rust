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
foreach($name in @('TownUserInfo637','TownUserInfo549','DungeonOp2_549','ItemHead13','Town1437','Town537_0','Town537_1','Town537_2','Town537_3','Town1617','Town86','Town251','TownParty105','TownOp120Noti','Town172','Town174','Town528','SelectOp1_28','Select376','Select440','Select402','Select397','Select1372','Select344_0','Select344_1','Select344_2','Select344_3','Select344_4','Select1585','Select362','ItemUpdate14A','ItemUpdate14B','ExitOp1734')){
    $pattern='(?s)public\s+static\s+readonly\s+byte\[\]\s+'+[regex]::Escape($name)+'\s*=\s*new\s+byte\[(?<size>\d+)\]\s*\{(?<bytes>[^}]*)\};'
    $match=[regex]::Match($source,$pattern)
    if($match.Success){
        $content=[regex]::Replace($match.Groups['bytes'].Value,'//[^\r\n]*','')
        [byte[]]$bytes=@($content.Split(',',[System.StringSplitOptions]::RemoveEmptyEntries)|ForEach-Object{[byte]::Parse($_.Trim(),[System.Globalization.CultureInfo]::InvariantCulture)})
        if($bytes.Length -ne [int]$match.Groups['size'].Value){throw "Template length mismatch: $name"}
    }else{
        $hex=[regex]::Match($source,'public\s+static\s+readonly\s+byte\[\]\s+'+[regex]::Escape($name)+'\s*=\s*Convert\.FromHexString\("(?<hex>[0-9A-Fa-f]+)"\);')
        if($hex.Success){
            [byte[]]$bytes=[System.Convert]::FromHexString($hex.Groups['hex'].Value)
        }else{
            $zero=[regex]::Match($source,'public\s+static\s+readonly\s+byte\[\]\s+'+[regex]::Escape($name)+'\s*=\s*new\s+byte\[(?<size>\d+)\];')
            if(!$zero.Success){throw "Literal template missing: $name"}
            [byte[]]$bytes=[byte[]]::new([int]$zero.Groups['size'].Value)
        }
    }
    $path=Join-Path $OutputDirectory ($name+'.bin')
    [System.IO.File]::WriteAllBytes($path,$bytes)
    $assets+=@{name=$name;size=$bytes.Length;sha256=[System.Convert]::ToHexString([System.Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()}
}
$repairRelative='100CN/02-开发源码/精灵的诗歌/src/FreshRoot/equipment-repair.json'
$repairBytes=[System.IO.File]::ReadAllBytes((Join-Path $CSharpRepository $repairRelative))
$repair=[System.Text.Json.JsonDocument]::Parse([string][System.Text.Encoding]::UTF8.GetString($repairBytes),[System.Text.Json.JsonDocumentOptions]::new())
$rules=[System.Collections.Generic.SortedDictionary[uint32,uint16]]::new()
foreach($entry in $repair.RootElement.EnumerateObject()){
    $id=[uint32]::Parse($entry.Name,[System.Globalization.CultureInfo]::InvariantCulture)
    $maximum=$entry.Value[2].GetInt32()
    if($maximum -lt 0 -or $maximum -gt [uint16]::MaxValue){throw 'Durability out of range'}
    $rules.Add($id,[uint16]$maximum)
}
$buffer=[System.IO.MemoryStream]::new()
$writer=[System.IO.BinaryWriter]::new($buffer)
$writer.Write([byte[]](78,68,82,49));$writer.Write([uint32]1);$writer.Write([uint32]$rules.Count)
foreach($entry in $rules.GetEnumerator()){$writer.Write([uint32]$entry.Key);$writer.Write([uint16]$entry.Value)}
$writer.Flush();[byte[]]$durability=$buffer.ToArray();$writer.Dispose();$repair.Dispose()
[System.IO.File]::WriteAllBytes((Join-Path $OutputDirectory 'DurabilityCatalog.bin'),$durability)
$catalog=@{name='DurabilityCatalog';size=$durability.Length;rows=$rules.Count;sha256=[System.Convert]::ToHexString([System.Security.Cryptography.SHA256]::HashData($durability)).ToLowerInvariant();source=$repairRelative;source_sha256=[System.Convert]::ToHexString([System.Security.Cryptography.SHA256]::HashData($repairBytes)).ToLowerInvariant()}
$skillRelative='100CN/02-开发源码/精灵的诗歌/src/FreshRoot/all-job-skills.json'
$skillBytes=[System.IO.File]::ReadAllBytes((Join-Path $CSharpRepository $skillRelative))
$skillData=[System.Text.Json.JsonDocument]::Parse([string][System.Text.Encoding]::UTF8.GetString($skillBytes),[System.Text.Json.JsonDocumentOptions]::new())
$tpRows=[ordered]@{}
foreach($job in $skillData.RootElement.EnumerateObject()){
    $costs=[ordered]@{}
    foreach($skill in $job.Value.EnumerateObject()){
        $tp=$skill.Value.GetProperty('Tp')
        if($tp.GetArrayLength() -gt 0){$costs[$skill.Name]=@($tp.EnumerateArray()|ForEach-Object{$_.GetInt32()})}
    }
    $tpRows[$job.Name]=$costs
}
$tpPath=Join-Path $OutputDirectory 'tp-costs.json'
$tpEnvelope=[ordered]@{Schema=1;Source='panliming666/dof100';Branch='dev';Commit=$actual;Rows=$tpRows}
[System.IO.File]::WriteAllText($tpPath,($tpEnvelope|ConvertTo-Json -Depth 8 -Compress),[System.Text.UTF8Encoding]::new($false))
$skillData.Dispose()
$tpCatalog=@{file='tp-costs.json';source=$skillRelative;source_sha256=[System.Convert]::ToHexString([System.Security.Cryptography.SHA256]::HashData($skillBytes)).ToLowerInvariant();sha256=(Get-FileHash -LiteralPath $tpPath -Algorithm SHA256).Hash.ToLowerInvariant();commit=$actual}
$challengeRelative='100CN/02-开发源码/精灵的诗歌/src/FreshRoot/AdventureChallenges.Pvf.cs'
$challengeSource=[System.IO.File]::ReadAllText((Join-Path $CSharpRepository $challengeRelative))
$challengePattern='new\((?<Id>\d+),\s*(?<Category>\d+),\s*"(?<Kind>[^"]*)",\s*(?<Goal>-?\d+),\s*(?<Main>-?\d+),\s*(?<Sub>-?\d+),\s*\[(?<Conditions>[\d,\s-]*)\],\s*\[(?<Requires>[\d,\s-]*)\],\s*(?<Item>-?\d+),\s*(?<Quantity>-?\d+),\s*(?<Emotion>-?\d+)\)'
$challengeRules=@([regex]::Matches($challengeSource,$challengePattern)|ForEach-Object{
    $row=[ordered]@{}
    foreach($field in @('Id','Category','Goal','Main','Sub','Item','Quantity','Emotion')){$row[$field]=[int]::Parse($_.Groups[$field].Value,[System.Globalization.CultureInfo]::InvariantCulture)}
    $row['Kind']=$_.Groups['Kind'].Value
    foreach($field in @('Conditions','Requires')){$row[$field]=@($_.Groups[$field].Value.Split(',',[System.StringSplitOptions]::RemoveEmptyEntries)|ForEach-Object{[int]::Parse($_.Trim(),[System.Globalization.CultureInfo]::InvariantCulture)})}
    $row
})
if($challengeRules.Count -ne 178){throw 'Expected the complete pinned challenge rules'}
$challengePath=Join-Path $OutputDirectory 'challenge-rules.json'
$challengeEnvelope=[ordered]@{Schema=1;Source='panliming666/dof100';Branch='dev';Commit=$actual;Rules=$challengeRules}
[System.IO.File]::WriteAllText($challengePath,($challengeEnvelope|ConvertTo-Json -Depth 8 -Compress),[System.Text.UTF8Encoding]::new($false))
$challengeCatalog=@{file='challenge-rules.json';source=$challengeRelative;sha256=(Get-FileHash -LiteralPath $challengePath -Algorithm SHA256).Hash.ToLowerInvariant();commit=$actual}
$manifest=@{repository='panliming666/dof100';branch='dev';commit=$actual;source=$relative;purpose='Original C# literal templates and complete numeric durability metadata. Dynamic role fields come from committed native records.';assets=$assets;catalog=$catalog}
$manifest['tp_catalog']=$tpCatalog
$manifest['challenge_catalog']=$challengeCatalog
$oldManifest=Join-Path $OutputDirectory 'manifest.json'
if(Test-Path -LiteralPath $oldManifest){
    $previous=Get-Content -LiteralPath $oldManifest -Raw|ConvertFrom-Json -AsHashtable
    foreach($key in @('numeric_catalog','quest_catalog','quest_progress_catalog')){
        if($previous.ContainsKey($key)){$manifest[$key]=$previous[$key]}
    }
}
[System.IO.File]::WriteAllText((Join-Path $OutputDirectory 'manifest.json'),($manifest|ConvertTo-Json -Depth 5)+"`n",[System.Text.UTF8Encoding]::new($false))
Write-Output ('Exported original literal templates: '+$assets.Count)
