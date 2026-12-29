# Compare the actual clipped HWND with visible pixels on two controlled backdrops.
# The test resizes its own probe, never the OS display or DPI. No image is saved.
param([switch]$AllowWindow,[ValidateRange(2,120)][int]$Samples=10,[string]$Executable)
$ErrorActionPreference='Stop'
if(!$AllowWindow){throw 'Use -AllowWindow to open a temporary test surface'}
if(!$Executable){$Executable="$PSScriptRoot/../target/release/depet.exe"}
$exe=(Resolve-Path -LiteralPath $Executable).Path
Add-Type -AssemblyName System.Windows.Forms
if (!('PetInput' -as [type])) {Add-Type -Path "$PSScriptRoot/PetInput.cs"}
if (!('Contour' -as [type])) {
    $refs=[System.AppDomain]::CurrentDomain.GetAssemblies() | Where-Object { $_.GetName().Name -match '^System\.(Drawing|Private\.Windows|Windows\.Forms)' } | ForEach-Object Location
    Add-Type -Path "$PSScriptRoot/Contour.cs" -ReferencedAssemblies $refs
}
$oldDpi=[PetInput]::SetThreadDpiAwarenessContext(-4)
$original=[PetInput]::GetForegroundWindow()
$form=[System.Windows.Forms.Form]::new()
$pet=[IntPtr]::Zero
$proc=$null
try{
    $desktop=[System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
    $cx=[int]($desktop.Left+$desktop.Width/2)
    $cy=[int]($desktop.Top+$desktop.Height/2)
    $form.FormBorderStyle='None'
    $form.StartPosition='Manual'
    $form.Bounds=[Drawing.Rectangle]::new(($cx-265),($cy-265),530,530)
    $form.BackColor=[Drawing.Color]::FromArgb(219,228,244)
    $form.Show()
    $form.Refresh()
    [void][PetInput]::SetForegroundWindow($form.Handle)
    $proc=Start-Process -FilePath $exe -ArgumentList '--probe' -WindowStyle Hidden -PassThru
    for($i=0;$i -lt 80;$i++){
        Start-Sleep -Milliseconds 45
        $pet=[PetInput]::Find($proc.Id)
        if($pet -ne 0){break}
    }
    if($pet -eq 0){throw 'No test window'}
    $failed=$false
    foreach($theme in 'light','dark'){
        if($theme -eq 'dark'){$form.BackColor=[Drawing.Color]::FromArgb(43,48,72)}
        $form.Refresh()
        foreach($size in 180,225,270,360){
            $x=$cx-[int]($size/2)
            $y=$cy-[int]($size/2)
            if(![PetInput]::SetWindowPos($pet,0,$x,$y,$size,$size,20)){throw 'Failed to set test size'}
            Start-Sleep -Milliseconds 340
            $b=[PetInput]::Client($pet)
            if($b.Left -ne $x -or $b.Top -ne $y -or $b.Right-$b.Left -ne $size){throw 'Unsupported test size'}
            $n=$maxOutside=$maxHidden=$sumHits=0
            for($attempt=0;$attempt -lt 8*$Samples -and $n -lt $Samples;$attempt++){
                [System.Windows.Forms.Application]::DoEvents()
                Start-Sleep -Milliseconds 38
                if([PetInput]::GetForegroundWindow() -ne $form.Handle){throw 'Foreground changed'}
                foreach($a in 1,0.25,0.5,0.75,0) {
                    foreach($c in 0,0.5,1){
                        $point=[PetInput+Point]::new(($x+$a*($size-1)),($y+$c*($size-1)))
                        $hit=[PetInput]::WindowFromPoint($point)
                        if($hit -ne $form.Handle -and $hit -ne $pet){throw 'Unrelated surface'}
                    }
                }
                $sample=[Contour]::Sample($pet,$x,$y,$size,$form.BackColor.ToArgb())
                if($null -eq $sample){continue}
                if($sample.Drawn -lt $size*$size*.2){throw 'Pet disappeared'}
                $sumHits+=$sample.Hit
                $maxOutside=[Math]::Max($maxOutside,$sample.OutsideBeyond2)
                $maxHidden=[Math]::Max($maxHidden,$sample.InvisibleBeyond2)
                $n++
            }
            "$theme side=$size n=$n hits=$sumHits maxHiddenBeyond2=$maxHidden maxOutsideBeyond2=$maxOutside"
            if ($n -ne $Samples -or $maxHidden -or $maxOutside){$failed=$true}
        }
    }
    if($failed){throw 'Contour exceeded two pixels or insufficient stable samples'}
}finally{
    if ($proc){
        if(!$proc.HasExited -and $pet -ne 0){[void][PetInput]::PostMessageW($pet,0x10,0,0)}
        if(!$proc.WaitForExit(2000)){$proc.Kill();$proc.WaitForExit()}
        $proc.Dispose()
    }
    $form.Close()
    $form.Dispose()
    [void][PetInput]::SetForegroundWindow($original)
    [void][PetInput]::SetThreadDpiAwarenessContext($oldDpi)
}
