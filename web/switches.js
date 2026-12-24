// The keyboard with a switch on every key, its volume knob, and the sound settings under it.
import {
  $, FEELS, blurbOf, bus, capFor, change, colorOf, element, feelOf, fetchPack, known, player, select, state, tap, title, whenVisible,
} from "./core.js";
import { KNOB } from "./knob.js";
import { volumeKnob } from "./volume.js";

const HEART = '<svg viewBox="0 0 24 24"><path d="M12 20S4 15 4 9.3A4.3 4.3 0 0 1 12 7a4.3 4.3 0 0 1 8 2.3C20 15 12 20 12 20z"/></svg>';
// Every switch in the order of the tester: linear, tactile, clicky, then recordings.
export const ordered = () => [
  ...Object.keys(FEELS).flatMap((feel) => state.packs.filter((pack) => pack.group === "modelled" && feelOf(pack) === feel)),
  ...state.packs.filter((pack) => pack.group === "recorded"),
];

/* The keyboard: a key for every switch, with its name on it and as wide as the name needs, and a metal knob in the corner.
   The names run from A to Z. A key shows the colour of its switch only while it is pointed at, pressed, or selected. */

const PHONE = matchMedia("(max-width:600px)");
const TABLET = matchMedia("(max-width:1000px)");
let keys = []; // Every switch from A to Z, with its key: { pack, node }.

const dial = element("span", "knob");
dial.title = "Turn for volume, press to mute";
dial.innerHTML = `<input type="range" min="0" max="100" aria-label="Volume">${KNOB}<output></output>`;
dial.onpointerenter = () => tell(state.selected);
volumeKnob(dial, dial.lastChild);

// "turn me" and an arrow to the knob, which are the pictures turn.svg and turn-side.svg.
const hint = element("span", "hint");
hint.setAttribute("aria-hidden", true);

// A phone has no room to spare, so there the fullest row is made as empty as the order of the names allows.
function pack(rows) {
  // In letters, with the edges of a key and what capitals take on top.
  const widths = keys.map(({ node: { textContent: name } }) => name.length + 2 + 0.25 * name.replace(/[^A-Z]/g, "").length);
  const place = (full) => {
    let at = 0;
    let used = 0;
    const places = widths.map((width) => {
      if (used + width > rows[at]?.room * full) [at, used] = [at + 1, 0];
      used += width;
      return at;
    });
    return at < rows.length && places;
  };
  let full = Math.max(...widths);
  while (!place(full)) full += 0.25;
  place(full).forEach((at, key) => rows[at].node.append(keys[key].node));
}

function renderLibrary() {
  // `room` is how much of each row is left for keys: the knob takes the end of the first two.
  const [count, knobShare] = PHONE.matches ? [14, 0.17] : TABLET.matches ? [9, 0.1] : [7, 0.08];
  const rows = Array.from({ length: count }, (_, at) => ({ node: element("div", "keys-row"), used: 0, room: at < 2 ? 1 - knobShare : 1 }));
  keys = state.packs.map((pack) => {
    const node = tile(pack);
    node.addEventListener("pointerenter", (event) => {
      if (event.pointerType === "touch") return;
      tell(pack);
      hear(pack, node);
    });
    return { pack, node };
  }).sort((a, b) => a.node.textContent.localeCompare(b.node.textContent));
  // About how wide each key is, in letters, so that every row ends up equally full. CSS stretches the keys over the rest.
  const widthOf = (node) => node.textContent.length + 3;
  const full = keys.reduce((sum, { node }) => sum + widthOf(node), 0) / rows.reduce((sum, { room }) => sum + room, 0);
  if (PHONE.matches) pack(rows);
  else {
    let at = 0;
    for (const { node } of keys) {
      const width = widthOf(node);
      if (at < count - 1 && rows[at].used + width / 2 > rows[at].room * full) at++;
      rows[at].used += width;
      rows[at].node.append(node);
    }
  }
  $("library").replaceChildren(...rows.map(({ node }) => node), dial, hint);
}
for (const size of [PHONE, TABLET]) size.addEventListener("change", renderLibrary);

