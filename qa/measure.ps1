param([string]$Executable="$PSScriptRoot/../dist/Facet.exe",[string]$Model="$PSScriptRoot/results/Spiral vase.stl")
. "$PSScriptRoot/window.ps1"
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class FacetDisplay{
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern bool EnumDisplaySettingsW(string name,int mode,byte[] data);
 public static string Mode(string name){
   byte[] buf=new byte[220];buf[68]=220;
   if(!EnumDisplaySettingsW(name,-1,buf))return "Unknown";
   return BitConverter.ToInt32(buf,172)+"x"+BitConverter.ToInt32(buf,176)+" @ "+BitConverter.ToInt32(buf,184)+"Hz";
 }
}
"@
function Measure-FacetLoad([string]$phase){
    $app.Refresh()
    $time=[Diagnostics.Stopwatch]::StartNew()
    $t=$app.TotalProcessorTime
    $gpu=Get-Counter '\GPU Engine(*)\Utilization Percentage' -MaxSamples 3 -SampleInterval 1 -ErrorAction SilentlyContinue
    $app.Refresh()
    $cpu=($app.TotalProcessorTime-$t).TotalSeconds*100/$time.Elapsed.TotalSeconds
    $values=foreach($sample in $gpu){
        $s=$sample.CounterSamples | Where-Object {$_.InstanceName -like "pid_$($app.Id)_*engtype_3D"}
        if($s){($s|Measure-Object -Property CookedValue -Sum).Sum}
    }
    "$phase, CPU (percent of one core) $([Math]::Round($cpu,2)), working set $([Math]::Round($app.WorkingSet64/1MB,1)) MiB, process GPU 3D samples [$($values -join ', ')]"
}
Start-FacetTest (Resolve-Path $Executable) -Models $Model -Profile
try{
    $display=[Windows.Forms.Screen]::FromHandle($hwnd)
    "Display $($display.DeviceName) $([FacetDisplay]::Mode($display.DeviceName))"
    # Place the window in the half of this display away from the pointer.
    $r=Get-FacetBounds
    $px=[Windows.Forms.Cursor]::Position.X
    $x=if($px -lt $display.Bounds.X+$display.Bounds.Width/2){$display.Bounds.Right-($r[2]-$r[0])-26}else{$display.Bounds.X+26}
    if($display.Bounds.Width -gt ($r[2]-$r[0])+60){[void][FacetQA]::SetWindowPos($hwnd,0,$x,$r[1],0,0,0x15)}
    Save-FacetView large 220
    Start-Sleep -Milliseconds 600
    $sampleStart=([DateTime]::Now-$app.StartTime).TotalMilliseconds
    Measure-FacetLoad 'idle'
    Send-FacetKey 82
    Measure-FacetLoad 'rotation'
    Send-FacetKey 82
    Start-Sleep -Milliseconds 600
}finally{Stop-FacetTest}
$data=Get-Content "$results/profile.log"
$data | Select-Object -First 4
$times=@(foreach($line in $data){if($line -match '^frame ([\d.]+) spin$'){[double]$Matches[1]}})
if($times.Count -lt 20){throw 'Too few frames to measure'}
$samples=for($i=6;$i -lt $times.Count-4;$i++){$times[$i]-$times[$i-1]}
$sorted=$samples|Sort-Object
$avg=($samples|Measure-Object -Average).Average
"Frame rate $([Math]::Round(1000/$avg,1)) updates per second, median $([Math]::Round($sorted[[int]($samples.Count/2)],3)) ms, p95 $([Math]::Round($sorted[[int]($samples.Count*0.95)],3)) ms over $($samples.Count) samples"
"Frames during idle sampling $(@($data|Where-Object {$_ -match '^frame ([\d.]+) still' -and [double]$Matches[1] -gt $sampleStart -and [double]$Matches[1] -lt $times[0]-50}).Count)"
