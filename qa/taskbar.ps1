param([Parameter(Mandatory)][string]$Executable)
. "$PSScriptRoot/window.ps1"
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
Start-FacetTest (Resolve-Path -LiteralPath $Executable)
try{
    $element=[System.Windows.Automation.AutomationElement]
    $find=[System.Windows.Automation.PropertyCondition]::new($element::ClassNameProperty,'Shell_TrayWnd')
    $bar=$element::RootElement.FindFirst([Windows.Automation.TreeScope]::Children,$find)
    $old=[Windows.Forms.Cursor]::Position
    $bounds=$bar.Current.BoundingRectangle
    if($bounds.Y -gt ([Windows.Forms.Screen]::PrimaryScreen.Bounds.Bottom-5)){
        [void][FacetQA]::SetCursorPos([int]($bounds.Width/2),[Windows.Forms.Screen]::PrimaryScreen.Bounds.Bottom-1)
        Start-Sleep -Milliseconds 1100
    }
    $entries=$bar.FindAll([Windows.Automation.TreeScope]::Descendants,[Windows.Automation.Condition]::TrueCondition)
    "Taskbar has $($entries.Count) elements"
    $item=$entries | Where-Object {$_.Current.Name -like '*Facet*'} | Select-Object -First 1
    if(!$item){throw 'Facet taskbar button not detected'}
    $r=$item.Current.BoundingRectangle
    if($r.Width -lt 12 -or $r.Width -gt 320 -or $r.Height -gt 95){throw 'Unexpected button bounds'}
    $im=[Drawing.Bitmap]::new([int]$r.Width,[int]$r.Height)
    $g=[Drawing.Graphics]::FromImage($im)
    $g.CopyFromScreen([int]$r.X,[int]$r.Y,0,0,$im.Size)
    $im.Save("$results/taskbar.png",[Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose();$im.Dispose()
    "Facet taskbar button at $r"
    [void][FacetQA]::ShowWindow($hwnd,6)
    Start-Sleep -Milliseconds 500
    for($j=0;$j -lt 18;$j++){
        $item=$bar.FindAll([Windows.Automation.TreeScope]::Descendants,[Windows.Automation.Condition]::TrueCondition) | Where-Object {$_.Current.Name -like 'Facet*'} | Select-Object -First 1
        if($item){
            $r=$item.Current.BoundingRectangle
            if($r.Bottom -le [Windows.Forms.Screen]::PrimaryScreen.Bounds.Bottom){break}
        }
        if($j -eq 0){[void][FacetQA]::SetCursorPos([int]($bounds.Width/2),[Windows.Forms.Screen]::PrimaryScreen.Bounds.Bottom-1)}
        Start-Sleep -Milliseconds 75
    }
    if(!$item -or $r.Bottom -gt [Windows.Forms.Screen]::PrimaryScreen.Bounds.Bottom){throw 'Taskbar hidden'}
    $cx=[int]($r.X+$r.Width/2)
    $cy=[int]($r.Y+$r.Height/2)
    $under=$element::FromPoint([Windows.Point]::new($cx,$cy))
    if($under.Current.Name -notlike 'Facet*'){throw 'Facet moved'}
    $button=[FacetQA]::WindowFromPoint([Drawing.Point]::new($cx,$cy))
    $buttonRect=[int[]]::new(4)
    [void][FacetQA]::GetWindowRect($button,$buttonRect)
    $pos=(($cy-$buttonRect[1]) -shl 16) -bor ($cx-$buttonRect[0])
    [FacetQA]::Click($button,$pos)
    Start-Sleep -Milliseconds 580
    "Taskbar restored = $(-not [FacetQA]::IsIconic($hwnd))"
}finally{Stop-FacetTest;if($old){[void][FacetQA]::SetCursorPos($old.X,$old.Y)}}
