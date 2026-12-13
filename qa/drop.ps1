param([string]$Executable="$PSScriptRoot/../dist/Facet.exe")
. "$PSScriptRoot/window.ps1"
if([Threading.Thread]::CurrentThread.GetApartmentState() -ne 'STA'){throw 'Run with pwsh -STA.'}
if([Windows.Forms.Application]::OleRequired() -ne 'STA'){throw 'OLE STA initialization failed'}
Add-Type @'
using System;
using System.Threading;
using System.Runtime.InteropServices;
public static class DropSourceMessages {
    public static readonly ManualResetEventSlim Done = new ManualResetEventSlim();
    [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")] static extern bool PostThreadMessageW(uint id,uint msg,IntPtr w,IntPtr l);
    public static void QueueRelease(int x, int y) {
        uint id=GetCurrentThreadId();
        IntPtr point=(IntPtr)((y<<16)|(x&65535));
        // The OLE loop asks the source whether to drop when the button changes.
        // Signal our own thread only. No global mouse state is modified.
        ThreadPool.QueueUserWorkItem(_=>{
            if (Done.Wait(120)) return;
            PostThreadMessageW(id,0x200,(IntPtr)1,point);
            if (Done.Wait(350)) return;
            PostThreadMessageW(id,0x202,IntPtr.Zero,point);
            if (Done.Wait(1500)) return;
            PostThreadMessageW(id,0x100,(IntPtr)27,IntPtr.Zero);
        });
    }
}
'@
# Use a copy-only OLE data source. No clicks, keystrokes or clipboard writes.

$senderControl=[Windows.Forms.Control]::new()
$status=@{queries=0;feedback='Unknown';last='Not started'}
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
        $status.queries++
        $eventArgs.Action=[Windows.Forms.DragAction]::Cancel
        if(!$eventArgs.EscapePressed -and [Windows.Forms.Control]::MouseButtons -eq 'None' -and
           [Windows.Forms.Cursor]::Position -eq $at -and [FacetQA]::WindowFromPoint($at) -eq $hwnd){
            if($eventArgs.KeyState -band 1){$eventArgs.Action=[Windows.Forms.DragAction]::Continue}
            else{$eventArgs.Action=[Windows.Forms.DragAction]::Drop}
        }
        $status.last=$eventArgs.Action
    })
    $senderControl.add_GiveFeedback({param($senderObj,$eventArgs) $status.feedback=$eventArgs.Effect})
    $data=[Windows.Forms.DataObject]::new()
    $paths=[Collections.Specialized.StringCollection]::new()
    [void]$paths.Add("$results\Spiral vase.stl")
    $data.SetFileDropList($paths)
    [void]$senderControl.Handle
    [DropSourceMessages]::QueueRelease($at.X,$at.Y)
    try{$effect=$senderControl.DoDragDrop($data,[Windows.Forms.DragDropEffects]::Copy)}
    finally{[DropSourceMessages]::Done.Set()}
    Start-Sleep -Milliseconds 690
    $app.Refresh()
    "OLE effect $effect, window $($app.MainWindowTitle), queries $($status.queries), action $($status.last), feedback $($status.feedback)"
    if($app.MainWindowTitle -notlike '*Spiral vase.stl'){throw 'Drop did not load the sample'}
    Save-FacetView dropped 0
}finally{
    $senderControl.Dispose()

    Stop-FacetTest
}
