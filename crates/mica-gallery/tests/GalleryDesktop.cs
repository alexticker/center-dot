// Loaded by gallery-isolated.ps1. The observer stays on the input desktop.
// Both the UIA client and the Gallery get an explicit, non-input desktop.
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using Microsoft.Win32.SafeHandles;

public static class GalleryDesktop
{
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct Startup {
        public int size;
        public string reserved, desktop, title;
        public int x, y, width, height, columns, rows, fill, flags;
        public short show, reservedSize;
        public IntPtr reservedData, stdin, stdout, stderr;
    }
    [StructLayout(LayoutKind.Sequential)]
    struct Child { public IntPtr process, thread; public int pid, tid; }
    [StructLayout(LayoutKind.Sequential)]
    struct JobLimits {
        public long processTime, jobTime;
        public uint flags;
        public UIntPtr minWorkingSet, maxWorkingSet;
        public uint processLimit;
        public UIntPtr affinity;
        public uint priority, scheduling;
        public ulong readOps, writeOps, otherOps, readBytes, writeBytes, otherBytes;
        public UIntPtr processMemory, jobMemory, peakProcess, peakJob;
    }
    [StructLayout(LayoutKind.Sequential)]
    struct Point { public int x, y; }
    [StructLayout(LayoutKind.Sequential)]
    struct Gui {
        public int size, flags;
        public IntPtr active, focus, capture, menu, move, caret;
        public int left, top, right, bottom;
    }

