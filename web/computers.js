// The app on a PC and on a Mac, one at a time: its window and the tray on one, the notch and the menu bar on the other. It is
// drawn like the real one, with the switches, the sound settings, and the typing of this page. The app itself draws these in
// app/src/ui and app/src/mac.
import {
  $, FEELS, blurbOf, bus, capFor, change, element, favourites, feelOf, playText, player, state, stopText, tap, title, whenVisible,
} from "./core.js";
import { highlight } from "./apps.js";
import { flow } from "./motion.js";
import { drawLayers } from "./build.js";
import { board } from "./keyboard.js";
import { KNOB } from "./knob.js";
import { ordered, step, tile } from "./switches.js";
import { volumeKnob } from "./volume.js";

const PAGES = { switches: "Switches", practice: "Typing test", settings: "Settings" };
const HOMES = { now: "Player", keys: "Keyboard", tester: "Tester", bar: "Menu bar only" };
// Every view: its button, where that is, and what it says.
const TOUR = {
  windows: {
    switches: ["Main window", "Opens when you need it.", "Every switch, a volume knob, and all the settings. Its buttons work, so try them."],
    tray: ["System tray", "Lives in your tray.", "Close the window and HeyKeys keeps playing from down by the clock."],
  },
  mac: {
    now: ["Player", "Lives in your notch.", "A key and five bars sit beside the camera, and move with every key you press."],
    keys: ["Keyboard", "Lives in your notch.", "Type in any app and a little keyboard drops out of the notch."],
    tester: ["Tester", "Lives in your notch.", "Point at the notch, and every switch is one click away."],
    bar: ["Menu bar", "Or in your menu bar.", "For a Mac without a notch, or if you’d rather leave it alone."],
    switches: ["Main window", "Opens when you need it.", "Every switch, a volume knob, and all the settings. Its buttons work, so try them."],
  },
};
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

// The wallpapers. Both take their colours from the switch: folds of light on the Mac, petals on the PC.
const fold = (at, path) => `<path style="--at:${at}" d="${path}"/>`;
const PAPER = {
  mac: `<svg class="paper" viewBox="0 0 920 575" preserveAspectRatio="xMidYMid slice" aria-hidden="true">${[
    "M0 250C180 120 330 330 520 235S800 60 920 130V575H0z", "M0 330C160 215 350 420 560 310S810 160 920 225V575H0z",
    "M0 420C210 290 380 480 590 385S830 270 920 320V575H0z", "M0 500C230 400 420 545 640 460S850 380 920 410V575H0z",
  ].map((path, at) => fold(at, path)).join("")}</svg>`,
  windows: `<svg class="paper" viewBox="0 0 980 517" preserveAspectRatio="xMidYMid slice" aria-hidden="true"><g transform="translate(505 500) rotate(-9) scale(1.62)">${
    [-78, 78, -56, 56, -36, 36, -17, 17, 0].map((turn, at) => `<g transform="rotate(${turn})">${fold(at / 2, "M0 60C-92 10-104-150-34-262C-20-284 20-284 34-262C104-150 92 10 0 60z")}</g>`).join("")}</g></svg>`,
};
const APPLE = '<svg class="solid" viewBox="0 0 24 24" aria-hidden="true"><path d="M12.15 6.9c-.95 0-2.41-1.08-3.96-1.04-2.04.03-3.91 1.18-4.96 3.01-2.12 3.68-.55 9.1 1.52 12.09 1.01 1.46 2.21 3.09 3.79 3.04 1.52-.07 2.09-.99 3.94-.99 1.83 0 2.35.99 3.96.95 1.64-.03 2.68-1.48 3.68-2.95 1.16-1.69 1.64-3.33 1.66-3.42-.04-.01-3.18-1.22-3.22-4.86-.03-3.04 2.48-4.49 2.6-4.56-1.43-2.09-3.62-2.32-4.39-2.38-2-.16-3.68 1.09-4.61 1.09zM15.53 3.83c.84-1.01 1.4-2.43 1.25-3.83-1.21.05-2.66.81-3.53 1.82-.78.9-1.45 2.34-1.27 3.71 1.34.1 2.72-.69 3.56-1.7"/></svg>';
const BATTERY = '<svg viewBox="0 0 28 24" aria-hidden="true"><rect x="1.5" y="7" width="22" height="10.5" rx="3"/><path d="M26 10.8v3"/><rect class="full" x="3.6" y="9.1" width="15" height="6.3" rx="1.4"/></svg>';
const UP = icon('<path d="m6.5 14.5 5.5-5.5 5.5 5.5"/>');
const SEEK = icon('<circle cx="11" cy="11" r="6"/><path d="m15.5 15.5 4.5 4.5"/>');
const BELL = icon('<path d="M6.5 16.5V11a5.5 5.5 0 0 1 11 0v5.5l1.5 1.5H5zM10.5 20.5h3"/>');
const FOLDER = icon('<path d="M3.5 7a1.5 1.5 0 0 1 1.5-1.5h4l2 2.5h8a1.5 1.5 0 0 1 1.5 1.5V17a1.5 1.5 0 0 1-1.5 1.5H5A1.5 1.5 0 0 1 3.5 17z"/>');
const GLOBE = icon('<circle cx="12" cy="12" r="8.5"/><path d="m15.5 8.5-2 5-5 2 2-5z"/>');
const MAIL = icon('<path d="M3.5 6.5h17v11h-17zM4 7l8 6.5L20 7"/>');
const CHAT = icon('<path d="M4 5.5h16V16h-8.5L7 20v-4H4z"/>');
const CODER = icon('<path d="m8.5 7.5-5 4.5 5 4.5m7-9 5 4.5-5 4.5"/>');
const MUSIC = icon('<path d="M9 17.5V6l10-2v11.5"/><circle cx="6.5" cy="17.5" r="2.5"/><circle cx="16.5" cy="15.5" r="2.5"/>');
const BIN = icon('<path d="M5 7h14M9.5 7V4.5h5V7M7 7l1 13h8l1-13"/>');
const tiles = (list) => list.map(([look, art]) => `<i class="pin ${look}">${art}</i>`).join("");
// Any app at all, to type in while HeyKeys is in the tray, the notch, or the menu bar. What is typed on the page lands in it.
const coder = (mac) => `<div class="win coder"><div class="coder-top">${mac ? '<i class="lamps"><i></i><i></i><i></i></i>' : ""}<span class="coder-tab">press.js</span>${mac ? "" : '<i class="min"></i><i class="x"></i>'}</div>
  <div class="coder-in"><div class="coder-tree"><small>my-keyboard</small><span>src</span><span class="in on">press.js</span><span class="in">sound.js</span><span class="in">switches.js</span><span>readme.md</span></div>
    <div class="coder-page"><div class="coder-nums"></div><pre></pre></div></div>
  <div class="coder-foot"><span>main</span><span data-spot></span><span>JavaScript</span></div></div>`;
