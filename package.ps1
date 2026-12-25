#Requires -Version 7.0
param([switch]$Offline, [string]$OutputDirectory = 'dist', [switch]$Store)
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
    $edition = @()
    if ($Store) { $edition = @('--no-default-features', '--target-dir', 'target/msix') }
    Invoke-FacetCargo clippy @edition --locked --offline --workspace --all-targets '--' -D warnings
    Invoke-FacetCargo test @edition --locked --offline --workspace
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
        $build = Invoke-FacetCargo build @edition --locked --offline --release --message-format=json-render-diagnostics |
            ConvertFrom-Json | Where-Object { $_.package_id -like '*#facet-viewer@*' }
    } finally {
        $env:CARGO_ENCODED_RUSTFLAGS = $originalFlags
    }
    $binary = ($build | Where-Object executable).executable
    if (!$binary -or (Split-Path $binary -Leaf) -cne 'Facet.exe') {throw "Facet binary missing from Cargo output"}
    $exe = [IO.File]::ReadAllBytes($binary)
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
    if ($Store) {
        & ./store/pack.ps1 -Binary $binary -ArtDirectory ($build | Where-Object out_dir).out_dir -OutputDirectory (Join-Path $OutputDirectory 'store')
        return
    }
    $output = Join-Path $OutputDirectory "Facet.exe"
    New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null
    Copy-Item -LiteralPath $binary -Destination $output -Force
    Get-Item -LiteralPath $output | Select-Object FullName,Length
    Get-FileHash -LiteralPath $output -Algorithm SHA256 | Format-List Hash
} finally {
    Pop-Location
}
