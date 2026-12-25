#Requires -Version 7.0
# Exercise the binary actually shipped inside the local package, without installing it.
param([Parameter(Mandatory)][string]$Package)
. "$PSScriptRoot/../qa/window.ps1"
$Package = (Resolve-Path -LiteralPath $Package).Path
$digest = (Get-FileHash -LiteralPath $Package).Hash
if ((Get-Content "$Package.sha256" -Raw).Split(' ')[0] -ne $digest) { throw 'Package digest mismatch' }
$results = Join-Path $results "store-$($digest.Substring(0,12))"
New-Item -ItemType Directory -Force -Path $results | Out-Null
$exe = Join-Path $results 'Facet.exe'
$zip = [IO.Compression.ZipFile]::OpenRead($Package)
try {
    [IO.Compression.ZipFileExtensions]::ExtractToFile($zip.GetEntry('Facet.exe'),$exe,$true)
} finally { $zip.Dispose() }
if (![Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($exe)).Contains('Microsoft Store edition')) {
    throw 'Expected the Store build.'
}
& "$PSScriptRoot/../qa/fixtures.ps1"

# Colored, twisted three-lobe torus. A coarse tessellation makes individual edges legible.
function New-FacetLoop([string]$Path) {
    $n = 96
    $m = 24
    $lines = [Collections.Generic.List[string]]::new()
    $lines.Add(@"
ply
format ascii 1.0
element vertex $($m*$n)
property float x
property float y
property float z
property uchar red
property uchar green
property uchar blue
element face $($m*$n)
property list uchar int vertex_indices
end_header
"@)
    for ($i=0; $i -lt $n; $i++) {
        $u = 2*[Math]::PI*$i/$n
        $wave = [Math]::Cos(3*$u)
        for ($j=0; $j -lt $m; $j++) {
            $v = 2*[Math]::PI*$j/$m
            $s = 16 + 3.5*[Math]::Cos(3*$v - 5*$u)
            $r = 42 + 7*$wave + $s*[Math]::Cos($v)
            $x = $r*[Math]::Cos($u)
            $y = $r*[Math]::Sin($u)
            $z = 15*[Math]::Sin(3*$u) + $s*[Math]::Sin($v)
            $t = (1 + [Math]::Cos($u - 0.7 + 0.65*[Math]::Sin($v)))/2
            $lines.Add("$x $y $z $([int](241-210*$t)) $([int](109+102*$t)) $([int](55+190*$t))")
        }
    }
    for ($i=0; $i -lt $n; $i++) {
        $a = $i*$m
        $b = (($i+1)%$n)*$m
        for ($j=0; $j -lt $m; $j++) {
            $k = ($j+1)%$m
            $lines.Add("4 $($a+$j) $($b+$j) $($b+$k) $($a+$k)")
        }
    }
    [IO.File]::WriteAllLines($Path,$lines)
}
New-FacetLoop "$results/Wave ring.ply"

function Start-FacetStoreView([string]$model) {
    Start-FacetTest $exe -Models $model
    if ($model) {
        $file = Split-Path $model -Leaf
        for ($attempt = 0; $attempt -lt 40; $attempt++) {
            $app.Refresh()
            if ($app.MainWindowTitle.EndsWith($file)) {break}
            Start-Sleep -Milliseconds 100
        }
        if (!$app.MainWindowTitle.EndsWith($file)) {throw "Failed to load $model"}
        "Opened $file"
    }
    if ($dpi -lt 1.25) { Set-FacetBounds 1400 943 }
}
try {
    Start-FacetStoreView
    Save-FacetView welcome
    Invoke-FacetAction 'Settings'
    Save-FacetView types
    Set-FacetBounds 570 508
    Save-FacetView compact
    Set-FacetBounds 1120 754
    Invoke-FacetAction 'About'
    Save-FacetView about
    Invoke-FacetAction 'Controls & GPU'
    Save-FacetView controls
    Invoke-FacetAction 'Dismiss'
} finally { Stop-FacetTest }
try {
    Start-FacetStoreView "$PSScriptRoot/../qa/results/Spiral vase.stl"
    Save-FacetView shaded
    Send-FacetKey 78
    Save-FacetView normals
    Send-FacetKey 51
    Save-FacetView top
} finally { Stop-FacetTest }
try {
    Start-FacetStoreView "$results/Wave ring.ply"
    Save-FacetView color
    Send-FacetKey 87
    Save-FacetView edges
    Send-FacetKey 51
    Save-FacetView mesh
    Send-FacetKey 116
    Save-FacetView reload
} finally { Stop-FacetTest }
foreach ($file in 'Plate.glb','Plate.gltf','Tile.obj','Prism.vtk','Prism.off','Twin prisms.3mf','ASCII.stl.gz','Tile.obj.gz') {
    try {
        Start-FacetStoreView "$PSScriptRoot/../qa/results/$file"
    } finally { Stop-FacetTest }
}
if ((Get-FileHash "$results/color.png").Hash -eq (Get-FileHash "$results/edges.png").Hash -or
    (Get-FileHash "$results/shaded.png").Hash -eq (Get-FileHash "$results/normals.png").Hash) {
    throw 'Expected a visibly different frame after switching rendering modes.'
}
$out = Join-Path (Split-Path $Package) 'screenshots'
New-Item -ItemType Directory -Force -Path $out | Out-Null
$i = 0
foreach ($view in 'shaded','normals','mesh','color','welcome') {
    $file = "$results/$view.png"
    $bitmap = [Drawing.Bitmap]::new($file)
    try {
        if ($bitmap.Width -lt 1366 -or $bitmap.Height -lt 768) {throw "Small screenshot $view"}
    } finally { $bitmap.Dispose() }
    $i++
    Copy-Item -LiteralPath $file -Destination "$out/0$i-$view.png" -Force
}
"Captured $out from package $digest"
