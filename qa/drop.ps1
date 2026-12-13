param([string]$Executable="$PSScriptRoot/../dist/Facet.exe")
. "$PSScriptRoot/window.ps1"
if([Threading.Thread]::CurrentThread.GetApartmentState() -ne 'STA'){throw 'Run with pwsh -STA.'}
# Use a copy-only OLE data source. No clicks, keystrokes or clipboard writes.

$senderControl=[Windows.Forms.Control]::new()
$clock=[Diagnostics.Stopwatch]::new()
$timer=[Windows.Forms.Timer]::new()
$timer.Interval=40
for($n=0;$n -lt 4;$n++){
    $before=[Windows.Forms.Cursor]::Position
    Start-Sleep -Milliseconds 2100
    if([Windows.Forms.Cursor]::Position -eq $before -and [Windows.Forms.Control]::MouseButtons -eq 'None'){break}
}
if($n -eq 4){throw 'Pointer is in use'}
Start-FacetTest (Resolve-Path $Executable)
try {
    $at=[Windows.Forms.Cursor]::Position
    [void][FacetQA]::SetWindowPos($hwnd,0,($at.X-[int](500*$dpi)),($at.Y-[int](310*$dpi)),0,0,0x15)
    for($retry=0;$retry -lt 12;$retry++){
        $at=[Windows.Forms.Cursor]::Position
        Start-Sleep -Milliseconds 350
        if([Windows.Forms.Cursor]::Position -eq $at -and [Windows.Forms.Control]::MouseButtons -eq 'None'){break}
    }
    if($retry -eq 12){throw 'Pointer busy'}
    if([FacetQA]::WindowFromPoint($at) -ne $hwnd){throw 'Window covered'}
    $senderControl.add_QueryContinueDrag({
        param($senderObj,$eventArgs)
        $eventArgs.Action=[Windows.Forms.DragAction]::Cancel
        if(!$eventArgs.EscapePressed -and [Windows.Forms.Control]::MouseButtons -eq 'None' -and
           [Windows.Forms.Cursor]::Position -eq $at -and [FacetQA]::WindowFromPoint($at) -eq $hwnd){
            if($clock.ElapsedMilliseconds -lt 350){$eventArgs.Action=[Windows.Forms.DragAction]::Continue}
            else{$eventArgs.Action=[Windows.Forms.DragAction]::Drop}
        }
    })
    $timer.add_Tick({
        if([Windows.Forms.Cursor]::Position -eq $at){[void][FacetQA]::SetCursorPos($at.X,$at.Y)}
    })
    $data=[Windows.Forms.DataObject]::new()
    $data.SetData([Windows.Forms.DataFormats]::FileDrop,[string[]]@("$results\Spiral vase.stl"))
    $clock.Start()
    $timer.Start()
    $effect=$senderControl.DoDragDrop($data,[Windows.Forms.DragDropEffects]::Copy)
    $timer.Stop()
    Start-Sleep -Milliseconds 690
    $app.Refresh()
    "OLE effect $effect, window $($app.MainWindowTitle)"
    if($app.MainWindowTitle -notlike '*Spiral vase.stl'){throw 'Drop did not load the sample'}
    Save-FacetView dropped 0
}finally{
    $timer.Dispose()
    $senderControl.Dispose()

    Stop-FacetTest
}
