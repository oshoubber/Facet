param([string]$Executable="$PSScriptRoot/../dist/Facet.exe",[switch]$HomeView,[switch]$Baseline)
. "$PSScriptRoot/window.ps1"
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Threading;
public static class FacetSweep {
 [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr hwnd,int message,IntPtr w,IntPtr l);
 public static Thread Start(IntPtr h,double scale,int duration,bool welcome){
     var task=new Thread(()=>{
         var t=System.Diagnostics.Stopwatch.StartNew();
         int i=0;
         while(t.ElapsedMilliseconds<duration){
             // The welcome dial is interactive. Sweep the static area beside it.
             double x=(welcome?190+140*Math.Sin(i*0.038):560+280*Math.Sin(i*0.038))*scale,y=(350+139*Math.Cos(i*0.029))*scale;
             PostMessageW(h,512,IntPtr.Zero,(IntPtr)(((int)y<<16)|(int)x));i++;
             Thread.Sleep(2);
         }
         Console.WriteLine("Sent "+i+" client moves.");
     });
     task.Start();return task;
 }
}
"@
$params=@{}
if(!$HomeView){$params.Models="$results/Spiral vase.stl"}
Start-FacetTest (Resolve-Path $Executable) @params -Profile
try{
    $display=[Windows.Forms.Screen]::FromHandle($hwnd)
    $r=Get-FacetBounds
    $x=if([Windows.Forms.Cursor]::Position.X -lt $display.Bounds.X+$display.Bounds.Width/2){$display.Bounds.Right-($r[2]-$r[0])-26}else{$display.Bounds.X+26}
    if($display.Bounds.Width -gt ($r[2]-$r[0])+60){[void][FacetQA]::SetWindowPos($hwnd,0,$x,$r[1],0,0,0x15)}
    if($HomeView){Move-FacetPointer 190 341}else{Move-FacetPointer 556 341}
    Start-Sleep -Milliseconds 950
    $app.Refresh()
    $before=$app.TotalProcessorTime
    $samplingStart=([DateTime]::Now-$app.StartTime).TotalMilliseconds + 550
    $thread=[FacetSweep]::Start($hwnd,$dpi,5100,$HomeView.IsPresent)
    $elapsed=[Diagnostics.Stopwatch]::StartNew()
    $gpu=Get-Counter '\GPU Engine(*)\Utilization Percentage' -MaxSamples 3 -SampleInterval 1 -ErrorAction SilentlyContinue
    $thread.Join()
    $app.Refresh()
    $cpu=($app.TotalProcessorTime-$before).TotalSeconds*100/$elapsed.Elapsed.TotalSeconds
    $values=foreach($sample in $gpu){
        $s=$sample.CounterSamples|Where-Object {$_.InstanceName -like "pid_$($app.Id)_*engtype_3D"}
        if($s){($s|Measure-Object -Property CookedValue -Sum).Sum}
    }
    "Cursor motion, CPU (percent of one core) $([Math]::Round($cpu,2)), process GPU 3D samples [$($values -join ', ')]"
    Start-Sleep -Milliseconds 500
}finally{Stop-FacetTest}
$tag=if($Baseline){'before'}else{'after'}
$scene=if($HomeView){'home'}else{'model'}
Copy-Item "$results/profile.log" "$results/$tag-$scene.log"
$frames=@(Get-Content "$results/profile.log"|Where-Object {$_ -match '^frame ([\d.]+)' -and [double]$Matches[1] -gt $samplingStart -and [double]$Matches[1] -lt ($samplingStart+4000)})
"$scene $tag - $($frames.Count) frames during the middle 4 seconds"
if(!$Baseline -and $frames.Count -gt 0){throw 'Unexpected idle repaints. Check for other desktop interaction.'}