// The switch under the pointer, or the selected one.
function tell(pack) {
  if (!pack) return;
  $("name").textContent = title(pack);
  $("name").style.setProperty("--long", title(pack).length);
  $("name").style.setProperty("--c", colorOf(pack));
  $("blurb").textContent = blurbOf(pack);
}
$("library").addEventListener("pointerleave", () => tell(state.selected));

// Running the mouse over the keys plays them, once the browser allows sound.
async function hear(pack, node) {
  if (!matchMedia("(hover:hover)").matches || player.context?.state !== "running") return;
  const audio = await fetchPack(pack).catch(() => null);
  if (!audio || !node.matches(":hover")) return;
  const { pack: before } = player;
  player.load(audio);
  player.play(70, false);
  player.load(before);
}

/* Typing presses the key of the switch that is heard. */

let here = false;
whenVisible($("switches"), (now) => { here = now; }, 0.4);
bus.addEventListener("key", ({ detail }) => {
  if (here) keys.find(({ pack }) => pack === state.selected)?.node.classList.toggle("down", !detail.release);
});
bus.addEventListener("textend", () => { for (const { node } of keys) node.classList.remove("down"); });

// Light the key of the selected switch.
function mark(pack) {
  for (const node of document.querySelectorAll(".tile[data-id]")) {
    const chosen = node.dataset.id === pack.id;
    node.setAttribute("aria-pressed", chosen);
    if (!chosen) node.classList.remove("down");
  }
}

export function tile(pack) {
  const button = element("button", "tile");
  button.dataset.id = pack.id;
  button.title = title(pack);
  button.setAttribute("aria-label", title(pack));
  button.setAttribute("aria-pressed", pack.id === state.selected?.id);
  const cap = capFor(pack);
  cap.firstChild.textContent = pack.group === "recorded" ? `${pack.switchModel}${known(pack.keycaps) ? ` ${pack.keycaps}` : ""}` : title(pack);
  // The longest word sets the size of the name, so it always fits the cap. The stem below the cap needs its colour too.
  button.style.setProperty("--long", Math.max(...cap.textContent.split(" ").map((word) => word.length)));
  button.style.setProperty("--c", colorOf(pack));
  const heart = element("span", "heart");
  heart.innerHTML = HEART;
  cap.append(heart);
  button.append(cap);
  button.onpointerenter = () => fetchPack(pack).catch(() => {});
  // A mouse picks the switch the moment it goes down, and the key comes back up by itself. A finger may be about to scroll, so
  // for touch it is the tap that counts.
  let picked = false;
  const pick = async () => {
    player.wake();
    button.classList.add("down");
    setTimeout(() => button.classList.remove("down"), 110);
    mark(pack);
    if (await select(pack)) tap();
  };
  button.onpointerdown = (event) => {
    picked = event.pointerType !== "touch" && event.button === 0;
    if (picked) pick();
  };
  button.onclick = (event) => {
    // A click without a mouse, as from Enter, has no detail.
    if (!picked || !event.detail) pick();
    picked = false;
  };
  return button;
}

export async function step(by) {
  const list = keys.map(({ pack }) => pack);
  const at = list.indexOf(state.selected);
  player.wake();
  if (await select(list[at < 0 ? 0 : (at + by + list.length) % list.length])) tap();
}

bus.addEventListener("library", renderLibrary);
bus.addEventListener("switch", ({ detail: pack }) => {
  for (const node of document.querySelectorAll("[data-name]")) node.textContent = title(pack);
  for (const node of document.querySelectorAll("[data-blurb]")) node.textContent = blurbOf(pack);
  for (const node of document.querySelectorAll("[data-cap]")) node.replaceChildren(capFor(pack));
  mark(pack);
  tell(pack);
});

/* Sound settings */

const tones = [...$("tone").children];
function renderSettings() {
  const { tone, release, stereo } = player.settings;
  for (const button of tones) button.setAttribute("aria-pressed", Number(button.dataset.tone) === tone);
  $("release").checked = release;
  $("stereo").checked = stereo;
}
bus.addEventListener("settings", renderSettings);
for (const button of tones) button.onclick = () => { change("tone", Number(button.dataset.tone)); tap(); };
for (const name of ["release", "stereo"]) $(name).onchange = () => { change(name, $(name).checked); tap(); };
renderSettings();
