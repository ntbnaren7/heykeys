using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Security;
using System.Text;
using System.Text.RegularExpressions;
using System.Web.Script.Serialization;

internal sealed class Recording
{
    private const int ClipCount = 36;
    private const int ModelledTakes = 5;
    private const int ModelledClipCount = 60;
    private const int MaxFrames = 24000;
    private const string ResourcePrefix = "HeyClicks.Recordings.";
    private static readonly string[] Fields = {
        "id", "switchBrand", "switchModel", "switchFeel", "switchMechanism", "board", "mount",
        "caseMaterial", "plate", "keycaps", "stabilizers", "mods", "microphone", "setup",
        "recordedBy", "recordedOn", "license"
    };
    private readonly Dictionary<string, object> metadata;
    private readonly Func<Stream> open;
    public readonly short[][] Clips;
    public readonly bool IsTypingDemo;
    public readonly bool IsSwitchPreview;
    public readonly bool IsModelled;
    public readonly bool IsBuiltIn;
    public string Id { get { return Field("id"); } }
    public string SwitchName
    {
        get
        {
            if (IsTypingDemo)
                return Board;
            if (IsModelled)
                return Field("switchModel");
            return Field("switchBrand") + " " + Field("switchModel");
        }
    }
    public string Feel { get { return Field("switchFeel"); } }
    public string Keycaps { get { return Field("keycaps"); } }
    public string Plate { get { return Field("plate"); } }
    public string Board { get { return Field("board"); } }
    public string SearchText { get { return SwitchName + " " + Feel + " " + Keycaps + " " + Board + " " + Field("switchBrand"); } }
    public string CardDetail
    {
        get
        {
            if (IsTypingDemo)
                return "Typing demo";
            if (IsModelled)
                return Feel + "  /  Modelled";
            if (Board != "Unknown")
                return Feel + "  /  " + Board;
            return Keycaps == "Unknown" ? Feel : Feel + "  /  " + Keycaps;
        }
    }
    public string Label { get { return ToString() + " / " + Id; } }

