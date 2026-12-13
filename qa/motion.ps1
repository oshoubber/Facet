param([string]$Executable="$PSScriptRoot/../dist/Facet.exe",[switch]$HomeView)
. "$PSScriptRoot/window.ps1"
# Keep the pointer inside the test window. Do not send clicks. Stop if the
# user moves the pointer or another window covers the expected position.
$old=[Windows.Forms.Cursor]::Position
$last=$old
$arguments=@{}
$cx=559;$cy=621;$suffix="-home"
if(!$HomeView){$arguments.Models="$results/Spiral vase.stl";$cx=541;$cy=699;$suffix=""}
Start-FacetTest (Resolve-Path $Executable) @arguments -Profile
function Set-FacetTestPointer($x,$y){
    $next=[Drawing.Point]::new(($r[0]+[int]($x*$dpi)),($r[1]+[int]($y*$dpi)))
    if([Windows.Forms.Cursor]::Position -ne $script:last){throw 'Pointer in use'}
    if([Windows.Forms.Control]::MouseButtons -ne 'None' -or [FacetQA]::WindowFromPoint($next) -ne $hwnd){throw 'Window obscured or pointer busy'}
    [void][FacetQA]::SetCursorPos($next.X,$next.Y)
    $script:last=$next
}
try{
    $r=Get-FacetBounds
    Set-FacetTestPointer 530 312
    Start-Sleep -Milliseconds 360
    $timer=[diagnostics.stopwatch]::StartNew()
    for($i=0;$i -lt 78;$i++){
        Set-FacetTestPointer (550+193*[math]::Cos($i*0.12)) (332+120*[math]::Sin($i*0.09))
        Start-Sleep -Milliseconds 10
    }
    "Viewport movement $($timer.ElapsedMilliseconds) ms"
    Set-FacetTestPointer $cx $cy
    Save-FacetView "hover$suffix" 350
    for($i=0;$i -lt 50;$i++){
        Set-FacetTestPointer ($cx+12*[math]::Cos($i*0.23)) ($cy+9*[math]::Sin($i*0.19))
        Start-Sleep -Milliseconds 10
    }
    Set-FacetTestPointer 540 422
    Save-FacetView "settled$suffix" 370
    Start-Sleep -Milliseconds 390
}finally{
    if([Windows.Forms.Cursor]::Position -eq $last){[void][FacetQA]::SetCursorPos($old.X,$old.Y)}
    Stop-FacetTest
}
Copy-Item "$results/profile.log" "$results/motion$suffix.log"
Get-Content "$results/motion$suffix.log" | Select-String 'Scene draws'
$t=0
foreach($line in Get-Content "$results/motion$suffix.log"){
    if($line -match '^frame ([\d.]+) still'){
        $ms=[double]$Matches[1]
        if(($ms-$t) -gt 240){"No frames between $t and $ms ms"}
        $t=$ms
    }
}
