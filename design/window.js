// The HeyKeys window: the switch tester, the sound controls, the typing test, and the settings. The app and the browser
// preview both run this file, each with its own host.js. The keyboards, the knob, and the exploded drawing are the website's.
import { isDark, send, ui } from "./host.js";
import {
  $, FEELS, best, blurbOf, bus, capFor, change, colorOf, element, favourites, feelOf, fetchPack, known, playText, player, refresh, save,
  select, state, tap, title,
} from "./core.js";
import "./build.js";
import "./keyboard.js";
import { volumeKnob } from "./volume.js";

export { ui };
export const all = (query, host = document) => [...host.querySelectorAll(query)];
export const mark = (nodes, name, value) => nodes.forEach((node) => node.setAttribute("aria-pressed", node.dataset[name] === String(value)));
export const LOOKS = { now: "Player", keys: "Keyboard", tester: "Tester", bar: "Menu bar only" };
const theme = document.querySelector(".theme");
const HEART = '<svg viewBox="0 0 24 24"><path d="M12 20S4 15 4 9.3A4.3 4.3 0 0 1 12 7a4.3 4.3 0 0 1 8 2.3C20 15 12 20 12 20z"/></svg>';

/* Everything that shows a choice is drawn from `ui` here. "ui" tells the rest of the page to follow. */
export function render() {
  const mac = ui.os === "mac";
  theme.dataset.os = ui.os;
  theme.classList.toggle("night", isDark());
  theme.classList.toggle("paused", !ui.on);
  theme.classList.toggle("large", Boolean(ui.large));
  mark(all("button[data-look]"), "look", ui.look);
  mark(all("[data-view]"), "view", ui.view);
  for (const view of all(".view")) view.hidden = view.dataset.is !== ui.view;
  for (const button of all("[data-power]")) {
    button.setAttribute("aria-pressed", ui.on);
    button.setAttribute("aria-label", mac ? "Play across macOS" : "Play across Windows");
  }
  all("[data-power] em").forEach((label) => { label.textContent = mac ? "Play across macOS" : "Play across Windows"; });
  bus.dispatchEvent(new Event("ui"));
}
// What the host has changed.
export function sync(values) {
  Object.assign(ui, values);
  render();
  renderSettings();
}
// What the user has changed.
export function set(values) {
  sync(values);
  send("set", values);
}
matchMedia("(prefers-color-scheme:dark)").addEventListener("change", render);

/* Keys */
addEventListener("keydown", (event) => { if (event.key === "Escape") closeSheet(); }, true);
bus.addEventListener("key", ({ detail }) => {
  for (const node of all(".live,.tile[aria-pressed=true]")) node.classList.toggle("down", !detail.release);
});
bus.addEventListener("textend", () => all(".live,.tile").forEach((node) => node.classList.remove("down")));

/* The switch library. It can be shown in more than one place, each with its own filter. */
const testers = [];
const ordered = () => [
  ...Object.keys(FEELS).flatMap((feel) => state.packs.filter((pack) => pack.group === "modelled" && feelOf(pack) === feel)),
  ...state.packs.filter((pack) => pack.group === "recorded"),
];
const words = (pack) => [title(pack), pack.switchFeel, pack.switchMechanism, blurbOf(pack), ...(pack.soundTags ?? [])].join(" ").toLowerCase();
const shows = (pack, filter) => filter === "All" || (filter === "Favourites" ? favourites.has(pack.id) : filter === "Recorded" ? pack.group === "recorded" : feelOf(pack) === filter);

