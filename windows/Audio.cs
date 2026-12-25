using System;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading;

internal sealed class Audio : IDisposable
{
    private readonly AudioMixer mixer = new AudioMixer();
    private readonly ManualResetEvent stop = new ManualResetEvent(false);
    private readonly ManualResetEvent started = new ManualResetEvent(false);
    private readonly Thread worker;
    private volatile bool failed;
    private bool disposed;
    private Exception failure;

    public Audio()
    {
        worker = new Thread(Render)
        {
            IsBackground = true, Name = "HeyKeys audio", Priority = ThreadPriority.AboveNormal
        };
        worker.SetApartmentState(ApartmentState.MTA);
        worker.Start();
        started.WaitOne();
        if (failed)
        {
            Dispose();
            throw new InvalidOperationException("Windows audio output is unavailable.", failure);
        }
    }

    public bool Failed { get { return failed; } }

    public void Play(Recording recording, int category, bool release, float volume, int tone, float pan, int key)
    {
        if (volume > 0 && (!recording.IsTypingDemo || !release))
            mixer.Play(recording, category, release, volume, tone, pan, key);
    }

    private void Render()
    {
        try
        {
            bool retry = true;
            while (!stop.WaitOne(0))
            {
                using (var output = WasapiOutput.TryOpen())
                {
                    if (output == null)
                        break;
                    try
                    {
                        Ready();
                        output.Run(mixer, stop);
                        retry = true;
                    }
                    catch (COMException)
                    {
                        if (!retry)
                            break;
                        retry = false;
                    }
                    finally
                    {
                        mixer.SetReady(false);
                    }
                }
            }

            if (!stop.WaitOne(0))
            {
                using (var output = new WaveOutOutput())
                {
                    Ready();
                    output.Run(mixer, stop);
                }
            }
        }
        catch (COMException error) { failure = error; failed = true; }
        catch (InvalidOperationException error) { failure = error; failed = true; }
        finally
        {
            mixer.SetReady(false);
            started.Set();
        }
    }

    private void Ready()
    {
        mixer.SetReady(true);
        started.Set();
    }

    public void Dispose()
    {
        if (disposed)
            return;
        disposed = true;
        stop.Set();
        worker.Join();
        started.Dispose();
        stop.Dispose();
    }
}

internal sealed class AudioMixer
{
    public const int SourceRate = 48000;
    private readonly Voice[] voices = new Voice[16];
    private readonly object gate = new object();
    private readonly Random random = new Random();
    private readonly int[] lastTakes = new int[12];
    // Dealt out anew at each start, so that nobody who hears the keys can look up which one it was.
    private readonly int[] pitches = Enumerable.Range(-30, 61).OrderBy(step => Guid.NewGuid()).ToArray();
    private int nextVoice;
    private bool ready;

    public void Play(Recording recording, int category, bool release, float volume, int tone, float pan, int key)
    {
        lock (gate)
        {
            if (!ready)
                return;
            // Never play the same take twice in a row for one kind of key.
            int count = recording.TakeCount;
            int group = (release ? 6 : 0) + category;
            int take = random.Next(count);
            if (take == lastTakes[group])
                take = (take + 1) % count;
            lastTakes[group] = take;
            int sound = recording.ClipIndex(category, release, take);
            double rate = 1;
            if (recording.IsModelled)
            {
                // Each physical key keeps its own slight pitch, and each press varies a little.
                rate = 1 + pitches[key % 61] / 1000.0 + (random.NextDouble() - 0.5) * 0.04;
                volume *= 1 - 0.12f * (float)random.NextDouble();
            }
            int slot = nextVoice;
            for (int i = 0; i < voices.Length; i++)
            {
                int candidate = (nextVoice + i) % voices.Length;
                if (voices[candidate].Sample == null)
                {
                    slot = candidate;
                    break;
                }
            }
            nextVoice = (slot + 1) % voices.Length;
            voices[slot] = new Voice
            {
                Sample = recording.Clips[sound], Tone = tone, Rate = rate,
                LeftGain = volume * (1 - Math.Max(0, pan)),
                RightGain = volume * (1 + Math.Min(0, pan))
            };
        }
    }

    // Mix into a preallocated stereo buffer. Clip positions stay in the source timebase
    // so the same PCM plays correctly on endpoints running at different sample rates.
    public bool Fill(float[] mix, int frames, int sampleRate)
    {
        bool active = false;
        double step = SourceRate / (double)sampleRate;
        float filter = sampleRate == SourceRate ? 0.18f : (float)(1 - Math.Pow(0.82, step));
        lock (gate)
        {
            for (int i = 0; i < voices.Length; i++)
            {
                var voice = voices[i];
                if (voice.Sample == null)
                    continue;
                if (!active)
                {
                    Array.Clear(mix, 0, frames * 2);
                    active = true;
                }
                double advance = step * voice.Rate;
                for (int frame = 0; frame < frames && voice.Position < voice.Sample.Length; frame++)
                {
                    int index = (int)voice.Position;
                    float sample = voice.Sample[index];
                    if (advance != 1)
                    {
                        int next = Math.Min(index + 1, voice.Sample.Length - 1);
                        sample += (voice.Sample[next] - sample) * (float)(voice.Position - index);
                    }
                    if (voice.Tone != 0)
                    {
                        voice.Low += filter * (sample - voice.Low);
                        sample += voice.Tone * 0.45f * (sample - voice.Low);
                    }
                    mix[frame * 2] += sample * voice.LeftGain;
                    mix[frame * 2 + 1] += sample * voice.RightGain;
                    voice.Position += advance;
                }
                if (voice.Position >= voice.Sample.Length)
                    voice.Sample = null;
                voices[i] = voice;
            }
        }
        return active;
    }

    public void SetReady(bool value)
    {
        lock (gate)
        {
            ready = value;
            if (!ready)
                Array.Clear(voices, 0, voices.Length);
        }
    }

    public static short Pcm16(float sample)
    {
        return (short)Math.Max(short.MinValue, Math.Min(short.MaxValue, sample));
    }

    private struct Voice
    {
        public short[] Sample;
        public double Position, Rate;
        public int Tone;
        public float LeftGain, RightGain, Low;
    }
}
