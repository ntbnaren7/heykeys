using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Threading;
using System.Windows.Forms;
using Microsoft.Win32;

internal static class Program
{
    [STAThread]
    private static void Main()
    {
        bool firstInstance;
        using (var instance = new Mutex(true, "Local\\HeyClicks.Desktop", out firstInstance))
        {
            if (!firstInstance)
            {
                MessageBox.Show("HeyClicks is already running. Open it from the system tray.",
                    "HeyClicks", MessageBoxButtons.OK, MessageBoxIcon.Information);
                return;
            }
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            using (var context = new Clicks())
                Application.Run(context);
        }
    }
}

internal sealed class Clicks : ApplicationContext
{
    private const string DefaultRecordingId = "mechvibes-cherrymx-red-abs";
    private static readonly int[] DemoKeys = {
        'A', 'S', 'D', 'F', (int)Keys.Space, 'J', 'K', 'L', (int)Keys.Back, 'P', (int)Keys.Enter
    };

    private readonly StudioWindow window = new StudioWindow();
    private readonly NotifyIcon tray;
    private readonly ContextMenuStrip menu = new ContextMenuStrip();
    private readonly ToolStripMenuItem trayToggle;
    private readonly Keyboard keyboard;
    private readonly RegistryKey preferences;
    private readonly HashSet<Keys> localKeys = new HashSet<Keys>();
    private readonly System.Windows.Forms.Timer demo = new System.Windows.Forms.Timer();
    private List<Recording> library;
    private Audio audio;
    private Recording recording;
    private long audioRetryAt;
    private int demoStep;
    private bool enabled;
    private bool changing;
    private bool quitting;

    public Clicks()
    {
        try { preferences = Registry.CurrentUser.CreateSubKey(@"Software\HeyClicks"); }
        catch (UnauthorizedAccessException) { }
        catch (System.Security.SecurityException) { }
        catch (IOException) { }

        using (var stream = typeof(Clicks).Assembly.GetManifestResourceStream("HeyClicks.Icon"))
        using (var icon = new Icon(stream))
            window.Icon = (Icon)icon.Clone();

        window.FormClosing += delegate(object sender, FormClosingEventArgs args)
        {
            if (quitting || args.CloseReason != CloseReason.UserClosing)
                return;
            args.Cancel = true;
            StopDemo();
            localKeys.Clear();
            window.Hide();
            if (!enabled)
                CloseAudio();
        };
        window.FormClosed += delegate { ExitThread(); };
        window.Volume.Value = Read("Volume", 55, 100);
        window.Tone.SelectedIndex = Read("Tone", 1, 2);
        window.Release.Checked = Read("Release", 1, 1) == 1;
        window.Stereo.Checked = Read("Stereo", 0, 1) == 1;

        keyboard = new Keyboard(delegate(int key, bool up) { PlayKey(key, up); });
        trayToggle = new ToolStripMenuItem("Enable playback across Windows", null, delegate { SetEnabled(!enabled); });
        menu.Items.AddRange(new ToolStripItem[] {
            new ToolStripMenuItem("Open Switch Studio", null, delegate { ShowSettings(); }),
            trayToggle, new ToolStripSeparator(),
            new ToolStripMenuItem("Import recording…", null, delegate { ShowSettings(); ImportRecording(); }),
            new ToolStripMenuItem("Quit HeyClicks", null, delegate { ExitThread(); })
        });
        tray = new NotifyIcon { Icon = window.Icon, Text = "HeyClicks", ContextMenuStrip = menu, Visible = true };
        tray.DoubleClick += delegate { ShowSettings(); };

        window.Activated += delegate
        {
            if (!quitting && recording != null)
                EnsureAudio();
        };
        window.Resize += delegate
        {
            if (!enabled && window.WindowState == FormWindowState.Minimized)
                CloseAudio();
        };
        demo.Tick += delegate { AdvanceDemo(); };
        window.RecordingSelected += delegate(string id) { ChooseRecording(id, true); };
        window.SwitchPressed += delegate { PlayKey((int)Keys.F, false); };
        window.Demo.Click += delegate
        {
            if (demo.Enabled)
                StopDemo();
            else
            {
                demoStep = 0;
                window.Demo.Text = "■  Stop demo";
                AdvanceDemo();
                demo.Start();
            }
        };
        window.Details.Click += delegate { if (recording != null) window.ShowDetails(recording.Details); };
        window.Import.Click += delegate { ImportRecording(); };
        window.Global.CheckedChanged += delegate { if (!changing) SetEnabled(window.Global.Checked); };
        window.Volume.ValueChanged += delegate { Save(); };
        window.Release.CheckedChanged += delegate { Save(); };
        window.Stereo.CheckedChanged += delegate { Save(); };
        window.Tone.SelectedIndexChanged += delegate { Save(); };

        window.Typing.KeyDown += delegate(object sender, KeyEventArgs args)
        {
            if (!enabled && localKeys.Add(args.KeyCode))
                PlayKey((int)args.KeyCode, false);
        };
        window.Typing.KeyUp += delegate(object sender, KeyEventArgs args)
        {
            if (!enabled && localKeys.Remove(args.KeyCode))
                PlayKey((int)args.KeyCode, true);
        };
        window.Typing.LostFocus += delegate { localKeys.Clear(); };

        RefreshRecordings(preferences == null ? null : preferences.GetValue("Recording") as string, false);
        SetEnabled(recording != null && Read("Enabled", 0, 1) == 1);
        ShowSettings();
    }

