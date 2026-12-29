# Measure an existing release binary without touching the user's preferences.
# A private copy allows further builds while the sample is running.
param(
    [ValidateSet('idle','walk','motion','play','sleep','mixed')][string[]]$Scenario=@('idle','walk','motion','play','sleep'),
    [ValidateRange(5,86400)][int]$Seconds=300,
    [ValidateRange(0,3600)][int]$Warmup=60,
    [ValidateRange(1,300)][int]$Interval=5,
    [string]$Output,
    [string]$Executable
)
$ErrorActionPreference='Stop'
if (!$Executable) {$Executable="$PSScriptRoot/../target/release/depet.exe"}
if (!$Output) {$Output=Join-Path "$PSScriptRoot/../target" ("bench-" + (Get-Date -Format 'yyyyMMdd-HHmmss'))}
if (!('PetInput' -as [type])){Add-Type -Path "$PSScriptRoot/PetInput.cs"}
if (!('FrameStats' -as [type])){Add-Type -Path "$PSScriptRoot/FrameStats.cs"}
$root=(New-Item -ItemType Directory -Path $Output).FullName
$exe=Join-Path $root 'depet.exe'
Copy-Item -LiteralPath $Executable -Destination $exe
$environment=[ordered]@{
    startedUtc=(Get-Date -AsUTC -Format o)
    sha256=(Get-FileHash -LiteralPath $exe).Hash
    os=(Get-CimInstance Win32_OperatingSystem | Select-Object Caption,Version,BuildNumber)
    cpu=(Get-CimInstance Win32_Processor|Select-Object Name,NumberOfLogicalProcessors)
    display=(Get-CimInstance Win32_VideoController | Select-Object Name,CurrentHorizontalResolution,CurrentVerticalResolution,CurrentRefreshRate,DriverVersion)
    power=(powercfg /GetActiveScheme)
    scenarios=$Scenario
    seconds=$Seconds
    warmup=$Warmup
    interval=$Interval
}
$environment | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath "$root/host.json" -Encoding utf8NoBOM
"Output = $root"
$oldDpi=[PetInput]::SetThreadDpiAwarenessContext(-4)
function Read-Resources($process,$timer) {
    $process.Refresh()
    if($process.HasExited){throw "Unexpected exit $($process.ExitCode)"}
    $private=[PetInput]::PrivateSet($process.Handle)
    if(!$private) {
        $counters=Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$($process.Id)"
        $private=$counters.WorkingSetPrivate
    }
    if(!$private){ throw 'Private working set unavailable' }
    [PSCustomObject]@{
        Elapsed=[Math]::Round($timer.Elapsed.TotalSeconds,3)
        CpuSeconds=$process.TotalProcessorTime.TotalSeconds
        PrivateWS=[Math]::Round($private/1MB,3)
        WS=[Math]::Round($process.WorkingSet64/1MB,3)
        PrivateBytes=[Math]::Round($process.PrivateMemorySize64/1MB,3)
        GDI=[PetInput]::GetGuiResources($process.Handle,0)
        USER=[PetInput]::GetGuiResources($process.Handle,1)
        Handles=$process.HandleCount
        Visible=[PetInput]::IsWindowVisible($hwnd)
    }
}
function Wait-Sample($timer,[double]$until,$process){
    $remaining=[Math]::Ceiling(($until-$timer.Elapsed.TotalSeconds)*1000)
    if ($remaining -gt 0 -and $process.WaitForExit([int]$remaining)) {throw "Exited at $until seconds"}
}
function Measure-Scene([string]$name){
    $dir=(New-Item -ItemType Directory -Path "$root/$name").FullName
    $hwnd=[IntPtr]::Zero
    $proc=Start-Process -FilePath $exe -ArgumentList ('--data-dir "'+$dir+'" --benchmark '+$name) -WindowStyle Hidden -PassThru
    $timer=[Diagnostics.Stopwatch]::StartNew()
    try {
        while($timer.Elapsed.TotalSeconds -lt 6) {
            if($proc.HasExited){throw 'Failed to launch benchmark'}
            $hwnd=[PetInput]::Find($proc.Id)
            if($hwnd -ne 0){break}
            Start-Sleep -Milliseconds 50
        }
        if($hwnd -eq 0){throw 'Missing pet window'}
        Start-Sleep -Milliseconds 400
        if (([PetInput]::GetWindowLongW($hwnd,-20) -band 0x28) -ne 0x20) { throw 'Expected passive background window' }
        $dpi=[PetInput]::GetDpiForWindow($hwnd)
        "$name pid=$($proc.Id) dpi=$dpi warmup=$Warmup s sample=$Seconds s"
        $timer.Restart()
        Wait-Sample $timer $Warmup $proc
        $first=Read-Resources $proc $timer
        $first|Export-Csv -LiteralPath "$dir/resources.csv" -NoTypeInformation
        for($t=[Math]::Min($Interval,$Seconds);;$t=[Math]::Min($t+$Interval,$Seconds)){
            Wait-Sample $timer ($Warmup+$t) $proc
            $last=Read-Resources $proc $timer
            $last|Export-Csv -LiteralPath "$dir/resources.csv" -NoTypeInformation -Append
            if($t -ge $Seconds){break}
        }
    } finally {
        if(!$proc.HasExited -and $hwnd -ne 0){[void][PetInput]::PostMessageW($hwnd,0x10,0,0)}
        if(!$proc.WaitForExit(3500)){$proc.Kill();$proc.WaitForExit()}
        $code=$proc.ExitCode
        $proc.Dispose()
    }
    if($code -ne 0){throw "Unclean exit $code"}
    $cpu=($last.CpuSeconds-$first.CpuSeconds)/($last.Elapsed-$first.Elapsed)/[Environment]::ProcessorCount*100
    $samples=Import-Csv -LiteralPath "$dir/resources.csv"
    $frames=[FrameStats]::Read("$dir/frames.csv",$Warmup,($Warmup+$Seconds))
    $stats=[ordered]@{
        scene=$name; dpi=$dpi; elapsed=[Math]::Round($last.Elapsed-$first.Elapsed,2)
        cpuPercent=[Math]::Round($cpu,4)
        privateMiB=($samples|Measure-Object PrivateWS -Minimum -Maximum -Average | Select-Object Minimum,Average,Maximum)
        gdi=($samples|Measure-Object GDI -Minimum -Maximum| Select-Object Minimum,Maximum)
        user=($samples|Measure-Object USER -Minimum -Maximum| Select-Object Minimum,Maximum)
        handles=($samples|Measure-Object Handles -Minimum -Maximum| Select-Object Minimum,Maximum)
        hiddenSamples=@($samples|Where-Object Visible -eq 'False').Count
        first=$first; last=$last; render=$frames
    }
    $stats|ConvertTo-Json -Depth 5|Set-Content -LiteralPath "$dir/report.json" -Encoding utf8NoBOM
    "Measured $name CPU=$($stats.cpuPercent)% private peak=$($stats.privateMiB.Maximum)MiB GDI=$($stats.gdi.Minimum)..$($stats.gdi.Maximum) FPS=$($frames.Fps) P95=$($frames.P95Ms)ms"
    if($stats.privateMiB.Maximum -ge 100 -or ($name -eq 'idle' -and $stats.cpuPercent -ge 1) -or
       ($name -in 'motion','play' -and $frames.P95Ms -gt 20)){
        Write-Warning "Performance target missed for $name. Inspect $dir/report.json."
    }
}
try {
    foreach($name in $Scenario){Measure-Scene $name}
    (Get-Date -AsUTC -Format o)|Set-Content -LiteralPath "$root/completed.txt"
}finally{
    [void][PetInput]::SetThreadDpiAwarenessContext($oldDpi)
}
