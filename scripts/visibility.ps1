# Foreground test in its own process. Does not send input, restart Explorer
# or change the user's session state. Run on an idle, unlocked desktop.
param([switch]$AllowWindow,[ValidateSet("debug","release")][string]$Profile="release",
      [ValidateRange(1,100)][int]$Cycles=10,[string]$Executable)
$ErrorActionPreference='Stop'
if(!$AllowWindow){throw 'Use -AllowWindow to allow a temporary borderless window'}
Add-Type -AssemblyName System.Windows.Forms
if (!('PetInput' -as [type])) {Add-Type -Path "$PSScriptRoot/PetInput.cs"}
$oldDpi=[PetInput]::SetThreadDpiAwarenessContext(-4)
$original=[PetInput]::GetForegroundWindow()
if(!$Executable){$Executable="$PSScriptRoot/../target/$Profile/depet.exe"}
$exe=(Resolve-Path -LiteralPath $Executable).Path
$dir=Join-Path $PSScriptRoot ("../target/visibility-" + [guid]::NewGuid().ToString("N"))
[void](New-Item -ItemType Directory -Path $dir)
'{"mode":"stay","hide_fullscreen":true}' | Set-Content -LiteralPath "$dir/settings.json" -Encoding utf8NoBOM
$form=[System.Windows.Forms.Form]::new()
$pet=[IntPtr]::Zero
$proc=$null
$desk=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$almost=[System.Drawing.Rectangle]::new($desk.X,$desk.Y,$desk.Width,($desk.Height-12))
function Wait-Events([int]$ms) {
    $timer=[Diagnostics.Stopwatch]::StartNew()
    do {
        [System.Windows.Forms.Application]::DoEvents()
        Start-Sleep -Milliseconds 12
    }while ($timer.ElapsedMilliseconds -lt $ms)
}
function Assert-Visible([bool]$expected,[string]$reason,[int]$timeout=1800){
    $timer=[Diagnostics.Stopwatch]::StartNew()
    do {
        if ($proc.HasExited) {throw "Unexpected exit $($proc.ExitCode)"}
        if ([PetInput]::GetForegroundWindow() -ne $form.Handle) {throw 'Foreground changed'}
        if ([PetInput]::IsWindowVisible($pet) -eq $expected -and
            [PetInput]::IsWindowVisible($shadow) -eq $expected) {return $timer.ElapsedMilliseconds}
        Wait-Events 20
    }while($timer.ElapsedMilliseconds -lt $timeout)
    throw "Expected visible=$expected at $reason"
}
function Send-TestNotification([uint32]$msg,[int]$wp=0,[int]$lp=0){
    if(![PetInput]::PostMessageW($pet,$msg,$wp,$lp)){throw 'Could not post window message'}
    Wait-Events 80
}
try {
    $form.Text='DePet fullscreen test'
    $form.FormBorderStyle='None'
    $form.StartPosition='Manual'
    $form.BackColor=[System.Drawing.Color]::FromArgb(35,38,48)
    $form.Bounds=$almost
    $label=[System.Windows.Forms.Label]::new()
    $label.Text='DePet · 全屏切换测试'
    $label.TextAlign='MiddleCenter'
    $label.ForeColor=[System.Drawing.Color]::White
    $label.Font=[System.Drawing.Font]::new('Microsoft YaHei UI',14)
    $label.Dock='Fill'
    $form.Controls.Add($label)
    $form.Show()
    [void][PetInput]::SetForegroundWindow($form.Handle)
    Wait-Events 180
    $proc=Start-Process -FilePath $exe -ArgumentList ('--data-dir "'+$dir+'"') -WindowStyle Hidden -PassThru
    for($i=0;$i -lt 60;$i++){
        $pet=[PetInput]::Find($proc.Id)
        if($pet -ne 0){break}
        Wait-Events 60
    }
    if($pet -eq 0){throw 'No desktop pet'}
    Wait-Events 850
    $bounds=[PetInput]::Bounds($pet)
    $side=$bounds.Right-$bounds.Left
    $shadow=[PetInput]::Other($proc.Id,$pet,[int]($side*0.74),[int]($side*0.82))
    if($shadow -eq 0){throw 'No ground shadow'}
    [void](Assert-Visible $true 'ordinary window' 50)
    $form.Bounds=$desk
    Wait-Events 250
    [void](Assert-Visible $true 'short fullscreen' 25)
    $form.Bounds=$almost
    Wait-Events 500
    [void](Assert-Visible $true 'cancelled fullscreen' 25)
    $msg=[PetInput]::RegisterWindowMessageW('TaskbarCreated')
    $icon=[PetInput+Rect]::new()
    for ($i=1;$i -le $Cycles;$i++){
        $label.Text="DePet · 全屏切换测试   $i / $Cycles"
        $form.Bounds=$desk
        $hide=Assert-Visible $false "enter #$i"
        if ($hide -lt 460){throw 'Early fullscreen suppression'}
        Send-TestNotification $msg
        if ([PetInput]::TrayStatus($pet,[ref]$icon) -ne 0){throw 'Shell did not register icon'}
        [void](Assert-Visible $false 'TaskbarCreated while covered' 25)
        $form.Bounds=$almost
        $show=Assert-Visible $true "leave #$i"
        if ($show -lt 460){throw 'Early fullscreen recovery'}
        "PASS: #$i hide=$hide ms restore=$show ms tray registered"
    }
    $form.Bounds=$desk
    [void](Assert-Visible $false 'final fullscreen')
    Send-TestNotification 0x8031 0 0x10400
    Wait-Events 950
    [void](Assert-Visible $true 'tray override' 25)
    $form.Bounds=$almost
    Wait-Events 800
    Send-TestNotification 0x2b1 7
    [void](Assert-Visible $false 'lock')
    Send-TestNotification 0x218 4
    Send-TestNotification 0x2b1 8
    [void](Assert-Visible $false 'unlock while suspended' 25)
    Send-TestNotification 0x218 18
    [void](Assert-Visible $true 'automatic resume')
    'PASS: recall overrides fullscreen, simulated lock and power resume'
} finally {
    if ($proc) {
        if (!$proc.HasExited -and $pet -ne 0) {[void][PetInput]::PostMessageW($pet,0x10,0,0)}
        if (!$proc.WaitForExit(2000)) { $proc.Kill(); $proc.WaitForExit() }
        $proc.Dispose()
    }
    $form.Close()
    $form.Dispose()
    [void][PetInput]::SetForegroundWindow($original)
    [void][PetInput]::SetThreadDpiAwarenessContext($oldDpi)
}
