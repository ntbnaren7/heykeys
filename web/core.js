// Shared state: the switch library, the selected switch, and every key that is pressed.
// Sections listen on `bus` for "switch" (a new selection), "key" (press or release), and "library".

import { Player, parsePack } from "./engine.js";

export const $ = (id) => document.getElementById(id);
export const player = new Player();
export const bus = new EventTarget();
export const state = { packs: [], selected: null, downloads: {}, audition: null };
export const FEELS = {
  Linear: "Smooth all the way down.",
  Tactile: "A bump you can feel, without a click.",
  Clicky: "A bump and an audible click.",
};
export const RIGHT = 0x100; // Tells apart the two Shift keys, which share one key code.
const FALLBACK = { Linear: "#e58f78", Tactile: "#dcb36a", Clicky: "#8fb3e0", Other: "#9fb58a" };
const CODES = { " ": 32, "\n": 13, "\b": 8, ";": 186, "=": 187, "+": 187, ",": 188, "-": 189, ".": 190, "/": 191, "?": 191,
  "`": 192, "[": 219, "{": 219, "\\": 220, "]": 221, "}": 221, "'": 222, "’": 222, "(": 57, ")": 48, "!": 49, "$": 52 };
const loaded = new Map();
const held = new Map();
let timers = [];

const emit = (name, detail) => bus.dispatchEvent(new CustomEvent(name, { detail }));

let saved = {};
try { saved = JSON.parse(localStorage.getItem("heyclicks")) ?? {}; } catch { /* start fresh */ }
Object.assign(player.settings, saved.settings);
export const favourites = new Set(saved.favourites);
export const best = saved.best ?? {};

export function save() {
  try {
    localStorage.setItem("heyclicks", JSON.stringify({ id: state.selected?.id, settings: player.settings, favourites: [...favourites], best }));
  } catch { /* private browsing can refuse storage */ }
}

export function element(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

/* Describing a switch */

export const known = (value) => value && value !== "Unknown" && value !== "None";
export const title = (pack) => pack.mode === "typing-demo" ? pack.board :
  pack.group === "recorded" ? `${pack.switchBrand} ${pack.switchModel}${known(pack.keycaps) ? ` ${pack.keycaps}` : ""}` : pack.switchModel;
export const feelOf = (pack) => pack.mode !== "typing-demo" && pack.switchFeel in FEELS ? pack.switchFeel : "Other";
export const colorOf = (pack) => pack.color ?? FALLBACK[feelOf(pack)];
export const slug = (pack) => pack.id.replace(/^modelled-/, "");
export const blurbOf = (pack) => pack.blurb ?? "Recorded from a real keyboard.";

export function textOn(hex) {
  const [r, g, b] = [1, 3, 5].map((at) => (parseInt(hex.slice(at, at + 2), 16) / 255) ** 2.2);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.2 ? "#1d1a16" : "#fffaf2";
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

export async function select(pack) {
  stopText();
  state.selected = pack;
  const root = document.documentElement.style;
  root.setProperty("--sw", colorOf(pack));
  root.setProperty("--on-sw", textOn(colorOf(pack)));
  emit("switch", pack);
  save();
  try {
    const audio = await fetchPack(pack);
    if (state.selected !== pack) return false;
    if (!state.audition) player.load(audio);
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
    state.downloads = data.downloads ?? {};
    if (JSON.stringify(data.packs) !== JSON.stringify(state.packs)) {
      state.packs = data.packs;
      const linked = new URLSearchParams(location.search).get("switch");
      const find = (id) => state.packs.find((pack) => pack.id === id || slug(pack) === id);
      const pack = find(state.selected?.id) ?? find(linked) ?? find(saved.id) ?? find("butterscotch") ?? state.packs[0];
      if (pack && !state.audition) await select(pack);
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

export function stopText() {
  if (!timers.length) return;
  timers.forEach(clearTimeout);
  timers = [];
  emit("textend");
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
  timers.push(setTimeout(() => { stopText(); done?.(); }, at + 80));
}

// Holding a key makes one sound, and every release is matched to its own press.
addEventListener("keydown", (event) => {
  if (event.repeat || held.has(event.code)) return;
  if (!event.target.closest("dialog")) stopText();
  const id = event.code === "ShiftRight" ? 16 | RIGHT : event.keyCode;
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
// After a mouse click, give the keyboard back to typing instead of leaving a button focused.
addEventListener("click", (event) => {
  if (event.detail > 0) event.target.closest("button, input[type=checkbox], input[type=range]")?.blur();
});

export function whenVisible(node, change, threshold = 0.35) {
  new IntersectionObserver(([entry]) => change(entry.isIntersecting), { threshold }).observe(node);
}
