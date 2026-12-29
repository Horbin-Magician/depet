// Win32 bindings for the Windows desktop tests.
using System;
using System.Runtime.InteropServices;
public static class PetInput {
    // PROCESS_MEMORY_COUNTERS_EX2, available on the Windows 11 benchmark host.
    [StructLayout(LayoutKind.Sequential)]
    struct Memory {
        public uint size, faults;
        public UIntPtr peak, workingSet, peakPaged, paged, peakNonPaged, nonPaged,
            pagefile, peakPagefile, privateBytes, privateWorkingSet;
        public ulong sharedCommit;
    }
    [DllImport("kernel32")] static extern bool K32GetProcessMemoryInfo(IntPtr process,ref Memory mem,uint size);
    public static ulong PrivateSet(IntPtr process) {
        var m = new Memory {size=(uint)Marshal.SizeOf<Memory>()};
        return K32GetProcessMemoryInfo(process, ref m, m.size) ? m.privateWorkingSet.ToUInt64() : 0;
    }
    [StructLayout(LayoutKind.Sequential)]
    public struct Rect { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)]
    public struct Point {
        public int X, Y;
        public Point(int x,int y) {X=x; Y=y;}
    }
    [StructLayout(LayoutKind.Sequential)]
    struct MouseInput {
        public uint type;
        public Payload mouse;
    }
    [StructLayout(LayoutKind.Sequential)]
    struct Payload {
        public int dx, dy;
        public uint data, flags, time;
        public UIntPtr extra;
    }
    [StructLayout(LayoutKind.Sequential)]
    public struct ThreadInfo {
        public int size, flags;
        public IntPtr active, focus, capture, menuOwner, moveSize, caret;
        public Rect caretRect;
    }
    [StructLayout(LayoutKind.Sequential)]
    struct TrayId {
        public int size;
        public IntPtr hwnd;
        public uint id;
        public Guid guid;
    }
    [StructLayout(LayoutKind.Sequential)]
    struct MenuInfo {
        public int size;
        public Rect rect;
        public IntPtr menu, menuWindow;
        public int flags;
    }
    [DllImport("user32")] public static extern uint GetGuiResources(IntPtr process, uint flags);
    [DllImport("user32")] public static extern uint GetDpiForWindow(IntPtr hwnd);
    [DllImport("user32")] public static extern bool RegisterHotKey(IntPtr hwnd, int id, uint mods, uint key);
    [DllImport("user32")] public static extern bool UnregisterHotKey(IntPtr hwnd, int id);
    [DllImport("user32")] static extern bool ClientToScreen(IntPtr hwnd, ref Point p);
    [DllImport("user32")] static extern bool GetClientRect(IntPtr hwnd, out Rect r);
    public static Rect Client(IntPtr hwnd) {
        Point tl = new Point();
        Rect r;
        if (!ClientToScreen(hwnd, ref tl) || !GetClientRect(hwnd, out r)) throw new Exception("No client");
        return new Rect {Left=tl.X, Top=tl.Y, Right=tl.X+r.Right, Bottom=tl.Y+r.Bottom};
    }
    [DllImport("user32")] public static extern int GetWindowLongW(IntPtr h, int index);
    [DllImport("user32")] public static extern uint RegisterWindowMessageW([MarshalAs(UnmanagedType.LPWStr)] string name);
    [DllImport("user32")] static extern bool GetMenuBarInfo(IntPtr h, int objId, int item, ref MenuInfo info);
    [DllImport("user32")] static extern bool GetMenuItemRect(IntPtr h, IntPtr menu, int index, out Rect r);
    [DllImport("user32")] static extern int GetClassNameW(IntPtr h, [Out] [MarshalAs(UnmanagedType.LPWStr)] System.Text.StringBuilder name, int capacity);
    [DllImport("shell32")] static extern int Shell_NotifyIconGetRect(ref TrayId icon, out Rect r);
    public static int TrayStatus(IntPtr hwnd, out Rect r) {
        var key = new TrayId {size=Marshal.SizeOf<TrayId>(), hwnd=hwnd, id=1};
        return Shell_NotifyIconGetRect(ref key,out r);
    }
    public static IntPtr MenuWindow(uint id) {
        IntPtr result = IntPtr.Zero;
        EnumWindows(delegate(IntPtr h, IntPtr unused) {
            uint pid;
            GetWindowThreadProcessId(h,out pid);
            if (pid!=id || !IsWindowVisible(h)) return true;
            var name = new System.Text.StringBuilder(64);
            GetClassNameW(h,name,64);
            if (name.ToString()!="#32768") return true;
            result=h;
            return false;
        },IntPtr.Zero);
        return result;
    }
    public static Rect Item(IntPtr popup,int index) {
        var info = new MenuInfo {size=Marshal.SizeOf<MenuInfo>()};
        Rect r;
        if (!GetMenuBarInfo(popup,-4,0,ref info) ||
            !GetMenuItemRect(IntPtr.Zero,info.menu,index,out r)) throw new Exception("No menu item "+index);
        return r;
    }
    delegate bool Visit(IntPtr h, IntPtr p);
    [DllImport("user32")] static extern bool EnumWindows(Visit v, IntPtr p);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32")] static extern int GetWindowRgnBox(IntPtr h, out Rect r);
    public static double SilhouetteCenter(IntPtr h) {
        Rect r;
        if (GetWindowRgnBox(h, out r) < 2) throw new Exception("Missing pet silhouette");
        var client=Client(h);
        return (r.Left+r.Right)*0.5/(client.Right-client.Left);
    }
    [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out Rect r);
    [DllImport("user32")] static extern bool GetGUIThreadInfo(uint tid, ref ThreadInfo info);
    [DllImport("user32")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr dpi);
    [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32")] public static extern bool SetForegroundWindow(IntPtr hwnd);
    [DllImport("user32")] public static extern bool SetWindowPos(IntPtr hwnd, IntPtr after, int left, int top, int width, int height, uint flags);
    [DllImport("user32")] public static extern IntPtr WindowFromPoint(Point p);
    [DllImport("user32")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32")] public static extern bool GetCursorPos(out Point pos);
    [DllImport("user32")] public static extern short GetAsyncKeyState(int key);
    [DllImport("user32")] public static extern bool PostMessageW(IntPtr h, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32")] static extern uint SendInput(uint count, ref MouseInput input, int size);
    public static IntPtr Other(uint id, IntPtr pet, int minWidth, int maxWidth) {
        IntPtr result=IntPtr.Zero;
        EnumWindows(delegate(IntPtr h,IntPtr unused) {
            uint pid; Rect r;
            GetWindowThreadProcessId(h,out pid);
            if (h==pet || pid!=id || !IsWindowVisible(h) || !GetWindowRect(h,out r)) return true;
            int width=r.Right-r.Left;
            if (width<minWidth || width>maxWidth) return true;
            result=h;
            return false;
        },IntPtr.Zero);
        return result;
    }
    public static IntPtr Find(uint id) {
        IntPtr result = IntPtr.Zero;
        EnumWindows(delegate(IntPtr h, IntPtr unused) {
            uint pid; Rect r;
            GetWindowThreadProcessId(h, out pid);
            if (pid != id || !IsWindowVisible(h) || !GetWindowRect(h,out r)) return true;
            if (r.Right-r.Left<80 || r.Bottom-r.Top<80) return true;
            result=h;
            return false;
        }, IntPtr.Zero);
        return result;
    }
    public static ThreadInfo Info(IntPtr h) {
        uint pid;
        uint tid = GetWindowThreadProcessId(h, out pid);
        var info = new ThreadInfo {size = Marshal.SizeOf<ThreadInfo>()};
        if (tid == 0 || !GetGUIThreadInfo(tid,ref info)) throw new Exception("No GUI thread");
        return info;
    }
    public static Rect Bounds(IntPtr h) {
        Rect r;
        if (!GetWindowRect(h,out r)) throw new Exception("No window");
        return r;
    }
    public static void Mouse(uint flags, IntPtr required) {
        if (required != IntPtr.Zero) {
            Point p;
            if (!GetCursorPos(out p) || WindowFromPoint(p) != required)
                throw new Exception("Input target changed");
        }
        var input = new MouseInput { mouse=new Payload { flags=flags } };
        if (SendInput(1,ref input,Marshal.SizeOf<MouseInput>()) != 1)
            throw new Exception("SendInput failed");
    }
}