    const string User = "user32.dll", Kernel = "kernel32.dll";
    [DllImport(User, SetLastError=true, CharSet=CharSet.Unicode)]
    static extern IntPtr CreateDesktop(string name, IntPtr device, IntPtr mode, int flags, int access, IntPtr security);
    [DllImport(User, SetLastError=true)] static extern bool CloseDesktop(IntPtr desktop);
    [DllImport(User, SetLastError=true)] static extern IntPtr GetThreadDesktop(uint tid);
    [DllImport(User, SetLastError=true)] static extern IntPtr GetProcessWindowStation();
    [DllImport(User, SetLastError=true, CharSet=CharSet.Unicode)]
    static extern bool GetUserObjectInformation(IntPtr h, int index, StringBuilder value, int bytes, out int needed);
    [DllImport(User, SetLastError=true, CharSet=CharSet.Unicode)]
    static extern bool GetUserObjectInformation(IntPtr h, int index, out int value, int bytes, out int needed);
    [DllImport(User)] static extern IntPtr GetForegroundWindow();
    [DllImport(User, SetLastError=true)] static extern bool GetGUIThreadInfo(uint tid, ref Gui info);
    [DllImport(User, SetLastError=true)] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport(User, SetLastError=true)] static extern bool GetCursorPos(out Point point);
    [DllImport(User, SetLastError=true)] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport(User, SetLastError=true)] static extern bool ScreenToClient(IntPtr hwnd, ref Point point);
    [DllImport(Kernel)] static extern uint GetCurrentThreadId();
    [DllImport(Kernel, SetLastError=true)] static extern SafeFileHandle CreateJobObjectW(IntPtr security, IntPtr name);
    [DllImport(Kernel, SetLastError=true)]
    static extern bool SetInformationJobObject(SafeFileHandle job, int type, ref JobLimits limits, int length);
    [DllImport(Kernel, SetLastError=true)]
    static extern bool QueryInformationJobObject(SafeFileHandle job, int type, [Out] byte[] list, int bytes, out int length);
    [DllImport(Kernel, SetLastError=true)] static extern bool AssignProcessToJobObject(SafeFileHandle job, IntPtr process);
    [DllImport(Kernel, SetLastError=true, CharSet=CharSet.Unicode)]
    static extern bool CreateProcess(string app, StringBuilder cmd, IntPtr processAttrs, IntPtr threadAttrs,
        bool inherit, int flags, IntPtr env, string directory, ref Startup startup, out Child child);
    [DllImport(Kernel, SetLastError=true)] static extern uint ResumeThread(IntPtr thread);
    [DllImport(Kernel)] static extern bool TerminateProcess(IntPtr process, int code);
    [DllImport(Kernel)] static extern bool CloseHandle(IntPtr h);

    static void Check(bool ok) {
        if (!ok) throw new Win32Exception(Marshal.GetLastWin32Error());
    }

    static string Name(IntPtr obj) {
        Check(obj != IntPtr.Zero);
        var name = new StringBuilder(256);
        Check(GetUserObjectInformation(obj, 2 /* UOI_NAME */, name, name.Capacity * 2, out _));
        return name.ToString();
    }

    static bool IsInput(IntPtr desktop) {
        Check(GetUserObjectInformation(desktop, 6 /* UOI_IO */, out int input, sizeof(int), out _));
        return input != 0;
    }

    public static void AssertPrivate(string name, uint tid = 0) {
        var desktop = GetThreadDesktop(tid == 0 ? GetCurrentThreadId() : tid);
        if (Name(desktop) != name || IsInput(desktop))
            throw new InvalidOperationException("Expected a private, non-input desktop. Refusing to send UI actions.");
    }

    static Gui Info(uint tid) {
        var info = new Gui { size = Marshal.SizeOf<Gui>() };
        Check(GetGUIThreadInfo(tid, ref info));
        return info;
    }

    public static IntPtr Capture(uint tid) => Info(tid).capture;
    public static IntPtr Focus(uint tid) => Info(tid).focus;
    public static IntPtr ClientPoint(IntPtr hwnd, int x, int y) {
        var pt = new Point { x = x, y = y };
        // UIA reports physical screen pixels even in a DPI-unaware test process.
        var previous = SetThreadDpiAwarenessContext((IntPtr)(-4));
        Check(previous != IntPtr.Zero);
        try { Check(ScreenToClient(hwnd, ref pt)); }
        finally { SetThreadDpiAwarenessContext(previous); }
        return (IntPtr)((pt.y << 16) | (pt.x & 0xffff));
    }

    // None of the arguments are directories or free-form command lines.
    static string Quote(string arg) {
        if (arg.Contains('"') || arg.EndsWith('\\')) throw new ArgumentException("Invalid argument");
        return "\"" + arg + "\"";
    }

    static Process Launch(string desktop, string exe, string[] args, SafeFileHandle job) {
        var startup = new Startup {
            size = Marshal.SizeOf<Startup>(), desktop = Name(GetProcessWindowStation()) + "\\" + desktop,
            flags = 1, show = 0 // STARTF_USESHOWWINDOW, SW_HIDE
        };
        var cmd = new StringBuilder(string.Join(" ", args.Prepend(exe).Select(Quote)));
        const int Suspended = 4, NoWindow = 0x08000000;
        // Do not inherit an HDESK. It would override startup.desktop.
        Check(CreateProcess(exe, cmd, IntPtr.Zero, IntPtr.Zero, false, Suspended | NoWindow,
                            IntPtr.Zero, null, ref startup, out var child));
        try {
            if (job != null) Check(AssignProcessToJobObject(job, child.process));
            var process = Process.GetProcessById(child.pid);
            _ = process.Handle; // Keep the exit code available even for a short-lived worker.
            Check(ResumeThread(child.thread) != uint.MaxValue);
            return process;
        } catch {
            TerminateProcess(child.process, 1);
            throw;
        } finally {
            CloseHandle(child.thread);
            CloseHandle(child.process);
        }
    }

    public static Process StartOnDesktop(string desktop, string exe, params string[] args) {
        AssertPrivate(desktop);
        return Launch(desktop, exe, args, null);
    }

    static IntPtr NewDesktop(string name) {
        // CreateDesktop can bind its caller. Keep the observer on its original desktop.
        IntPtr handle = IntPtr.Zero;
        int error = 0;
        var thread = new Thread(() => {
            const int ReadObjects = 1, CreateWindow = 2, CreateMenu = 4, Enumerate = 64, WriteObjects = 128;
            handle = CreateDesktop(name, IntPtr.Zero, IntPtr.Zero, 0,
                ReadObjects | CreateWindow | CreateMenu | Enumerate | WriteObjects, IntPtr.Zero);
            error = Marshal.GetLastWin32Error();
        });
        thread.Start();
        thread.Join();
        if (handle == IntPtr.Zero) throw new Win32Exception(error);
        return handle;
    }

    sealed class Observer {
        readonly IntPtr input = GetThreadDesktop(GetCurrentThreadId());
        readonly HashSet<uint> workers = new();
        // JOBOBJECT_BASIC_PROCESS_ID_LIST has two DWORDs followed by ULONG_PTRs.
        readonly byte[] members = new byte[8 + 8 * IntPtr.Size];
        readonly Stopwatch clock = Stopwatch.StartNew();
        IntPtr foreground, focus, capture;
        Point cursor;
        long last, maxGap;
        int count, activeSamples, missed, frontChanges, focusChanges, captureChanges, moves, unknown;

        public Observer() {
            if (!IsInput(input)) throw new InvalidOperationException("Observer must start on the input desktop.");
            Sample();
            if (missed != 0) throw new InvalidOperationException("No foreground thread to monitor.");
        }

        void ReadWorkers(SafeFileHandle job) {
            Check(QueryInformationJobObject(job, 3, members, members.Length, out _));
            int returned = BitConverter.ToInt32(members, 4);
            if (returned != BitConverter.ToInt32(members, 0))
                throw new InvalidOperationException("Incomplete list of test processes.");
            for (int i = 0; i < returned; i++)
                workers.Add(BitConverter.ToUInt32(members, 8 + i * IntPtr.Size));
        }

        void Observe(ref IntPtr previous, IntPtr current, ref int changes) {
            if (current != IntPtr.Zero) {
                if (GetWindowThreadProcessId(current, out var pid) == 0) {
                    unknown++;
                    return;
                }
                if (workers.Contains(pid))
                    throw new InvalidOperationException($"Test PID {pid} took foreground, focus or capture on the input desktop.");
            }
            if (count > 0 && previous != current) changes++;
            previous = current;
        }

        public void Sample(SafeFileHandle job = null) {
            if (!IsInput(input)) throw new InvalidOperationException("Input desktop changed. Stopping test.");
            var now = clock.ElapsedMilliseconds;
            maxGap = Math.Max(maxGap, now - last);
            last = now;
            Check(GetCursorPos(out var pt));
            if (count > 0 && (pt.x != cursor.x || pt.y != cursor.y)) moves++;
            cursor = pt;
            if (job != null) ReadWorkers(job);
            var front = GetForegroundWindow();
            var tid = GetWindowThreadProcessId(front, out _);
            var gui = new Gui { size = Marshal.SizeOf<Gui>() };
            if (tid == 0 || !GetGUIThreadInfo(tid, ref gui) || front != GetForegroundWindow()) {
                missed++;
                return;
            }
            Observe(ref foreground, front, ref frontChanges);
            Observe(ref focus, gui.focus, ref focusChanges);
            Observe(ref capture, gui.capture, ref captureChanges);
            if (job != null) activeSamples++;
            count++;
        }

        public string Report(int status) {
            if (status == 0 && (activeSamples == 0 || workers.Count < 2))
                throw new InvalidOperationException("Insufficient observations of the worker and Gallery.");
            return $"Input desktop {Name(input)} remained active for {last} ms. " +
                $"Monitored test PIDs {string.Join(", ", workers)} over {activeSamples} worker samples, max interval {maxGap} ms. " +
                $"No test PID observed in foreground, keyboard focus or mouse capture. " +
                $"Changes: foreground={frontChanges}, keyboard focus={focusChanges}, capture={captureChanges}, " +
                $"pointer position={moves}. Missed snapshots={missed}, unattributed handles={unknown}.";
        }
    }

    public static string Run(string name, string shell, string[] args, out int exitCode) {
        exitCode = -1;
        var observer = new Observer();
        var desktop = NewDesktop(name);
        try {
            if (IsInput(desktop) || Name(desktop) != name) throw new InvalidOperationException("Unsafe desktop.");
            using var job = CreateJobObjectW(IntPtr.Zero, IntPtr.Zero);
            Check(!job.IsInvalid);
            var limits = new JobLimits { flags = 0x2000 }; // JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            Check(SetInformationJobObject(job, 9, ref limits, Marshal.SizeOf<JobLimits>()));
            observer.Sample();
            using var worker = Launch(name, shell, args, job);
            var time = Stopwatch.StartNew();
            while (!worker.WaitForExit(8)) {
                observer.Sample(job);
                if (time.Elapsed.TotalSeconds > 360) throw new TimeoutException("Gallery worker exceeded 360 seconds.");
            }
            exitCode = worker.ExitCode;
        } finally {
            Check(CloseDesktop(desktop));
        }
        for (int i = 0; i < 25; i++) {
            Thread.Sleep(8);
            observer.Sample();
        }
        return observer.Report(exitCode);
    }
}
