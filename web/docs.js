// The docs page. Its examples use the same sound engine and settings as the rest of the website.
import { $, FEELS, bus, change, element, feelOf, player, press, refresh, select, state, tap, title } from "./core.js";
import { drawBars } from "./bars.js";
import { keyCategory, keyPan } from "./engine.js";
import "./nav.js";
import "./footer.js";
import { knob } from "./knob.js";
import { glide, mark } from "./motion.js";

const here = document.querySelector("#menu [aria-current]");
mark(here);
document.fonts.ready.then(() => mark(here));
addEventListener("resize", () => mark(here));

/* The pad: one key for each topic, and a knob that flips through them. Only the open topic is on the page. */

const topics = [...document.querySelectorAll("#topics a")].map((key) => ({ key, name: key.textContent, article: $(key.hash.slice(1)) }));
const dial = $("flip").querySelector("input");
let open = -1;

function show(at) {
  if (at === open) return;
  const reader = document.querySelector(".reader");
  reader.style.setProperty("--from", at < open ? -0.5 : 0.5);
  open = at;
  topics.forEach(({ key, article }, other) => {
    article.hidden = other !== at;
    key.toggleAttribute("aria-current", other === at);
  });
  dial.value = at;
  dial.setAttribute("aria-valuetext", topics[at].name);
  $("flip").style.setProperty("--level", at / (topics.length - 1));
  for (const [link, topic, arrow] of [[$("before"), topics[at - 1], "← "], [$("after"), topics[at + 1], ""]]) {
    link.hidden = !topic;
    if (!topic) continue;
    link.hash = topic.key.hash;
    link.firstChild.textContent = arrow + topic.name + (arrow ? "" : " →");
  }
  document.title = `${topics[at].article.querySelector("h2").textContent}: HeyClicks docs`;
}

// Open a topic and put its start in view. On a phone the pad is above the text, so go down to the text.
function visit(at) {
  if (!topics[at]) return;
  show(at);
  history.replaceState(null, "", topics[at].key.hash);
  const top = innerWidth < 1081 ? topics[at].article.getBoundingClientRect().top + scrollY - 48 : 0;
  if (innerWidth < 1081 || scrollY > 0) glide(top);
}
const find = (hash) => topics.findIndex(({ key }) => key.hash === hash);
show(Math.max(0, find(location.hash)));
addEventListener("hashchange", () => { if (find(location.hash) >= 0) show(find(location.hash)); });
// Links to a topic, wherever they are on the page. This runs before the scrolling that other links do.
document.addEventListener("click", (event) => {
  const link = event.target.closest("a[href^='#']");
  if (!link || find(link.hash) < 0 || event.ctrlKey || event.metaKey || event.shiftKey) return;
  event.preventDefault();
  event.stopPropagation();
  visit(find(link.hash));
}, true);
knob({ host: $("flip"), turn: show, press: () => visit((open + 1) % topics.length), notch: 1, down: 1,
  settle: () => history.replaceState(null, "", topics[open].key.hash) });
dial.oninput = () => visit(Number(dial.value));
addEventListener("keydown", (event) => {
  if (event.target.closest("input,summary") || event.ctrlKey || event.altKey || event.metaKey) return;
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

/* The screen shows the last key you pressed and draws its sound */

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
  if (sound) drawBars($("lastBars"), sound.clip);
  if (document.activeElement === $("topic")) return;
  const side = !player.settings.stereo || !keyPan(key) ? "" : keyPan(key) < 0 ? ", left" : ", right";
  $("readout").textContent = sound ? `${nameOf(key)}: ${GROUPS[keyCategory(key)]}, take ${sound.take} of ${sound.takes}${side}` : "Sound is off";
});
bus.addEventListener("textend", () => { for (const key of document.querySelectorAll(".demo .pressed")) key.classList.remove("pressed"); });
drawBars($("lastBars"), []);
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
  const { windows } = state.downloads;
  $("getWindows").hidden = !windows;
  if (windows) $("getWindows").href = windows.url;
});
bus.addEventListener("switch", ({ detail: pack }) => { for (const node of document.querySelectorAll("[data-name]")) node.textContent = title(pack); });

/* Commands can be copied */

for (const block of document.querySelectorAll("article pre")) {
  const holder = element("div", "code-block");
  block.replaceWith(holder);
  const copy = element("button", "copy", "Copy");
  copy.onclick = async () => {
    try {
      await navigator.clipboard.writeText(block.textContent);
      copy.textContent = "Copied";
    } catch {
      getSelection().selectAllChildren(block);
      copy.textContent = "Selected";
    }
    setTimeout(() => { copy.textContent = "Copy"; }, 1600);
  };
  holder.append(block, copy);
}

await refresh();
