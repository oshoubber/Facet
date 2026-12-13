#Requires -Version 7.0
param([switch]$Offline)
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    function Invoke-FacetCargo {
        & cargo @args
        if ($LASTEXITCODE -ne 0) {throw "cargo $args failed"}
    }
    if (!$Offline) {
        Invoke-FacetCargo fetch --locked --target x86_64-pc-windows-msvc
        Invoke-FacetCargo audit --deny unmaintained
    }
    Invoke-FacetCargo fmt --all '--' --check
    & "$PSScriptRoot/notices.ps1"
    Invoke-FacetCargo clippy --locked --offline --workspace --all-targets '--' -D warnings
    Invoke-FacetCargo test --locked --offline --workspace
    Invoke-FacetCargo build --locked --offline --release
    New-Item -ItemType Directory -Force -Path dist | Out-Null
    Copy-Item -LiteralPath target/release/Facet.exe -Destination dist/Facet.exe -Force
    Get-Item -LiteralPath dist/Facet.exe | Select-Object FullName,Length
    Get-FileHash -LiteralPath dist/Facet.exe -Algorithm SHA256 | Format-List Hash
} finally {
    Pop-Location
}
