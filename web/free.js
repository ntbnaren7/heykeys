// The download section: a till that rings up everything the visitor does here, for nothing. The receipt counts the real keys of
// this visit, by switch, and its barcode is the rhythm they were typed in. All of it stays in the page.
import { $, bus, element, state, title, whenVisible } from "./core.js";
import { CAPS, fit } from "./fit.js";

const number = new Intl.NumberFormat();
const SHOWN = 3; // Switches with a line of their own.
const BARS = 90;
const typed = new Map();
const still = matchMedia("(prefers-reduced-motion:reduce)").matches;
const flow = "cubic-bezier(.16,1,.3,1)";
let last = 0;
let beats = 0;
let rolling = null;
let visible = false;

/* The word */

const word = $("free").firstElementChild;
const draw = () => fit(word, $("free").clientWidth, $("free").clientHeight, CAPS, 2.2);
new ResizeObserver(draw).observe($("free"));
document.fonts.load('900 100px "Anybody"').then(draw, draw);

/* Windows or Mac, the visitor's own first */

function choose(name) {
  for (const button of $("yourOs").children) button.setAttribute("aria-pressed", button.dataset.os === name);
  for (const way of document.querySelectorAll(".way")) way.hidden = way.dataset.os !== name;
  $("sold").textContent = `HeyKeys for ${name === "mac" ? "Mac" : "Windows"}`;
}
for (const button of $("yourOs").children) button.onclick = () => choose(button.dataset.os);
choose(/Mac|iP(hone|ad)/.test(navigator.platform) ? "mac" : "windows");

/* The receipt */

function line(name, count) {
  const row = element("li");
  row.append(element("span", "", name), element("span", "", `${number.format(count)} x 0.00`), element("b", "", "0.00"));
  return row;
}

// The barcode is a tape that moves on by one bar for each press.
function bar(wide) {
  const node = element("i");
  node.style.setProperty("--wide", wide);
  node.style.setProperty("--gap", 1 + beats++ * 2 % 3);
  return node;
}
$("tape").append(...Array.from({ length: BARS }, (_, at) => bar(1 + (at * 7 + at % 3) % 4)));
function roll(wide) {
  const tape = $("tape");
  const node = bar(wide);
  tape.append(node);
  tape.firstElementChild.remove();
  if (still || !visible) return;
  // From where the tape is now, should it still be moving.
  const moved = (parseFloat(getComputedStyle(tape).translate) || 0) + node.offsetWidth + parseFloat(getComputedStyle(node).marginLeft);
  rolling?.cancel();
  rolling = tape.animate({ translate: [`${moved}px`, "0px"] }, { duration: 420, easing: flow });
}

function print() {
  const tall = $("receipt").offsetHeight;
  $("everySwitch").textContent = state.packs.length ? `All ${number.format(state.packs.length)} switches` : "Every switch";
  const used = [...typed].sort((a, b) => b[1].at - a[1].at);
  const rows = used.slice(0, SHOWN).map(([name, { count }]) => line(`${name} keys`, count));
  const rest = used.slice(SHOWN).reduce((sum, [, { count }]) => sum + count, 0);
  if (rest) rows.push(line("Other keys", rest));
  if (!rows.length) rows.push(line("Keys you pressed", 0));
  $("rung").replaceChildren(...rows);
  // A new line comes out of the slot, and pushes the rest of the paper down.
  const more = $("receipt").offsetHeight - tall;
  if (more && tall && visible && !still) $("receipt").animate({ translate: [`0 ${-more}px`, "0 0"] }, { duration: 520, easing: flow });
}

bus.addEventListener("key", ({ detail }) => {
  if (detail.release || detail.scripted || !state.selected) return;
  const name = title(state.selected);
  typed.set(name, { count: (typed.get(name)?.count ?? 0) + 1, at: performance.now() });
  // A quick press makes a thin bar, and a slow one a thick bar.
  const now = performance.now();
  roll(Math.max(1, Math.min(7, Math.round((now - last) / 70))));
  last = now;
  if (!visible) return;
  print();
});
bus.addEventListener("switch", () => { if (visible) print(); });

// Taking it is paying for it.
$("ways").addEventListener("click", (event) => { if (event.target.closest(".keycap,.copy")) $("receipt").classList.add("paid"); });

whenVisible($("download"), (now) => {
  visible = now;
  if (!now) return;
  $("rungAt").textContent = new Date().toLocaleString([], { dateStyle: "medium", timeStyle: "short" });
  print();
  $("till").classList.add("on");
}, 0.3);
