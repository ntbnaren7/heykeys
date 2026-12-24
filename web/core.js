// Shared state: the switch library, the selected switch, and every key that is pressed.
// Sections listen on `bus` for "switch" (a new selection), "key" (press or release), "settings", and "library".

import { Player, parsePack } from "./engine.js";

export const $ = (id) => document.getElementById(id);
// How much bigger the page is than it was drawn; see the top of style.css. Canvases need it, because they draw in pixels.
export const zoom = () => parseFloat(getComputedStyle(document.documentElement).fontSize) / 16;
export const player = new Player();
export const bus = new EventTarget();
export const state = { packs: [], selected: null };
export const FEELS = {
  Linear: "Smooth all the way down.",
  Tactile: "A bump you can feel, without a click.",
  Clicky: "A bump and an audible click.",
};
export const RIGHT = 0x100; // Tells apart left and right Shift, Ctrl, and Alt, which share key codes.
const OPENING = "inkwell"; // Every visit opens on this switch, unless a ?switch= link names another.
// Recorded switches have no colour of their own, so they take one from their name.
const NAMED = { Red: "#d9323b", Blue: "#1f6bd8", Brown: "#ffa04d", Black: "#5a4de0", Purple: "#9440e0", Oreo: "#3dd3e8" };
const CODES = { " ": 32, "\n": 13, "\b": 8, ";": 186, "=": 187, "+": 187, ",": 188, "-": 189, ".": 190, "/": 191, "?": 191,
  "`": 192, "[": 219, "{": 219, "\\": 220, "]": 221, "}": 221, "'": 222, "’": 222, "(": 57, ")": 48, "!": 49, "$": 52 };
const loaded = new Map();
const held = new Map();
let timers = [];
let pointer = null; // The last place that was pressed, where a new switch's colour spreads from.

const emit = (name, detail) => bus.dispatchEvent(new CustomEvent(name, { detail }));

let saved = {};
try { saved = JSON.parse(localStorage.getItem("heykeys")) ?? {}; } catch { /* start fresh */ }
Object.assign(player.settings, saved.settings);
export const favourites = new Set(saved.favourites);
export const best = saved.best ?? {};

export function save() {
  try {
    localStorage.setItem("heykeys", JSON.stringify({ settings: player.settings, favourites: [...favourites], best }));
  } catch { /* private browsing can refuse storage */ }
}

// Change a sound setting. Everything that shows settings listens for "settings".
export function change(name, value) {
  player.settings[name] = value;
  emit("settings");
  save();
}

export function element(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

// A button shaped like a key: the outer element is the skirt and the span is its top.
export function keycap(label, kind = "") {
  const button = element("button", `keycap ${kind}`.trim());
  button.append(element("span", "", label));
  return button;
}

/* Describing a switch */

export const known = (value) => value && value !== "Unknown" && value !== "None";
export const title = (pack) => pack.mode === "typing-demo" ? pack.board :
  pack.group === "recorded" ? `${pack.switchBrand} ${pack.switchModel}${known(pack.keycaps) ? ` ${pack.keycaps}` : ""}` : pack.switchModel;
export const feelOf = (pack) => pack.mode !== "typing-demo" && pack.switchFeel in FEELS ? pack.switchFeel : "Other";
export const colorOf = (pack) => pack.color ?? NAMED[Object.keys(NAMED).find((name) => pack.switchModel.includes(name))] ?? "#5fdb9a";
export const slug = (pack) => pack.id.replace(/^modelled-/, "");
export const blurbOf = (pack) => pack.blurb ?? "Recorded from a real keyboard.";

const DARK = "#1d1a16";
const LIGHT = "#fffaf2";
const channels = (hex) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16) / 255);

