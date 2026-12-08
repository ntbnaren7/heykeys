using System;
using System.Runtime.InteropServices;
using System.Threading;
using DataFlow = CoreAudio.DataFlow;
using IAudioClient = CoreAudio.IAudioClient;
using IAudioClient3 = CoreAudio.IAudioClient3;
using IDevice = CoreAudio.IDevice;
using IDeviceEnumerator = CoreAudio.IDeviceEnumerator;
using IDeviceNotification = CoreAudio.IDeviceNotification;
using IRenderClient = CoreAudio.IRenderClient;
using Role = CoreAudio.Role;

internal sealed class WasapiOutput : IDisposable
{
    private readonly AutoResetEvent bufferReady = new AutoResetEvent(false);
    private readonly AutoResetEvent defaultChanged = new AutoResetEvent(false);
    private IDeviceEnumerator devices;
    private IAudioClient client;
    private IRenderClient render;
    private EndpointNotification notification;
    private SampleWriter samples;
    private uint queuedFrames;
    private bool running;

    public static WasapiOutput TryOpen()
    {
        var output = new WasapiOutput();
        try
        {
            output.Open();
            return output;
        }
        catch (COMException)
        {
            output.Dispose();
            return null;
        }
        catch (InvalidOperationException)
        {
            output.Dispose();
            return null;
        }
    }

    private void Open()
    {
        devices = (IDeviceEnumerator)new CoreAudio.DeviceEnumerator();
        var endpointNotification = new EndpointNotification(defaultChanged);
        CoreAudio.Check(devices.RegisterEndpointNotificationCallback(endpointNotification));
        notification = endpointNotification;

        IDevice device;
        CoreAudio.Check(devices.GetDefaultAudioEndpoint(DataFlow.Render, Role.Multimedia, out device));
        IntPtr format = IntPtr.Zero;
        try
        {
            client = Activate(device);
            CoreAudio.Check(client.GetMixFormat(out format));
            var shortest = client as IAudioClient3;
            if (shortest == null || !OpenLowLatency(shortest, format))
            {
                // A different shared stream can reserve the engine period. A fresh
                // client can still use event-driven playback at the shared default.
                Marshal.ReleaseComObject(client);
                client = null;
                client = Activate(device);
                Marshal.FreeCoTaskMem(format);
                format = IntPtr.Zero;
                CoreAudio.Check(client.GetMixFormat(out format));
                CoreAudio.Check(client.Initialize(0, CoreAudio.EventCallback, 0, 0, format, IntPtr.Zero));
            }

            uint capacity;
            CoreAudio.Check(client.GetBufferSize(out capacity));
            var wave = (CoreAudio.WaveFormat)Marshal.PtrToStructure(format, typeof(CoreAudio.WaveFormat));
            uint period = EnginePeriod(client, wave.Rate);
            // Keep about one engine period queued, plus enough headroom for a late wake.
            // Filling the whole endpoint buffer would leave older silence ahead of each click.
            queuedFrames = Math.Min(capacity, period + Math.Max(period / 2, wave.Rate / 1000));
            samples = new SampleWriter(format, (int)queuedFrames);
            CoreAudio.Check(client.SetEventHandle(bufferReady.SafeWaitHandle.DangerousGetHandle()));
            var renderId = typeof(IRenderClient).GUID;
            object service;
            CoreAudio.Check(client.GetService(ref renderId, out service));
            render = (IRenderClient)service;
            IntPtr data;
            CoreAudio.Check(render.GetBuffer(queuedFrames, out data));
            CoreAudio.Check(render.ReleaseBuffer(queuedFrames, CoreAudio.Silent));
            CoreAudio.Check(client.Start());
            running = true;
        }
        finally
        {
            Marshal.FreeCoTaskMem(format);
            Marshal.ReleaseComObject(device);
        }
    }

    private static IAudioClient Activate(IDevice device)
    {
        var clientId = typeof(IAudioClient).GUID;
        object instance;
        CoreAudio.Check(device.Activate(ref clientId, 23, IntPtr.Zero, out instance));
        return (IAudioClient)instance;
    }

    private static bool OpenLowLatency(IAudioClient3 client, IntPtr format)
    {
        uint standard, fundamental, minimum, maximum;
        return client.GetSharedModeEnginePeriod(format, out standard, out fundamental, out minimum, out maximum) >= 0 &&
            client.InitializeSharedAudioStream(CoreAudio.EventCallback, minimum, format, IntPtr.Zero) >= 0;
    }

    private static uint EnginePeriod(IAudioClient client, uint sampleRate)
    {
        var modern = client as IAudioClient3;
        if (modern != null)
        {
            IntPtr format = IntPtr.Zero;
            uint frames;
            int result = modern.GetCurrentSharedModeEnginePeriod(out format, out frames);
            Marshal.FreeCoTaskMem(format);
            if (result >= 0 && frames > 0)
                return frames;
        }
        long standard, minimum;
        CoreAudio.Check(client.GetDevicePeriod(out standard, out minimum));
        return (uint)Math.Max(1, Math.Round(standard * (double)sampleRate / 10000000));
    }

