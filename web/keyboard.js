// The on-screen keyboards in the hero and the typing test: a 65% board, 16 key widths across.
import { $, RIGHT, bus, element, press, player } from "./core.js";
import { KNOB } from "./knob.js";
import { volumeKnob } from "./volume.js";

// [key code, label, width, kind]. A two-part label is printed as shifted and plain legends.
// "extra" keys are hidden on phones.
const alphas = (text) => [...text].map((c) => [c.charCodeAt(0), c]);
const numbers = [..."1234567890"].map((c, at) => [c.charCodeAt(0), `${"!@#$%^&*()"[at]} ${c}`]);
const KEYS = [
  [[27, "esc", 1, "accent extra"], ...numbers, [189, "_ -", 1, "extra"], [187, "+ =", 1, "extra"], [8, "back", 2, "mod"], [46, "del", 1, "mod extra"]],
  [[9, "tab", 1.5, "mod extra"], ...alphas("QWERTYUIOP"), [219, "{ [", 1, "extra"], [221, "} ]", 1, "extra"], [220, "| \\", 1.5, "mod extra"], [33, "pgup", 1, "mod extra"]],
  [[20, "caps", 1.75, "mod extra"], ...alphas("ASDFGHJKL"), [186, ": ;", 1, "extra"], [222, "\" '", 1, "extra"], [13, "enter", 2.25, "accent"], [34, "pgdn", 1, "mod extra"]],
  [[16, "shift", 2.25, "mod"], ...alphas("ZXCVBNM"), [188, "< ,", 1, "extra"], [190, "> .", 1, "extra"], [191, "? /", 1, "extra"], [16 | RIGHT, "shift", 1.75, "mod extra"], [38, "↑", 1, "accent extra"], [35, "end", 1, "mod extra"]],
  [[17, "ctrl", 1.25, "mod"], [91, "win", 1.25, "mod extra"], [18, "alt", 1.25, "mod"], [32, "", 6.25], [18 | RIGHT, "alt", 1.5, "mod extra"], [17 | RIGHT, "ctrl", 1.5, "mod extra"], [37, "←", 1, "accent extra"], [40, "↓", 1, "accent extra"], [39, "→", 1, "accent extra"]],
];

// A Mac names some keys differently, and has Command beside the space bar.
const MAC = { back: "delete", enter: "return" };
const MAC_KEYS = [...KEYS.slice(0, 4).map((keys) => keys.map(([id, label, ...rest]) => [id, MAC[label] ?? label, ...rest])),
  [[17, "ctrl", 1.25, "mod"], [18, "opt", 1.25, "mod"], [91, "cmd", 1.25, "mod"], [32, "", 6.25], [93, "cmd", 1.5, "mod"], [18 | RIGHT, "opt", 1.5, "mod"], ...KEYS[4].slice(-3)]];

// A volume knob the size of one key, in the corner where Del would be.
function corner() {
  const host = element("span", "knob");
  host.title = "Turn for volume, press to mute";
  host.style.setProperty("--w", 1);
  host.innerHTML = `<input type="range" min="0" max="100" aria-label="Volume">${KNOB}<output></output>`;
  volumeKnob(host, host.lastChild);
  return host;
}

// `pressed` runs with the key code when a key on this board is clicked or touched. `withKnob` puts a volume knob in the corner,
// and `mac` prints a Mac's names on the keys.
export function board(host, pressed, withKnob = false, mac = false) {
  const caps = new Map();
  for (const keys of mac ? MAC_KEYS : KEYS) {
    const row = element("div", "row");
    for (const [id, label, width = 1, kind = ""] of keys) {
      if (withKnob && id === 46) {
        row.append(corner());
        continue;
      }
      const cap = element("button", `key ${kind}`);
      const top = element("span");
      top.append(...label.split(" ").map((legend) => element("b", "", legend)));
      cap.append(top);
      cap.tabIndex = -1;
      cap.setAttribute("aria-label", label.split(" ").pop() || "space");
      cap.style.setProperty("--w", width);
      cap.style.setProperty("--span", width * 4);
      cap.onpointerdown = (event) => {
        event.preventDefault();
        cap.setPointerCapture(event.pointerId);
        player.wake();
        press(id, false);
        pressed?.(id);
      };
      cap.onpointerup = cap.onpointercancel = () => {
        if (cap.classList.contains("down")) press(id, true);
      };
      caps.set(id, cap);
      row.append(cap);
    }
    host.append(row);
  }
  bus.addEventListener("key", ({ detail }) => caps.get(detail.id)?.classList.toggle("down", !detail.release));
  bus.addEventListener("textend", () => caps.forEach((cap) => cap.classList.remove("down")));
}

board($("keyboard"), null, true);

// Space should play a sound here, not scroll the page away from the keyboard.
addEventListener("keydown", (event) => {
  if (event.code !== "Space" || event.target !== document.body) return;
  const { top, bottom } = $("keyboard").getBoundingClientRect();
  if (bottom > 80 && top < innerHeight - 80) event.preventDefault();
});
