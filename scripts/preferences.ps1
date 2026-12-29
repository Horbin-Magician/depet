# Exercise the real GPUI controls through this test instance's own client area.
# No global input, sign-in setting changes or audio playback.
param([ValidateSet("debug","release")][string]$Profile="release",[string]$Executable,[switch]$TestShortcut)
$ErrorActionPreference='Stop'
if (!('PetInput' -as [type])) {Add-Type -Path "$PSScriptRoot/PetInput.cs"}
$oldDpi=[PetInput]::SetThreadDpiAwarenessContext(-4)
$original=[PetInput]::GetForegroundWindow()
if (!$Executable) { $Executable="$PSScriptRoot/../target/$Profile/depet.exe" }
$exe=(Resolve-Path -LiteralPath $Executable).Path
$dir=Join-Path $PSScriptRoot ("../target/设置测试 " + [guid]::NewGuid().ToString("N"))
[void](New-Item -ItemType Directory -Path $dir)
$file=Join-Path $dir "settings.json"
'{"mode":"stay"}' | Set-Content -LiteralPath $file -Encoding utf8NoBOM
$options='--data-dir "'+$dir+'"'
function Assert-Setting([bool]$ok,[string]$name) {
    if(!$ok){throw "Failed: $name"}
}
function Wait-Setting([scriptblock]$condition,[string]$name,[int]$milliseconds=3500) {
    $timer=[Diagnostics.Stopwatch]::StartNew()
    do {
        if ($proc.HasExited) {throw "Unexpected exit $($proc.ExitCode)"}
        if (& $condition) {return}
        Start-Sleep -Milliseconds 60
    }while($timer.ElapsedMilliseconds -lt $milliseconds)
    throw "Timeout: $name"
}
function Click-Setting([int]$x,[int]$y){
    $l=[int]($y*$scale)*65536+[int]($x*$scale)
    foreach($msg in 0x200,0x201,0x202) {
        Assert-Setting ([PetInput]::PostMessageW($prefs,$msg,[int]($msg -eq 0x201),$l)) 'dispatch'
    }
    Start-Sleep -Milliseconds 120
}
function Get-Setting {Get-Content $file -Raw | ConvertFrom-Json}
function Get-Style {[PetInput]::GetWindowLongW($pet,-20)}
function Send-PreferenceKey([int]$key,[int]$scan){
    Assert-Setting ([PetInput]::PostMessageW($prefs,0x100,$key,(1+$scan*65536))) 'key down'
    Assert-Setting ([PetInput]::PostMessageW($prefs,0x101,$key,(-1073741823+$scan*65536))) 'key up'
    Start-Sleep -Milliseconds 80
}
function Open-Preferences {
    $copy=Start-Process -FilePath $exe -ArgumentList "$options --settings" -WindowStyle Hidden -PassThru
    try {
        Assert-Setting ($copy.WaitForExit(2300) -and $copy.ExitCode -eq 0) 'duplicate settings launcher exits'
    }finally{$copy.Dispose()}
    Wait-Setting { [PetInput]::Other($proc.Id,$pet,$min,$max) -ne 0 } 'reopen preferences via second launch'
    $script:prefs=[PetInput]::Other($proc.Id,$pet,$min,$max)
    Start-Sleep -Milliseconds 300
}
function Stop-TestInstance {
    if (!$proc) { return }
    if(!$proc.HasExited -and $pet -ne 0){ [void][PetInput]::PostMessageW($pet,0x10,0,0) }
    if(!$proc.WaitForExit(2500)){$proc.Kill();$proc.WaitForExit()}
    $code=$proc.ExitCode
    $proc.Dispose()
    $script:proc=$null
    Assert-Setting ($code -eq 0) "clean shutdown ($code)"
}
$proc=$null
$pet=[IntPtr]::Zero
try {
    $proc=Start-Process -FilePath $exe -ArgumentList "$options --settings" -WindowStyle Hidden -PassThru
    Wait-Setting { [PetInput]::Find($proc.Id) -ne 0 } 'visible window'
    $scale=[PetInput]::GetDpiForWindow([PetInput]::Find($proc.Id))/96
    $min=[int](460*$scale)
    $max=[int](540*$scale)
    Wait-Setting { [PetInput]::Other($proc.Id,0,$min,$max) -ne 0 } 'preferences'
    $prefs=[PetInput]::Other($proc.Id,0,$min,$max)
    $pet=[PetInput]::Other($proc.Id,$prefs,[int](175*$scale),[int](185*$scale))
    Assert-Setting ($pet -ne 0) 'pet behind settings'
    $r=[PetInput]::Client($prefs)
    Assert-Setting (($r.Bottom-$r.Top)/$scale -ge 540) 'display tall enough for UI test'
    Start-Sleep -Milliseconds 470
    1..3 | ForEach-Object {Send-PreferenceKey 9 15}
    Send-PreferenceKey 13 28
    Click-Setting 430 297
    Wait-Setting { (Get-Setting).activity -eq 3 } 'Tab and Enter select Interaction'
    Send-PreferenceKey 27 1
    Wait-Setting { ![PetInput]::IsWindowVisible($prefs) } 'Esc closes preferences'
    Open-Preferences
    'PASS: keyboard traversal, activation and close'
    Click-Setting 422 489
    Wait-Setting { [PetInput]::SilhouetteCenter($pet) -lt 0.46 } '3D turn shows the reverse side'
    Click-Setting 354 489
    Wait-Setting { [PetInput]::SilhouetteCenter($pet) -gt 0.53 } 'return to default camera'
    'PASS: the live 3D view turns and resets'
    Click-Setting 440 297
    Wait-Setting { $box=[PetInput]::Bounds($pet); [Math]::Abs($box.Right-$box.Left-225*$scale) -le 1 } '125% scale'
    Click-Setting 325 360
    Wait-Setting { ((Get-Style) -band 0x80020) -eq 0x80000 } 'translucent and interactive'
    Click-Setting 430 425
    Wait-Setting { ((Get-Style) -band 8) -eq 0 } 'topmost disabled'
    Click-Setting 430 425
    Wait-Setting { ((Get-Style) -band 8) -ne 0 } 'topmost restored'
    'PASS: resize, opacity and z-order'
    Click-Setting 80 204
    Wait-Setting { (Get-Setting).mode -eq 'free' } 'free mode'
    Click-Setting 190 204
    Wait-Setting { (Get-Setting).mode -eq 'follow' } 'follow mode'
    Click-Setting 300 204
    Click-Setting 419 204
    Wait-Setting { ((Get-Style) -band 32) -ne 0 } 'quiet mode passes through'
    $copy=Start-Process -FilePath $exe -ArgumentList $options -WindowStyle Hidden -PassThru
    try {
        Assert-Setting ($copy.WaitForExit(2300) -and $copy.ExitCode -eq 0) 'duplicate exits'
    }finally{$copy.Dispose()}
    Wait-Setting { ((Get-Style) -band 32) -eq 0 } 'duplicate recalls'
    Wait-Setting { (Get-Setting).mode -eq 'stay' } 'restored previous mode'
    'PASS: all modes, single instance and restore'
    Click-Setting 240 120
    Click-Setting 430 297
    Click-Setting 325 360
    Click-Setting 440 489
    Click-Setting 395 120
    Click-Setting 430 297
    # The sign-in control is deliberately not touched.
    Wait-Setting { $s=Get-Setting; $s.activity -eq 3 -and $s.sleep_minutes -eq 2 -and
        $s.volume -eq 50 -and $s.audio -eq $false -and $s.hide_fullscreen -eq $false } 'saved preferences'
    if($TestShortcut){
        # Briefly occupy the configured key chord, then free it. Never send
        # global keystrokes. WM_HOTKEY goes solely to the pet started above.
        $bound=$false
        try{
            $bound=[PetInput]::RegisterHotKey(0,0x2601,0x4007,0x44)
            Assert-Setting $bound 'shortcut free before test'
            Click-Setting 430 425
            Start-Sleep -Milliseconds 850
            Assert-Setting (!(Get-Setting).shortcut) 'conflicting shortcut refused'
            Assert-Setting ([PetInput]::UnregisterHotKey(0,0x2601)) 'release temporary shortcut'
            $bound=$false
            Click-Setting 430 425
            Wait-Setting { (Get-Setting).shortcut } 'registration successful'
            $bound=[PetInput]::RegisterHotKey(0,0x2601,0x4007,0x44)
            Assert-Setting (!$bound) 'DePet has registered the shortcut'
            Click-Setting 419 204
            Wait-Setting { ((Get-Style) -band 32) -ne 0 } 'quiet before shortcut'
            [void][PetInput]::PostMessageW($pet,0x312,0x2510,0x440007)
            Wait-Setting { ((Get-Style) -band 32) -eq 0 } 'shortcut recalls from quiet mode'
            Click-Setting 430 425
            Wait-Setting { !(Get-Setting).shortcut } 'shortcut disabled'
            $bound=[PetInput]::RegisterHotKey(0,0x2601,0x4007,0x44)
            Assert-Setting $bound 'shortcut free after test'
            'PASS: shortcut conflict, registration, recall notification and cleanup'
        }finally{
            if($bound){[void][PetInput]::UnregisterHotKey(0,0x2601)}
        }
    }
    Click-Setting 430 (($r.Bottom-$r.Top)/$scale-29)
    Wait-Setting { ![PetInput]::IsWindowVisible($prefs) } 'Done closes preferences'
    Assert-Setting ([PetInput]::IsWindowVisible($pet)) 'pet survives closing settings'
    Stop-TestInstance
    $prior=Get-Setting
    Assert-Setting ($prior.zoom -eq 125 -and $prior.opacity -eq 90 -and $prior.location) 'disk settings'
    $pet=[IntPtr]::Zero
    $proc=Start-Process -FilePath $exe -ArgumentList $options -WindowStyle Hidden -PassThru
    Wait-Setting { [PetInput]::Find($proc.Id) -ne 0 } 'restored stationary pet'
    $pet=[PetInput]::Find($proc.Id)
    Start-Sleep -Milliseconds 850
    $pos=[PetInput]::Bounds($pet)
    $center=[PetInput+Point]::new((($pos.Left+$pos.Right)/2),(($pos.Top+$pos.Bottom)/2))
    Assert-Setting ([Math]::Abs($center.X-$prior.location[0]) -le 1) 'saved anchor'
    Assert-Setting ([Math]::Abs($pos.Right-$pos.Left-225*$scale) -le 1) 'restored size'
    Assert-Setting ([PetInput]::WindowFromPoint($center) -eq $pet) 'stationary pet has usable region'
    'PASS: interaction and system tabs, durable settings, stationary restart'
    Open-Preferences
    Click-Setting 440 360
    Stop-TestInstance
    Assert-Setting ((Get-Setting).opacity -eq 100) 'last edit persisted on immediate shutdown'
    'PASS: reopen preferences and preserve last edit on immediate exit'
} finally {
    try {Stop-TestInstance} finally {
        [void][PetInput]::SetForegroundWindow($original)
        [void][PetInput]::SetThreadDpiAwarenessContext($oldDpi)
    }
}
