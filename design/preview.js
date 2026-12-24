// The app preview: a Mac or Windows desktop around the window that window.js draws. This file is only the desktop, the
// notch, and what the program would do.
import { program, ui } from "./host.js";
import { $, bus, element, playText, stopText } from "./core.js";
import { board } from "./keyboard.js";
import { LOOKS, all, askPermission, closeSheet, foot, heading, mark, nameKeys, render, set, sheet, sheetButton, tester } from "./window.js";

const desk = $("desk");
const app = $("app");
const notch = $("notch");
const [os, look] = location.hash.slice(1).split("-");
if (os === "windows") ui.os = os;
if (look in LOOKS) ui.look = look;
if (!(ui.look in LOOKS)) ui.look = "now";
let front = "app"; // The window being typed in: "app" or "notes".
const isOpen = () => !app.classList.contains("gone");

/* The desktop fills the page, and shrinks as a whole when the page is too small for the window. */
function fit() {
  const { clientWidth: width, clientHeight: height } = $("stage");
  const scale = Math.max(0.5, Math.min(1, width / 1120, height / 772));
  $("stage").classList.toggle("tight", Math.min(width / 1120, height / 772) < 0.5);
  desk.style.width = `${Math.max(width / scale, 1120)}px`;
  desk.style.height = `${Math.max(height / scale, 772)}px`;
  desk.style.transform = `scale(${scale})`;
}
const watching = new ResizeObserver(fit);
watching.observe($("stage"));
const scaleOf = () => desk.getBoundingClientRect().width / desk.offsetWidth;

/* The desktop follows the window's choices. */
function follow() {
  const mac = ui.os === "mac";
  desk.dataset.look = ui.look;
  desk.classList.toggle("open-app", isOpen());
  mark(all("[data-os]", $("osPick")), "os", ui.os);
  mark(all("[data-theme-to]"), "themeTo", desk.classList.contains("night") ? "dark" : "light");
  $("lookPick").hidden = $("firstRun").hidden = !mac;
  document.querySelector("[data-do=power]").textContent = ui.on ? "Pause sounds" : "Resume sounds";
  $("frontApp").textContent = front === "app" && isOpen() ? "HeyKeys" : "Notes";
  app.className = app.className.replace(/\b(front|back)\b/g, "").trim() + (front === "app" ? " front" : " back");
  $("notes").className = `win ${front === "notes" ? "front" : "back"}`;
  $("hint").textContent = !mac ? "Type to hear it. The tray icon by the clock opens the window; right-click it for the menu."
    : ui.look === "bar" ? "Type to hear it. The name in the menu bar opens the window; right-click it for the menu."
    : "Type to hear it. Point at the notch for quick controls, or click it to open the window.";
  try {
    const { theme, on, grow, login } = ui;
    localStorage.setItem("heykeys-preview", JSON.stringify({ look: ui.look, theme, on, grow, login }));
  } catch { /* private browsing can refuse storage */ }
}
bus.addEventListener("ui", follow);

/* Windows */
function toFront(name) {
  front = name;
  if (name === "notes") $("note").focus({ preventScroll: true });
  else if (document.activeElement === $("note")) $("note").blur();
  render();
}
function openApp() {
  app.classList.remove("gone");
  $("toast").hidden = true;
  notch.classList.remove("open", "typing");
  toFront("app");
}
let told = 0;
function quitApp() {
  closeApp(false);
  say("HeyKeys has quit. In this preview, its tray icon still opens it again.");
}
function closeApp(tell = true) {
  app.classList.add("gone");
  toFront("notes");
  const home = ui.os === "windows" ? $("trayItem") : ui.look === "bar" ? $("barItem") : null;
  if (home && tell) {
    home.classList.remove("call");
    void home.offsetWidth;
    home.classList.add("call");
  }
  if (tell) say(`HeyKeys is still running. Click ${ui.os === "windows" ? "its tray icon" : ui.look === "bar" ? "its name in the menu bar" : "the notch"} to open it again.`);
}
function say(text) {
  $("toast").textContent = text;
  $("toast").hidden = false;
  clearTimeout(told);
  told = setTimeout(() => { $("toast").hidden = true; }, 5000);
}
app.addEventListener("pointerdown", () => { if (front !== "app") toFront("app"); }, true);
$("notes").addEventListener("pointerdown", (event) => {
  if (event.target !== $("note")) event.preventDefault();
  if (front !== "notes" || document.activeElement !== $("note")) toFront("notes");
});

// Drag the window by its top edge. On the Mac, a double-click zooms it.
for (const handle of all(".grab")) {
  let from = null;
  handle.addEventListener("pointerdown", (event) => {
    if (event.button !== 0 || event.target.closest("button") || app.classList.contains("max")) return;
    const [x = 0, y = 0] = (app.style.translate || "0px 0px").split(" ").map(parseFloat);
    from = [event.clientX, event.clientY, x, y];
    handle.setPointerCapture(event.pointerId);
  });
  handle.addEventListener("pointermove", (event) => {
    if (!from) return;
    const scale = scaleOf();
    app.style.translate = `${from[2] + (event.clientX - from[0]) / scale}px ${Math.max(-60, from[3] + (event.clientY - from[1]) / scale)}px`;
  });
  handle.addEventListener("pointerup", () => { from = null; });
  handle.addEventListener("pointercancel", () => { from = null; });
  handle.addEventListener("dblclick", (event) => { if (ui.os === "mac" && !event.target.closest("button")) app.classList.toggle("max"); });
}