const MENU = '<div class="menu"><button data-open>Open HeyKeys</button><button data-power="menu"></button><hr><button data-shut>Quit HeyKeys</button></div>';
const desk = {
  mac: () => `${PAPER.mac}<div class="menubar">${APPLE}<b></b><span>File</span><span>Edit</span><span>View</span><i class="gap"></i><button class="item live" data-open aria-label="Open HeyKeys"><i class="dot"></i><span data-name></span></button>${BATTERY}${WIFI}<span data-clock></span></div>
    <div class="dock">${tiles([["sky", FOLDER], ["", GLOBE], ["sky", MAIL], ["warm", CHAT], ["", MUSIC], ["dark", CODER]])}<i class="pin own"><b>hey</b></i><hr>${tiles([["glassy", BIN]])}</div>${coder(true)}${pane(true)}${NOTCH}${MENU}`,
  windows: () => `${PAPER.windows}${coder(false)}${pane(false)}<div class="task"><div class="pins"><i class="start"><i></i><i></i><i></i><i></i></i><span class="find">${SEEK}Search</span>${tiles([["warm", FOLDER], ["sky", GLOBE], ["", MAIL], ["dark", CODER]])}<i class="pin own"><b>hey</b></i></div>
    <div class="corner">${UP}<button class="item live" data-open aria-label="Open HeyKeys"><i class="dot"></i></button><span class="quick">${WIFI}${SPEAKER}${BATTERY}</span><span data-clock></span>${BELL}</div></div>${MENU}`,
};

const CODE = `import { play } from "./sound.js";

const held = new Set();

export function press(key) {
  if (held.has(key)) return;
  held.add(key);
  play(key);
}

`;
const WORDS = "about after again always around because before between bright brown change city close could every first found garden gentle green hand heavy house light little morning never night often open paper people place quiet quick river round small sound still stone table thing think under water where white window world write young".split(" ");
const some = () => Array.from({ length: 19 }, () => WORDS[Math.floor(Math.random() * WORDS.length)]).join(" ");

