$ErrorActionPreference='Stop'
$results=Join-Path $PSScriptRoot 'results'
New-Item -ItemType Directory -Force -Path $results | Out-Null
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class FacetQA {
 [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr v);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,[Out]int[] r);
 [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h,[Out]int[] r);
 [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h,ref System.Drawing.Point p);
 [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h,IntPtr z,int x,int y,int w,int t,int flags);
 [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int s);
 [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
 [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
 [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr h,int m,IntPtr w,IntPtr l);
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(System.Drawing.Point p);
 [DllImport("user32.dll")] public static extern void mouse_event(int flags, int x, int y, int data, IntPtr extra);
 [DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(IntPtr h,out int id);
 public static void Click(IntPtr h,int p){
     PostMessageW(h,512,0,p-1);
     PostMessageW(h,512,0,p);
     PostMessageW(h,513,1,p);
     PostMessageW(h,514,0,p);
 }
 [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h,int msg,IntPtr w,IntPtr l);
 [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h,IntPtr dc,int flags);
 [DllImport("user32.dll")] public static extern IntPtr GetLastActivePopup(IntPtr h);
 [DllImport("user32.dll")] public static extern uint MapVirtualKeyW(uint vkey,uint code);
}
'@
[void][FacetQA]::SetThreadDpiAwarenessContext(-4)
function Start-FacetTest([string]$file,[string[]]$Models,[switch]$Profile){
    $options=@{}

    if($Models){
        $options.ArgumentList = ($Models | ForEach-Object { '"' + (Resolve-Path -LiteralPath $_).Path + '"' }) -join ' '
    }
    if($Profile){$options.ArgumentList="--profile "+$options.ArgumentList;$options.RedirectStandardError="$results/profile.log"}
    $script:app=Start-Process -FilePath $file -WorkingDirectory $env:TEMP -PassThru @options
    for($i=0;$i -lt 150 -and $app.MainWindowTitle -notlike 'Facet*';$i++){Start-Sleep -Milliseconds 100;$app.Refresh();if($app.HasExited){throw "App exited $($app.ExitCode)"}}
    $script:hwnd=$app.MainWindowHandle
    if(!$hwnd){throw 'No test window'}
    $script:dpi=[FacetQA]::GetDpiForWindow($hwnd)/96

    Start-Sleep -Milliseconds 600
    "Facet PID $($app.Id), scaling $dpi, bounds $(Get-FacetBounds)"
}
function Get-FacetBounds{
    $r=[int[]]::new(4)
    if(![FacetQA]::GetWindowRect($hwnd,$r)){throw 'No window bounds'}
    $r
}
function Save-FacetView([string]$label,[int]$delay=490){
    Start-Sleep -Milliseconds $delay
    $r=Get-FacetBounds
    $w=$r[2]-$r[0];$height=$r[3]-$r[1]
    $im=[Drawing.Bitmap]::new($w,$height)
    $g=[Drawing.Graphics]::FromImage($im)
    try{
        $dc=$g.GetHdc()
        try{if(![FacetQA]::PrintWindow($hwnd,$dc,2)){throw 'PrintWindow failed'}}finally{$g.ReleaseHdc($dc)}
        $im.Save("$results/$label.png",[Drawing.Imaging.ImageFormat]::Png)
    }finally{$g.Dispose();$im.Dispose()}
}
function Set-FacetBounds([int]$w,[int]$height){
    [void][FacetQA]::SetWindowPos($hwnd,0,0,0,[int]($w*$dpi),[int]($height*$dpi),0x16)
    Start-Sleep -Milliseconds 250
}
function Stop-FacetTest{
    if(!$app.HasExited){
        $app.Refresh()
        if([FacetQA]::IsIconic($hwnd)){[void][FacetQA]::ShowWindow($hwnd,9)}
        [void][FacetQA]::PostMessageW($hwnd,16,0,0)
        if(!$app.WaitForExit(4000)){throw "Test process $($app.Id) did not close."}
    }
}

function Send-FacetKey([int]$vk){
    $scan=([FacetQA]::MapVirtualKeyW($vk,0) -shl 16) -bor 1
    [void][FacetQA]::PostMessageW($hwnd,256,$vk,$scan)
    Start-Sleep -Milliseconds 60
    [void][FacetQA]::PostMessageW($hwnd,257,$vk,([long]$scan -bor 3221225472))
    Start-Sleep -Milliseconds 160
}
function Move-FacetPointer([int]$x,[int]$y){
    $pos=([int]($y*$dpi) -shl 16) -bor [int]($x*$dpi)
    [void][FacetQA]::PostMessageW($hwnd,512,0,$pos)
    Start-Sleep -Milliseconds 70
}
function Invoke-FacetClick([int]$x,[int]$y){
    $pos=([int]($y*$dpi) -shl 16) -bor [int]($x*$dpi)
    [FacetQA]::Click($hwnd,$pos)
    Start-Sleep -Milliseconds 240
}
function Invoke-FacetAction([string]$name){
    Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
    $root=[Windows.Automation.AutomationElement]::FromHandle($hwnd)
    $condition=[Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty,$name)
    for($j=0;$j -lt 50;$j++){
        $control=$root.FindFirst([Windows.Automation.TreeScope]::Descendants,$condition)
        if($control -and $control.Current.IsEnabled){
            $patterns=$control.GetSupportedPatterns().ProgrammaticName
            if($patterns -contains 'InvokePatternIdentifiers.Pattern'){
                $control.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
            }elseif($patterns -contains 'TogglePatternIdentifiers.Pattern'){
                $control.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Toggle()
            }else{
                Start-Sleep -Milliseconds 120
                continue
            }
            Start-Sleep -Milliseconds 390
            "Activated $name"
            return
        }
        Start-Sleep -Milliseconds 120
    }
    throw "Missing active Facet button $name"
}
