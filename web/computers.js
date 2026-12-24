// "On your Mac. On your PC.": the app as it looks on a MacBook and on a Windows PC. It is drawn like the real one, with the
// switches, the sound settings, and the typing of this page. The app itself draws these in app/src/ui and app/src/mac.
import {
  $, FEELS, blurbOf, bus, capFor, change, element, favourites, feelOf, playText, player, state, stopText, tap, title, whenVisible,
} from "./core.js";
import { drawLayers } from "./build.js";
import { board } from "./keyboard.js";
import { KNOB } from "./knob.js";
import { ordered, step, tile } from "./switches.js";
import { volumeKnob } from "./volume.js";

const PAGES = { switches: "Switches", practice: "Typing test", settings: "Settings" };
const HOMES = { now: "Player", keys: "Keyboard", tester: "Tester", bar: "Menu bar only" };
// Every view: its button, its heading, and what it says.
const TOUR = {
  mac: [
    ["Notch", {
      now: ["Player", "Beside the camera", "A keycap and five bars sit either side of the camera and move with every key. Point at them for the volume and the next switch."],
      keys: ["Keyboard", "A keyboard in the notch", "Type in any app and a little keyboard drops out of the notch, pressing the same keys. Point at it for a bigger one you can click."],
      tester: ["Tester", "Every switch, up there", "One keycap drops down while you type. Point at the notch and the whole tester opens, so a new sound is one click away."],
    }],
    ["", { bar: ["Menu bar", "Or in the menu bar", "No notch, or you’d rather leave it alone? HeyKeys sits in the menu bar. Click it for the window, right-click it for this menu."] }],
    ["Window", {
      switches: ["Switches", "The whole tester", "Pick a keycap to hear that switch. The knob is the volume, and the drawing shows how the keyboard is built."],
      practice: ["Typing test", "A quick typing test", "Go on, type the words. The keyboard follows along, down to the Mac’s own keys."],
      settings: ["Settings", "Where should it live?", "Pick a home for HeyKeys here: one of three in the notch, or the menu bar. Try them, they work."],
    }],
  ],
  windows: [
    ["", { tray: ["Tray", "Quiet, by the clock", "Close the window and HeyKeys keeps playing from the tray. Click its keycap for the window, right-click it for this menu."] }],
    ["Window", {
      switches: ["Switches", "The whole tester", "Pick a keycap to hear that switch. The knob is the volume, and the drawing shows how the keyboard is built."],
      practice: ["Typing test", "A quick typing test", "Go on, type the words. The keyboard follows along."],
      settings: ["Settings", "Not much to set up", "Have it start with Windows, or add a recording of a keyboard you own. That’s about all there is."],
    }],
  ],
};
const views = (name) => Object.assign({}, ...TOUR[name].map(([, group]) => group));
const all = (query, host) => [...host.querySelectorAll(query)];
const press = (nodes, name, value) => nodes.forEach((node) => node.setAttribute("aria-pressed", node.dataset[name] === String(value)));

const icon = (path) => `<svg viewBox="0 0 24 24" aria-hidden="true">${path}</svg>`;
const BACK = icon('<path d="M14.5 5.5 8 12l6.5 6.5"/>');
const NEXT = icon('<path d="M9.5 5.5 16 12l-6.5 6.5"/>');
const HEART = icon('<path d="M12 20S4 15 4 9.3A4.3 4.3 0 0 1 12 7a4.3 4.3 0 0 1 8 2.3C20 15 12 20 12 20z"/>');
const WIFI = icon('<path d="M2.5 9a14 14 0 0 1 19 0M6 12.8a9 9 0 0 1 12 0M9.3 16.5a4 4 0 0 1 5.4 0"/>');
const SPEAKER = icon('<path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5zM15.5 9a4 4 0 0 1 0 6M18 6.5a8 8 0 0 1 0 11"/>');
const POWER = '<button class="power" data-power aria-label="Play sounds"><span></span></button>';
const arrows = (kind) => [[-1, "Previous", BACK], [1, "Next", NEXT]].map(([by, name, art]) =>
  `<button class="${kind}" data-by="${by}" aria-label="${name} switch">${kind === "arrow" ? art : `<span>${art}</span>`}</button>`).join("");

