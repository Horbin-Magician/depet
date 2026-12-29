# Explicit desktop test. Moves the pointer and clicks only on owned test windows.
param([switch]$AllowMouse,[switch]$Live, [ValidateSet("debug","release")] [string]$Profile = "debug",
    [string]$Executable,[ValidateRange(1,20)][int]$Cycles=1)
$ErrorActionPreference = 'Stop'
if (!$AllowMouse) { throw 'Use -AllowMouse on an unlocked, idle Windows desktop.' }
Add-Type -AssemblyName System.Windows.Forms
if (!('PetInput' -as [type])) { Add-Type -Path "$PSScriptRoot/PetInput.cs" }
function Wait-Desktop([int]$ms = 100) {
    $watch = [System.Diagnostics.Stopwatch]::StartNew()
    do {
        [System.Windows.Forms.Application]::DoEvents()
        Start-Sleep -Milliseconds 10
    } while ($watch.ElapsedMilliseconds -lt $ms)
}
function Assert-Pet([bool]$ok, [string]$label) {
    if (!$ok) { throw "Failed: $label" }
}
function Move-Pointer([int]$x,[int]$y) {
    Assert-Pet ([PetInput]::SetCursorPos($x,$y)) 'move pointer'
}
function Assert-Editor {
    Assert-Pet ([PetInput]::GetForegroundWindow() -eq $form.Handle) 'foreground remains the editor'
    Assert-Pet ([PetInput]::Info($form.Handle).focus -eq $editor.Handle) 'keyboard focus remains in text box'
    Assert-Pet ($editor.SelectionStart -eq 3) 'caret remains unchanged'
}
function Press-Pet([int]$x,[int]$y) {
    Move-Pointer $x $y
    Wait-Desktop 40
    Assert-Editor
    [PetInput]::Mouse(2, $pet)
    $script:pressed = $true
    Wait-Desktop 90
    Assert-Editor
    Assert-Pet ([PetInput]::Info($pet).capture -eq $pet) 'mouse captured on press'
}
function Release-Pointer {
    [PetInput]::Mouse(4, 0)
    $script:pressed = $false
    Wait-Desktop 130
    Assert-Editor
    Assert-Pet ([PetInput]::Info($pet).capture -eq 0) 'mouse released'
}
function Assert-Position([int]$x,[int]$y) {
    $b = [PetInput]::Bounds($pet)
    Assert-Pet ($b.Left -eq $x -and $b.Top -eq $y) "position ($x,$y), got ($($b.Left),$($b.Top))"
}
function Test-Animation([int]$durationMs) {
    # Only sample the test window over our own solid editor. Never save screen pixels.
    $background = [PetInput]::Bounds($editor.Handle)
    Assert-Pet ($r.Left -gt $background.Left -and $r.Top -gt $background.Top -and
        $r.Right -lt $background.Right -and $r.Bottom -lt $background.Bottom) 'test editor covers pet'
    $bitmap = [System.Drawing.Bitmap]::new($side,$side)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $scale = $side/180
    $minWidth = $side
    $left = $side
    $right = $frames = 0
    $mint = $false
    $watch = [System.Diagnostics.Stopwatch]::StartNew()
    try {
        do {
            Assert-Editor
            $graphics.CopyFromScreen($r.Left,$r.Top,0,0,$bitmap.Size)
            # The iris sits on a curved surface. Sample a patch rather than
            # assuming the same texel survives every blink and DPI.
            if (!$mint) {
                foreach ($ey in 72..82) {
                    foreach ($ex in 54..70) {
                        $eye = $bitmap.GetPixel(($ex*$scale),($ey*$scale))
                        if ($eye.G -gt 205 -and $eye.R -lt 150 -and $eye.B -gt 135) { $mint=$true; break }
                    }
                    if ($mint) {break}
                }
            }
            Assert-Pet ($bitmap.GetPixel(($side/2),($side/2)).R -lt 70) 'pet still drawn at center'
            $dark = 0
            for ($col=[int](128*$scale); $col -lt 176*$scale; $col++) {
                if ($bitmap.GetPixel($col,(82*$scale)).R -lt 70) {
                    if (!$dark) {
                        $left = [Math]::Min($left,$col)
                        $right = [Math]::Max($right,$col)
                    }
                    $dark++
                }
            }
            $minWidth = [Math]::Min($minWidth,$dark)
            $frames++
            Wait-Desktop 20
        } while ($watch.ElapsedMilliseconds -lt $durationMs)
    } finally {
        $graphics.Dispose()
        $bitmap.Dispose()
    }
    "Animation samples=$frames minTailWidth=$minWidth tipTravel=$($right-$left) mintEye=$mint"
    Assert-Pet $mint 'click changes eye color, drag does not'
    Assert-Pet ($minWidth -ge 5*$scale) 'tail stays visible throughout'
    if ($durationMs -gt 3000) { Assert-Pet (($right-$left) -gt 12*$scale) 'tail moves' }
}
function Invoke-Menu([int]$index, [switch]$FromTray) {
    Move-Pointer $x $y
    Wait-Desktop 60
    if ($FromTray) {
        # Shell v4 WM_CONTEXTMENU notification for icon 1. The menu itself is real.
        [void][PetInput]::PostMessageW($pet,0x8031,0,0x1007b)
    } else {
        [PetInput]::Mouse(8,$pet)
        [PetInput]::Mouse(16,0)
    }
    for ($i=0; $i -lt 25; $i++) {
        Wait-Desktop 50
        $popup = [PetInput]::MenuWindow($proc.Id)
        if ($popup -ne 0) {break}
    }
    Assert-Pet ($popup -ne 0) 'pet menu opened'
    $item = [PetInput]::Item($popup,$index)
    Move-Pointer (($item.Left+$item.Right)/2) (($item.Top+$item.Bottom)/2)
    Wait-Desktop 100
    [PetInput]::Mouse(2,$popup)
    $script:pressed = $true
    Wait-Desktop 40
    [PetInput]::Mouse(4,0)
    $script:pressed = $false
    Wait-Desktop 250
    Assert-Pet ([PetInput]::MenuWindow($proc.Id) -eq 0) 'menu closed'
}
if (!$Executable){ $Executable="$PSScriptRoot/../target/$Profile/depet.exe" }
$exe = (Resolve-Path -LiteralPath $Executable).Path
foreach ($key in 1,2,4,16,17,18) {
    Assert-Pet ([PetInput]::GetAsyncKeyState($key) -ge 0) 'release mouse buttons and modifier keys'
}
$oldDpi = [PetInput]::SetThreadDpiAwarenessContext(-4)
$oldCursor = [PetInput+Point]::new(0,0)
$original = [PetInput]::GetForegroundWindow()
$script:pressed = $false
$proc = $null
$pet = [IntPtr]::Zero
$form = [System.Windows.Forms.Form]::new()
try {
    Assert-Pet ([PetInput]::GetCursorPos([ref]$oldCursor)) 'read cursor'
    $form.Text = 'DePet input test'
    $area = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
    $form.StartPosition = 'Manual'
    $form.Bounds = $area
    $editor = [System.Windows.Forms.TextBox]::new()
    $editor.Multiline = $true
    $editor.BackColor = [System.Drawing.Color]::FromArgb(144,176,216)
    $script:clicks = 0
    $editor.add_MouseDown({ $script:clicks++ })
    $editor.Dock = 'Fill'
    $editor.Text = 'DePet focus and caret check'
    $form.Controls.Add($editor)
    $form.Show()
    [void][PetInput]::SetForegroundWindow($form.Handle)
    Wait-Desktop 120
    if ([PetInput]::GetForegroundWindow() -ne $form.Handle) {
        $form.TopMost = $true
        Wait-Desktop
        $area = [PetInput]::Bounds($editor.Handle)
        Move-Pointer (($area.Left+$area.Right)/2) (($area.Top+$area.Bottom)/2)
        Wait-Desktop 60
        [PetInput]::Mouse(2,$editor.Handle)
        [PetInput]::Mouse(4,0)
        Wait-Desktop
        $form.TopMost = $false
    }
    [void]$editor.Focus()
    $editor.Select(3,0)
    Wait-Desktop
    Assert-Editor
    $options = "--probe"
    if ($Live) {
        $dir = Join-Path $PSScriptRoot ("../target/test-" + [guid]::NewGuid().ToString("N"))
        [void](New-Item -ItemType Directory -Path $dir)
        $pref = Join-Path $dir "settings.json"
        '{"mode":"stay"}' | Set-Content -LiteralPath $pref -Encoding utf8NoBOM
        $options = '--data-dir "' + $dir + '"'
    }
    $proc = Start-Process -FilePath $exe -ArgumentList $options -WindowStyle Hidden -PassThru
    for ($i=0; $i -lt 50; $i++) {
        Wait-Desktop
        if ($proc.HasExited) { throw "Exited $($proc.ExitCode)" }
        $pet = [PetInput]::Find($proc.Id)
        if ($pet -ne 0) { break }
    }
    Assert-Pet ($pet -ne 0) 'visible pet'
    Wait-Desktop 350
    Assert-Editor
    if ($Live) {
        . "$PSScriptRoot/product.ps1"
        return
    }
    $r = [PetInput]::Bounds($pet)
    $side = $r.Right-$r.Left
    $jump = [Math]::Min(($side+35), ($area.Right-$r.Right-1))
    Assert-Pet ($jump -gt ($side/2+38)) 'primary screen wide enough for off-window release'
    $x = $r.Left+$side/2
    $y = $r.Top+$side/2
    Press-Pet $x $y
    Move-Pointer ($x+2) $y
    Wait-Desktop
    Release-Pointer
    Assert-Position $r.Left $r.Top
    'PASS: click with 2px jitter, focus and caret unchanged'

    Press-Pet $x $y
    Move-Pointer ($x+38) ($y+24)
    Wait-Desktop
    Assert-Position ($r.Left+38) ($r.Top+24)
    Assert-Editor
    $paw = [PetInput+Point]::new(($r.Left+38+106*$side/180),($r.Top+24+161*$side/180))
    Assert-Pet ([PetInput]::WindowFromPoint($paw) -eq $pet) 'paw extends during drag'
    Move-Pointer ($x+$jump) ($y-34)
    Release-Pointer
    Assert-Position ($r.Left+$jump) ($r.Top-34)
    Move-Pointer $x $y
    Wait-Desktop
    Assert-Position ($r.Left+$jump) ($r.Top-34)
    'PASS: fast exit, release and no stuck drag'

    Press-Pet ($x+$jump) ($y-34)
    Move-Pointer $x $y
    Wait-Desktop
    Assert-Position $r.Left $r.Top
    [void][PetInput]::PostMessageW($pet,0x1f,0,0) # WM_CANCELMODE
    Wait-Desktop
    Assert-Pet ([PetInput]::Info($pet).capture -eq 0) 'cancel releases capture'
    Move-Pointer ($x+60) $y
    Release-Pointer
    Assert-Position $r.Left $r.Top
    'PASS: cancel while dragging, no movement after cancellation'
    # Send only to the test HWND. Never lock the actual Windows session.
    foreach ($event in @(@(0x215,0),@(0x2b1,7))) {
        Press-Pet $x $y
        [void][PetInput]::PostMessageW($pet,$event[0],$event[1],0)
        Wait-Desktop
        Assert-Pet ([PetInput]::Info($pet).capture -eq 0) 'capture released on cancellation message'
        Release-Pointer
        Assert-Position $r.Left $r.Top
    }
    'PASS: simulated WM_CAPTURECHANGED and WTS_SESSION_LOCK'
    Test-Animation 3450
    $trayRect = [PetInput+Rect]::new()
    $status = [PetInput]::TrayStatus($pet,[ref]$trayRect)
    Assert-Pet ($status -eq 0) "Explorer registered notification icon"
    Invoke-Menu 1
    Assert-Editor
    $style = [PetInput]::GetWindowLongW($pet,-20)
    Assert-Pet (($style -band 0x80020) -eq 0x80020) 'layered pass-through'
    $center = [PetInput+Point]::new($x,$y)
    Assert-Pet ([PetInput]::WindowFromPoint($center) -eq $editor.Handle) 'center passes to test editor'
    Test-Animation 550
    Move-Pointer $x $y
    Wait-Desktop 80
    $before = $script:clicks
    [PetInput]::Mouse(2,$editor.Handle)
    [PetInput]::Mouse(4,0)
    Wait-Desktop
    Assert-Pet ($script:clicks -eq $before+1) "editor receives real click through pet"
    $editor.Select(3,0)
    # Shell V4 notification NIN_SELECT, ID 1.
    [void][PetInput]::PostMessageW($pet,0x8031,0,0x10400)
    Wait-Desktop 200
    Assert-Editor
    Assert-Pet ([PetInput]::WindowFromPoint($center) -eq $pet) 'center interactive after restore'
    'PASS: full pass-through and tray recovery'
    Invoke-Menu 0 -FromTray
    Assert-Pet (![PetInput]::IsWindowVisible($pet)) "hidden"
    # Simulate Explorer re-announcing its taskbar without restarting Explorer.
    $message = [PetInput]::RegisterWindowMessageW("TaskbarCreated")
    Assert-Pet ($message -ne 0) "TaskbarCreated registration"
    [void][PetInput]::PostMessageW($pet,$message,0,0)
    Wait-Desktop 300
    Assert-Pet ([PetInput]::TrayStatus($pet,[ref]$trayRect) -eq 0) "tray registration renewed"
    Assert-Pet (![PetInput]::IsWindowVisible($pet)) "still hidden"
    Assert-Editor
    Invoke-Menu 0 -FromTray
    Assert-Pet ([PetInput]::IsWindowVisible($pet)) 'visible after tray action'
    Assert-Editor
    'PASS: hide, then show via tray menu'
    Press-Pet $x $y
    Move-Pointer ($x-50) ($y+50)
    Wait-Desktop
    Release-Pointer
    Assert-Position ($r.Left-50) ($r.Top+50)
    Invoke-Menu 2 -FromTray
    Assert-Position $r.Left $r.Top
    Assert-Editor
    "PASS: recall centers pet on current work area"
    Invoke-Menu 4 -FromTray
    Assert-Pet ($proc.WaitForExit(2500)) 'process exits on menu command'
    Assert-Pet ($proc.ExitCode -eq 0) 'successful exit'
    Assert-Pet ([PetInput]::TrayStatus($pet,[ref]$trayRect) -ne 0) "icon removed after exit"
    "PASS: exit and icon removal via tray menu"
} finally {
    if ($script:pressed) { [PetInput]::Mouse(4,0) }
    if ($proc) {
        if (!$proc.HasExited) {
            if ($pet) { [void][PetInput]::PostMessageW($pet,0x10,0,0) }
            if (!$proc.WaitForExit(2000)) { $proc.Kill(); $proc.WaitForExit() }
        }
        $proc.Dispose()
    }
    $form.Close()
    $form.Dispose()
    [void][PetInput]::SetCursorPos($oldCursor.X,$oldCursor.Y)
    [void][PetInput]::SetForegroundWindow($original)
    [void][PetInput]::SetThreadDpiAwarenessContext($oldDpi)
}
