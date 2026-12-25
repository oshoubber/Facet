#Requires -Version 7.0
# Called by package.ps1 -Store only. Never install, sign or upload from here.
param(
    [Parameter(Mandatory)][string]$Binary,
    [Parameter(Mandatory)][string]$ArtDirectory,
    [Parameter(Mandatory)][string]$OutputDirectory
)
$ErrorActionPreference = 'Stop'
$sdk = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin" -Directory |
    Where-Object { $_.Name -match '^10\.0\.\d+\.\d+$' -and
        (Test-Path "$_\x64\MakeAppx.exe") -and (Test-Path "$_\x64\MakePri.exe") } |
    Sort-Object { [version]$_.Name } -Descending | Select-Object -First 1
if (!$sdk) { throw 'Install the Windows 10 or 11 SDK with MakeAppx and MakePri.' }
function Invoke-FacetSdk([string]$Tool) {
    & "$sdk\x64\$Tool.exe" @args
    if ($LASTEXITCODE) { throw "$Tool exited with code $LASTEXITCODE" }
}

# Store reserves the last component and rejects a leading zero.
$v = [version](Get-Item -LiteralPath $Binary).VersionInfo.ProductVersion
$version = [version]::new(($v.Major+1),$v.Minor,$v.Build,0)
$manifest = (Get-Content "$PSScriptRoot/AppxManifest.xml" -Raw).Replace('@VERSION@', "$version")
$work = Join-Path $PSScriptRoot "../target/msix/stage-$([guid]::NewGuid().ToString('N'))"
$stage = Join-Path $work 'package'
$assets = New-Item -ItemType Directory -Path "$stage/Assets" -Force
$out = New-Item -ItemType Directory -Path $OutputDirectory -Force
$filename = "Facet-$version-x64.msix"
$package = Join-Path $work $filename
Set-Content "$stage/AppxManifest.xml" $manifest -Encoding utf8NoBOM -NoNewline
Copy-Item -LiteralPath $Binary -Destination "$stage/Facet.exe"
Copy-Item -LiteralPath "$PSScriptRoot/../assets/notices.txt" -Destination "$stage/Notices.txt"
$icons = Get-ChildItem -LiteralPath $ArtDirectory -Filter '*.png' -File |
    Where-Object Name -Match '^(Square44x44Logo|Square150x150Logo|StoreLogo)\.(scale|targetsize)-'
if ($icons.Count -ne 24) { throw 'Incomplete MSIX icon set' }
$icons | Copy-Item -Destination $assets.FullName
Invoke-FacetSdk MakePri createconfig /cf "$work/pri.xml" /dq en-US /pv 10.0.0 /o
# Produce one self-contained package with all DPI variants.
[xml]$config = Get-Content "$work/pri.xml" -Raw
$config.SelectNodes('//packaging') | ForEach-Object { [void]$_.ParentNode.RemoveChild($_) }
$config.Save("$work/pri.xml")
Invoke-FacetSdk MakePri new /pr $stage /cf "$work/pri.xml" /mn "$stage/AppxManifest.xml" /of "$stage/resources.pri" /o
Invoke-FacetSdk MakeAppx pack /d $stage /p $package /o
Invoke-FacetSdk MakeAppx unpack /p $package /d "$work/check" /o
foreach ($file in Get-ChildItem -LiteralPath $stage -File -Recurse) {
    $relative = [IO.Path]::GetRelativePath($stage, $file.FullName)
    if ((Get-FileHash -LiteralPath $file.FullName).Hash -ne
        (Get-FileHash -LiteralPath "$work/check/$relative").Hash) { throw "Readback failed for $relative" }
}
$image = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes("$work/check/Facet.exe"))
if (!$image.Contains('Microsoft Store edition') -or $image -match 'winhttp\.dll|--install-update|FacetViewer\\Capabilities|api\.github\.com') {
    throw 'Unexpected portable updater or registration code in Store binary'
}
Copy-Item -LiteralPath $package -Destination $out.FullName -Force
Copy-Item -LiteralPath "$assets/Square150x150Logo.scale-200.png" -Destination "$out/Facet-300.png" -Force
$hash = (Get-FileHash -LiteralPath "$out/$filename").Hash
"$hash  $filename" | Set-Content -LiteralPath "$out/$filename.sha256" -Encoding ascii
"Verified $out/$filename ($hash)"