const NOTCH = `<div class="notch live">
  <span class="ear"><i class="dot"></i></span><span class="ear"><i class="jumps"><i></i><i></i><i></i><i></i><i></i></i></span>
  <div class="part-now"><span data-cap></span><div class="names"><b data-name></b><small data-feel></small></div><div class="both">${arrows("keycap dome plain")}</div>
    <label class="slide">${SPEAKER}<input type="range" min="0" max="100" aria-label="Volume"></label>${POWER}</div>
  <div class="part-keys"><div class="line">${arrows("arrow")}<div class="names"><b data-name></b><small data-feel></small></div>${POWER}</div><div class="board"></div></div>
  <div class="part-tester"><span data-cap></span><div class="line"><div class="tabs" data-tabs></div>${POWER}</div><div class="shelf"></div></div>
</div>`;

const row = (name, note, control = "") => `<div><p>${name}<small>${note}</small></p>${control}</div>`;
const toggle = (name) => `<button class="power" data-flip aria-pressed="false" aria-label="${name}"><span></span></button>`;
const settings = (mac) => `${mac ? `<h4>Where HeyKeys lives <small>On a display without a notch, it moves to the menu bar.</small></h4>
  <div class="rows"><div class="homes">${Object.entries(HOMES).map(([id, name]) => `<button data-home="${id}"><i class="thumb t-${id}"><i></i><i></i><i></i></i>${name}</button>`).join("")}</div></div>` : ""}
  <h4>${mac ? "On this Mac" : "On this PC"}</h4><div class="rows">${mac
    ? row("Open at login", "Starts quietly, without this window.", toggle("Open at login")) + row("Input Monitoring", "Allowed, so HeyKeys can hear your keys in every app.")
    : row("Start with Windows", "Starts quietly in the tray, without this window.", toggle("Start with Windows")) + row("Closing the window", "HeyKeys keeps playing from the tray. To quit it, right-click its icon there.")}</div>
  <h4>Switches</h4><div class="rows">${row("Add a recording", "Open a .heykeys file to add a real keyboard to the tester.", '<span class="quiet">Choose a file</span>')}
  ${row("What you type stays yours", "Keys are turned into sound and forgotten. Nothing is stored or sent.")}</div>`;

const pane = (mac) => `<div class="win hey" role="group" aria-label="The HeyKeys window">
  <div class="pane">
    <div class="top">${mac ? '<div class="lamps"><button data-close aria-label="Close"></button><button data-close aria-label="Minimise"></button><i></i></div>' : '<span class="logo"><b>hey</b></span>'}</div>
    <p class="called"><b data-name></b>${HEART}</p><p class="blurb" data-blurb></p>
    <ol class="layers"></ol>
    <div class="buttons"><button class="keycap" data-quiet data-listen><span>Listen</span></button>${arrows("keycap dome plain")}</div>
  </div>
  <div class="main">
    <div class="top"><div class="pages">${Object.entries(PAGES).map(([id, name]) => `<button data-view="${id}">${name}</button>`).join("")}</div>
      <label class="across">Play across ${mac ? "macOS" : "Windows"} ${POWER}</label>${mac ? "" : '<button class="min" data-close aria-label="Minimise"></button><button class="x" data-close aria-label="Close"></button>'}</div>
    <div class="page p-switches"><div class="seek"><span>Search a name or a sound, like deep</span><div class="tabs" data-tabs></div></div>
      <div class="tray"><div class="shelf"></div></div>
      <div class="deck"><div class="knob"><input type="range" min="0" max="100" aria-label="Volume"><i class="lights"></i>${KNOB}</div><p class="read"><b></b><small>Volume</small></p>
        <div class="tone"><small>Tone</small><div class="tabs"><button data-tone="-1">Warm</button><button data-tone="0">Original</button><button data-tone="1">Bright</button></div></div>
        <div class="toggles"><label class="switch">Sound on release<input type="checkbox" data-set="release"><span></span></label><label class="switch">Left and right in stereo<input type="checkbox" data-set="stereo"><span></span></label></div></div></div>
    <div class="page p-practice"><p class="scores"><span><b data-wpm>0</b> wpm</span><span><b data-right>100</b>% accurate</span><span><b data-left>30</b> seconds left</span></p><p class="words"></p><div class="board"></div></div>
    <div class="page p-settings">${settings(mac)}</div>
  </div></div>`;