function tile(pack) {
  const button = element("button", "tile");
  button.dataset.id = pack.id;
  button.title = title(pack);
  button.setAttribute("aria-label", title(pack));
  const cap = capFor(pack);
  cap.firstChild.textContent = pack.group === "recorded" ? `${pack.switchModel}${known(pack.keycaps) ? ` ${pack.keycaps}` : ""}` : title(pack);
  // The longest word sets the size of the name, so it always fits the cap.
  button.style.setProperty("--long", Math.max(...cap.textContent.split(" ").map((word) => word.length)));
  button.style.setProperty("--c", colorOf(pack));
  button.append(cap);
  button.onpointerenter = () => fetchPack(pack).catch(() => {});
  button.onpointerdown = () => button.classList.add("down");
  button.onpointerup = button.onpointerleave = button.onpointercancel = () => button.classList.remove("down");
  button.onclick = () => choose(pack);
  return button;
}
async function choose(pack) {
  player.wake();
  const chosen = select(pack);
  send("switch", pack.id);
  if (await chosen) tap();
}
const query = () => $("search").value.trim().toLowerCase();
function renderFilters() {
  for (const { host, tabs, search, filter } of testers) {
    let count = 0;
    for (const node of host.children) {
      const pack = state.packs.find(({ id }) => id === node.dataset.id);
      const shown = shows(pack, filter) && (!search || words(pack).includes(query()));
      count += shown;
      node.classList.toggle("off", !shown);
      node.classList.toggle("kept", favourites.has(pack.id));
      node.disabled = !shown;
    }
    mark([...tabs.children], "filter", filter);
    if (!search) continue;
    $("none").hidden = count > 0 || !state.packs.length;
    $("none").textContent = filter === "Favourites" && !favourites.size ? "No favourites yet. Press the heart beside a switch’s name to keep it here." : "No switches match. Try a word like deep, bright, or quiet.";
  }
}
export function tester(host, tabs, search = false) {
  const own = { host, tabs, search, filter: "All" };
  testers.push(own);
  tabs.append(...["All", ...Object.keys(FEELS), "Recorded", "Favourites"].map((name) => {
    const button = element("button", "", name);
    if (name === "Favourites") {
      button.innerHTML = HEART;
      button.setAttribute("aria-label", name);
      button.title = name;
    }
    button.dataset.filter = name;
    button.onclick = () => {
      own.filter = name;
      renderFilters();
    };
    return button;
  }));
}
tester($("library"), $("tabs"), true);
$("search").oninput = renderFilters;
bus.addEventListener("library", () => {
  for (const { host } of testers) host.replaceChildren(...ordered().map(tile));
  mark(all(".tile"), "id", state.selected?.id);
  renderFilters();
});

function renderKeep() {
  const kept = favourites.has(state.selected?.id);
  $("keep").setAttribute("aria-pressed", kept);
  $("keep").title = kept ? "Remove from favourites" : "Add to favourites";
  $("keep").setAttribute("aria-label", $("keep").title);
}
bus.addEventListener("switch", ({ detail: pack }) => {
  for (const node of all("[data-name]")) node.textContent = title(pack);
  document.querySelector("h1").style.setProperty("--long", Math.max(...title(pack).split(" ").map((word) => word.length)));
  for (const node of all("[data-blurb]")) node.textContent = blurbOf(pack);
  for (const node of all("[data-feel]")) node.textContent = [feelOf(pack), ...(pack.soundTags ?? [])].filter((word) => word !== "Other").join(", ").toLowerCase().replace(/^./, (letter) => letter.toUpperCase());
  for (const node of all("[data-cap]")) node.replaceChildren(capFor(pack));
  mark(all(".tile"), "id", pack.id);
  all(".tile").forEach((node) => node.classList.remove("down"));
  renderKeep();
  send("worn", { name: title(pack), color: colorOf(pack) });
});
$("keep").onclick = () => {
  if (!favourites.delete(state.selected.id)) favourites.add(state.selected.id);
  renderKeep();
  renderFilters();
  save();
  send("favourites", [...favourites]);
};
$("listen").onclick = () => playText("the quick brown fox jumps over");
function step(by) {
  const visible = ordered().filter((pack) => shows(pack, testers[0].filter) && words(pack).includes(query()));
  const list = visible.length ? visible : ordered();
  const at = list.indexOf(state.selected);
  choose(list[at < 0 ? 0 : (at + by + list.length) % list.length]);
}

/* Sound controls */
volumeKnob($("knob"), $("level"));
$("release").onchange = () => change("release", $("release").checked);
$("stereo").onchange = () => change("stereo", $("stereo").checked);
for (const button of $("tones").children) button.onclick = () => { change("tone", Number(button.dataset.tone)); tap(); };
for (const input of all("[data-volume]")) {
  input.oninput = () => { player.settings.muted = false; change("volume", input.value / 100); };
  input.onchange = () => tap();
}
function renderSound() {
  const { release, stereo, tone, volume, muted } = player.settings;
  $("release").checked = release;
  $("stereo").checked = stereo;
  mark([...$("tones").children], "tone", tone);
  for (const input of all("[data-volume]")) {
    input.value = muted ? 0 : Math.round(volume * 100);
    input.style.setProperty("--fill", `${input.value}%`);
  }
}
bus.addEventListener("settings", () => {
  renderSound();
  send("settings", { ...player.settings });
});

/* A Mac keyboard has its own names for some keys. */
const MAC = { back: "delete", enter: "return", win: "cmd", alt: "opt" };
export function nameKeys() {
  const named = (host, name) => host.querySelector(`.key[aria-label="${name}"]`);
  for (const host of all(".board")) {
    for (const [name, other] of Object.entries(MAC)) {
      for (const cap of all(`.key[aria-label="${name}"] b`, host)) cap.textContent = ui.os === "mac" ? other : name;
    }
    // The Mac puts Option before Command.
    const [win, alt] = [named(host, "win"), named(host, "alt")];
    if (!win) continue; // This board has not been drawn yet.
    if (ui.os === "mac") alt.after(win);
    else win.after(alt);
  }
}

