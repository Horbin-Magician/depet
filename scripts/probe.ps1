# Run on an unlocked Windows desktop. No synthetic clicks or keyboard input.
$ErrorActionPreference = 'Stop'
if (-not ('DePetCheck' -as [type])) {
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class DePetCheck {
    public delegate bool Visit(IntPtr h, IntPtr p);
    [DllImport("user32")] static extern bool EnumWindows(Visit v, IntPtr p);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out Rect r);
    [DllImport("user32")] static extern IntPtr WindowFromPoint(Point pt);
    [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32")] static extern int GetWindowLongW(IntPtr h, int index);
    struct Rect { public int l,t,r,b; }
    struct Point { public int x,y; public Point(int a,int b){x=a;y=b;} }
    public static string Inspect(uint id) {
        string result = "";
        EnumWindows(delegate(IntPtr h,IntPtr unused) {
            uint pid; Rect r;
            GetWindowThreadProcessId(h,out pid);
            if (pid!=id || !IsWindowVisible(h) || !GetWindowRect(h,out r)) return true;
            int w=r.r-r.l, height=r.b-r.t;
            if (w<80 || height<80) return true;
            bool center=WindowFromPoint(new Point(r.l+w/2,r.t+height/2))==h;
            bool corner=WindowFromPoint(new Point(r.l+5,r.t+5))==h;
            int style=GetWindowLongW(h,-20);
            result=String.Format("size={0}x{1} center={2} corner={3} topmost={4} noActivate={5}",w,height,center,corner,(style&8)!=0,(style&0x08000000)!=0);
            return false;
        },IntPtr.Zero);
        return result;
    }
}
"@
}
$exe = (Resolve-Path "$PSScriptRoot/../target/debug/depet.exe").Path
foreach ($mode in '--raw','--clip') {
    $before = [DePetCheck]::GetForegroundWindow()
    $process = Start-Process -FilePath $exe -ArgumentList $mode -WindowStyle Hidden -PassThru
    try {
        for ($i=0; $i -lt 40; $i++) {
            Start-Sleep -Milliseconds 250
            if ($process.HasExited) { throw "Probe exited $($process.ExitCode)" }
            $info = [DePetCheck]::Inspect($process.Id)
            if ($info) { break }
        }
        if (!$info) { throw 'No visible probe within 10 seconds' }
        Start-Sleep -Milliseconds 500
        $info = [DePetCheck]::Inspect($process.Id)
        $same = $before -eq [DePetCheck]::GetForegroundWindow()
        "$mode $info foregroundUnchanged=$same"
        if ($mode -eq '--clip' -and ($info -notlike '*center=True corner=False topmost=True noActivate=True' -or !$same)) {
            throw 'Clipped probe did not pass'
        }
    } finally {
        if (!$process.HasExited) { $process.Kill(); $process.WaitForExit() }
        $process.Dispose()
    }
}