const machines = Object.fromEntries(["mac", "windows"].map((name) => [name, { name, host: $(name), view: name === "mac" ? "now" : "switches", home: "now", text: CODE }]));
// The visitor's own system comes first.
let front = /mac|iphone|ipad/i.test(navigator.userAgentData?.platform || navigator.platform) ? machines.mac : machines.windows;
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
    write(machine);
    restart(machine);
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

function render() {
  for (const { name, host, view, home } of Object.values(machines)) {
    host.dataset.view = view;
    host.dataset.kind = view in PAGES ? "window" : view === "bar" || view === "tray" ? "menu" : "notch";
    host.closest(".device").classList.toggle("on", name === front.name);
    host.inert = name !== front.name;
    if (!built) continue;
    press(all("[data-view]", host), "view", view);
    press(all("[data-home]", host), "home", home);
    if (name === "mac") host.querySelector(".menubar b").textContent = view in PAGES ? "HeyKeys" : "Code";
  }
  const at = front.view in PAGES ? "switches" : front.view;
  $("machines").parentElement.dataset.system = front.name;
  press([...$("systems").children], "system", front.name);
  $("lives").textContent = TOUR[front.name][at][1];
  for (const button of $("looks").children) {
    button.hidden = button.dataset.system !== front.name;
    button.setAttribute("aria-pressed", !button.hidden && button.dataset.look === at);
  }
}

function show(machine, view) {
  stopText();
  if (view === "tray" || view in HOMES) machine.home = view;
  front = machine;
  machine.view = view;
  if (built) hold();
  machine.host.classList.remove("shut");
  if (view === "practice" && built) restart(machine);
  // From one look to the next, the list makes room for the words of the chosen one.
  const about = $("looks").parentElement;
  if (about.parentElement.dataset.system === machine.name) flow([...about.children].flatMap((part) => part.id === "looks" ? [...part.children].filter((look) => !look.hidden) : part), render);
  else render();
}
for (const machine of Object.values(machines)) {
  for (const [view, [name, , text]] of Object.entries(TOUR[machine.name])) {
    const button = element("button");
    button.dataset.look = view;
    button.dataset.system = machine.name;
    button.dataset.quiet = "";
    button.append(element("b", "", name), element("span", "", text));
    button.onclick = () => show(machine, view);
    $("looks").append(button);
  }
}
for (const button of $("systems").children) button.onclick = () => show(machines[button.dataset.system], machines[button.dataset.system].view);

$("machines").addEventListener("click", (event) => {
  const hit = (name) => event.target.closest(`button[data-${name}]`);
  const side = Object.values(machines).find(({ host }) => host.contains(event.target));
  if (!built || !side) return;
  front = side;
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
  const side = Object.values(machines).find(({ host }) => host.contains(event.target));
  if (!side || !event.target.closest(".item")) return;
  front = side;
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
  const page = host.querySelector(".coder-page");
  const lines = text.split("\n");
  page.firstElementChild.replaceChildren(...lines.map((_, at) => element("span", at === lines.length - 1 ? "here" : "", at + 1)));
  page.lastElementChild.replaceChildren(...highlight(text, "press.js"), element("i", "here"));
  host.querySelector("[data-spot]").textContent = `Line ${lines.length}, column ${lines.at(-1).length + 1}`;
  page.scrollTop = page.scrollHeight;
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

// One letter for whatever is in front: the typing test, or the code.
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
  machine.text = letter === "\b" ? machine.text.slice(0, -1) : machine.text + letter;
  if (machine.text.length > 2000) machine.text = CODE; // Nobody reads that far back, and it stays quick.
  write(machine);
  if (machine.name === "mac") grow();
}

addEventListener("keydown", (event) => {
  if (!visible || event.target !== document.body || event.ctrlKey || event.metaKey || event.altKey) return;
  const letter = { Backspace: "\b", Enter: "\n" }[event.key] ?? (event.key.length === 1 ? event.key : "");
  if (!letter) return;
  // Space would scroll the page, and some browsers search for / and '.
  if (" /'\b".includes(letter)) event.preventDefault();
  enter(letter);
});

bus.addEventListener("key", ({ detail }) => {
  if (!visible || !built) return;
  for (const node of all(".live,.tile[aria-pressed=true]", $("machines"))) node.classList.toggle("down", !detail.release);
  if (detail.release || front.view !== "now") return;
  // The bars jump with the sound that was heard, each to its own slice of the clip.
  const clip = detail.sound?.clip;
  all(".jumps > i", machines.mac.host).forEach((bar, at) => {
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
