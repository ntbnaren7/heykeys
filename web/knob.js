// The volume knob: drag it round, scroll on it, or press it to mute. A hidden slider keeps it usable from the keyboard.
import { $, player } from "./core.js";

const SWEEP = 270; // Degrees from silent to full.
const NOTCH = 4; // Volume steps between two clicks of the knob.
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

// `turn` receives a volume from 0 to 100, `settle` runs when the hand lets go, and `mute` when the knob is pressed.
export function knob({ turn, settle, mute }) {
  const host = $("knob");
  let grip = null;
  let ready = false;
  let resting = 0;

  function to(level) {
    const before = Number($("volume").value);
    const next = Math.max(0, Math.min(100, level));
    if (Math.round(next) === before) return;
    turn(Math.round(next));
    if (Math.floor(next / NOTCH) !== Math.floor(before / NOTCH)) notch();
  }
  const angle = (event) => {
    const box = host.getBoundingClientRect();
    return Math.atan2(event.clientY - box.top - box.height / 2, event.clientX - box.left - box.width / 2) * 180 / Math.PI;
  };

  host.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    event.preventDefault();
    host.setPointerCapture(event.pointerId);
    grip = { angle: angle(event), level: Number($("volume").value), x: event.clientX, y: event.clientY, moved: false };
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
    grip.level = Math.max(0, Math.min(100, grip.level + by * 100 / SWEEP));
    to(grip.level);
  });
  const release = (event) => {
    if (!grip) return;
    const { moved } = grip;
    grip = null;
    host.classList.remove("held");
    if (moved) settle();
    else if (event.type === "pointerup") mute();
  };
  host.addEventListener("pointerup", release);
  host.addEventListener("pointercancel", release);

  // Scrolling turns the knob only once the pointer has moved onto it, so scrolling down the page never gets caught.
  addEventListener("scroll", () => { ready = false; }, { passive: true });
  host.addEventListener("wheel", (event) => {
    if (!ready || event.ctrlKey) return;
    event.preventDefault();
    const size = Math.min(NOTCH, Math.abs(event.deltaY) * (event.deltaMode ? 2 : 0.08));
    to(Number($("volume").value) - Math.sign(event.deltaY) * Math.max(1, size));
    clearTimeout(resting);
    resting = setTimeout(settle, 260);
  }, { passive: false });
}