    private void RefreshRecordings(string id, bool resetFilter)
    {
        library = Recording.Discover();
        int defaultIndex = library.FindIndex(entry => entry.Id == DefaultRecordingId);
        if (defaultIndex > 0)
        {
            var startingRecording = library[defaultIndex];
            library.RemoveAt(defaultIndex);
            library.Insert(0, startingRecording);
        }
        var selected = library.Find(entry => entry.Id == id) ?? (library.Count == 0 ? null : library[0]);
        string selectedId = selected == null ? null : selected.Id;
        window.SetLibrary(library, selectedId, resetFilter);
        ChooseRecording(selectedId, false);
    }

    private void ChooseRecording(string id, bool persist)
    {
        var selected = library.Find(entry => entry.Id == id);
        if (recording != null && selected != null && recording.Id == selected.Id)
            return;
        StopDemo();
        string error = null;
        recording = null;
        try { recording = selected == null ? null : selected.LoadAudio(); }
        catch (InvalidDataException problem) { error = problem.Message; }
        catch (IOException) { error = "This recording could not be opened."; }
        catch (UnauthorizedAccessException) { error = "This recording could not be opened."; }
        window.SetSelection(selected);
        if (recording == null && enabled)
            SetEnabled(false);
        if (persist)
            Save();
        UpdateState(error);
        if (recording != null && window.Visible && window.WindowState != FormWindowState.Minimized)
            EnsureAudio();
    }

    private void AdvanceDemo()
    {
        if (demoStep >= DemoKeys.Length * 2)
        {
            StopDemo();
            return;
        }
        int index = demoStep / 2;
        bool up = (demoStep % 2) != 0;
        PlayKey(DemoKeys[index], up);
        demoStep++;
        demo.Interval = up ? (index == 4 ? 100 : 45) : 42;
    }

    private void StopDemo()
    {
        demo.Stop();
        window.Demo.Text = "▶  Play demo";
    }

    private void ImportRecording()
    {
        using (var picker = new OpenFileDialog { Filter = "HeyClicks recordings (*.heyclicks)|*.heyclicks" })
        {
            if (picker.ShowDialog(window) != DialogResult.OK)
                return;
            try
            {
                var imported = Recording.Read(picker.FileName, false);
                if (library.Exists(entry => entry.Id == imported.Id))
                    throw new InvalidDataException("A recording with this ID is already in the library.");
                Directory.CreateDirectory(Recording.UserDirectory);
                var destination = Path.Combine(Recording.UserDirectory, "pack-" + imported.Id + ".heyclicks");
                var staging = Path.Combine(Recording.UserDirectory, Guid.NewGuid() + ".tmp");
                try
                {
                    File.Copy(picker.FileName, staging);
                    if (Recording.Read(staging, false).Id != imported.Id)
                        throw new InvalidDataException("The recording changed during import.");
                    File.Move(staging, destination);
                }
                finally { File.Delete(staging); }
                RefreshRecordings(imported.Id, true);
                Save();
            }
            catch (InvalidDataException error) { ShowImportError(error.Message); }
            catch (IOException error) { ShowImportError(error.Message); }
            catch (UnauthorizedAccessException error) { ShowImportError(error.Message); }
        }
    }

