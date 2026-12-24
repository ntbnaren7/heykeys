// "Watch it work": one window with a tab for each of three apps that really work. Type into them, or let the demo do it.
import { $, bus, fetchPack, playText, state, stopText, whenVisible, zoom } from "./core.js";
import { apps, focus, insert } from "./apps.js";

const NAMES = Object.keys(apps);
let current = NAMES[0];
let visible = false;
let demo = 0; // Counts up with every start and stop, so an old demo knows it is over.
let playing = false;
let finish = null;

function show(name) {
  current = name;
  $("apps").dataset.on = name;
  $("scenes").style.setProperty("--at", NAMES.indexOf(name));
  for (const tab of $("scenes").children) tab.setAttribute("aria-pressed", tab.dataset.scene === name);
  for (const app of document.querySelectorAll("#apps .app")) {
    app.classList.toggle("on", app.dataset.app === name);
    app.inert = app.dataset.app !== name;
  }
}

/* The demo */

function setPlaying(now) {
  playing = now;
  $("play").classList.toggle("playing", now);
  $("play").lastElementChild.textContent = now ? "Stop" : "Play a demo";
}

function stop() {
  if (!playing) return;
  demo++;
  setPlaying(false);
  finish?.(false);
}

// Both resolve to whether the demo should carry on.
const type = (text) => new Promise((resolve) => {
  finish = resolve;
  playText(text, (letter) => {
    insert(apps[current].editor(), letter);
    apps[current].typed?.();
  });
});
const pause = (time) => new Promise((resolve) => {
  finish = resolve;
  setTimeout(resolve, time, true);
});

async function run() {
  const turn = ++demo;
  setPlaying(true);
  for (const name of NAMES.slice(NAMES.indexOf(current))) {
    show(name);
    apps[name].begin();
    if (!await pause(700) || turn !== demo) return;
    for (const line of apps[name].script) {
      if (!await type(line) || turn !== demo) return;
      if (!await pause(350) || turn !== demo) return;
      apps[name].send();
      if (!await pause(name === "chat" ? 2300 : 1100) || turn !== demo) return;
    }
  }
  setPlaying(false);
}

// "textend" says true when the text was typed to its end, false when something cut it short.
bus.addEventListener("textend", ({ detail }) => {
  if (detail === true) finish?.(true);
  if (detail === false) stop();
  $("heard").querySelector(".cap")?.classList.remove("down");
});
$("play").onclick = () => {
  if (!playing) return run();
  stopText();
  stop();
};
for (const tab of $("scenes").children) {
  tab.onclick = () => {
    stopText();
    stop();
    show(tab.dataset.scene);
    focus(apps[current].editor());
  };
}

/* Typing anywhere while this section is on screen goes to the open app */

whenVisible($("watch"), (now) => {
  visible = now;
  if (now) return;
  if (playing) { stopText(); stop(); }
  if ($("apps").contains(document.activeElement)) document.activeElement.blur();
}, 0.5);
addEventListener("keydown", (event) => {
  if (playing && !["Shift", "Control", "Alt", "Meta"].includes(event.key)) stop();
  if (!visible || event.target !== document.body || event.ctrlKey || event.metaKey || event.altKey) return;
  if (event.key.length === 1 || event.key === "Backspace") apps[current].editor().focus({ preventScroll: true });
});

/* The last sound, drawn from the samples that were played */

const canvas = $("wave");
let last = null;

function draw() {
  const box = canvas.getBoundingClientRect();
  if (!box.width) return;
  const scale = Math.min(devicePixelRatio, 2);
  canvas.width = canvas.offsetWidth * scale;
  canvas.height = canvas.offsetHeight * scale;
  const big = zoom();
  const [width, height] = [canvas.offsetWidth / big, canvas.offsetHeight / big];
  const paint = canvas.getContext("2d");
  paint.scale(scale * big, scale * big);
  paint.fillStyle = getComputedStyle(canvas).color;
  const bars = Math.floor(width / 5);
  const span = 0.08 * 48000; // 80 ms across
  for (let bar = 0; bar < bars; bar++) {
    let peak = 0;
    const from = Math.floor(bar * span / bars);
    for (let at = from; at < from + span / bars; at++) peak = Math.max(peak, Math.abs(last?.clip[at] ?? 0) / 32768);
    const tall = Math.max(3, Math.sqrt(peak) * height * 0.95);
    paint.globalAlpha = peak > 0.001 ? 1 : 0.35;
    paint.beginPath();
    paint.roundRect(bar * 5, (height - tall) / 2, 3, tall, 1.5);
    paint.fill();
  }
}

bus.addEventListener("key", ({ detail }) => {
  if (visible) $("heard").querySelector(".cap")?.classList.toggle("down", !detail.release);
  if (detail.release || !detail.sound) return;
  last = detail.sound;
  if (!visible) return;
  draw();
});
// Until a key is pressed it shows how the new switch will sound.
bus.addEventListener("switch", async ({ detail: pack }) => {
  const audio = await fetchPack(pack).catch(() => null);
  if (state.selected !== pack) return;
  last = audio && { clip: audio.clips[0] };
  requestAnimationFrame(draw);
});
addEventListener("resize", draw);
show(current);
draw();
