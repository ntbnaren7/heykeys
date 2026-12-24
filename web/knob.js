// A metal knob: drag it round, scroll on it, or press it. The hidden slider inside sets its range and keeps it usable from the keyboard.
import { player } from "./core.js";

const SWEEP = 270; // Degrees from one end to the other.

export const KNOB = '<i class="grip"></i><i class="face"></i><i class="mark"></i>';
let grain = null;

// The faint click of a detent. It follows the volume, so it gets quieter as you turn down.
function notch() {
  if (player.settings.muted) return;
  const context = player.wake();
  if (!grain) {
    grain = context.createBuffer(1, 240, 48000);
    const samples = grain.getChannelData(0);
    for (let at = 0; at < samples.length; at++) samples[at] = (Math.random() * 2 - 1) * Math.exp(-at / 28);
  }
  const source = context.createBufferSource();
  const gain = context.createGain();
  source.buffer = grain;
  gain.gain.value = 0.03 + 0.12 * player.settings.volume;
  source.connect(gain).connect(context.destination);
  source.start();
}

// `turn` receives the new value, `settle` runs when the hand lets go, and `press` when the knob is pressed.
// `notch` is how many steps lie between two clicks. Scrolling down turns it by `down`: back for a volume, on for a list.
export function knob({ host, turn, settle, press, notch: gap = 4, down = -1 }) {
  const input = host.querySelector("input");
  const most = Number(input.max);
  let grip = null;
  let ready = false;
  let resting = 0;
  let rolled = null;

  const clamp = (level) => Math.max(0, Math.min(most, level));
  function to(level) {
    const before = Number(input.value);
    if (Math.round(level) === before) return;
    turn(Math.round(level));
    if (gap === 1 || Math.floor(level / gap) !== Math.floor(before / gap)) notch();
  }
  const angle = (event) => {
    const box = host.getBoundingClientRect();
    return Math.atan2(event.clientY - box.top - box.height / 2, event.clientX - box.left - box.width / 2) * 180 / Math.PI;
  };

  host.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    event.preventDefault();
    host.setPointerCapture(event.pointerId);
    grip = { angle: angle(event), level: Number(input.value), x: event.clientX, y: event.clientY, moved: false };
    host.classList.add("held");
  });
  host.addEventListener("pointermove", (event) => {
    ready = true;
    if (!grip) return;
    // A small wobble while pressing is not a turn.
    if (!grip.moved && Math.hypot(event.clientX - grip.x, event.clientY - grip.y) < 4) return;
    grip.moved = true;
    const now = angle(event);
    const by = ((now - grip.angle + 540) % 360) - 180;
    grip.angle = now;
    // Past either end the knob stops, and turning back takes hold at once.
    grip.level = clamp(grip.level + by * most / SWEEP);
    to(grip.level);
  });
  const release = (event) => {
    if (!grip) return;
    const { moved } = grip;
    grip = null;
    host.classList.remove("held");
    if (moved) settle?.();
    else if (event.type === "pointerup") press();
  };
  host.addEventListener("pointerup", release);
  host.addEventListener("pointercancel", release);

  // Scrolling turns the knob only once the pointer has moved onto it, so scrolling down the page never gets caught.
  addEventListener("scroll", () => { ready = false; }, { passive: true });
  host.addEventListener("wheel", (event) => {
    if (!ready || event.ctrlKey) return;
    event.preventDefault();
    const pull = Math.abs(event.deltaY) * (event.deltaMode ? 25 : 1);
    const size = gap === 1 ? Math.min(1, pull / 100) : Math.max(1, Math.min(gap, pull * 0.08));
    rolled = clamp((rolled ?? Number(input.value)) + Math.sign(event.deltaY) * down * size);
    to(rolled);
    clearTimeout(resting);
    resting = setTimeout(() => { rolled = null; settle?.(); }, 260);
  }, { passive: false });
}
