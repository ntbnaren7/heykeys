// The open source section: whatever is typed, the next piece of web/engine.js appears. That is the code that makes the sound of
// that same press, and it is read from the file the page itself runs.
import { $, bus, element, tap, whenVisible } from "./core.js";
import { highlight } from "./apps.js";
import { fill } from "./fit.js";
import { questions } from "./motion.js";

fill([...document.querySelectorAll("#open h2 span")]);

const START = 9; // Lines that are there from the start.
const KEPT = 60; // Lines that are drawn. More than fit on any screen.
const page = $("written");
const number = new Intl.NumberFormat();
const still = matchMedia("(prefers-reduced-motion:reduce)").matches;
let rolling = null;
let source = "";
let at = 0;
let visible = false;
const steps = []; // Where each press began, for the backspace.

function show() {
  const box = $("source");
  const before = box.scrollHeight;
  const text = source.slice(0, at);
  const lines = text.split("\n");
  const first = Math.max(0, lines.length - KEPT);
  page.replaceChildren(...lines.slice(first).map((line, row) => {
    const node = element("p");
    const code = element("span");
    code.append(...highlight(line, "engine.js"));
    node.append(element("small", "", first + row + 1), code);
    return node;
  }));
  page.lastElementChild.lastElementChild.append(element("i", "here"));
  box.scrollTop = box.scrollHeight;
  // A new line pushes the others up, instead of having them jump.
  const by = box.scrollHeight - before;
  if (by && box.scrollTop && Math.abs(by) < 200 && !still) {
    rolling?.cancel();
    rolling = page.animate({ translate: [`0 ${by}px`, "0 0"] }, { duration: 260, easing: "cubic-bezier(.16,1,.3,1)" });
  }
  $("progress").textContent = at === source.length ? "That’s all of it. You wrote HeyKeys." : `${number.format(at)} of ${number.format(source.length)} characters`;
  $("bar-source").style.scale = `${at / source.length} 1`;
}

// The first lines, once the section comes near.
async function open() {
  if (source) return;
  try {
    const response = await fetch("engine.js");
    if (!response.ok) throw new Error();
    source = (await response.text()).trimEnd();
  } catch { return; }
  at = source.split("\n", START).join("\n").length;
  show();
}

bus.addEventListener("key", ({ detail }) => {
  if (!visible || !source || detail.release || detail.scripted) return;
  if (detail.id === 8) {
    if (steps.length) at = steps.pop();
  } else if (at < source.length) {
    steps.push(at);
    // A word or a few signs, with the empty space before it.
    at += source.slice(at).match(/^\s*(\w{1,7}|[^\w\s]{1,3})/)?.[0].length ?? 1;
  }
  show();
});
// Without a keyboard, tapping the code writes it.
$("source").addEventListener("click", () => tap());
whenVisible($("open"), (now) => { visible = now; if (now) open(); }, 0.2);

/* The questions */

const asked = [...document.querySelectorAll("#questions details")];
questions(asked);
for (const one of asked) one.firstElementChild.addEventListener("click", () => tap());
