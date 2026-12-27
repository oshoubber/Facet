param([string]$Executable="$PSScriptRoot/../dist/Facet.exe")
. "$PSScriptRoot/window.ps1"
$exe=(Resolve-Path -LiteralPath $Executable).Path
function Get-FacetStlSelection {
    $root=[Windows.Automation.AutomationElement]::FromHandle($hwnd)
    $byName=[Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty,'stl Stereolithography')
    $stl=$root.FindFirst([Windows.Automation.TreeScope]::Descendants,$byName)
    $stl.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Current.ToggleState
}
function Send-FacetDrag([int]$button){
    $x=[int](433*$dpi);$y=[int](344*$dpi)
    $mask=if($button -eq 513){1}else{2}
    $pos=($y -shl 16) -bor $x
    [void][FacetQA]::PostMessageW($hwnd,512,0,$pos)
    [void][FacetQA]::PostMessageW($hwnd,$button,$mask,$pos)
    Start-Sleep -Milliseconds 60
    for($i=1;$i -le 18;$i++){
        $pos=(($y-$i*4) -shl 16) -bor ($x+$i*7)
        [void][FacetQA]::PostMessageW($hwnd,512,$mask,$pos)
        Start-Sleep -Milliseconds 12
    }
    [void][FacetQA]::PostMessageW($hwnd,($button+1),0,$pos)
}
Start-FacetTest $exe
try{
    Save-FacetView home
    Invoke-FacetAction 'Settings'
    Save-FacetView types
    $initial=Get-FacetStlSelection
    Invoke-FacetAction 'stl Stereolithography'
    if((Get-FacetStlSelection) -eq $initial){throw 'STL change did not register'}
    Save-FacetView selected
    Invoke-FacetAction 'Controls & GPU'
    Invoke-FacetAction 'File types'
    if((Get-FacetStlSelection) -eq $initial){throw 'Tab switch reset the pending selection'}
    Save-FacetView reselected
    Send-FacetKey 27
    Send-FacetKey 112
    Save-FacetView info
    Invoke-FacetAction 'Dismiss'
    Set-FacetBounds 570 508
    Save-FacetView compact
    Invoke-FacetAction 'Settings'
    if((Get-FacetStlSelection) -ne $initial){throw 'Dismissing Settings retained an unsaved selection'}
    Save-FacetView compact-settings
    Invoke-FacetAction 'Controls & GPU'
    Save-FacetView compact-controls
}finally{Stop-FacetTest}
foreach($file in 'Plate.glb','Plate.gltf','Pyramid.obj','ASCII.stl','Broken.stl','Prism.ply','Prism.vtk','Prism.off','Tile.obj','Tile.obj.gz','ASCII.stl.gz','Twin prisms.3mf','Spiral vase.stl'){
    Start-FacetTest $exe -Models "$results/$file"
    try{
        $app.Refresh()
        $app.MainWindowTitle
        if($file -ne 'Broken.stl' -and $app.MainWindowTitle -notlike "*$file"){Save-FacetView "$file-error";throw "Could not open $file"}
        Save-FacetView "$file" 60
        if($file -eq 'Spiral vase.stl'){
            Send-FacetDrag 513
            Save-FacetView orbit
            Send-FacetDrag 516
            Save-FacetView pan
            Move-FacetPointer 477 361
            $r=Get-FacetBounds
            $loc=(($r[1]+[int](361*$dpi)) -shl 16) -bor ($r[0]+[int](477*$dpi))
            [void][FacetQA]::PostMessageW($hwnd,522,(120 -shl 16),$loc)
            Save-FacetView zoom
            Send-FacetKey 36
            Send-FacetKey 80
            Save-FacetView perspective
            Invoke-FacetAction 'Normals  ·  N'
            Save-FacetView normals
            Send-FacetKey 51
            Save-FacetView top
            Send-FacetKey 78
            Send-FacetKey 36
            Set-FacetBounds 570 508
            Save-FacetView tiny
        }
    }finally{Stop-FacetTest}
}