/* Keys. When HeyKeys is paused it hears only its own window, as in the real app. */
const FIELD = "input:not([type=range]):not([type=checkbox]),textarea";
addEventListener("keydown", (event) => {
  if (event.key === "Escape") $("menu").hidden = true;
  if (!ui.on && !(front === "app" && isOpen())) event.stopPropagation();
  // Keep the browser's own shortcuts, such as scrolling or quick find, out of the way of plain typing.
  if (!event.target.matches(FIELD) && !event.metaKey && !event.ctrlKey && [" ", "/", "'", "Backspace"].includes(event.key) && !event.target.matches("button,input,a,summary")) event.preventDefault();
}, true);

let idle = 0;
bus.addEventListener("key", ({ detail }) => {
  for (const node of all(".live")) node.classList.toggle("down", !detail.release);
  if (detail.release) return;
  // The bars jump with the sound that was heard, each to its own slice of the clip.
  const clip = detail.sound?.clip;
  all(".meter > i").forEach((bar, at) => {
    let peak = 0;
    if (clip) for (let i = at * 480; i < (at + 1) * 480; i++) peak = Math.max(peak, Math.abs(clip[i] ?? 0));
    bar.style.scale = `1 ${Math.max(0.2, Math.min(1, Math.sqrt(peak / 32768) * 1.5))}`;
    setTimeout(() => { bar.style.scale = ""; }, 110 + at * 25);
  });
  // The notch only grows for typing in other apps. Inside HeyKeys the window already shows every key.
  if (ui.os !== "mac" || !ui.grow || (front === "app" && isOpen())) return;
  notch.classList.add("typing");
  clearTimeout(idle);
  idle = setTimeout(() => notch.classList.remove("typing"), 1500);
});

/* The notch: point at it for controls, click it to open the window. */
let wait = 0;
notch.addEventListener("pointerenter", () => {
  clearTimeout(wait);
  wait = setTimeout(() => notch.classList.add("open"), 90);
});
notch.addEventListener("pointerleave", () => {
  clearTimeout(wait);
  wait = setTimeout(() => notch.classList.remove("open"), 320);
});
notch.addEventListener("click", (event) => { if (!event.target.closest("button,input,label,.board,.library")) openApp(); });
board($("notchBoard"), null, true);
tester($("notchLibrary"), $("notchTabs"));

/* What the program would do */
Object.assign(program, {
  close: () => ui.os === "windows" ? quitApp() : closeApp(),
  min: () => closeApp(),
  zoom: () => app.classList.toggle("max"),
  import: () => sheet([heading("Add a recording"), element("p", "", "The real app opens a file picker here, checks the .heykeys file, and adds its keycap to the end of the tester. This preview can’t open files."), foot(sheetButton("Done"))]),
  link: (address) => open(address, "_blank", "noopener"),
  grant: () => say("In the real app, System Settings opens here. This preview acts as if you turned HeyKeys on."),
});
$("firstRun").onclick = () => {
  if (!isOpen()) openApp();
  askPermission();
};

/* A short demonstration in Notes, after choosing where HeyKeys lives */
function demo(text) {
  const note = $("note");
  playText(text, (letter) => {
    note.value += letter;
    note.scrollTop = note.scrollHeight;
  });
}

/* Clicks */
document.addEventListener("click", (event) => {
  const hit = (name) => event.target.closest(`button[data-${name}]`);
  $("menu").hidden = true;
  if (hit("theme-to")) set({ theme: hit("theme-to").dataset.themeTo });
  else if (hit("os")) {
    stopText();
    closeSheet();
    app.classList.remove("max");
    app.style.translate = "";
    set({ os: hit("os").dataset.os });
    nameKeys();
    history.replaceState(null, "", ui.os === "mac" ? `#mac-${ui.look}` : "#windows");
    openApp();
  } else if (hit("look")) {
    history.replaceState(null, "", `#mac-${ui.look}`);
    if (hit("look").closest("#lookPick")) {
      closeSheet();
      closeApp(false);
      demo({ now: "Water the plants\n", keys: "Book the dentist for Tuesday\n", tester: "Wash the car before Sunday\n", bar: "Find the spare key\n" }[ui.look]);
    }
  } else if (hit("do")) {
    const { do: action } = hit("do").dataset;
    if (action === "open") openApp();
    if (action === "power") set({ on: !ui.on });
    if (action === "quit") say("Quitting is switched off in this preview.");
  }
  // Give the keyboard back to the app being typed in.
  if (front === "notes" && isOpenForTyping(event.target)) $("note").focus({ preventScroll: true });
});
const isOpenForTyping = (target) => !target.closest("#app,#tools input");
$("trayItem").onclick = $("barItem").onclick = openApp;
for (const item of [$("trayItem"), $("barItem"), notch]) {
  item.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    const [box, scale] = [desk.getBoundingClientRect(), scaleOf()];
    const menu = $("menu");
    menu.hidden = false;
    $("toast").hidden = true;
    menu.style.left = `${Math.min((event.clientX - box.left) / scale - 20, desk.offsetWidth - 230)}px`;
    const y = (event.clientY - box.top) / scale;
    menu.style.top = ui.os === "windows" ? `${desk.offsetHeight - 48 - menu.offsetHeight - 8}px` : `${y + 14}px`;
  });
}

function clock() {
  const now = new Date();
  const time = now.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  for (const node of all("[data-clock]")) node.textContent = node.dataset.clock === "two" ? `${time}\n${now.toLocaleDateString()}` : `${now.toLocaleDateString([], { weekday: "short", month: "short", day: "numeric" })}  ${time}`;
}
setInterval(clock, 10000);
const themes = new MutationObserver(render);
themes.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
matchMedia("(prefers-color-scheme:dark)").addEventListener("change", render);


$("note").setSelectionRange($("note").value.length, $("note").value.length);
clock();
fit();
nameKeys();
render();
