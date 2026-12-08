using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Windows.Forms;

internal sealed class Keyboard : NativeWindow, IDisposable
{
    private const int Input = 0x00FF;
    private const int DeviceChange = 0x00FE;
    private readonly Dictionary<IntPtr, Dictionary<int, int>> held =
        new Dictionary<IntPtr, Dictionary<int, int>>();
    private readonly Action<int, bool> play;
    private readonly uint headerSize = (uint)Marshal.SizeOf(typeof(Header));
    private bool enabled;

    public Keyboard(Action<int, bool> play)
    {
        this.play = play;
        CreateHandle(new CreateParams { Parent = new IntPtr(-3) });
    }

    public void SetEnabled(bool value)
    {
        if (value == enabled)
            return;
        var device = new Device
        {
            UsagePage = 1,
            Usage = 6,
            Flags = value ? 0x2100u : 1u,
            Target = value ? Handle : IntPtr.Zero
        };
        if (!RegisterRawInputDevices(ref device, 1, (uint)Marshal.SizeOf(typeof(Device))))
            throw new Win32Exception();
        held.Clear();
        enabled = value;
    }

    protected override void WndProc(ref Message message)
    {
        if (enabled && message.Msg == Input)
            ReadKeyboard(message.LParam);
        if (enabled && message.Msg == DeviceChange && message.WParam.ToInt32() == 2)
            held.Remove(message.LParam);
        base.WndProc(ref message);
    }

    private void ReadKeyboard(IntPtr handle)
    {
        uint size = (uint)Marshal.SizeOf(typeof(Packet));
        Packet packet;
        if (GetRawInputData(handle, 0x10000003, out packet, ref size, headerSize) != headerSize + 16 ||
            packet.Header.Kind != 1 || packet.Key >= 255 || packet.Scan == 255)
            return;

        int identity = packet.Scan | ((packet.Flags & 6) << 16);
        if (packet.Scan == 0)
            identity |= packet.Key << 20;
        Dictionary<int, int> keys;
        if (!held.TryGetValue(packet.Header.Device, out keys))
        {
            keys = new Dictionary<int, int>();
            held.Add(packet.Header.Device, keys);
        }

        int key;
        if ((packet.Flags & 1) != 0)
        {
            if (keys.TryGetValue(identity, out key))
            {
                keys.Remove(identity);
                play(key, true);
            }
            return;
        }
        if (keys.ContainsKey(identity))
            return;
        keys.Add(identity, packet.Key);
        play(packet.Key, false);
    }

    public static int Category(int key)
    {
        if (key == 0x20)
            return 1;
        if (key == 0x0D)
            return 2;
        if (key == 0x08)
            return 3;
        if ((key >= 0x10 && key <= 0x12) || key == 0x14 || key == 0x5B ||
            key == 0x5C || (key >= 0xA0 && key <= 0xA5))
            return 4;
        if ((key >= 0x21 && key <= 0x28) || key == 0x2D || key == 0x2E)
            return 5;
        return 0;
    }

    public static float Pan(int key)
    {
        const string left = "12345QWERTASDFGZXCVB";
        const string right = "67890YUIOPHJKLNM";
        if (key >= '0' && key <= 'Z')
        {
            if (left.IndexOf((char)key) >= 0)
                return -0.38f;
            if (right.IndexOf((char)key) >= 0)
                return 0.38f;
        }
        if (key == 0xA0 || key == 0xA2 || key == 0xA4 || key == 0x5B || key == 0x09 || key == 0x14)
            return -0.38f;
        if (key == 0xA1 || key == 0xA3 || key == 0xA5 || key == 0x5C || key == 0x0D || key == 0x08 ||
            key >= 0x21 && key <= 0x2E)
            return 0.38f;
        return 0;
    }

    public void Dispose()
    {
        try { SetEnabled(false); }
        finally { DestroyHandle(); }
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct Device
    {
        public ushort UsagePage, Usage;
        public uint Flags;
        public IntPtr Target;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct Header
    {
        public uint Kind, Size;
        public IntPtr Device, Parameter;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct Packet
    {
        public Header Header;
        public ushort Scan, Flags, Reserved, Key;
        public uint Message, Information;
    }

    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool RegisterRawInputDevices(ref Device device, uint count, uint size);

    [DllImport("user32.dll")]
    private static extern uint GetRawInputData(IntPtr input, uint command, out Packet packet,
        ref uint size, uint headerSize);
}
