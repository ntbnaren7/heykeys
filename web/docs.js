// The docs page. Its examples use the same sound engine and settings as the rest of the website.
import { $, FEELS, bus, change, element, feelOf, player, press, refresh, select, state, tap, title } from "./core.js";
import { drawBars } from "./bars.js";
import { keyCategory, keyPan } from "./engine.js";
import { copies } from "./copy.js";
import "./nav.js";
import "./footer.js";
import "./count.js";
import { knob } from "./knob.js";
import { glide, questions } from "./motion.js";
import { fill } from "./fit.js";

fill([...document.querySelectorAll(".lead h1 span")]);

/* The pad has one key for each topic, and a knob. The topics follow it, each on a screen of its own. */

const topics = [...document.querySelectorAll("#topics a")].map((key) => ({ key, name: key.textContent, article: $(key.hash.slice(1)) }));
const dial = $("flip").querySelector("input"); // 0 is the pad itself, and the first topic is 1.
const still = matchMedia("(prefers-reduced-motion:reduce)").matches;
let open; // The topic that is chosen, or -1 at the top.
let leading = 0; // Until this time the page is on its way to a topic, so the topics it passes don't count.

function show(at) {
  if (at === open) return;
  open = at;
  topics.forEach(({ key }, other) => key.toggleAttribute("aria-current", other === at));
  dial.value = at + 1;
  dial.setAttribute("aria-valuetext", topics[at]?.name ?? "None");
  $("flip").style.setProperty("--level", (at + 1) / topics.length);
  $("where").textContent = topics[at]?.name ?? "Docs";
}

function visit(at) {
  if (at >= topics.length || at < -1) return;
  show(at);
  history.replaceState(null, "", topics[at]?.key.hash ?? location.pathname + location.search);
  const top = at < 0 ? 0 : topics[at].article.getBoundingClientRect().top + scrollY;
  leading = performance.now() + 1400;
  if (still) scrollTo({ top, behavior: "instant" });
  else glide(top);
}

function follow() {
  if (performance.now() < leading) return;
  show(topics.findLastIndex(({ article }) => article.getBoundingClientRect().top < innerHeight * 0.4));
}
addEventListener("scroll", follow, { passive: true });
for (const name of ["wheel", "touchmove"]) addEventListener(name, () => { leading = 0; }, { passive: true });
follow();

const find = (hash) => topics.findIndex(({ key }) => key.hash === hash);
// Links to a topic, wherever they are on the page. This runs before the scrolling that other links do.
document.addEventListener("click", (event) => {
  const link = event.target.closest("a[href^='#']");
  if (!link || find(link.hash) < 0 || event.ctrlKey || event.metaKey || event.shiftKey) return;
  event.preventDefault();
  event.stopPropagation();
  visit(find(link.hash));
}, true);
// Turning the knob only points at a topic. The page goes there when the hand lets go.
knob({ host: $("flip"), turn: (at) => { show(at - 1); say(topics[at - 1]?.name ?? "Press any key"); }, settle: () => visit(open), press: () => visit(Math.max(0, open)), notch: 1, down: 1 });
dial.oninput = () => visit(Number(dial.value) - 1);
addEventListener("keydown", (event) => {
  if (event.target.closest("input,summary") || document.querySelector("dialog[open]") || event.ctrlKey || event.altKey || event.metaKey) return;
  if (event.key === "ArrowRight") visit(open + 1);
  if (event.key === "ArrowLeft") visit(open - 1);
});

// Searching looks through the text of every topic. Keys without a match go dark.
$("topic").oninput = () => {
  const words = $("topic").value.toLowerCase().split(/\s+/).filter(Boolean);
  let found = 0;
  for (const { key, name, article } of topics) {
    const text = `${name} ${article.textContent}`.toLowerCase();
    const hit = words.every((word) => text.includes(word));
    key.classList.toggle("dim", !hit);
    found += hit;
  }
  $("readout").textContent = !words.length ? "Press any key" : found ? `${found} ${found === 1 ? "topic" : "topics"}. Enter opens the first.` : "Nothing about that yet";
};
$("topic").onkeydown = (event) => {
  if (event.key === "Enter") visit(topics.findIndex(({ key }) => !key.classList.contains("dim")));
};

