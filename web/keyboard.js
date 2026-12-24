// The on-screen keyboard in the hero.
import { $, RIGHT, bus, element, press, player } from "./core.js";

// [key code, label, width, kind]. "extra" keys are hidden on phones.
const letters = (text) => text.split("").map((c) => [c.charCodeAt(0), c]);
const KEYS = [
  [[192, "`", 1, "extra"], ...letters("1234567890"), [189, "-", 1, "extra"], [187, "=", 1, "extra"], [8, "⌫", 2, "mod"]],
  [[9, "tab", 1.5, "mod extra"], ...letters("QWERTYUIOP"), [219, "[", 1, "extra"], [221, "]", 1, "extra"], [220, "\\", 1.5, "mod extra"]],
  [[20, "caps", 1.75, "mod extra"], ...letters("ASDFGHJKL"), [186, ";", 1, "extra"], [222, "'", 1, "extra"], [13, "enter", 2.25, "accent"]],
  [[16, "shift", 2.25, "mod"], ...letters("ZXCVBNM"), [188, ",", 1, "extra"], [190, ".", 1, "extra"], [191, "/", 1, "extra"], [16 | RIGHT, "shift", 2.75, "mod extra"]],
  [[17, "ctrl", 1.5, "mod"], [18, "alt", 1.5, "mod"], [32, "", 6.75], [37, "←", 1.3, "mod extra"], [38, "↑", 1.3, "mod extra"], [40, "↓", 1.3, "mod extra"], [39, "→", 1.3, "mod extra"]],
];
const caps = new Map();

for (const keys of KEYS) {
  const row = element("div", "row");
  for (const [id, label, width = 1, kind = ""] of keys) {
    const cap = element("button", `key ${kind}`);
    cap.append(element("span", "", label));
    cap.tabIndex = -1;
    cap.setAttribute("aria-label", label || "space");
    cap.style.setProperty("--w", width);
    cap.onpointerdown = (event) => {
      event.preventDefault();
      cap.setPointerCapture(event.pointerId);
      player.wake();
      press(id, false);
    };
    cap.onpointerup = cap.onpointercancel = () => {
      if (cap.classList.contains("down")) press(id, true);
    };
    caps.set(id, cap);
    row.append(cap);
  }
  $("keyboard").append(row);
}

bus.addEventListener("key", ({ detail }) => caps.get(detail.id)?.classList.toggle("down", !detail.release));
bus.addEventListener("textend", () => caps.forEach((cap) => cap.classList.remove("down")));

// Space should play a sound here, not scroll the page away from the keyboard.
addEventListener("keydown", (event) => {
  if (event.code !== "Space" || event.target !== document.body) return;
  const { top, bottom } = $("keyboard").getBoundingClientRect();
  if (bottom > 80 && top < innerHeight - 80) event.preventDefault();
});