    private void ShowImportError(string message)
    {
        MessageBox.Show(window, message, "Could not import recording", MessageBoxButtons.OK, MessageBoxIcon.Warning);
    }

    private void ShowSettings()
    {
        window.Show();
        if (window.WindowState == FormWindowState.Minimized)
            window.WindowState = FormWindowState.Normal;
        window.Activate();
        window.Typing.Select();
        if (recording != null)
            EnsureAudio();
    }

    private void SetEnabled(bool value)
    {
        if (value && (recording == null || !EnsureAudio()))
        {
            SetToggle();
            return;
        }
        try
        {
            keyboard.SetEnabled(value);
            enabled = value;
            localKeys.Clear();
            if (!enabled && (!window.Visible || window.WindowState == FormWindowState.Minimized))
                CloseAudio();
            Save();
            UpdateState(null);
        }
        catch (Win32Exception)
        {
            if (!enabled)
                CloseAudio();
            UpdateState("Windows keyboard input is unavailable.");
        }
        SetToggle();
    }

    private void SetToggle()
    {
        changing = true;
        window.Global.Checked = enabled;
        changing = false;
    }

    private void UpdateState(string error)
    {
        window.Status.Text = error ?? (recording == null ? "Choose a playable recording." :
            (enabled ? "Keyboard playback active across Windows" : "Keyboard playback active in the typing test"));
        window.Global.Enabled = trayToggle.Enabled = recording != null;
        window.Release.Enabled = recording != null && !recording.IsTypingDemo;
        window.Release.Text = recording != null && recording.IsTypingDemo ? "No release samples" : "Key releases";
        window.Volume.Enabled = window.Demo.Enabled = window.Details.Enabled =
            window.Stereo.Enabled = window.Tone.Enabled = recording != null;
        trayToggle.Text = enabled ? "Pause playback across Windows" : "Enable playback across Windows";
        tray.Text = enabled ? "HeyClicks · Windows playback active" : "HeyClicks · Typing test";
    }

    private bool EnsureAudio()
    {
        if (audio != null && !audio.Failed)
            return true;
        if (Stopwatch.GetTimestamp() < audioRetryAt)
            return false;
        CloseAudio();
        try
        {
            audio = new Audio();
            audioRetryAt = 0;
        }
        catch (InvalidOperationException)
        {
            audioRetryAt = Stopwatch.GetTimestamp() + Stopwatch.Frequency;
            UpdateState("Audio output is unavailable. Check your Windows output device.");
            return false;
        }
        UpdateState(null);
        return true;
    }

    private void PlayKey(int key, bool up)
    {
        if (recording == null || up && (!window.Release.Checked || recording.IsTypingDemo))
            return;
        if (window.Volume.Value > 0 && EnsureAudio())
        {
            float pan = window.Stereo.Checked ? Keyboard.Pan(key) : 0f;
            int category = Keyboard.Category(key);
            audio.Play(recording, category, up, window.Volume.Value / 100f, window.Tone.SelectedIndex - 1, pan);
        }
        if (!up && window.Visible)
            window.ShowActivity();
    }

    private void CloseAudio()
    {
        if (audio == null)
            return;
        audio.Dispose();
        audio = null;
    }

    private int Read(string name, int fallback, int maximum)
    {
        object value = preferences == null ? null : preferences.GetValue(name);
        return value is int ? Math.Max(0, Math.Min(maximum, (int)value)) : fallback;
    }

    private void Save()
    {
        if (preferences == null)
            return;
        try
        {
            if (recording != null)
                preferences.SetValue("Recording", recording.Id);
            preferences.SetValue("Volume", window.Volume.Value);
            preferences.SetValue("Release", window.Release.Checked ? 1 : 0);
            preferences.SetValue("Enabled", enabled ? 1 : 0);
            preferences.SetValue("Tone", window.Tone.SelectedIndex);
            preferences.SetValue("Stereo", window.Stereo.Checked ? 1 : 0);
        }
        catch (UnauthorizedAccessException) { }
        catch (System.Security.SecurityException) { }
        catch (IOException) { }
    }

    protected override void ExitThreadCore()
    {
        if (quitting)
            return;
        quitting = true;
        demo.Dispose();
        tray.Dispose();
        menu.Dispose();
        try { keyboard.Dispose(); }
        catch (Win32Exception) { }
        CloseAudio();
        if (preferences != null)
            preferences.Dispose();
        window.Dispose();
        base.ExitThreadCore();
    }
}
