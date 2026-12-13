param([string]$Executable="$PSScriptRoot/../dist/Facet.exe")
. "$PSScriptRoot/window.ps1"
Start-FacetTest (Resolve-Path $Executable) -Profile
try {
    # Put the test window under the pointer for Windows hover tracking.
    # Send client messages only to our own window and leave the cursor alone.
    $pt=[Windows.Forms.Cursor]::Position
    $screen=[Windows.Forms.Screen]::FromHandle($hwnd).WorkingArea
    $r=Get-FacetBounds
    $x=[Math]::Clamp([int]($pt.X-280*$dpi),$screen.Left,[Math]::Max($screen.Left,$screen.Right-($r[2]-$r[0])))
    $y=[Math]::Clamp([int]($pt.Y-300*$dpi),$screen.Top,[Math]::Max($screen.Top,$screen.Bottom-($r[3]-$r[1])))
    [void][FacetQA]::SetWindowPos($hwnd,0,$x,$y,0,0,0x15)
    Start-Sleep -Milliseconds 250
    if([FacetQA]::WindowFromPoint([Windows.Forms.Cursor]::Position) -ne $hwnd){throw 'Pointer outside the test window'}
    Move-FacetPointer 210 280
    Save-FacetView dial-rest 550
    Move-FacetPointer 443 259
    Save-FacetView dial-left 420
    $start=([DateTime]::Now-$app.StartTime).TotalMilliseconds
    Start-Sleep -Milliseconds 650
    $end=([DateTime]::Now-$app.StartTime).TotalMilliseconds
    Move-FacetPointer 675 345
    Save-FacetView dial-right 440
    Move-FacetPointer 860 280
    Save-FacetView dial-return 480
    if([FacetQA]::WindowFromPoint([Windows.Forms.Cursor]::Position) -ne $hwnd){throw 'Pointer left the test window'}
}finally{Stop-FacetTest}
Copy-Item "$results/profile.log" "$results/dial.log"
$frames=@(Get-Content "$results/dial.log" | Where-Object {$_ -match '^frame ([\d.]+)' -and [double]$Matches[1] -gt $start+50 -and [double]$Matches[1] -lt $end-50})
$hashes=foreach($view in 'rest','left','right','return'){(Get-FileHash "$results/dial-$view.png").Hash}
"Frames while held after settling = $($frames.Count)"
if($frames.Count -or $hashes[0] -ne $hashes[3] -or ($hashes[0..2] | Sort-Object -Unique).Count -ne 3){
    throw 'Inspect dial captures and timing. The desktop must be stationary and animations enabled.'
}
'Two distinct tilt poses and a pixel-identical return to rest.'
