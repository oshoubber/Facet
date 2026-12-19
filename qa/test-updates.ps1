#Requires -Version 7.4
param([Parameter(Mandatory)][string]$Fixture,[switch]$Rollback)
. "$PSScriptRoot/window.ps1"
$root=(Resolve-Path $Fixture).Path
if ((Split-Path $root -Parent) -ne (Resolve-Path "$PSScriptRoot/../target").Path -or (Split-Path $root -Leaf) -notmatch '^fixture-[0-9a-f]{32}$'){throw 'Expected a disposable updater fixture'}
$results=Join-Path $root ('test-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $results | Out-Null
$exe=Join-Path $results 'Facet.exe'
$model=Join-Path $results 'Étoile test.obj'
"v 0 0 0`nv 1 0 0`nv 0 1 0`nf 1 2 3" | Set-Content -LiteralPath $model
Copy-Item "$root/old/Facet.exe" $exe
$env:LOCALAPPDATA=$results
$env:FACET_FIXTURE=$root
if ($Rollback){$env:FACET_FAIL_NEW='1'}else{$env:FACET_FAIL_NEW=$null}
Start-FacetTest $exe -Models $model
try {
    Set-FacetBounds 570 508
    Save-FacetView available
    Invoke-FacetAction 'Settings'
    Invoke-FacetAction 'About'
    Save-FacetView about
    Invoke-FacetClick 285 441
    Save-FacetView downloading 200
    if(!$app.WaitForExit(15000)){Save-FacetView error;throw "No restart in $results"}
    $expected=if($Rollback){'90.0.1'}else{'90.0.2'}
    $next=$null
    for($i=0;$i -lt 120;$i++){
        Start-Sleep -Milliseconds 150
        $owners=@(Get-Process Facet -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe -and $_.MainWindowTitle -like '*Étoile test.obj' })
        if($owners.Count -eq 1){$next=$owners[0];break}
    }
    if(!$next){throw "Model did not reopen in $results"}
    $app=$next
    $hwnd=$app.MainWindowHandle
    Save-FacetView restarted
    if ((Get-Item $exe).VersionInfo.ProductVersion -ne $expected){throw 'Wrong installed version'}
    if ((Get-FileHash $exe).Hash -ne (Get-FileHash "$root/$(if($Rollback){'old'}else{'dist'})/Facet.exe").Hash){throw 'Unexpected payload'}
    "Verified $expected, one viewer, $($app.MainWindowTitle), $results"
} finally { Stop-FacetTest }
