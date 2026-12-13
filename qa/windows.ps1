param([string]$Executable="$PSScriptRoot/../dist/Facet.exe")
. "$PSScriptRoot/window.ps1"
$file=(Resolve-Path -LiteralPath $Executable).Path
$second=$null
Start-FacetTest $file -Models "$results/Spiral vase.stl" -Profile
try {
    $app.Refresh()
    $firstTitle=$app.MainWindowTitle
    if($firstTitle -notlike '*Spiral vase.stl'){throw 'First instance did not load'}
    Send-FacetKey 82
    Start-Sleep -Milliseconds 260
    [void][FacetQA]::ShowWindow($hwnd,6)
    Start-Sleep -Milliseconds 550
    if(![FacetQA]::IsIconic($hwnd)){throw "Minimize failed"}
    $second=Start-Process -FilePath $file -ArgumentList ('"'+$results+'\Plate.gltf"') -PassThru -WorkingDirectory $env:TEMP
    Start-Sleep -Milliseconds 950
    $second.Refresh()
    if($second.MainWindowTitle -notlike '*Plate.gltf'){throw 'Second instance did not load'}
    $app.Refresh()
    $t=$app.TotalProcessorTime
    Start-Sleep -Milliseconds 1500
    $app.Refresh()
    "First instance minimized during auto-rotation, CPU time $([math]::Round(($app.TotalProcessorTime-$t).TotalMilliseconds)) ms over 1.5 seconds"
    "Independent models $firstTitle and $($second.MainWindowTitle)"
    [void][FacetQA]::ShowWindow($hwnd,9)
    Start-Sleep -Milliseconds 580
    Send-FacetKey 82
}finally{
    if($second -and !$second.HasExited){
        [void]$second.CloseMainWindow()
        if(!$second.WaitForExit(4000)){Write-Warning 'Second instance failed to close'}
    }
    Stop-FacetTest
}
Copy-Item "$results/profile.log" "$results/windows.log"
$prev=0
$largest=0
foreach($line in Get-Content "$results/windows.log"){
    if($line -match '^frame ([\d.]+) spin'){
        $next=[double]$Matches[1]
        if($prev){$largest=[math]::Max($largest,$next-$prev)}
        $prev=$next
    }
}
"Gap between rotation frames during minimize $largest ms"
if($largest -lt 2100){throw 'Rotation did not pause on minimize'}
