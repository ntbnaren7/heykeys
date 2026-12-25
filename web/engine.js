// Browser port of windows/Recording.cs, Keyboard.cs, and AudioMixer. Keep the clip order,
// key categories, take choice, tone, pan, and pitch rules the same as the desktop apps.

const RATE = 48000;
const CLIPS = { "typing-demo": 3, "switch-preview": 9, modelled: 60 };

export function parsePack(data) {
  const view = new DataView(data);
  const text = new TextDecoder();
  if (text.decode(new Uint8Array(data, 0, 8)) !== "HEYKEY01") throw new Error("Not a HeyKeys pack");
  const size = view.getUint32(8, true);
  const metadata = JSON.parse(text.decode(new Uint8Array(data, 12, size)));
  const clips = [];
  let cursor = 12 + size;
  while (cursor < data.byteLength) {
    const frames = view.getUint32(cursor, true);
    clips.push(new Int16Array(data.slice(cursor + 4, cursor + 4 + frames * 2)));
    cursor += 4 + frames * 2;
  }
  if (clips.length !== (CLIPS[metadata.mode] ?? 36)) throw new Error("The pack has the wrong number of clips");
  return { mode: metadata.mode, clips, buffers: new Map() };
}

const takeCount = (mode) => mode === "modelled" ? 5 : 3;

export function clipIndex(mode, category, release, take) {
  if (mode === "typing-demo") return take;
  if (mode === "switch-preview") {
    if (!release && category >= 1 && category <= 3) return 5 + category;
    return (release ? 3 : 0) + take;
  }
  return ((release ? 6 : 0) + category) * takeCount(mode) + take;
}

// `key` is a Windows virtual-key code, which is also what KeyboardEvent.keyCode reports.
export function keyCategory(key) {
  if (key === 0x20) return 1;
  if (key === 0x0d) return 2;
  if (key === 0x08) return 3;
  if ((key >= 0x10 && key <= 0x12) || key === 0x14 || key === 0x5b || key === 0x5c) return 4;
  if ((key >= 0x21 && key <= 0x28) || key === 0x2d || key === 0x2e) return 5;
  return 0;
}

export function keyPan(key) {
  const letter = key >= 0x30 && key <= 0x5a ? String.fromCharCode(key) : "";
  if (letter && "12345QWERTASDFGZXCVB".includes(letter)) return -0.38;
  if (letter && "67890YUIOPHJKLNM".includes(letter)) return 0.38;
  if (key === 0x5b || key === 0x09 || key === 0x14) return -0.38;
  if (key === 0x5c || key === 0x0d || key === 0x08 || (key >= 0x21 && key <= 0x2e)) return 0.38;
  return 0;
}

// Each key keeps its own slight pitch. They are dealt out anew each time, so that nobody who hears them can look up the key.
const pitches = [...crypto.getRandomValues(new Uint32Array(61))]
  .map((order, at) => ({ order, step: at - 30 })).sort((a, b) => a.order - b.order).map(({ step }) => step);
const keyPitch = (key) => 1 + pitches[key % 61] / 1000;

export class Player {
  constructor() {
    this.settings = { volume: 0.8, tone: 0, release: true, stereo: false, muted: false };
    this.pack = null;
    this.lastTakes = new Array(12).fill(0);
  }

  load(pack) {
    this.pack = pack;
  }

  // Browsers only allow audio to start from a key press or click.
  wake() {
    this.context ??= new AudioContext({ latencyHint: "interactive", sampleRate: RATE });
    if (this.context.state !== "running") this.context.resume();
    return this.context;
  }

  buffer(index) {
    const tone = this.settings.tone;
    const id = `${index}:${tone}`;
    const { buffers } = this.pack;
    if (!buffers.has(id)) {
      const clip = this.pack.clips[index];
      const buffer = this.context.createBuffer(1, clip.length, RATE);
      const output = buffer.getChannelData(0);
      let low = 0;
      for (let i = 0; i < clip.length; i++) {
        let sample = clip[i] / 32768;
        if (tone) {
          low += 0.18 * (sample - low);
          sample += tone * 0.45 * (sample - low);
        }
        output[i] = sample;
      }
      buffers.set(id, buffer);
    }
    return buffers.get(id);
  }

  play(key, release) {
    const { pack, settings } = this;
    if (!pack || settings.muted || settings.volume <= 0) return null;
    if (release && (!settings.release || pack.mode === "typing-demo")) return null;
    const context = this.wake();
    const category = keyCategory(key);
    const count = takeCount(pack.mode);
    const group = (release ? 6 : 0) + category;
    let take = Math.floor(Math.random() * count);
    if (take === this.lastTakes[group]) take = (take + 1) % count;
    this.lastTakes[group] = take;

    const source = context.createBufferSource();
    const index = clipIndex(pack.mode, category, release, take);
    source.buffer = this.buffer(index);
    let volume = settings.volume;
    if (pack.mode === "modelled") {
      source.playbackRate.value = keyPitch(key) + (Math.random() - 0.5) * 0.04;
      volume *= 1 - 0.12 * Math.random();
    }
    const pan = settings.stereo ? keyPan(key) : 0;
    const merger = context.createChannelMerger(2);
    [1 - Math.max(0, pan), 1 + Math.min(0, pan)].forEach((side, channel) => {
      const gain = context.createGain();
      gain.gain.value = volume * side;
      source.connect(gain).connect(merger, 0, channel);
    });
    merger.connect(context.destination);
    source.onended = () => merger.disconnect();
    source.start();
    return { clip: pack.clips[index], take: take + 1, takes: count, rate: source.playbackRate.value };
  }
}
