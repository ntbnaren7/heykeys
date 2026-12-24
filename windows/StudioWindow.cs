using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Linq;
using System.Windows.Forms;

internal sealed class StudioWindow : Form
{
    private static readonly Color Canvas = Color.FromArgb(244, 242, 233);
    private static readonly Color Paper = Color.FromArgb(255, 253, 247);
    private static readonly Color Line = Color.FromArgb(219, 218, 207);
    private static readonly Color Ink = Color.FromArgb(24, 40, 43);
    private static readonly Color Muted = Color.FromArgb(75, 88, 83);
    private static readonly Color Night = Color.FromArgb(24, 46, 48);
    private static readonly Color Mist = Color.FromArgb(187, 208, 196);
    private static readonly Color Mint = Color.FromArgb(204, 238, 169);
    private static readonly Color ActiveCard = Color.FromArgb(226, 239, 212);
    private static readonly Font BodyFont = new Font("Segoe UI", 10f);
    private static readonly Font SmallFont = new Font("Segoe UI", 9f);
    private static readonly Font SectionFont = new Font("Segoe UI Semibold", 12f);
    private static readonly Font TitleFont = new Font("Georgia", 31f);
    private static readonly Font SwitchFont = new Font("Georgia", 24f);

    private readonly TextBox search;
    private readonly ComboBox filter;
    private readonly Label resultCount;
    private readonly FlowLayoutPanel cards;
    private readonly Label switchFeel;
    private readonly Label switchName;
    private readonly Label switchDetail;
    private readonly SwitchButton switchButton;
    private readonly Label volumeText;
    private readonly Dictionary<Recording, Button> selectors = new Dictionary<Recording, Button>();
    private List<Recording> recordings = new List<Recording>();
    private Recording selected;

    public readonly Button Import;
    public readonly Button Demo;
    public readonly Button Details;
    public readonly TextBox Typing;
    public readonly TrackBar Volume;
    public readonly ComboBox Tone;
    public readonly CheckBox Release;
    public readonly CheckBox Stereo;
    public readonly CheckBox Global;
    public readonly Label Status;
    public event Action<string> RecordingSelected;
    public event Action SwitchPressed;

