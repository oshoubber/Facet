param([string]$Executable="$PSScriptRoot/../dist/Facet.exe")
. "$PSScriptRoot/window.ps1"
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class FacetBrowse {
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr dialog, int id);
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr SendMessageW(IntPtr window,int message,IntPtr wparam,string text);
}
"@
Start-FacetTest (Resolve-Path $Executable)
try{
    # Cancel, ensure the owner remains responsive and reopen the same picker.
    Invoke-FacetAction 'Open model'
    for($i=0;$i -lt 50;$i++){
        $popup=[FacetQA]::GetLastActivePopup($hwnd)
        if($popup -ne $hwnd -and $popup){break}
        Start-Sleep -Milliseconds 100
    }
    if(!$popup -or $popup -eq $hwnd){throw 'Native picker was not opened'}
    $owner=0
    [void][FacetQA]::GetWindowThreadProcessId($popup,[ref]$owner)
    if($owner -ne $app.Id){throw 'Unexpected picker owner'}
    Start-Sleep -Milliseconds 450
    [void][FacetQA]::PostMessageW($popup,273,2,0)
    Start-Sleep -Milliseconds 700
    if([FacetQA]::GetLastActivePopup($hwnd) -eq $popup){throw 'Native cancel failed'}
    Invoke-FacetAction 'Open model'
    for($i=0;$i -lt 45;$i++){
        $popup=[FacetQA]::GetLastActivePopup($hwnd)
        if($popup -ne $hwnd -and $popup){break}
        Start-Sleep -Milliseconds 100
    }
    if(!$popup -or $popup -eq $hwnd){throw 'Native picker was not opened'}
    $owner=0
    [void][FacetQA]::GetWindowThreadProcessId($popup,[ref]$owner)
    if($owner -ne $app.Id){throw 'Unexpected picker owner'}
    Start-Sleep -Milliseconds 400
    $field=[FacetBrowse]::GetDlgItem($popup,1148)
    if(!$field){$field=[FacetBrowse]::GetDlgItem($popup,1152)}
    if(!$field){throw 'No filename box'}
    if(![FacetBrowse]::SendMessageW($field,12,0,"$results\Plate.glb")){throw 'Could not set filename'}
    Start-Sleep -Milliseconds 200
    [void][FacetQA]::PostMessageW($popup,273,1,0)
    Start-Sleep -Milliseconds 870
    $app.Refresh()
    if($app.MainWindowTitle -notlike '*Plate.glb'){throw 'GLB did not load from file chooser'}
    Save-FacetView browse 0
    Invoke-FacetAction 'Top  ·  3'
    Save-FacetView axis-uia 120
    if(!$app.Responding){throw 'Accessibility query blocked the viewport'}
    "Loaded $($app.MainWindowTitle) using native Open"
}finally{
    if($popup -and $popup -ne $hwnd -and $owner -eq $app.Id -and [FacetQA]::GetLastActivePopup($hwnd) -eq $popup){[void][FacetQA]::PostMessageW($popup,273,2,0); Start-Sleep -Milliseconds 300}
    Stop-FacetTest
}