    public static readonly string UserDirectory = System.IO.Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "HeyClicks", "Recordings");

    private Recording(Func<Stream> open, Dictionary<string, object> metadata, short[][] clips,
        string mode, bool isBuiltIn)
    {
        this.open = open;
        this.metadata = metadata;
        Clips = clips;
        IsTypingDemo = mode == "typing-demo";
        IsSwitchPreview = mode == "switch-preview";
        IsModelled = mode == "modelled";
        IsBuiltIn = isBuiltIn;
    }

    private string Field(string name) { return (string)metadata[name]; }

    public int TakeCount { get { return IsModelled ? ModelledTakes : 3; } }

    public int ClipIndex(int category, bool release, int take)
    {
        if (IsTypingDemo)
            return take;
        if (IsSwitchPreview)
        {
            if (!release && category >= 1 && category <= 3)
                return 5 + category;
            return (release ? 3 : 0) + take;
        }
        return ((release ? 6 : 0) + category) * TakeCount + take;
    }

    public override string ToString()
    {
        if (IsTypingDemo)
            return Field("board") + " (typing demo)";
        if (IsModelled)
            return SwitchName + " (modelled switch)";
        if (IsSwitchPreview && Board == "Unknown")
            return SwitchName + (Keycaps == "Unknown" ? "" : " (" + Keycaps + " keycaps)");
        return Field("switchBrand") + " " + Field("switchModel") + " / " + Field("board") +
            " (" + Field("mount") + ")";
    }

    public string Details
    {
        get
        {
            object tags;
            var values = metadata.TryGetValue("soundTags", out tags) ? tags as IList : null;
            var lines = new List<string> {
                ToString(),
                Field("switchFeel") + " / " + Field("switchMechanism"),
                "Case: " + Field("caseMaterial") + "   Plate: " + Field("plate"),
                "Keycaps: " + Field("keycaps"),
                "Stabilizers: " + Field("stabilizers"),
                "Modifications: " + Field("mods"),
                "",
                IsModelled ? "Mount: " + Field("mount") : "Microphone: " + Field("microphone"),
                "Setup: " + Field("setup"),
                (IsModelled ? "Made by " : "Recorded by ") + Field("recordedBy") +
                    (Field("recordedOn") == "Unknown" ? "" : " on " + Field("recordedOn")),
                "License: " + Field("license")
            };
            if (metadata.ContainsKey("source"))
                lines.Add("Source: " + Field("source"));
            if (metadata.ContainsKey("edits"))
                lines.Add("Edits: " + Field("edits"));
            if (IsTypingDemo)
                lines.Insert(1, "Typing excerpts use the same pool of takes for every key press.");
            if (IsSwitchPreview)
                lines.Insert(1, "Space, Enter and Backspace have dedicated press clips. Other presses and all releases use shared takes.");
            if (values != null && values.Count > 0)
            {
                var labels = new string[values.Count];
                values.CopyTo(labels, 0);
                lines.Insert(2, "Sound tags: " + string.Join(", ", labels));
            }
            if (metadata.ContainsKey("licenseNotice"))
                lines.Add("\r\n" + Field("licenseNotice").Replace("\r\n", "\n").Replace("\n", "\r\n"));
            return string.Join(Environment.NewLine, lines);
        }
    }

    public static Recording Read(string path, bool loadAudio)
    {
        return Read(() => File.OpenRead(path), loadAudio, false);
    }

    public Recording LoadAudio()
    {
        return Read(open, true, IsBuiltIn);
    }

    private static Recording Read(Func<Stream> open, bool loadAudio, bool isBuiltIn)
    {
        using (var stream = open())
        using (var reader = new BinaryReader(stream))
        {
            if (stream.Length > 12 + 32768 + ModelledClipCount * (4 + MaxFrames * 2))
                throw new InvalidDataException("The recording pack is too large.");
            if (Encoding.ASCII.GetString(reader.ReadBytes(8)) != "HEYCLK01")
                throw new InvalidDataException("This file is not a HeyClicks recording pack.");
            int length = reader.ReadInt32();
            if (length < 1 || length > 32768 || length > stream.Length - stream.Position)
                throw new InvalidDataException("The recording metadata is invalid.");
            Dictionary<string, object> metadata;
            try
            {
                var json = new UTF8Encoding(false, true).GetString(reader.ReadBytes(length));
                metadata = new JavaScriptSerializer { RecursionLimit = 8 }.Deserialize<Dictionary<string, object>>(json);
            }
            catch (ArgumentException)
            {
                throw new InvalidDataException("The recording metadata is invalid.");
            }
            catch (InvalidOperationException)
            {
                throw new InvalidDataException("The recording metadata is invalid.");
            }
            foreach (string name in Fields)
            {
                object value;
                if (metadata == null || !metadata.TryGetValue(name, out value) || !(value is string) ||
                    ((string)value).Length > 300 || string.IsNullOrWhiteSpace((string)value))
                    throw new InvalidDataException("Missing or invalid recording field: " + name);
            }
            string id = (string)metadata["id"];
            string license = (string)metadata["license"];
            if (!Regex.IsMatch(id, @"\A[a-z0-9][a-z0-9-]{0,79}\z") ||
                (license != "CC0-1.0" && license != "CC-BY-4.0" && license != "MIT"))
                throw new InvalidDataException("The recording ID or license is invalid.");
            foreach (string name in new[] { "source", "edits" })
            {
                object value;
                if (!metadata.TryGetValue(name, out value) && license == "CC0-1.0")
                    continue;
                if (!(value is string) || string.IsNullOrWhiteSpace((string)value) ||
                    ((string)value).Length > 1000)
                    throw new InvalidDataException("Missing or invalid attribution field: " + name);
            }
            object notice;
            if ((metadata.TryGetValue("licenseNotice", out notice) || license == "MIT") &&
                (!(notice is string) || string.IsNullOrWhiteSpace((string)notice) || ((string)notice).Length > 6000))
                throw new InvalidDataException("The full license notice is missing or invalid.");
            object tags;
            if (metadata.TryGetValue("soundTags", out tags))
            {
                var list = tags as IList;
                if (list == null || list.Count > 12)
                    throw new InvalidDataException("The sound tags are invalid.");
                foreach (object tag in list)
                    if (!(tag is string) || string.IsNullOrWhiteSpace((string)tag) || ((string)tag).Length > 40)
                        throw new InvalidDataException("The sound tags are invalid.");
            }

            object modeValue;
            bool hasMode = metadata.TryGetValue("mode", out modeValue);
            string mode = modeValue as string;
            if (hasMode && mode != "typing-demo" && mode != "switch-preview" && mode != "modelled")
                throw new InvalidDataException("The recording mode is unsupported.");
            int clipCount = ClipCount;
            switch (mode)
            {
                case "typing-demo": clipCount = 3; break;
                case "switch-preview": clipCount = 9; break;
                case "modelled": clipCount = ModelledClipCount; break;
            }
            var clips = loadAudio ? new short[clipCount][] : null;
            for (int i = 0; i < clipCount; i++)
            {
                int frames = reader.ReadInt32();
                if (frames < 1 || frames > MaxFrames || frames * 2 > stream.Length - stream.Position)
                    throw new InvalidDataException("The recorded audio is truncated or invalid.");
                if (!loadAudio)
                {
                    stream.Position += frames * 2;
                    continue;
                }
                byte[] pcm = reader.ReadBytes(frames * 2);
                clips[i] = new short[frames];
                Buffer.BlockCopy(pcm, 0, clips[i], 0, pcm.Length);
            }
            if (stream.Position != stream.Length)
                throw new InvalidDataException("The recording contains unexpected data.");
            return new Recording(open, metadata, clips, mode, isBuiltIn);
        }
    }

    public static List<Recording> Discover()
    {
        var recordings = new List<Recording>();
        var seen = new HashSet<string>(StringComparer.Ordinal);
        var assembly = typeof(Recording).Assembly;
        var resources = assembly.GetManifestResourceNames();
        Array.Sort(resources, StringComparer.Ordinal);
        foreach (string name in resources)
            if (name.StartsWith(ResourcePrefix, StringComparison.Ordinal))
                AddRecording(() => assembly.GetManifestResourceStream(name), true, seen, recordings);

        string adjacent = System.IO.Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "Recordings");
        foreach (string directory in new[] { adjacent, UserDirectory })
        {
            string[] files;
            try { files = Directory.GetFiles(directory, "*.heyclicks"); }
            catch (IOException) { continue; }
            catch (UnauthorizedAccessException) { continue; }
            catch (SecurityException) { continue; }
            Array.Sort(files, StringComparer.Ordinal);
            foreach (string file in files)
                AddRecording(() => File.OpenRead(file), false, seen, recordings);
        }
        recordings.Sort((left, right) =>
        {
            int order = right.IsBuiltIn.CompareTo(left.IsBuiltIn);
            if (order == 0)
                order = right.IsModelled.CompareTo(left.IsModelled);
            return order != 0 ? order :
                StringComparer.OrdinalIgnoreCase.Compare(left.Label, right.Label);
        });
        return recordings;
    }

    private static void AddRecording(Func<Stream> open, bool isBuiltIn, HashSet<string> seen, List<Recording> recordings)
    {
        try
        {
            var recording = Read(open, false, isBuiltIn);
            if (seen.Add(recording.Id))
                recordings.Add(recording);
        }
        catch (IOException) { }
        catch (InvalidDataException) { }
        catch (UnauthorizedAccessException) { }
        catch (SecurityException) { }
    }
}