    public StudioWindow()
    {
        SuspendLayout();
        Text = "HeyClicks · Switch Studio";
        AutoScaleDimensions = new SizeF(96f, 96f);
        AutoScaleMode = AutoScaleMode.Dpi;
        Font = BodyFont;
        BackColor = Canvas;
        ForeColor = Ink;
        StartPosition = FormStartPosition.CenterScreen;
        ClientSize = new Size(980, 655);
        MinimumSize = new Size(865, 660);

        var layout = new TableLayoutPanel
        {
            Dock = DockStyle.Fill, Padding = new Padding(24, 14, 24, 10),
            ColumnCount = 2, RowCount = 3
        };
        layout.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, 292));
        layout.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100));
        layout.RowStyles.Add(new RowStyle(SizeType.Absolute, 100));
        layout.RowStyles.Add(new RowStyle(SizeType.Percent, 100));
        layout.RowStyles.Add(new RowStyle(SizeType.Absolute, 37));
        Controls.Add(layout);

        var header = new Panel { Dock = DockStyle.Fill, Size = new Size(932, 100), Margin = Padding.Empty };
        header.Controls.Add(TextLabel("HEYCLICKS", 1, 1, 160, 20, SmallFont, Muted));
        header.Controls.Add(TextLabel("Switch Studio", -2, 23, 380, 60, TitleFont, Ink));
        Import = ActionButton("Import recording…", 755, 35, 176, 38, Paper, Ink, Line);
        Import.Anchor = AnchorStyles.Top | AnchorStyles.Right;
        header.Controls.Add(Import);
        layout.Controls.Add(header, 0, 0);
        layout.SetColumnSpan(header, 2);

        var library = new Panel
        {
            Dock = DockStyle.Fill, Size = new Size(274, 494), Margin = new Padding(0, 0, 18, 0),
            BackColor = Paper, BorderStyle = BorderStyle.FixedSingle
        };
        library.Controls.Add(TextLabel("Switch library", 15, 12, 218, 29, SectionFont, Ink));
        search = new TextBox
        {
            Bounds = new Rectangle(15, 47, 242, 28), AccessibleName = "Search switches",
            BackColor = Canvas, ForeColor = Ink
        };
        SendCueWhenReady(search, "Search switches");
        filter = Choice("Switch feel", 15, 82, 242, "All switches", "Linear", "Tactile", "Clicky", "Other");
        resultCount = TextLabel("", 16, 115, 242, 22, SmallFont, Muted);
        cards = new FlowLayoutPanel
        {
            Bounds = new Rectangle(15, 141, 242, 335), FlowDirection = FlowDirection.TopDown,
            WrapContents = false, AutoScroll = true,
            BackColor = Paper, AccessibleName = "Switches"
        };
        library.Controls.AddRange(new Control[] { search, filter, resultCount, cards });
        library.SizeChanged += delegate
        {
            cards.Height = Math.Max(0, library.ClientSize.Height - cards.Top - cards.Left);
        };
        layout.Controls.Add(library, 0, 1);
        search.TextChanged += delegate { RefreshCards(); };
        filter.SelectedIndexChanged += delegate { RefreshCards(); };

        var workspace = new TableLayoutPanel
        {
            Dock = DockStyle.Fill, RowCount = 2, ColumnCount = 1, Margin = Padding.Empty
        };
        workspace.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100));
        workspace.RowStyles.Add(new RowStyle(SizeType.Absolute, 216));
        workspace.RowStyles.Add(new RowStyle(SizeType.Percent, 100));

        var hero = new Panel { Dock = DockStyle.Fill, Size = new Size(640, 202), Margin = new Padding(0, 0, 0, 14), BackColor = Night };
        switchFeel = TextLabel("", 22, 17, 255, 26, SmallFont, Mint);
        switchName = TextLabel("", 20, 45, 408, 72, SwitchFont, Color.White);
        switchDetail = TextLabel("", 22, 119, 395, 25, SmallFont, Mist);
        switchName.Anchor = switchDetail.Anchor = AnchorStyles.Left | AnchorStyles.Right | AnchorStyles.Top;
        Demo = ActionButton("▶  Play demo", 22, 154, 133, 34, Mint, Night, Mint);
        Details = ActionButton("Sound details", 165, 154, 147, 34, Night, Color.White, Color.FromArgb(87, 115, 107));
        switchButton = new SwitchButton
        {
            Bounds = new Rectangle(446, 11, 170, 179), Anchor = AnchorStyles.Right | AnchorStyles.Top
        };
        switchButton.Click += delegate { if (SwitchPressed != null) SwitchPressed(); };
        hero.Controls.AddRange(new Control[] { switchFeel, switchName, switchDetail, Demo, Details, switchButton });
        workspace.Controls.Add(hero, 0, 0);

        var bench = new Panel
        {
            Dock = DockStyle.Fill, Size = new Size(640, 277), Margin = Padding.Empty,
            BackColor = Paper, BorderStyle = BorderStyle.FixedSingle
        };
        bench.Controls.Add(TextLabel("Typing test", 18, 10, 240, 25, SectionFont, Ink));
        var hint = TextLabel("Type here to hear the selected switch.", 19, 36, 350, 23, SmallFont, Muted);
        bench.Controls.Add(hint);
        var clear = ActionButton("Clear", 554, 13, 64, 29, Paper, Ink, Line);
        bench.Controls.Add(clear);
        Typing = new TextBox
        {
            Multiline = true, AcceptsReturn = true, Bounds = new Rectangle(19, 65, 599, 69),
            ScrollBars = ScrollBars.Vertical, MaxLength = 8192, BackColor = Canvas,
            ForeColor = Ink, AccessibleName = "Typing test", Font = BodyFont
        };
        bench.Controls.Add(Typing);
        clear.Click += delegate { Typing.Clear(); Typing.Focus(); };

        var audioSettings = new Panel
        {
            Bounds = new Rectangle(19, 145, 599, 119)
        };
        bench.Controls.Add(audioSettings);
        audioSettings.Paint += delegate(object sender, PaintEventArgs args)
        {
            using (var pen = new Pen(Line))
                args.Graphics.DrawLine(pen, 0, 0, audioSettings.Width, 0);
        };
        audioSettings.Controls.Add(TextLabel("Volume", 0, 10, 65, 23, SmallFont, Ink));
        Volume = new TrackBar
        {
            Bounds = new Rectangle(64, 8, 145, 37), TickStyle = TickStyle.None, Maximum = 100,
            SmallChange = 1, LargeChange = 10, AccessibleName = "Volume"
        };
        volumeText = TextLabel("", 212, 10, 44, 23, SmallFont, Muted);
        Tone = Choice("Tone", 341, 8, 124, "Warm", "Original", "Bright");
        audioSettings.Controls.Add(TextLabel("Tone", 285, 10, 52, 23, SmallFont, Ink));

        Release = Check("Key releases", 0, 44, 140);
        Stereo = Check("Stereo spread", 167, 44, 152);
        Global = Check("Play across Windows", 0, 79, 260);
        var globalHint = TextLabel("Applies while HeyClicks is in the tray.", 225, 79, 315, 26, SmallFont, Muted);
        audioSettings.Controls.AddRange(new Control[] { Volume, volumeText, Tone, Release, Stereo, Global, globalHint });
        Volume.ValueChanged += delegate { volumeText.Text = Volume.Value + "%"; };
        bench.SizeChanged += delegate
        {
            int width = Math.Max(0, bench.ClientSize.Width - 2 * Typing.Left);
            int settingsTop = bench.ClientSize.Height - audioSettings.Height - clear.Top;
            clear.Left = Typing.Left + width - clear.Width;
            audioSettings.SetBounds(audioSettings.Left, settingsTop, width, audioSettings.Height);
            Typing.Size = new Size(width, Math.Max(1, settingsTop - Typing.Top - clear.Top));
        };
        workspace.Controls.Add(bench, 0, 1);
        layout.Controls.Add(workspace, 1, 1);

        Status = TextLabel("", 0, 0, 900, 37, SmallFont, Muted);
        Status.Dock = DockStyle.Fill;
        Status.Margin = new Padding(0, 2, 0, 0);
        layout.Controls.Add(Status, 0, 2);
        layout.SetColumnSpan(Status, 2);
        ResumeLayout(true);
    }

    public void SetLibrary(List<Recording> entries, string selectedId, bool resetFilter)
    {
        recordings = entries;
        if (resetFilter)
        {
            search.Clear();
            filter.SelectedIndex = 0;
        }
        SetSelection(entries.Find(entry => entry.Id == selectedId));
        RefreshCards();
        Button button;
        if (selected != null && selectors.TryGetValue(selected, out button))
            cards.ScrollControlIntoView(button);
    }

    public void SetSelection(Recording entry)
    {
        selected = entry;
        switchFeel.Text = entry == null ? "" : (entry.IsTypingDemo ? "RECORDED TYPING DEMO" :
            entry.Feel.ToUpperInvariant() + (entry.IsModelled ? "  /  MODELLED SWITCH" : "  /  RECORDED SWITCH"));
        switchName.Text = entry == null ? "Choose a switch" : entry.SwitchName;
        switchDetail.Text = entry == null ? "Import a recording to try it here." :
            (entry.IsTypingDemo ? "Recorded typing excerpts" :
                RecordingContext(entry));
        switchButton.Accent = ColorFor(entry);
        switchButton.Enabled = entry != null;
        switchButton.Invalidate();
        foreach (var pair in selectors)
            StyleCard(pair.Value, pair.Key == selected);
    }

    public void ShowActivity()
    {
        switchButton.Pulse();
    }

    private void RefreshCards()
    {
        string query = search.Text.Trim();
        string feel = filter.SelectedItem as string;
        var matches = recordings.Where(entry =>
            (feel == "All switches" || FeelGroup(entry) == feel) &&
            entry.SearchText.IndexOf(query, StringComparison.CurrentCultureIgnoreCase) >= 0).ToList();

        cards.SuspendLayout();
        foreach (var button in selectors.Values)
            button.Dispose();
        selectors.Clear();
        float scale = CurrentAutoScaleDimensions.Width / 96f;
        foreach (var entry in matches)
        {
            var card = new LibraryButton(entry, ColorFor(entry));
            card.Size = new Size((int)(220 * scale), (int)(55 * scale));
            card.Margin = new Padding(0, 0, 0, (int)(7 * scale));
            card.Click += delegate { if (RecordingSelected != null) RecordingSelected(entry.Id); };
            StyleCard(card, entry == selected);
            selectors.Add(entry, card);
            cards.Controls.Add(card);
        }
        cards.ResumeLayout(true);
        cards.AutoScrollPosition = Point.Empty;
        resultCount.Text = matches.Count == 1 ? "1 switch" :
            (matches.Count == 0 ? "No matching switches" : matches.Count + " switches");
    }

    private static void StyleCard(Button button, bool isSelected)
    {
        button.BackColor = isSelected ? ActiveCard : Paper;
        button.FlatAppearance.BorderColor = isSelected ? Color.FromArgb(92, 129, 79) : Line;
        button.AccessibleDescription = isSelected ? "Selected switch" : "Select switch";
        button.Invalidate();
    }

    private static string RecordingContext(Recording entry)
    {
        if (entry.IsModelled)
            return entry.Keycaps + " keycaps  /  " + entry.Plate + " plate";
        if (entry.Board == "Unknown" && entry.Keycaps == "Unknown")
            return "Keyboard build unspecified";
        if (entry.Board == "Unknown")
            return entry.Keycaps + " keycaps";
        return entry.Keycaps == "Unknown" ? entry.Board : entry.Keycaps + " keycaps  /  " + entry.Board;
    }

    private static Color ColorFor(Recording entry)
    {
        switch (FeelGroup(entry))
        {
            case "Linear": return Color.FromArgb(240, 150, 125);
            case "Tactile": return Color.FromArgb(227, 190, 121);
            case "Clicky": return Color.FromArgb(160, 193, 236);
            default: return Mint;
        }
    }

    private static string FeelGroup(Recording entry)
    {
        if (entry == null || entry.IsTypingDemo)
            return "Other";
        switch (entry.Feel.ToLowerInvariant())
        {
            case "linear": return "Linear";
            case "tactile": return "Tactile";
            case "clicky": return "Clicky";
            default: return "Other";
        }
    }

    public void ShowDetails(string details)
    {
        using (var dialog = new Form
        {
            Text = "Sound details", StartPosition = FormStartPosition.CenterParent,
            ClientSize = new Size(560, 430), Padding = new Padding(16), BackColor = Paper,
            Font = BodyFont, ShowIcon = false, ShowInTaskbar = false, MinimizeBox = false,
            AutoScaleMode = AutoScaleMode.Dpi
        })
        {
            var content = new TextBox
            {
                Multiline = true, ReadOnly = true, ScrollBars = ScrollBars.Vertical, Dock = DockStyle.Fill,
                Text = details, BackColor = Paper, ForeColor = Ink, AccessibleName = "Sound details"
            };
            var close = ActionButton("Close", 0, 0, 100, 38, Paper, Ink, Line);
            close.Dock = DockStyle.Bottom;
            close.DialogResult = DialogResult.OK;
            dialog.Controls.Add(content);
            dialog.Controls.Add(close);
            dialog.CancelButton = close;
            dialog.ActiveControl = close;
            dialog.ShowDialog(this);
        }
    }

    private static Label TextLabel(string text, int x, int y, int w, int h, Font font, Color color)
    {
        return new Label
        {
            Text = text, Bounds = new Rectangle(x, y, w, h), Font = font, ForeColor = color,
            TextAlign = ContentAlignment.MiddleLeft, AutoEllipsis = true, UseMnemonic = false
        };
    }

    private static Button ActionButton(string text, int x, int y, int w, int h, Color fill, Color ink, Color border)
    {
        var button = new Button
        {
            Text = text, Bounds = new Rectangle(x, y, w, h), BackColor = fill, ForeColor = ink,
            Font = SmallFont, FlatStyle = FlatStyle.Flat, UseVisualStyleBackColor = false, Cursor = Cursors.Hand
        };
        button.FlatAppearance.BorderColor = border;
        return button;
    }

    private static ComboBox Choice(string name, int x, int y, int w, params string[] choices)
    {
        var box = new ComboBox
        {
            Bounds = new Rectangle(x, y, w, 26), DropDownStyle = ComboBoxStyle.DropDownList,
            AccessibleName = name, BackColor = Paper, ForeColor = Ink
        };
        box.Items.AddRange(choices);
        box.SelectedIndex = 0;
        return box;
    }

    private static CheckBox Check(string text, int x, int y, int w)
    {
        return new CheckBox { Text = text, Bounds = new Rectangle(x, y, w, 26), ForeColor = Ink };
    }

    private static void SendCueWhenReady(TextBox box, string cue)
    {
        box.HandleCreated += delegate { SendMessage(box.Handle, 0x1501, IntPtr.Zero, cue); };
    }

    [System.Runtime.InteropServices.DllImport("user32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode)]
    private static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr param, string text);

    private sealed class LibraryButton : Button
    {
        private readonly Recording entry;
        private readonly Color accent;
        public LibraryButton(Recording entry, Color accent)
        {
            this.entry = entry;
            this.accent = accent;
            AccessibleName = entry.SwitchName + ", " + entry.CardDetail;
            FlatStyle = FlatStyle.Flat;
            ForeColor = Ink;
            Cursor = Cursors.Hand;
            UseVisualStyleBackColor = false;
            FlatAppearance.MouseOverBackColor = Color.FromArgb(239, 241, 225);
            FlatAppearance.MouseDownBackColor = ActiveCard;
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            base.OnPaint(e);
            float scale = e.Graphics.DpiX / 96f;
            int icon = (int)(27 * scale);
            int left = (int)(11 * scale);
            int labelLeft = (int)(46 * scale);
            int available = Width - labelLeft - left;
            using (var fill = new SolidBrush(accent))
            {
                e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
                e.Graphics.FillEllipse(fill, left, (Height - icon) / 2, icon, icon);
            }
            using (var mark = new Pen(Color.FromArgb(130, Ink), scale * 1.6f))
            {
                float cx = left + icon / 2f, cy = Height / 2f, span = icon * 0.19f;
                e.Graphics.DrawLine(mark, cx - span, cy, cx + span, cy);
                e.Graphics.DrawLine(mark, cx, cy - span, cx, cy + span);
            }
            const TextFormatFlags flags = TextFormatFlags.SingleLine | TextFormatFlags.EndEllipsis | TextFormatFlags.NoPrefix;
            TextRenderer.DrawText(e.Graphics, entry.SwitchName, BodyFont,
                new Rectangle(labelLeft, (int)(7 * scale), available, (int)(21 * scale)), Ink, flags);
            TextRenderer.DrawText(e.Graphics, entry.CardDetail, SmallFont,
                new Rectangle(labelLeft, (int)(29 * scale), available, (int)(20 * scale)), Muted, flags);
        }
    }

    private sealed class SwitchButton : Button
    {
        private readonly Timer reset = new Timer { Interval = 95 };
        private bool pulse;
        public Color Accent = Mint;

        public SwitchButton()
        {
            BackColor = Night;
            ForeColor = Color.White;
            AccessibleName = "Play a keystroke";
            Cursor = Cursors.Hand;
            FlatStyle = FlatStyle.Flat;
            FlatAppearance.BorderSize = 0;
            UseVisualStyleBackColor = false;
            reset.Tick += delegate { reset.Stop(); pulse = false; Invalidate(); };
        }

        public void Pulse()
        {
            pulse = true;
            reset.Stop();
            reset.Start();
            Invalidate();
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            e.Graphics.Clear(Night);
            if (!Enabled)
                return;
            var g = e.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.ScaleTransform(Width / 170f, Height / 179f);
            using (var guide = new Pen(Color.FromArgb(55, 196, 230, 209)))
            {
                g.DrawEllipse(guide, 5, 2, 160, 148);
                g.DrawEllipse(guide, 13, 10, 144, 132);
                g.DrawLine(guide, 3, 76, 167, 76);
                g.DrawLine(guide, 85, 2, 85, 149);
            }
            DrawTile(g, new RectangleF(36, 45, 98, 91), 14, Color.FromArgb(8, 27, 30), Color.FromArgb(122, 166, 151));
            DrawTile(g, new RectangleF(42, 47, 86, 78), 12, Color.FromArgb(46, 78, 75), Color.FromArgb(113, 145, 132));
            int y = pulse ? 36 : 26;
            DrawTile(g, new RectangleF(52, y + 7, 66, 78), 12, Color.FromArgb(130, Accent), Color.FromArgb(117, 145, 103));
            DrawTile(g, new RectangleF(52, y, 66, 73), 11, Accent, Color.FromArgb(224, 243, 214));
            using (var groove = new Pen(Color.FromArgb(160, Ink), 4f))
            {
                groove.StartCap = groove.EndCap = LineCap.Round;
                g.DrawLine(groove, 73, y + 36, 97, y + 36);
                g.DrawLine(groove, 85, y + 24, 85, y + 48);
            }
            g.ResetTransform();
            TextRenderer.DrawText(g, "Play one key", SmallFont,
                new Rectangle(0, Height * 151 / 179, Width, Height * 25 / 179), Mist,
                TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter);
            if (Focused && ShowFocusCues)
                ControlPaint.DrawFocusRectangle(g, new Rectangle(3, 3, Width - 6, Height - 6), Mist, Night);
        }

        private static void DrawTile(Graphics g, RectangleF rectangle, int radius, Color fill, Color edge)
        {
            float d = radius * 2;
            using (var outline = new GraphicsPath())
            using (var brush = new SolidBrush(fill))
            using (var pen = new Pen(edge))
            {
                outline.AddArc(rectangle.Left, rectangle.Top, d, d, 180, 90);
                outline.AddArc(rectangle.Right - d, rectangle.Top, d, d, 270, 90);
                outline.AddArc(rectangle.Right - d, rectangle.Bottom - d, d, d, 0, 90);
                outline.AddArc(rectangle.Left, rectangle.Bottom - d, d, d, 90, 90);
                outline.CloseFigure();
                g.FillPath(brush, outline);
                g.DrawPath(pen, outline);
            }
        }

        protected override void Dispose(bool disposing)
        {
            if (disposing)
                reset.Dispose();
            base.Dispose(disposing);
        }
    }
}
