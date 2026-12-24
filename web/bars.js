// A sound drawn as bars.
import { element } from "./core.js";

const BARS = 44;
const SPAN = 0.12 * 48000; // 120 ms across

// Draw a clip as bars, reusing the ones already there so that they can move.
export function drawBars(host, clip) {
  if (!host.childElementCount) host.append(...Array.from({ length: BARS }, () => element("i")));
  [...host.children].forEach((bar, at) => {
    let peak = 0;
    for (let i = Math.floor(at * SPAN / BARS); i < (at + 1) * SPAN / BARS; i++) peak = Math.max(peak, Math.abs(clip[i] ?? 0));
    bar.style.transform = `scaleY(${Math.max(0.05, Math.sqrt(peak / 32768)).toFixed(3)})`;
  });
}