/* Typing test */
const WORDS = "about after again always around because before between board bright brown call change city close could every field first found garden gentle great green hand heavy house light little long make might morning never night often open paper people place quiet quick river round small sound still stone table their there thing think under until water where which white window world write young".split(" ");
const test = { length: 30, text: "", start: 0, hits: 0, keys: 0, done: 0, timer: 0 };
const pickWords = () => Array.from({ length: 21 }, () => WORDS[Math.floor(Math.random() * WORDS.length)]).join(" ");
const correct = (typed) => [...typed].filter((letter, at) => letter === test.text[at]).length;
function drawTest() {
  const typed = $("field").value;
  $("text").replaceChildren(...[...test.text].map((letter, at) => element("span", at === typed.length ? "here" : at > typed.length ? "" : typed[at] === letter ? "hit" : "miss", letter)));
  const spent = test.start ? Math.min(test.length, (performance.now() - test.start) / 1000) : 0;
  $("wpm").textContent = spent > 1 ? Math.round((test.done + correct(typed)) / 5 / (spent / 60)) : 0;
  $("accuracy").textContent = test.keys ? Math.round(100 * test.hits / test.keys) : 100;
  $("left").textContent = Math.ceil(test.length - spent);
  mark([...$("lengths").children], "length", test.length);
}
function resetTest() {
  clearInterval(test.timer);
  Object.assign(test, { text: pickWords(), start: 0, hits: 0, keys: 0, done: 0 });
  $("field").value = "";
  $("result").hidden = true;
  $("words").hidden = false;
  drawTest();
  if (ui.view === "practice") $("field").focus({ preventScroll: true });
}
function endTest() {
  clearInterval(test.timer);
  drawTest();
  const wpm = Math.round((test.done + correct($("field").value)) / 5 / (test.length / 60));
  const before = best[test.length] ?? 0;
  if (wpm > before) {
    best[test.length] = wpm;
    save();
    send("best", best);
  }
  $("finalWpm").textContent = wpm;
  $("verdict").textContent = `${$("accuracy").textContent}% accurate over ${test.length} seconds. ${wpm > before && before ? `Your best was ${before}.` : wpm > before ? "That’s the one to beat." : `Your best is ${before}.`}`;
  $("words").hidden = true;
  $("result").hidden = false;
  $("field").blur();
}
$("field").oninput = (event) => {
  const typed = $("field").value;
  if (!test.start) {
    test.start = performance.now();
    test.timer = setInterval(() => { if (performance.now() - test.start >= test.length * 1000) endTest(); else drawTest(); }, 200);
  }
  if (!event.inputType?.startsWith("delete")) {
    test.keys++;
    test.hits += typed.at(-1) === test.text[typed.length - 1];
  }
  if (typed.length >= test.text.length) {
    test.done += correct(typed);
    test.text = pickWords();
    $("field").value = "";
  }
  drawTest();
};
$("again").onclick = resetTest;
for (const button of $("lengths").children) button.onclick = () => { test.length = Number(button.dataset.length); resetTest(); };

/* Settings differ between the systems; the rest of the window does not. */
function renderSettings() {
  const mac = ui.os === "mac";
  const row = (name, note, control) => `<div><p>${name}<small>${note}</small></p>${control}</div>`;
  const toggle = (key, label) => `<button class="power" data-set="${key}" aria-pressed="${ui[key]}" aria-label="${label}"><span></span></button>`;
  const homes = Object.entries(LOOKS).map(([id, name]) => `<button data-look="${id}" aria-pressed="${ui.look === id}"><span class="thumb t-${id}">${id === "bar" ? "" : '<i class="hole"></i>'}${{ now: '<i class="a"></i><i class="b"></i>', keys: '<i class="k"></i>', tester: '<i class="c"></i>', bar: '<i class="a"></i>' }[id]}</span>${name}</button>`).join("");
  $("settings").innerHTML = `
    ${mac ? `<section><h2>Where HeyKeys lives</h2><div class="rows"><div class="homes">${homes}</div>
      ${ui.look === "bar" ? "" : row("Move with my typing", ui.look === "now" ? "The bars jump with each sound." : ui.look === "keys" ? "Shows the keys you press on screen, so turn it off before you share your screen." : "Drops down one keycap while you type in other apps.", toggle("grow", "Move with my typing"))}
      ${row("On a display without a notch", "HeyKeys moves to the menu bar by itself.", "")}</div></section>` : ""}
    <section><h2>${mac ? "On this Mac" : "On this PC"}</h2><div class="rows">
      ${row(mac ? "Open at login" : "Start with Windows", mac ? "Starts quietly, without this window." : "Starts quietly in the tray, without this window.", toggle("login", "Start with the computer"))}
      ${mac ? row("Input Monitoring", "macOS asks for this before any app can hear keys pressed in other apps.", '<button class="quiet" data-ask>See the request</button>') : row("Closing the window", "HeyKeys keeps playing from the tray. Quit it from the tray icon’s menu.", "")}</div></section>
    <section><h2>Switches</h2><div class="rows">
      ${row("Add a recording", "Open a .heykeys file to add a real keyboard to the tester.", '<button class="quiet" data-import>Choose a file</button>')}
      ${row("What you type stays yours", "Keys are turned into sound and forgotten. Nothing is stored or sent.", "")}</div></section>`;
}