const note = (mac) => `<div class="win memo"><p class="caption">${mac ? '<i class="lamps"><i></i><i></i><i></i></i>' : ""}Notes</p><p class="jot"><span></span><i class="here"></i></p></div>`;
const MENU = '<div class="menu"><button data-open>Open HeyKeys</button><button data-power="menu"></button><hr><button data-shut>Quit HeyKeys</button></div>';
const desk = {
  mac: () => `<div class="menubar"><b>Notes</b><span>File</span><span>Edit</span><span>View</span><i class="gap"></i><button class="item live" data-open aria-label="Open HeyKeys"><i class="dot"></i><span data-name></span></button>${WIFI}<span data-clock></span></div>${note(true)}${pane(true)}${NOTCH}${MENU}`,
  windows: () => `${note(false)}${pane(false)}<div class="task"><div class="pins"><i class="start"><i></i><i></i><i></i><i></i></i><i class="pin"></i></div><div class="corner"><button class="item live" data-open aria-label="Open HeyKeys"><i class="dot"></i></button>${WIFI}${SPEAKER}<span data-clock></span></div></div>${MENU}`,
};

const NOTE = "Saturday\n\nPick up the film from the lab\nCall Mum about Sunday lunch\n";
const DEMO = "Water the plants\nReturn the drill\n";
const WORDS = "about after again always around because before between bright brown change city close could every first found garden gentle green hand heavy house light little morning never night often open paper people place quiet quick river round small sound still stone table thing think under water where white window world write young".split(" ");
const some = () => Array.from({ length: 19 }, () => WORDS[Math.floor(Math.random() * WORDS.length)]).join(" ");

const machines = Object.fromEntries(["mac", "windows"].map((name) => [name, { name, host: $(name), view: name === "mac" ? "now" : "switches", home: "now", text: NOTE }]));
let front = /^Win/.test(navigator.platform) ? machines.windows : machines.mac;
let visible = false;
let built = false;

/* Drawing. Nothing is built until the section is near, and nothing moves unless a key does. */

const LONGEST = (name) => Math.max(...name.split(" ").map((word) => word.length));
function dress(pack) {
  for (const node of all("[data-feel]", $("machines"))) node.textContent = [feelOf(pack), ...(pack.soundTags ?? [])].filter((word) => word !== "Other").join(", ").toLowerCase().replace(/^./, (letter) => letter.toUpperCase());
  for (const node of all(".called", $("machines"))) {
    node.style.setProperty("--long", LONGEST(title(pack)));
    node.classList.toggle("kept", favourites.has(pack.id));
  }
}

function renderSound() {
  const { muted, volume, tone } = player.settings;
  const host = $("machines");
  host.classList.toggle("paused", muted);
  for (const node of all("[data-power]", host)) {
    if (node.dataset.power) node.textContent = muted ? "Resume sounds" : "Pause sounds";
    else node.setAttribute("aria-pressed", !muted);
  }
  press(all("[data-tone]", host), "tone", tone);
  for (const node of all("[data-set]", host)) node.checked = player.settings[node.dataset.set];
  for (const node of all(".slide input", host)) {
    node.value = muted ? 0 : Math.round(volume * 100);
    node.style.setProperty("--fill", `${node.value}%`);
  }
}

