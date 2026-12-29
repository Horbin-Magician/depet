# No synthetic input. Run on an unlocked desktop with the center unobstructed.
param(
    [ValidateSet('debug','release')] [string]$Profile = 'debug',
    [ValidateRange(4,3600)] [int]$Seconds = 4,
    [string]$Executable
)
$ErrorActionPreference = 'Stop'
if (!('PetInput' -as [type])) { Add-Type -Path "$PSScriptRoot/PetInput.cs" }
if (!$Executable){ $Executable="$PSScriptRoot/../target/$Profile/depet.exe" }
$exe = (Resolve-Path -LiteralPath $Executable).Path

function Test-Window([string]$Mode) {
    $before = [PetInput]::GetForegroundWindow()
    $pet = [IntPtr]::Zero
    $proc = Start-Process -FilePath $exe -ArgumentList $Mode -WindowStyle Hidden -PassThru
    try {
        for ($i=0; $i -lt 50; $i++) {
            Start-Sleep -Milliseconds 150
            if ($proc.HasExited) { throw "Probe exited $($proc.ExitCode)" }
            $pet = [PetInput]::Find($proc.Id)
            if ($pet -ne 0) { break }
        }
        if (!$pet) { throw 'No visible pet window' }
        Start-Sleep -Milliseconds 600
        $r = [PetInput]::Bounds($pet)
        $w = $r.Right - $r.Left
        $h = $r.Bottom - $r.Top
        $dpi = [PetInput]::GetDpiForWindow($pet)
        $style = [PetInput]::GetWindowLongW($pet,-20)
        $center = [PetInput+Point]::new(($r.Left+$w/2),($r.Top+$h/2))
        $corner = [PetInput+Point]::new(($r.Left+5),($r.Top+5))
        # A fixed screen point crossed by the 3D tail throughout its swing.
        $tip = [PetInput+Point]::new(($r.Left+146*$w/180),($r.Top+70*$h/180))
        $same = $before -eq [PetInput]::GetForegroundWindow()
        $blocked = [PetInput]::WindowFromPoint($corner) -eq $pet
        $solid = [PetInput]::WindowFromPoint($center) -eq $pet
        $topmost = ($style -band 8) -ne 0
        $passive = ($style -band 0x08000000) -ne 0
        "$Mode size=${w}x${h} dpi=$dpi center=$solid corner=$blocked topmost=$topmost noActivate=$passive foregroundUnchanged=$same"
        if (!$same -or !$solid -or !$topmost -or !$passive -or $blocked -ne ($Mode -eq '--raw')) {
            throw "Window check failed for $Mode"
        }
        if ($Mode -eq '--clip') {
            $watch = [System.Diagnostics.Stopwatch]::StartNew()
            $start = [PetInput]::GetGuiResources($proc.Handle,0)
            $hits = $misses = 0
            do {
                if ($proc.HasExited) { throw 'Unexpected process exit' }
                if ([PetInput]::WindowFromPoint($center) -ne $pet) { throw 'Center no longer hits pet' }
                if ([PetInput]::WindowFromPoint($tip) -eq $pet) { $hits++ } else { $misses++ }
                Start-Sleep -Milliseconds 35
            } while ($watch.Elapsed.TotalSeconds -lt $Seconds)
            $finish = [PetInput]::GetGuiResources($proc.Handle,0)
            "tailHits=$hits tailMisses=$misses GDI=$start->$finish duration=${Seconds}s"
            if ($hits -eq 0 -or $misses -eq 0) { throw 'Tail region failed to move' }
            if ($finish -gt $start + 8) { throw 'GDI count grew unexpectedly' }
        }
    } finally {
        if (!$proc.HasExited) {
            if ($pet) { [void][PetInput]::PostMessageW($pet,0x10,0,0) }
            if (!$proc.WaitForExit(2500)) {
                $proc.Kill()
                $proc.WaitForExit()
                $proc.Dispose()
                throw 'Pet did not exit on WM_CLOSE'
            }
        }
        $exitCode = $proc.ExitCode
        $proc.Dispose()
        if ($exitCode -ne 0) { throw "Unexpected exit code $exitCode" }
    }
}
$oldDpi = [PetInput]::SetThreadDpiAwarenessContext(-4)
try {
    Test-Window '--raw'
    Test-Window '--clip'
} finally {
    [void][PetInput]::SetThreadDpiAwarenessContext($oldDpi)
}
