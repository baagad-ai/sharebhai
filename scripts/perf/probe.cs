using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public static class Probe
{
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct PROCESSENTRY32
    {
        public uint dwSize;
        public uint cntUsage;
        public uint th32ProcessID;
        public IntPtr th32DefaultHeapID;
        public uint th32ModuleID;
        public uint cntThreads;
        public uint th32ParentProcessID;
        public int pcPriClassBase;
        public uint dwFlags;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)]
        public string szExeFile;
    }

    [StructLayout(LayoutKind.Sequential)]
    struct PMCEX
    {
        public uint cb;
        public uint PageFaultCount;
        public UIntPtr PeakWorkingSetSize;
        public UIntPtr WorkingSetSize;
        public UIntPtr QuotaPeakPagedPoolUsage;
        public UIntPtr QuotaPagedPoolUsage;
        public UIntPtr QuotaPeakNonPagedPoolUsage;
        public UIntPtr QuotaNonPagedPoolUsage;
        public UIntPtr PagefileUsage;
        public UIntPtr PeakPagefileUsage;
        public UIntPtr PrivateUsage;
    }

    delegate bool EnumProc(IntPtr hwnd, IntPtr lparam);

    [DllImport("kernel32.dll", SetLastError = true)]
    static extern IntPtr CreateToolhelp32Snapshot(uint flags, uint pid);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
    static extern bool Process32FirstW(IntPtr snap, ref PROCESSENTRY32 e);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
    static extern bool Process32NextW(IntPtr snap, ref PROCESSENTRY32 e);
    [DllImport("kernel32.dll")]
    static extern bool CloseHandle(IntPtr h);
    [DllImport("kernel32.dll")]
    static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
    [DllImport("kernel32.dll")]
    static extern bool GetProcessTimes(IntPtr h, out long c, out long e, out long k, out long u);
    [DllImport("kernel32.dll")]
    static extern bool QueryProcessCycleTime(IntPtr h, out ulong cycles);
    [DllImport("kernel32.dll", EntryPoint = "K32GetProcessMemoryInfo")]
    static extern bool GetProcessMemoryInfo(IntPtr h, out PMCEX c, uint cb);
    [DllImport("user32.dll")]
    static extern bool EnumWindows(EnumProc cb, IntPtr lparam);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern int GetWindowTextW(IntPtr hwnd, StringBuilder sb, int max);
    [DllImport("user32.dll")]
    static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")]
    static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("iphlpapi.dll", SetLastError = true)]
    static extern uint GetExtendedTcpTable(IntPtr table, ref int size, bool order, int af, int cls, uint reserved);

    sealed class Proc
    {
        public uint Pid;
        public uint Ppid;
        public string Name;
    }

    static List<Proc> Snapshot()
    {
        var list = new List<Proc>();
        IntPtr snap = CreateToolhelp32Snapshot(2, 0);
        if (snap == IntPtr.Zero || snap == new IntPtr(-1)) return list;
        var e = new PROCESSENTRY32();
        e.dwSize = (uint)Marshal.SizeOf(typeof(PROCESSENTRY32));
        if (Process32FirstW(snap, ref e))
        {
            do
            {
                list.Add(new Proc { Pid = e.th32ProcessID, Ppid = e.th32ParentProcessID, Name = e.szExeFile });
            } while (Process32NextW(snap, ref e));
        }
        CloseHandle(snap);
        return list;
    }

    static List<Proc> Tree(List<Proc> all, uint root)
    {
        var byParent = new Dictionary<uint, List<Proc>>();
        Proc rootProc = null;
        foreach (var p in all)
        {
            if (p.Pid == root) rootProc = p;
            List<Proc> kids;
            if (!byParent.TryGetValue(p.Ppid, out kids))
            {
                kids = new List<Proc>();
                byParent[p.Ppid] = kids;
            }
            kids.Add(p);
        }
        var result = new List<Proc>();
        if (rootProc == null) return result;
        var seen = new HashSet<uint>();
        var queue = new Queue<Proc>();
        queue.Enqueue(rootProc);
        seen.Add(rootProc.Pid);
        while (queue.Count > 0)
        {
            var p = queue.Dequeue();
            result.Add(p);
            List<Proc> kids;
            if (byParent.TryGetValue(p.Pid, out kids))
            {
                foreach (var k in kids)
                {
                    if (k.Pid != 0 && seen.Add(k.Pid)) queue.Enqueue(k);
                }
            }
        }
        return result;
    }

    static bool Alive(uint pid)
    {
        IntPtr h = OpenProcess(0x1000, false, pid);
        if (h == IntPtr.Zero) return false;
        long c, e, k, u;
        bool ok = GetProcessTimes(h, out c, out e, out k, out u);
        CloseHandle(h);
        if (!ok) return false;
        return e == 0;
    }

    static long NowMs()
    {
        return DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
    }

    static void Emit(string line)
    {
        Console.Out.WriteLine(line);
        Console.Out.Flush();
    }

    public static void Run(uint root, uint parent, int interval)
    {
        var clock = Stopwatch.StartNew();
        long tick = 0;
        while (true)
        {
            if (parent != 0 && !Alive(parent)) return;
            var procs = Tree(Snapshot(), root);
            var sb = new StringBuilder();
            sb.Append("{\"t\":").Append(NowMs()).Append(",\"p\":[");
            bool first = true;
            foreach (var p in procs)
            {
                IntPtr h = OpenProcess(0x1000, false, p.Pid);
                if (h == IntPtr.Zero) continue;
                PMCEX m;
                long c, e, k, u;
                bool okMem = GetProcessMemoryInfo(h, out m, (uint)Marshal.SizeOf(typeof(PMCEX)));
                bool okCpu = GetProcessTimes(h, out c, out e, out k, out u);
                ulong cyc;
                if (!QueryProcessCycleTime(h, out cyc)) cyc = 0;
                CloseHandle(h);
                if (!okMem || !okCpu) continue;
                if (!first) sb.Append(',');
                first = false;
                long cpuMs = (k + u) / 10000;
                sb.Append('[').Append(p.Pid).Append(",\"").Append(p.Name).Append("\",")
                  .Append((long)m.WorkingSetSize).Append(',').Append((long)m.PrivateUsage).Append(',')
                  .Append(cpuMs).Append(',').Append(cyc).Append(']');
            }
            sb.Append("]}");
            Emit(sb.ToString());
            tick++;
            long wait = tick * interval - clock.ElapsedMilliseconds;
            if (wait > 0) Thread.Sleep((int)wait);
        }
    }

    static ushort PortOf(uint raw)
    {
        return (ushort)(((raw & 0xFF) << 8) | ((raw >> 8) & 0xFF));
    }

    static bool HasConnection(HashSet<uint> pids, uint exclude, int port)
    {
        int size = 0;
        GetExtendedTcpTable(IntPtr.Zero, ref size, false, 2, 5, 0);
        IntPtr buf = Marshal.AllocHGlobal(size + 4096);
        try
        {
            size += 4096;
            if (GetExtendedTcpTable(buf, ref size, false, 2, 5, 0) != 0) return false;
            int n = Marshal.ReadInt32(buf);
            for (int i = 0; i < n; i++)
            {
                IntPtr row = IntPtr.Add(buf, 4 + i * 24);
                uint state = (uint)Marshal.ReadInt32(row, 0);
                uint rport = (uint)Marshal.ReadInt32(row, 16);
                uint owner = (uint)Marshal.ReadInt32(row, 20);
                if (state == 5 && PortOf(rport) == port && owner != exclude && pids.Contains(owner)) return true;
            }
            return false;
        }
        finally
        {
            Marshal.FreeHGlobal(buf);
        }
    }

    static bool HasWindow(HashSet<uint> pids, string title)
    {
        bool found = false;
        EnumWindows((hwnd, l) =>
        {
            uint pid;
            GetWindowThreadProcessId(hwnd, out pid);
            if (!pids.Contains(pid) || !IsWindowVisible(hwnd)) return true;
            var sb = new StringBuilder(256);
            GetWindowTextW(hwnd, sb, 256);
            if (sb.ToString() == title)
            {
                found = true;
                return false;
            }
            return true;
        }, IntPtr.Zero);
        return found;
    }

    public static void Watch(string image, int port, string title, int timeoutMs)
    {
        Emit("{\"event\":\"ready\",\"t\":" + NowMs() + "}");
        var clock = Stopwatch.StartNew();
        uint root = 0;
        bool window = false, conn = false;
        while (clock.ElapsedMilliseconds < timeoutMs)
        {
            var all = Snapshot();
            if (root == 0)
            {
                foreach (var p in all)
                {
                    if (string.Equals(p.Name, image, StringComparison.OrdinalIgnoreCase))
                    {
                        root = p.Pid;
                        Emit("{\"event\":\"proc\",\"t\":" + NowMs() + ",\"pid\":" + root + "}");
                        break;
                    }
                }
            }
            if (root != 0)
            {
                var pids = new HashSet<uint>();
                foreach (var p in Tree(all, root)) pids.Add(p.Pid);
                if (!window && HasWindow(pids, title))
                {
                    window = true;
                    Emit("{\"event\":\"window\",\"t\":" + NowMs() + "}");
                }
                if (!conn && HasConnection(pids, root, port))
                {
                    conn = true;
                    Emit("{\"event\":\"conn\",\"t\":" + NowMs() + "}");
                }
                if (window && conn) break;
            }
            Thread.Sleep(5);
        }
        Emit("{\"event\":\"done\",\"t\":" + NowMs() + "}");
    }
}
