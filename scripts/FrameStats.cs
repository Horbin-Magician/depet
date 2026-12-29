// Summarize the interval between actual, consecutive GPUI renders.
// Include missed frames, not just intervals close to the requested rate.
using System;
using System.Collections.Generic;
using System.IO;
public sealed class FrameStats {
    public long Frames {get; private set;}
    public double Fps {get; private set;}
    public double P50Ms {get; private set;}
    public double P95Ms {get; private set;}
    public double P99Ms {get; private set;}
    public double LongestMs {get; private set;}
    public static FrameStats Read(string path, double from, double to) {
        var samples = new List<int>();
        long duration = 0;
        foreach (string line in File.ReadLines(path)) {
            var fields=line.Split(',');
            long end, us;
            if (fields.Length != 3 || !Int64.TryParse(fields[0],out end)
                || !Int64.TryParse(fields[1],out us) || end-us < from*1000000 || end>to*1000000) continue;
            samples.Add((int)Math.Min(Int32.MaxValue,us));
            duration+=us;
        }
        if(samples.Count<2 || duration==0)throw new InvalidDataException("No render samples in requested interval.");
        samples.Sort();
        var n=samples.Count;
        return new FrameStats {
            Frames=n, Fps=Math.Round(1000000.0*n/duration,2),
            P50Ms=samples[(int)Math.Ceiling(n*0.50)-1]/1000.0,
            P95Ms=samples[(int)Math.Ceiling(n*0.95)-1]/1000.0,
            P99Ms=samples[(int)Math.Ceiling(n*0.99)-1]/1000.0,
            LongestMs=samples[n-1]/1000.0
        };
    }
}
