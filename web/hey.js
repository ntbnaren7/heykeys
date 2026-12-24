// The three giant keys. They spell "hey", and while you type they show the last three characters you pressed.
import { $, bus, player, press } from "./core.js";

const keys = [...document.querySelectorAll("[data-hey]")];
const WORD = ["h", "e", "y"];
const REST = 1400; // How long after the last key they say "hey" again.
const down = new Map(); // The key that was pressed, and which giant key went down for it.
let turn = 0;
let resting = 0;
let legend = null;

const say = (key, letter) => { key.querySelector("b").textContent = letter; };
const settled = () => {
  keys.forEach((key, at) => say(key, WORD[at]));
  turn = 0;
};

// The letter as it was typed. Only this page sees it, and it is gone a moment later.
addEventListener("keydown", (event) => { legend = event.key.length === 1 && event.key !== " " ? event.key : null; }, true);

bus.addEventListener("key", ({ detail: { id, release } }) => {
  if (release) {
    down.get(id)?.classList.remove("pressed");
    down.delete(id);
    return;
  }
  if (down.has(id)) return;
  // A key that is clicked keeps its letter. Anything typed lands on the next key along.
  const own = keys.find((key) => key.matches(":active"));
  const key = own ?? keys[turn++ % 3];
  if (!own && legend) say(key, legend);
  legend = null;
  key.classList.add("pressed");
  down.set(id, key);
  clearTimeout(resting);
  resting = setTimeout(settled, REST);
});
bus.addEventListener("textend", () => {
  for (const key of keys) key.classList.remove("pressed");
  down.clear();
});

for (const key of keys) {
  const id = Number(key.dataset.hey);
  let held = false;
  key.onpointerdown = (event) => {
    if (event.button !== 0) return;
    player.wake();
    held = true;
    press(id, false, true);
    down.get(id)?.classList.remove("pressed");
    down.set(id, key);
    key.classList.add("pressed");
  };
  key.onpointerup = key.onpointerleave = key.onpointercancel = () => {
    if (held) press(id, true, true);
    held = false;
  };
}

// Space should play a sound here, not scroll the page away.
addEventListener("keydown", (event) => {
  // Neither does it where a section asks for typing.
  if (event.code !== "Space" || event.target !== document.body) return;
  const middle = innerHeight * 0.4;
  if (["hey", "world", "download", "open"].some((id) => {
    const { top, bottom } = $(id).closest("section").getBoundingClientRect();
    return top <= middle && bottom > middle;
  })) event.preventDefault();
});