function fill(shelf, tabs) {
  const packs = ordered();
  shelf.replaceChildren(...packs.map(tile));
  const names = ["All", ...Object.keys(FEELS), "Recorded"];
  tabs.replaceChildren(...names.map((name) => {
    const button = element("button", "", name);
    button.dataset.kind = name;
    button.onclick = () => {
      press([...tabs.children], "kind", name);
      packs.forEach((pack, at) => {
        const off = name !== "All" && (name === "Recorded" ? pack.group !== "recorded" : pack.group === "recorded" || feelOf(pack) !== name);
        shelf.children[at].classList.toggle("off", off);
        shelf.children[at].disabled = off;
      });
    };
    return button;
  }));
  press([...tabs.children], "kind", "All");
}

function build() {
  if (built || !state.packs.length) return;
  built = true;
  for (const machine of Object.values(machines)) {
    const mac = machine.name === "mac";
    machine.host.innerHTML = desk[machine.name]();
    all(".board", machine.host).forEach((host) => board(host, (id) => { if (machine.view === "practice") letterOf(id, machine); }, true, mac));
    volumeKnob(machine.host.querySelector(".deck .knob"), machine.host.querySelector(".read b"));
    machine.test = null;
    restart(machine);
    write(machine);
  }
  for (const node of all(".slide input", $("machines"))) {
    node.oninput = () => { player.settings.muted = false; change("volume", node.value / 100); };
    node.onchange = () => tap();
  }
  for (const node of all("[data-set]", $("machines"))) node.onchange = () => change(node.dataset.set, node.checked);
  point(machines.mac.host.querySelector(".notch"));
  stock();
  renderSound();
  renderClock();
  render();
}

// Everything that comes from the library.
function stock() {
  if (!built) return;
  for (const { host } of Object.values(machines)) {
    const [shelves, tabs] = [all(".shelf", host), all("[data-tabs]", host)];
    // The notch comes after the window on the Mac, and so do its tabs.
    shelves.forEach((shelf, at) => fill(shelf, tabs[at]));
    drawLayers(host.querySelector(".layers"), state.selected);
    for (const node of all("[data-name]", host)) node.textContent = title(state.selected);
    for (const node of all("[data-blurb]", host)) node.textContent = blurbOf(state.selected);
    for (const node of all("[data-cap]", host)) node.replaceChildren(capFor(state.selected));
  }
  dress(state.selected);
}
bus.addEventListener("library", () => { if (built) stock(); });
bus.addEventListener("switch", ({ detail }) => { if (built) dress(detail); });
bus.addEventListener("settings", () => { if (built) renderSound(); });

function renderClock() {
  const now = new Date();
  const time = now.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  for (const node of all("[data-clock]", machines.mac.host)) node.textContent = `${now.toLocaleDateString([], { weekday: "short", month: "short", day: "numeric" })}  ${time}`;
  for (const node of all("[data-clock]", machines.windows.host)) node.textContent = `${time}\n${now.toLocaleDateString()}`;
}

/* Choosing a computer and a view */

function render(moved = false) {
  $("machines").dataset.front = front.name;
  for (const machine of Object.values(machines)) {
    const { name, host, view } = machine;
    const ahead = machine === front;
    host.closest(".machine").classList.toggle("front", ahead);
    host.inert = !ahead;
    host.closest(".machine").querySelector(".swap").hidden = ahead;
    host.dataset.view = view;
    host.dataset.kind = view in PAGES ? "window" : view === "bar" || view === "tray" ? "menu" : "notch";
    if (!built) continue;
    press(all("[data-view]", host), "view", view);
    press(all("[data-home]", host), "home", machine.home);
    if (name === "mac") host.querySelector(".menubar b").textContent = view in PAGES ? "HeyKeys" : "Notes";
  }
  press([...$("machinePick").children], "machine", front.name);
  const groups = TOUR[front.name].map(([label, group]) => {
    const node = element("div", "group");
    if (label) node.append(element("small", "", label));
    const tabs = element("div", "segments");
    tabs.setAttribute("role", "group");
    tabs.setAttribute("aria-label", label || "HeyKeys");
    for (const [view, [name]] of Object.entries(group)) {
      const button = element("button", "", name);
      button.setAttribute("aria-pressed", view === front.view);
      button.onclick = () => show(front, view);
      tabs.append(button);
    }
    node.append(tabs);
    return node;
  });
  $("viewPick").replaceChildren(...groups);
  const [, heading, text] = views(front.name)[front.view];
  $("viewTitle").textContent = heading;
  $("viewText").textContent = text;
  if (!moved) return;
  $("viewSays").classList.remove("fresh");
  void $("viewSays").offsetWidth;
  $("viewSays").classList.add("fresh");
}