/* Sheets */
export function closeSheet() { $("sheet").hidden = true; }
export function sheet(content) {
  $("sheet").firstElementChild.replaceChildren(...content);
  $("sheet").hidden = false;
}
export const foot = (...buttons) => { const node = element("div", "foot"); node.append(...buttons); return node; };
export function sheetButton(label, act, kind = "quiet") {
  const button = element("button", kind);
  button.append(kind === "keycap" ? element("span", "", label) : label);
  button.onclick = () => { closeSheet(); act?.(); };
  return button;
}
export const heading = (text) => { const node = element("h2", "", text); node.id = "sheetTitle"; return node; };
$("about").onclick = () => {
  const pack = state.selected;
  const made = pack.group === "modelled";
  const facts = element("dl");
  for (const [label, field] of [["Mechanism", "switchMechanism"], ["Keycaps", "keycaps"], ["Mount", "mount"], ["Plate", "plate"], ["Case", "caseMaterial"], ["Mods", "mods"], ["Recorded by", made ? "" : "recordedBy"], ["License", "license"]]) {
    if (!known(pack[field])) continue;
    const pair = element("div");
    pair.append(element("dt", "", label), element("dd", "", pack[field]));
    facts.append(pair);
  }
  const content = [heading(title(pack)), element("p", "", made ? `${blurbOf(pack)} HeyKeys works this sound out from a model of the build. There’s no recording behind it.` : pack.edits ?? blurbOf(pack)), facts];
  if (!made) {
    for (const url of (pack.source ?? "").split("\n").filter((line) => line.startsWith("https://"))) {
      const line = element("p");
      const link = element("a", "", new URL(url).pathname.split("/").slice(1, 3).join("/"));
      link.href = url;
      line.append("Source: ", link);
      content.push(line);
    }
    if (pack.licenseNotice) {
      const notice = element("details");
      notice.append(element("summary", "", "License text"), element("pre", "", pack.licenseNotice));
      content.push(notice);
    }
  }
  sheet([...content, foot(sheetButton("Done"))]);
};
export function askPermission() {
  const line = element("div", "ask");
  line.append(element("i", "dot"), element("b", "", "HeyKeys"), element("u"));
  sheet([heading("Let HeyKeys hear your keys"),
    element("p", "", "macOS keeps apps from hearing keys pressed in other apps until you say so. In System Settings, open Privacy & Security, then Input Monitoring, and turn on HeyKeys."),
    line, element("p", "", "HeyKeys turns each key into a sound and forgets it. Nothing is stored or sent. Until then, sounds play only in this window."),
    foot(sheetButton("Not now", () => set({ on: false })), sheetButton("Open System Settings", () => { set({ on: true }); send("grant"); }, "keycap"))]);
}
$("sheet").onclick = (event) => { if (event.target === $("sheet")) closeSheet(); };
export function problem(text) {
  sheet([heading("That didn’t work"), element("p", "", text), foot(sheetButton("Done"))]);
}
// A recording was added, so show it and play it.
export async function added(id) {
  await refresh();
  const pack = state.packs.find((pack) => pack.id === id);
  if (pack) choose(pack);
}

/* Clicks */
document.addEventListener("click", (event) => {
  const hit = (name) => event.target.closest(`button[data-${name}]`);
  if (hit("step")) step(Number(hit("step").dataset.step));
  else if (hit("power")) set({ on: !ui.on });
  else if (hit("set")) set({ [hit("set").dataset.set]: !ui[hit("set").dataset.set] });
  else if (hit("look")) set({ look: hit("look").dataset.look });
  else if (hit("close")) send("close");
  else if (hit("min")) send("min");
  else if (hit("max")) send("zoom");
  else if (hit("ask")) askPermission();
  else if (hit("import")) send("import");
  else if (hit("view")) {
    ui.view = hit("view").dataset.view;
    render();
    if (ui.view === "practice") resetTest();
  } else if (event.target.closest("a[href^=https]")) {
    event.preventDefault();
    send("link", event.target.closest("a").href);
  }
});

nameKeys();
render();
renderSettings();
renderSound();
resetTest();
refresh();
