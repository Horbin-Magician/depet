// Compare a snapshot of the actual window region with the rendered silhouette.
// Only called while our own test canvas and DePet cover the capture rectangle.
using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
public sealed class Contour {
    [DllImport("gdi32")] static extern IntPtr CreateRectRgn(int l,int t,int r,int b);
    [DllImport("user32")] static extern int GetWindowRgn(IntPtr w, IntPtr r);
    [DllImport("gdi32")] static extern bool EqualRgn(IntPtr a, IntPtr b);
    [DllImport("gdi32")] static extern bool PtInRegion(IntPtr r,int x,int y);
    [DllImport("gdi32")] static extern bool DeleteObject(IntPtr h);
    public int Drawn, Hit, InvisibleBeyond2, OutsideBeyond2;
    static bool Near(bool[] pixels,int n,int x,int y) {
        for(int dy=-2;dy<=2;dy++)for(int dx=-2;dx<=2;dx++) {
            if (dx*dx+dy*dy>4 || y+dy<0 || x+dx<0 || y+dy>=n || x+dx>=n)continue;
            if(pixels[(y+dy)*n+x+dx])return true;
        }
        return false;
    }
    public static Contour Sample(IntPtr window, int left, int top, int side, int background){
        var before = CreateRectRgn(0,0,1,1);
        var after = CreateRectRgn(0,0,1,1);
        try {
            using(var b=new Bitmap(side,side,PixelFormat.Format32bppRgb)){
                using(var g=Graphics.FromImage(b)){
                    if (GetWindowRgn(window,before)<2)return null;
                    g.CopyFromScreen(left,top,0,0,b.Size);
                    if (GetWindowRgn(window,after)<2 || !EqualRgn(before,after))return null;
                }
                var bits=b.LockBits(new Rectangle(0,0,side,side),ImageLockMode.ReadOnly,b.PixelFormat);
                var values=new int[side*side];
                Marshal.Copy(bits.Scan0,values,0,values.Length);
                b.UnlockBits(bits);
                int r=(background>>16)&255,green=(background>>8)&255,blue=background&255;
                var drawn=new bool[values.Length];var hit=new bool[values.Length];
                var m=new Contour();
                for (int i=0;i<values.Length;++i){
                    int v=values[i];
                    int d=Math.Max(Math.Abs(((v>>16)&255)-r), Math.Max(Math.Abs(((v>>8)&255)-green),Math.Abs((v&255)-blue)));
                    if (drawn[i]=d>=6)++m.Drawn;
                    if (hit[i]=PtInRegion(before,i%side,i/side))++m.Hit;
                }
                for(int i=0;i<values.Length;++i) {
                    if (hit[i] && !drawn[i] && !Near(drawn,side,i%side,i/side))++m.InvisibleBeyond2;
                    if (drawn[i] && !hit[i] && !Near(hit,side,i%side,i/side))++m.OutsideBeyond2;
                }
                return m;
            }
        } finally { DeleteObject(before); DeleteObject(after); }
    }
}