function show(machine, view) {
  stopText();
  if (view === "tray" || view in HOMES) machine.home = view;
  front = machine;
  machine.view = view;
  if (built) hold();
  machine.host.classList.remove("shut");
  if (view === "practice" && built) restart(machine);
  render(true);
}
for (const button of $("machinePick").children) button.onclick = () => show(machines[button.dataset.machine], machines[button.dataset.machine].view);
for (const button of all(".swap", $("machines"))) button.onclick = () => show(machines[button.dataset.machine], machines[button.dataset.machine].view);

$("machines").addEventListener("click", (event) => {
  const hit = (name) => event.target.closest(`button[data-${name}]`);
  if (!built || !front.host.contains(event.target)) return;
  // A new switch's colour spreads over the page, which takes the pointer off the notch for a moment.
  if (event.target.closest(".notch button")) held = true;
  if (hit("power")) change("muted", !player.settings.muted);
  else if (hit("by")) step(Number(hit("by").dataset.by));
  else if (hit("listen")) playText("the quick brown fox jumps over");
  else if (hit("tone")) { change("tone", Number(hit("tone").dataset.tone)); tap(); }
  else if (hit("flip")) hit("flip").setAttribute("aria-pressed", hit("flip").getAttribute("aria-pressed") !== "true");
  else if (hit("home")) show(front, hit("home").dataset.home);
  else if (hit("view")) show(front, hit("view").dataset.view);
  else if (hit("close")) show(front, front.name === "mac" ? front.home : "tray");
  else if (hit("open")) show(front, "switches");
  else if (hit("shut")) front.host.classList.add("shut");
  else if (event.target.closest(".notch") && !event.target.closest("button,label,.board,.shelf")) show(front, "switches");
});
// HeyKeys' own menu, wherever it lives.
$("machines").addEventListener("contextmenu", (event) => {
  if (!event.target.closest(".item")) return;
  event.preventDefault();
  if (front.view in PAGES) show(front, front.name === "mac" ? "bar" : "tray");
  front.host.classList.remove("shut");
});

/* The notch opens for the pointer. Until someone points at it, it is held open to show what is inside. */

let held = true;
let wait = 0;
let idle = 0;
const notch = () => machines.mac.host.querySelector(".notch");
function hold() {
  clearTimeout(wait);
  clearTimeout(idle);
  held = true;
  notch().classList.remove("typing");
  notch().classList.add("open");
}
function point(node) {
  hold();
  node.addEventListener("pointerenter", (event) => {
    if (event.pointerType === "touch") return;
    held = false;
    clearTimeout(wait);
    wait = setTimeout(() => node.classList.add("open"), 90);
  });
  node.addEventListener("pointerleave", (event) => {
    if (event.pointerType === "touch" || held) return;
    clearTimeout(wait);
    wait = setTimeout(() => node.classList.remove("open"), 320);
  });
}
function grow() {
  const node = notch();
  if (held) node.classList.remove("open");
  node.classList.add("typing");
  clearTimeout(idle);
  idle = setTimeout(() => {
    node.classList.remove("typing");
    idle = setTimeout(() => { if (held) node.classList.add("open"); }, 900);
  }, 1500);
}

/* Typing */

function write({ host, text }) {
  const paper = host.querySelector(".jot");
  paper.firstElementChild.textContent = text;
  paper.scrollTop = paper.scrollHeight;
}