/* The screens show the last key you pressed and draw its sound */

// The pad's own screen keeps what a search found.
function say(words) {
  for (const line of document.querySelectorAll("[data-readout]")) if (line.id !== "readout" || document.activeElement !== $("topic")) line.textContent = words;
}
const GROUPS = ["regular", "space", "enter", "backspace", "modifier", "navigation"];
const NAMES = { 8: "back", 9: "tab", 13: "enter", 16: "shift", 17: "ctrl", 18: "alt", 20: "caps", 27: "esc", 32: "space", 33: "pgup", 34: "pgdn", 35: "end", 36: "home",
  37: "←", 38: "↑", 39: "→", 40: "↓", 45: "ins", 46: "del", 91: "win", 186: ";", 187: "=", 188: ",", 189: "-", 190: ".", 191: "/", 192: "`", 219: "[", 220: "\\", 221: "]", 222: "'" };
const nameOf = (key) => NAMES[key] ?? (key >= 112 && key <= 123 ? `F${key - 111}` : key >= 48 && key <= 90 ? String.fromCharCode(key) : "key");

bus.addEventListener("key", ({ detail: { id, release, sound } }) => {
  const key = id & 0xff;
  for (const demo of document.querySelectorAll("[data-play]")) {
    if (Number(demo.dataset.play) === key) demo.classList.toggle("pressed", !release);
  }
  if (release) return;
  if (sound) for (const bars of document.querySelectorAll("[data-bars]")) drawBars(bars, sound.clip);
  const side = !player.settings.stereo || !keyPan(key) ? "" : keyPan(key) < 0 ? ", left" : ", right";
  say(sound ? `${nameOf(key)}: ${GROUPS[keyCategory(key)]}, take ${sound.take} of ${sound.takes}${side}` : "Sound is off");
});
bus.addEventListener("textend", () => { for (const key of document.querySelectorAll(".demo .pressed")) key.classList.remove("pressed"); });
for (const bars of document.querySelectorAll("[data-bars]")) drawBars(bars, []);
// Each key in an example plays the key it stands for.
for (const key of document.querySelectorAll("[data-play]")) {
  key.dataset.key = key.dataset.play;
  const id = Number(key.dataset.play);
  let down = false;
  const lift = () => {
    if (down) press(id, true);
    down = false;
  };
  key.onpointerdown = (event) => {
    if (event.button !== 0) return;
    key.setPointerCapture(event.pointerId);
    player.wake();
    down = true;
    press(id, false);
  };
  key.onpointerup = key.onpointercancel = lift;
}

/* Settings */

function render() {
  const { settings } = player;
  $("release").checked = settings.release;
  $("stereo").checked = settings.stereo;
  for (const button of $("toneKeys").children) button.setAttribute("aria-pressed", Number(button.dataset.tone) === settings.tone);
}
bus.addEventListener("settings", render);
for (const button of $("toneKeys").children) button.onclick = () => { change("tone", Number(button.dataset.tone)); tap(); };
for (const name of ["release", "stereo"]) $(name).onchange = () => change(name, $(name).checked);
render();

/* The switches */

bus.addEventListener("library", () => {
  for (const node of document.querySelectorAll("[data-count]")) node.textContent = state.packs.length;
  for (const feel of Object.keys(FEELS)) {
    const pool = state.packs.filter((pack) => pack.group === "modelled" && feelOf(pack) === feel);
    const card = $(`feel${feel}`);
    card.querySelector("small").textContent = `${pool.length} to try`;
    card.querySelector("button").onclick = async () => {
      const others = pool.filter((pack) => pack !== state.selected);
      player.wake();
      if (await select(others[Math.floor(Math.random() * others.length)])) tap();
    };
  }
});
bus.addEventListener("switch", ({ detail: pack }) => { for (const node of document.querySelectorAll("[data-name]")) node.textContent = title(pack); });

questions([...document.querySelectorAll("#trouble details")]);

/* Commands can be copied */

for (const block of document.querySelectorAll(".text pre")) {
  const holder = element("div", "code-block");
  block.replaceWith(holder);
  const copy = element("button", "copy", "Copy");
  copies(copy, block);
  holder.append(block, copy);
}

await refresh();
