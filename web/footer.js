// The footer is a desk with small keyboards left all over it. They play when clicked, and type along with yours.
import { $, bus, player, press } from "./core.js";

// Rows of key widths. "1x4" is four keys, "_1" a gap, "m" a modifier, "a" an accent key, and "o" a knob.
const MAIN = ["1x13 2m", "1.5m 1x12 1.5m", "1.75m 1x11 2.25a", "2.25m 1x10 2.75m", "1.25mx3 6.25 1.25mx4"];
const extend = (rows, ends) => rows.map((row, at) => `${row} ${ends[at]}`);
const TKL = extend(["1a _1 1x4 _.5 1mx4 _.5 1x4", ...MAIN], ["_.25 1mx3", "_.25 1mx3", "_.25 1mx3", "", "_1.25 1a", "_.25 1ax3"]);
const LAYOUTS = {
  sixty: MAIN,
  tkl: TKL,
  full: extend(TKL, ["_.25 1mx4", "_.25 1mx4", "_.25 1x3 1m", "_3.5 1x3 1m", "_1.25 1x3 1a", "_.25 2 1 1a"]),
  seventyfive: ["1a 1x4 1mx4 1x4 1mx3", "1x13 2m 1m", "1.5m 1x12 1.5m 1m", "1.75m 1x11 2.25a 1m", "2.25m 1x10 1.75m 1a 1m", "1.25mx3 6.25 1mx3 1ax3"],
  ortho: ["1m 1x10 1m", "1m 1x10 1a", "1m 1x10 1m", "1mx4 2x2 1mx4"],
  numpad: ["1mx4", "1x3 1m", "1x3 1m", "1x3 1a", "2 1 1a"],
  macro: ["1o 1mx2", "1x3", "1x2 1a"],
};

// [layout, colours, x, y, turn, x and y on small screens]. x is sixteenths of a rem from the middle; on small screens, percent across.
const DESK = [
  ["tkl", "dark", -438, 104, -9, 24, 66],
  ["macro", "bright", -228, 62, 15, 57, 50],
  ["sixty", "light", -62, 74, 6, 84, 84],
  ["seventyfive", "second", 190, 128, -7, 32, 178],
  ["numpad", "dark", 356, 72, 13, 68, 160],
  ["ortho", "pale", 506, 138, -13, 95, 196],
  ["ortho", "second", -78, 262, -16],
  ["full", "dark", -84, 418, 8],
  ["macro", "light", 556, 478, -18],
  ["sixty", "bright", 352, 496, 5],
  ["sixty", "bright", -742, 300, 68],
  ["tkl", "light", 748, 330, -66],
  ["numpad", "pale", -690, 74, -20],
  ["seventyfive", "pale", -900, 110, 12],
  ["full", "second", 890, 90, 9],
  ["ortho", "dark", -900, 430, -8],
  ["numpad", "bright", 900, 440, 18],
];

const U = 13;
const DEEP = 3; // How far a key stands above the case.
const box = (kind, x, y, w, h, r) => `<rect class="${kind}" x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}"/>`;

function draw(name) {
  const rows = LAYOUTS[name];
  let keys = "";
  let wide = 0;
  rows.forEach((row, at) => {
    let x = 6;
    const y = 5 + at * U + (rows.length === 6 && at && name !== "seventyfive" ? 4 : 0);
    for (const token of row.split(" ").filter(Boolean)) {
      const [, gap, width, kind, count = 1] = token.match(/^(_?)([\d.]+)([amo]?)(?:x(\d+))?$/);
      for (let n = 0; n < count; n++, x += width * U) {
        const w = width * U - 1.2;
        if (gap) continue;
        if (kind === "o") keys += `<circle class="turn" cx="${x + w / 2}" cy="${y + 6}" r="5.6"/><path class="tick" d="M${x + w / 2} ${y + 5}v-3.4"/>`;
        else keys += `<g class="k ${kind}" data-w="${width}">${box("skirt", x, y, w, 11.8, 2.6)}${box("dish", x + 1.4, y + 0.5, w - 2.8, 11.8 - DEEP, 2)}</g>`;
      }
    }
    wide = Math.max(wide, x);
  });
  const [w, h] = [wide + 5, rows.length * U + (rows.length === 6 && name !== "seventyfive" ? 4 : 0) + 9];
  return `<svg viewBox="0 0 ${w} ${h + 5}" style="width:${w / 16}rem;height:${(h + 5) / 16}rem">${box("lip", 0, 5, w, h, 8)}${box("case", 0, 0, w, h, 8)}${keys}</svg>`;
}

const boards = DESK.map(([name, colours, x, y, turn, mx, my], at) => {
  const mini = document.createElement("div");
  mini.className = `mini ${colours}${mx === undefined ? " spare" : ""}`;
  mini.innerHTML = draw(name);
  for (const [key, value] of Object.entries({ x: `${x / 16}rem`, y: `${y / 16}rem`, turn: `${turn}deg`, mx: `${mx ?? 0}%`, my: `${(my ?? 0) / 16}rem`, i: at })) mini.style.setProperty(`--${key}`, value);
  $("desk").append(mini);
  return [...mini.querySelectorAll(".k")];
});

let held = null;
function lift() {
  if (!held) return;
  const { key, id } = held;
  held = null;
  press(id, true, true);
  setTimeout(() => key.classList.remove("down"), 70);
}
$("desk").addEventListener("pointerdown", (event) => {
  const key = event.target.closest(".k");
  if (!key || event.button !== 0) return;
  lift();
  const id = key.dataset.w > 3 ? 32 : key.classList.contains("a") ? 13 : key.classList.contains("m") ? 16 : 70;
  held = { key, id };
  key.classList.add("down");
  player.wake();
  press(id, false, true);
});
for (const name of ["pointerup", "pointercancel", "blur"]) addEventListener(name, lift);

let near = false;
new IntersectionObserver(([entry]) => { near = entry.isIntersecting; }).observe($("desk"));
bus.addEventListener("key", ({ detail: { id, release, scripted } }) => {
  if (scripted || (!near && !release)) return;
  // Every key you own lands somewhere different on each board, except the space bar.
  boards.forEach((keys, at) => {
    const space = id === 32 && keys.find((key) => key.dataset.w > 3);
    (space || keys[(id * 7 + at * 11) % keys.length]).classList.toggle("down", !release);
  });
});
bus.addEventListener("textend", () => boards.flat().forEach((key) => key.classList.remove("down")));
