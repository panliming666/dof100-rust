# CN100 draws the localized captions from ImagePacks2, independently of Script.pvf.
[CmdletBinding(SupportsShouldProcess)]
param(
    [Parameter(Mandatory)][string]$Client,
    [ValidateSet("Check", "Disable", "Restore")][string]$Action = "Check"
)
$ErrorActionPreference = "Stop"
$clientRoot = (Resolve-Path -LiteralPath $Client).ProviderPath
$packs = Join-Path $clientRoot 'ImagePacks2'
$native = Join-Path $packs 'sprite_worldmap_selectdungeonslot.NPK'
if (!(Test-Path -LiteralPath $native -PathType Leaf)) { throw "Native nameplate pack missing: $native" }
$backup = Join-Path $clientRoot 'MapCardBackup'
$name = '%副本选择图片反和谐.NPK'
$active = Join-Path $packs $name
$saved = Join-Path $backup $name
$expected = '0D9F5C37E5C01C04CE971C6F2D7A7D63C551523C071F813309ADF79789A0C923'
if ($Action -eq 'Check') {
    if (Test-Path -LiteralPath $active) { throw "Nameplate override present: $active" }
    Write-Output "Native pack present, known override inactive."
    return
}
if (Get-Process -Name DNF -ErrorAction SilentlyContinue) { throw "Exit the game before changing the shared client." }
$source = $active
$target = $saved
if ($Action -eq 'Restore') { $source = $saved; $target = $active }
foreach ($path in @($packs, $backup, $source)) {
    if ((Test-Path -LiteralPath $path) -and ((Get-Item -LiteralPath $path).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Unexpected link: $path"
    }
}
if ((Test-Path -LiteralPath $target) -or (Get-FileHash -Algorithm SHA256 -LiteralPath $source).Hash -ne $expected) {
    throw "Destination exists or override differs from the tested package."
}
if ($PSCmdlet.ShouldProcess($source, "Move to $target")) {
    if ($Action -eq 'Disable' -and !(Test-Path -LiteralPath $backup)) {
        New-Item -ItemType Directory -Path $backup | Out-Null
    }
    Move-Item -LiteralPath $source -Destination $target
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath $target).Hash -ne $expected) { throw "Check moved file: $target" }
    Write-Output $target
}
