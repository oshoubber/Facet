param([string]$Executable="$PSScriptRoot/../dist/Facet.exe")
. "$PSScriptRoot/window.ps1"
$exe=(Resolve-Path -LiteralPath $Executable).Path
function Move-FacetAwayFromCursor {
    $display=[Windows.Forms.Screen]::FromHandle($hwnd)
    $r=Get-FacetBounds
    $px=[Windows.Forms.Cursor]::Position.X
    $x=if($px -lt $display.Bounds.X+$display.Bounds.Width/2){$display.Bounds.Right-($r[2]-$r[0])-26}else{$display.Bounds.X+26}
    if($display.Bounds.Width -gt ($r[2]-$r[0])+60){[void][FacetQA]::SetWindowPos($hwnd,0,$x,$r[1],0,0,0x15)}
}
Start-FacetTest $exe
try{
    Move-FacetAwayFromCursor
    Save-FacetView welcome
    Invoke-FacetAction 'Settings'
    Save-FacetView associations
    Invoke-FacetAction 'Controls & GPU'
    Save-FacetView controls
    Invoke-FacetAction 'File types'
    Invoke-FacetAction 'Cancel'
}finally{Stop-FacetTest}
Start-FacetTest $exe -Models "$results/Spiral vase.stl"
try{
    Move-FacetAwayFromCursor
    Save-FacetView shaded
    Send-FacetKey 78
    Save-FacetView orientation
    Send-FacetKey 51
    Save-FacetView overhead
}finally{Stop-FacetTest}
$colors=@{}
foreach($stem in 'Plate','Opaque','Masked'){
    Start-FacetTest $exe -Models "$results/$stem.gltf"
    try{
        $app.Refresh()
        if($app.MainWindowTitle -notlike "*$stem.gltf"){throw "Load failed for $stem"}
        Save-FacetView $stem 120
        $im=[Drawing.Bitmap]::new("$results/$stem.png")
        try{$colors[$stem]=$im.GetPixel([int](560*$dpi),[int](375*$dpi)).ToArgb()}
        finally{$im.Dispose()}
    }finally{Stop-FacetTest}
}
if($colors.Plate -ne $colors.Opaque -or $colors.Masked -eq $colors.Opaque){throw 'Material rendering mismatch'}
'Passed opaque and masked texture comparison.'
