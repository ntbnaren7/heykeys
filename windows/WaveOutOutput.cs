using System;
using System.Runtime.InteropServices;
using System.Threading;

internal sealed class WaveOutOutput : IDisposable
{
    private const int BufferFrames = 384;
    private readonly Buffer[] buffers = new Buffer[3];
    private readonly float[] mix = new float[BufferFrames * 2];
    private readonly AutoResetEvent ready = new AutoResetEvent(false);
    private IntPtr output;

    public WaveOutOutput()
    {
        try
        {
            var format = new CoreAudio.WaveFormat
            {
                Tag = 1, Channels = 2, Rate = AudioMixer.SourceRate, BytesPerSecond = AudioMixer.SourceRate * 4,
                Alignment = 4, Bits = 16
            };
            Check(waveOutOpen(out output, uint.MaxValue, ref format,
                ready.SafeWaitHandle.DangerousGetHandle(), IntPtr.Zero, 0x50000));
            for (int i = 0; i < buffers.Length; i++)
            {
                buffers[i] = new Buffer();
                Check(waveOutPrepareHeader(output, buffers[i].Header, HeaderSize));
                buffers[i].Prepared = true;
                Check(waveOutWrite(output, buffers[i].Header, HeaderSize));
            }
        }
        catch
        {
            Dispose();
            throw;
        }
    }

    public void Run(AudioMixer mixer, WaitHandle stop)
    {
        var events = new[] { stop, ready };
        int next = 0;
        while (WaitHandle.WaitAny(events) == 1)
        {
            while (!stop.WaitOne(0) && buffers[next].Done)
            {
                var buffer = buffers[next];
                if (mixer.Fill(mix, BufferFrames, AudioMixer.SourceRate))
                {
                    for (int i = 0; i < mix.Length; i++)
                        buffer.Samples[i] = AudioMixer.Pcm16(mix[i]);
                }
                else
                    Array.Clear(buffer.Samples, 0, buffer.Samples.Length);
                Marshal.Copy(buffer.Samples, 0, buffer.Data, buffer.Samples.Length);
                Check(waveOutWrite(output, buffer.Header, HeaderSize));
                next = (next + 1) % buffers.Length;
            }
        }
    }

    public void Dispose()
    {
        if (output != IntPtr.Zero)
        {
            waveOutReset(output);
            foreach (var buffer in buffers)
                if (buffer != null && buffer.Prepared)
                    waveOutUnprepareHeader(output, buffer.Header, HeaderSize);
            waveOutClose(output);
        }
        foreach (var buffer in buffers)
            if (buffer != null)
                buffer.Dispose();
        ready.Dispose();
    }

    private static void Check(uint result)
    {
        if (result != 0)
            throw new InvalidOperationException("Windows audio output error (" + result + ").");
    }

    private sealed class Buffer : IDisposable
    {
        public readonly short[] Samples = new short[BufferFrames * 2];
        public readonly IntPtr Data = Marshal.AllocHGlobal(BufferFrames * 4);
        public readonly IntPtr Header = Marshal.AllocHGlobal((int)HeaderSize);
        public bool Prepared;
        public bool Done { get { return (Marshal.ReadInt32(Header, FlagsOffset) & 1) != 0; } }

        public Buffer()
        {
            Marshal.Copy(Samples, 0, Data, Samples.Length);
            Marshal.StructureToPtr(new WaveHeader { Data = Data, Length = BufferFrames * 4 }, Header, false);
        }

        public void Dispose()
        {
            Marshal.FreeHGlobal(Header);
            Marshal.FreeHGlobal(Data);
        }
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct WaveHeader
    {
        public IntPtr Data;
        public uint Length, Recorded;
        public IntPtr User;
        public uint Flags, Loops;
        public IntPtr Next, Reserved;
    }

    private static readonly uint HeaderSize = (uint)Marshal.SizeOf(typeof(WaveHeader));
    private static readonly int FlagsOffset = (int)Marshal.OffsetOf(typeof(WaveHeader), "Flags");

    [DllImport("winmm.dll")]
    private static extern uint waveOutOpen(out IntPtr handle, uint device, ref CoreAudio.WaveFormat format,
        IntPtr callback, IntPtr instance, uint flags);
    [DllImport("winmm.dll")]
    private static extern uint waveOutPrepareHeader(IntPtr handle, IntPtr header, uint size);
    [DllImport("winmm.dll")]
    private static extern uint waveOutUnprepareHeader(IntPtr handle, IntPtr header, uint size);
    [DllImport("winmm.dll")]
    private static extern uint waveOutWrite(IntPtr handle, IntPtr header, uint size);
    [DllImport("winmm.dll")]
    private static extern uint waveOutReset(IntPtr handle);
    [DllImport("winmm.dll")]
    private static extern uint waveOutClose(IntPtr handle);
}