    public void Run(AudioMixer mixer, WaitHandle stop)
    {
        var events = new[] { stop, defaultChanged, bufferReady };
        uint task = 0;
        IntPtr priority = AvSetMmThreadCharacteristics("Pro Audio", ref task);
        try
        {
            int signal = WaitHandle.WaitAny(events, 1000);
            while (signal != 0 && signal != 1)
            {
                uint padding;
                CoreAudio.Check(client.GetCurrentPadding(out padding));
                if (padding < queuedFrames)
                {
                    uint frames = queuedFrames - padding;
                    IntPtr data;
                    CoreAudio.Check(render.GetBuffer(frames, out data));
                    uint flags = CoreAudio.Silent;
                    try
                    {
                        if (samples.Write(mixer, data, (int)frames))
                            flags = 0;
                    }
                    finally
                    {
                        CoreAudio.Check(render.ReleaseBuffer(frames, flags));
                    }
                }
                signal = WaitHandle.WaitAny(events, 1000);
            }
        }
        finally
        {
            if (priority != IntPtr.Zero)
                AvRevertMmThreadCharacteristics(priority);
        }
    }

    public void Dispose()
    {
        if (running)
            client.Stop();
        if (notification != null)
            devices.UnregisterEndpointNotificationCallback(notification);
        if (render != null)
            Marshal.ReleaseComObject(render);
        if (client != null)
            Marshal.ReleaseComObject(client);
        if (devices != null)
            Marshal.ReleaseComObject(devices);
        defaultChanged.Dispose();
        bufferReady.Dispose();
    }

    [ComVisible(true), ClassInterface(ClassInterfaceType.None)]
    private sealed class EndpointNotification : IDeviceNotification
    {
        private readonly EventWaitHandle changed;

        public EndpointNotification(EventWaitHandle changed)
        {
            this.changed = changed;
        }

        public int OnDefaultDeviceChanged(DataFlow flow, Role role, string id)
        {
            if (flow == DataFlow.Render && role == Role.Multimedia)
            {
                try { changed.Set(); }
                catch (ObjectDisposedException) { }
            }
            return 0;
        }

        public int OnDeviceStateChanged(string id, uint state) { return 0; }
        public int OnDeviceAdded(string id) { return 0; }
        public int OnDeviceRemoved(string id) { return 0; }
        public int OnPropertyValueChanged(string id, CoreAudio.PropertyKey key) { return 0; }
    }

    private sealed class SampleWriter
    {
        private static readonly Guid Pcm = new Guid("00000001-0000-0010-8000-00AA00389B71");
        private static readonly Guid Float = new Guid("00000003-0000-0010-8000-00AA00389B71");
        private readonly int rate, channels, width;
        private readonly bool floating;
        private readonly float[] stereo, floats;
        private readonly byte[] bytes;

        public SampleWriter(IntPtr format, int frames)
        {
            var wave = (CoreAudio.WaveFormat)Marshal.PtrToStructure(format, typeof(CoreAudio.WaveFormat));
            bool pcm = wave.Tag == 1;
            floating = wave.Tag == 3;
            if (wave.Tag == 0xfffe && wave.Extra >= 22)
            {
                var subtype = (Guid)Marshal.PtrToStructure(IntPtr.Add(format, 24), typeof(Guid));
                uint channelMask = unchecked((uint)Marshal.ReadInt32(format, 20));
                if (wave.Channels > 2 && (channelMask & 3) != 3)
                    throw new InvalidOperationException("The shared audio layout has no front stereo pair.");
                pcm = subtype == Pcm;
                floating = subtype == Float;
            }
            if (wave.Channels == 0 || wave.Rate == 0 || wave.Alignment != wave.Channels * (wave.Bits / 8) ||
                !(floating && wave.Bits == 32 || pcm && (wave.Bits == 16 || wave.Bits == 24 || wave.Bits == 32)))
                throw new InvalidOperationException("The shared audio format is unsupported.");

            rate = (int)wave.Rate;
            channels = wave.Channels;
            width = wave.Bits / 8;
            stereo = new float[frames * 2];
            if (floating)
                floats = new float[frames * channels];
            else
                bytes = new byte[frames * wave.Alignment];
        }

        public bool Write(AudioMixer mixer, IntPtr data, int frames)
        {
            if (!mixer.Fill(stereo, frames, rate))
                return false;
            for (int frame = 0; frame < frames; frame++)
            {
                float left = stereo[frame * 2];
                float right = stereo[frame * 2 + 1];
                int offset = frame * channels;
                if (channels == 1)
                    Put(offset, (left + right) * 0.5f);
                else
                {
                    Put(offset, left);
                    Put(offset + 1, right);
                }
            }
            if (floating)
                Marshal.Copy(floats, 0, data, frames * channels);
            else
                Marshal.Copy(bytes, 0, data, frames * channels * width);
            return true;
        }

        private void Put(int index, float value)
        {
            value = Math.Max(-32768f, Math.Min(32767f, value));
            if (floating)
            {
                floats[index] = value / 32768f;
                return;
            }
            int sample = (int)(value * (1 << (8 * (width - 2))));
            int offset = index * width;
            for (int i = 0; i < width; i++)
                bytes[offset + i] = (byte)(sample >> (8 * i));
        }
    }

    [DllImport("avrt.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr AvSetMmThreadCharacteristics(string name, ref uint task);
    [DllImport("avrt.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool AvRevertMmThreadCharacteristics(IntPtr priority);
}