// Light or dark text, whichever reads better on this colour.
export function textOn(hex) {
  const [r, g, b] = channels(hex).map((value) => value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.2 ? DARK : LIGHT;
}

// The dark sections use the opposite hue, except for blues and purples: their opposite is a muddy brown.
function isCool(hex) {
  const [r, g, b] = channels(hex);
  return b === Math.max(r, g, b) && (b - Math.min(r, g, b)) > 0 && g - r < 0.8 * (b - Math.min(r, g, b));
}

export function capFor(pack) {
  const cap = element("span", "cap");
  cap.style.setProperty("--c", colorOf(pack));
  cap.style.setProperty("--l", textOn(colorOf(pack)));
  cap.append(element("i", "", title(pack)[0]));
  return cap;
}

/* Choosing a switch */

export function fetchPack(pack) {
  if (!loaded.has(pack.url)) {
    const request = fetch(pack.url).then((response) => {
      if (!response.ok) throw new Error(`the server answered ${response.status}`);
      return response.arrayBuffer();
    }).then(parsePack);
    request.catch(() => loaded.delete(pack.url));
    loaded.set(pack.url, request);
  }
  return loaded.get(pack.url);
}

// Dress the page in the switch's colour.
function wear(pack) {
  const root = document.documentElement.style;
  root.setProperty("--sw", colorOf(pack));
  const text = textOn(colorOf(pack));
  root.setProperty("--on-sw", text);
  document.documentElement.classList.toggle("pale", text === DARK);
  root.setProperty("--turn", isCool(colorOf(pack)) ? 0 : 170);
  emit("switch", pack);
}

let spreading = null;
// The new colour spreads over the page from where it was picked, where the browser can do that.
function spread(pack) {
  if (!document.startViewTransition || document.hidden || matchMedia("(prefers-reduced-motion:reduce)").matches) return wear(pack);
  const [x, y] = pointer ?? [innerWidth / 2, innerHeight / 2];
  const root = document.documentElement.style;
  root.setProperty("--x", `${x}px`);
  root.setProperty("--y", `${y}px`);
  root.setProperty("--reach", `${Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y))}px`);
  // Picking another switch before this one has spread skips ahead, which is not an error.
  const change = document.startViewTransition(() => { if (state.selected === pack) wear(pack); });
  change.ready.catch(() => {});
  spreading = change;
  change.finished.finally(() => { if (spreading === change) spreading = null; });
}

// While the colour spreads, the browser gives every press to the page itself instead of what is under the pointer. So a
// press ends the spreading, and is handed to the right place.
addEventListener("pointerdown", async (event) => {
  if (!spreading || event.button !== 0 || event.target !== document.documentElement) return;
  const change = spreading;
  change.skipTransition();
  await change.finished.catch(() => {});
  const under = document.elementFromPoint(event.clientX, event.clientY);
  if (under?.closest(".tile") && event.pointerType !== "touch") under.dispatchEvent(new PointerEvent("pointerdown", event));
  else under?.closest("button,a,label")?.click();
});

export async function select(pack) {
  stopText();
  const first = !state.selected;
  const same = state.selected === pack;
  state.selected = pack;
  if (first || same) wear(pack);
  else spread(pack);
  save();
  try {
    const audio = await fetchPack(pack);
    if (state.selected !== pack) return false;
    player.load(audio);
    notice(null);
    return true;
  } catch (error) {
    if (state.selected === pack) {
      player.load(null);
      notice(`${title(pack)} could not be loaded: ${error.message}. Choose it again to retry.`);
    }
    return false;
  }
}

export function notice(message) {
  $("notice").hidden = !message;
  $("notice").textContent = message ?? "";
}

export async function refresh() {
  try {
    const response = await fetch("packs.json", { cache: "no-store" });
    if (!response.ok) throw new Error();
    const data = await response.json();
    if (JSON.stringify(data.packs) !== JSON.stringify(state.packs)) {
      state.packs = data.packs;
      const linked = new URLSearchParams(location.search).get("switch");
      const find = (id) => state.packs.find((pack) => pack.id === id || slug(pack) === id);
      const pack = find(state.selected?.id) ?? find(linked) ?? find(OPENING) ?? state.packs[0];
      if (pack) await select(pack);
      emit("library");
    }
    if (data.error) notice(`The switches could not be regenerated. ${data.error}`);
  } catch {
    if (!state.packs.length) notice("The switches could not be loaded. Check your connection and reload the page.");
  }
}

/* Playing keys */

export function press(id, release, scripted = false) {
  const sound = player.play(id & 0xff, release);
  emit("key", { id, release, sound, scripted });
}

export function tap(id = 70, hold = 75) {
  player.wake();
  press(id, false);
  setTimeout(press, hold, id, true);
}

// "textend" carries true when the text reached its end, false when it was cut short, and nothing when only the keys lift.
export function stopText(ended = false) {
  if (!timers.length) return;
  timers.forEach(clearTimeout);
  timers = [];
  emit("textend", ended);
}

// Type `text` with uneven, human timing. `typed` runs with each character as it lands.
export function playText(text, typed, done) {
  stopText();
  player.wake();
  let at = 60;
  for (const letter of text) {
    const id = CODES[letter] ?? letter.toUpperCase().charCodeAt(0);
    const hold = 55 + Math.random() * 35;
    timers.push(setTimeout(() => { press(id, false, true); typed?.(letter); }, at), setTimeout(press, at + hold, id, true, true));
    at += 75 + Math.random() * 65 + (letter === " " ? 25 : letter === "\n" ? 260 : 0);
  }
  timers.push(setTimeout(() => { stopText(true); done?.(); }, at + 80));
}

// Holding a key makes one sound, and every release is matched to its own press.
addEventListener("keydown", (event) => {
  if (event.repeat || held.has(event.code)) return;
  if (!event.target.closest("dialog")) stopText();
  const id = /^(Shift|Control|Alt)Right$/.test(event.code) ? event.keyCode | RIGHT : event.keyCode;
  held.set(event.code, id);
  press(id, false);
});
addEventListener("keyup", (event) => {
  if (!held.has(event.code)) return;
  press(held.get(event.code), true);
  held.delete(event.code);
});
addEventListener("blur", () => {
  held.clear();
  emit("textend");
});
addEventListener("pointerdown", (event) => { pointer = [event.clientX, event.clientY]; }, true);
// After a mouse click, give the keyboard back to typing instead of leaving a button focused.
addEventListener("click", (event) => {
  if (event.detail > 0) event.target.closest("button, input[type=checkbox], input[type=range]")?.blur();
});

export function whenVisible(node, change, threshold = 0.35) {
  new IntersectionObserver(([entry]) => change(entry.isIntersecting), { threshold }).observe(node);
}
