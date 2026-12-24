// "Watch it work": the page types into three pretend apps and draws the sound of each key.
import { $, bus, element, playText, player, state, stopText } from "./core.js";

const SCENES = {
  mail: { app: "Mail", text: "Hi Sam,\n\nThe desk move went well. Someone asked if I bought a new keyboard. I did not. It just sounds like I did.\n\nSee you Monday" },
  chat: { app: "Chat", text: "nope, same old laptop\nit just sounds expensive now\nfree. go get it" },
  code: { app: "Editor", text: "function press(key) {\n  const take = pickTake(key);\n  return play(take);\n}" },
};
const REPLIES = ["did you get a new keyboard??", "wait what. how much", "ok downloading"];
let scene = "mail";
let running = false;

function show(name) {
  scene = name;
  for (const tab of $("scenes").children) tab.setAttribute("aria-pressed", tab.dataset.scene === name);
  $("windowTitle").textContent = SCENES[name].app;
  $("screen").className = name;
  $("screen").replaceChildren();
  if (name === "mail") $("screen").append(element("p", "field", "To: Sam"), element("p", "field", "Subject: New desk"));
  if (name === "chat") $("screen").append(element("p", "them", REPLIES[0]));
  $("screen").append(element(name === "code" ? "pre" : "p", "typed caret"));
}

function write(letter) {
  const lines = $("screen").querySelectorAll(".typed");
  const line = lines[lines.length - 1];
  if (scene === "chat" && letter === "\n") {
    line.classList.remove("caret");
    $("screen").append(element("p", "them", REPLIES[lines.length]), element("p", "typed caret"));
  } else line.textContent += letter;
}

function run() {
  show(scene);
  running = true;
  $("play").textContent = "Stop";
  playText(SCENES[scene].text, write, () => {
    // Roll on to the next app, and stop after the last one.
    const names = Object.keys(SCENES);
    const next = names[names.indexOf(scene) + 1];
    if (next) setTimeout(() => { if (!running) { scene = next; run(); } }, 900);
  });
  running = true;
}

let advancing = 0;
bus.addEventListener("textend", () => {
  running = false;
  $("play").textContent = "Play";
});
$("play").onclick = () => {
  clearTimeout(advancing);
  if (running) stopText();
  else run();
};
for (const tab of $("scenes").children) {
  tab.onclick = () => {
    const resume = running;
    stopText();
    show(tab.dataset.scene);
    if (resume) run();
  };
}

/* The last sound, drawn from the samples that were played */

const canvas = $("wave");
let last = null;

function draw() {
  const box = canvas.getBoundingClientRect();
  if (!box.width) return;
  const scale = Math.min(devicePixelRatio, 2);
  canvas.width = box.width * scale;
  canvas.height = box.height * scale;
  const paint = canvas.getContext("2d");
  paint.scale(scale, scale);
  paint.fillStyle = getComputedStyle(canvas).color;
  const middle = box.height / 2;
  const bars = Math.floor(box.width / 4);
  const span = 0.08 * 48000; // 80 ms across
  for (let bar = 0; bar < bars; bar++) {
    let peak = 0;
    const from = Math.floor(bar * span / bars);
    for (let at = from; at < from + span / bars; at++) peak = Math.max(peak, Math.abs(last?.clip[at] ?? 0) / 32768);
    const height = Math.max(2, Math.sqrt(peak) * box.height * 0.95);
    paint.globalAlpha = peak > 0.001 ? 1 : 0.3;
    paint.fillRect(bar * 4, middle - height / 2, 2.5, height);
  }
}

bus.addEventListener("key", ({ detail }) => {
  if (detail.release || !detail.sound) return;
  last = detail.sound;
  const cents = Math.round(1200 * Math.log2(last.rate));
  $("take").textContent = last.takes > 1 ? `${last.take} of ${last.takes}` : "1";
  $("pitch").textContent = state.selected?.group === "modelled" ? `${cents > 0 ? "+" : ""}${cents} cents` : "As recorded";
  $("lasts").textContent = `${Math.round(last.clip.length / 48)} ms`;
  draw();
});
bus.addEventListener("switch", async () => {
  await 0;
  last = player.pack ? { clip: player.pack.clips[0] } : null;
  requestAnimationFrame(draw);
});
addEventListener("resize", draw);
show(scene);
draw();