function restart(machine) {
  machine.test = { text: some(), typed: "", keys: 0, hits: 0, start: 0 };
  score(machine);
}
function score({ host, test }) {
  host.querySelector(".words").replaceChildren(...[...test.text].map((letter, at) => {
    const { typed } = test;
    return element("span", at === typed.length ? "here" : at > typed.length ? "" : typed[at] === letter ? "hit" : "miss", letter);
  }));
  const spent = test.start ? (performance.now() - test.start) / 1000 : 0;
  const right = [...test.typed].filter((letter, at) => letter === test.text[at]).length;
  host.querySelector("[data-wpm]").textContent = spent > 1 ? Math.round(right / 5 / (spent / 60)) : 0;
  host.querySelector("[data-right]").textContent = test.keys ? Math.round(100 * test.hits / test.keys) : 100;
  host.querySelector("[data-left]").textContent = Math.max(0, Math.ceil(30 - spent));
}

function letterOf(id, machine) {
  if (id === 8) enter("\b", machine);
  else if (id === 32 || (id >= 65 && id <= 90)) enter(String.fromCharCode(id).toLowerCase(), machine);
}

// One letter for whatever is in front: the typing test, or the note.
function enter(letter, machine = front) {
  if (!built) return;
  if (machine.view === "practice") {
    const { test } = machine;
    if (letter === "\b") test.typed = test.typed.slice(0, -1);
    else if (letter !== "\n") {
      if (test.typed.length >= test.text.length || (test.start && performance.now() - test.start > 30000)) return restart(machine);
      test.start ||= performance.now();
      test.keys++;
      test.hits += letter === test.text[test.typed.length];
      test.typed += letter;
    }
    return score(machine);
  }
  if (machine.view in PAGES) return;
  // Only the end of a long note is kept.
  machine.text = (letter === "\b" ? machine.text.slice(0, -1) : machine.text + letter).slice(-600);
  write(machine);
  if (machine.name === "mac") grow();
}

$("typeForMe").onclick = () => {
  if (front.view === "practice" && built) restart(front);
  playText(front.view === "practice" ? front.test.text.slice(0, 48) : front.view in PAGES ? "the quick brown fox jumps over" : DEMO, (letter) => enter(letter));
};

addEventListener("keydown", (event) => {
  if (!visible || event.target !== document.body || event.ctrlKey || event.metaKey || event.altKey) return;
  const letter = { Backspace: "\b", Enter: "\n" }[event.key] ?? (event.key.length === 1 ? event.key : "");
  if (!letter) return;
  // Space would scroll the page, and some browsers search for / and '.
  if (" /'\b".includes(letter)) event.preventDefault();
  enter(letter);
});

bus.addEventListener("key", ({ detail }) => {
  if (!visible || !built || state.audition) return;
  for (const node of all(".live,.tile[aria-pressed=true]", front.host)) node.classList.toggle("down", !detail.release);
  if (detail.release || front.view !== "now") return;
  // The bars jump with the sound that was heard, each to its own slice of the clip.
  const clip = detail.sound?.clip;
  all(".jumps > i", front.host).forEach((bar, at) => {
    let peak = 0;
    if (clip) for (let i = at * 480; i < (at + 1) * 480; i++) peak = Math.max(peak, Math.abs(clip[i] ?? 0));
    bar.style.scale = `1 ${Math.max(0.2, Math.min(1, Math.sqrt(peak / 32768) * 1.5))}`;
    setTimeout(() => { bar.style.scale = ""; }, 110 + at * 25);
  });
});
bus.addEventListener("textend", () => { if (built) all(".live,.tile", $("machines")).forEach((node) => node.classList.remove("down")); });

whenVisible($("computers"), (now) => {
  visible = now;
  if (now && built) renderClock();
}, 0.5);
// Built a screen before it is seen.
const near = new IntersectionObserver((entries) => {
  if (!entries.some((entry) => entry.isIntersecting)) return;
  near.disconnect();
  build();
  bus.addEventListener("library", build);
}, { rootMargin: "100% 0px" });
near.observe($("computers"));
render();
