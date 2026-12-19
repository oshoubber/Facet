#Requires -Version 7.0
param([switch]$Offline, [string]$OutputDirectory = 'dist')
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
    # Rust panic locations can reveal names of home and checkout directories.
    # Pass each compiler argument separately so spaces in either path are safe.
    $originalFlags = $env:CARGO_ENCODED_RUSTFLAGS
    $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
    $roots = @($HOME, $cargoHome, $PSScriptRoot)
    try {
        $flags = @('-C', 'target-feature=+crt-static',
            "--remap-path-prefix=$HOME=/home",
            "--remap-path-prefix=$cargoHome=/cargo",
            "--remap-path-prefix=$PSScriptRoot=/facet")
        $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
        Invoke-FacetCargo build --locked --offline --release
    } finally {
        $env:CARGO_ENCODED_RUSTFLAGS = $originalFlags
    }
    $exe = [IO.File]::ReadAllBytes((Resolve-Path 'target/release/Facet.exe').Path)
    foreach ($encoding in [Text.Encoding]::ASCII, [Text.Encoding]::UTF8, [Text.Encoding]::Unicode) {
        $text = $encoding.GetString($exe)
        foreach ($root in $roots) {
            foreach ($prefix in $root, $root.Replace('\', '/')) {
                if ($text.Contains($prefix, [StringComparison]::OrdinalIgnoreCase)) {
                    throw 'Release binary contains a local build path.'
                }
            }
        }
    }
    $output = Join-Path $OutputDirectory "Facet.exe"
    New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null
    Copy-Item -LiteralPath target/release/Facet.exe -Destination $output -Force
    Get-Item -LiteralPath $output | Select-Object FullName,Length
    Get-FileHash -LiteralPath $output -Algorithm SHA256 | Format-List Hash
} finally {
    Pop-Location
}
