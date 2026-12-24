// Movement: gliding scroll, sections that flow in as they arrive, and buttons that act like keys.
// People who ask their system for less motion get none of the scrolling or entrances.
import { $, player, press, zoom } from "./core.js";

const still = matchMedia("(prefers-reduced-motion:reduce)").matches;
const root = document.documentElement;

/* Scrolling. A glide has a fixed length and eases at both ends; the wheel is followed smoothly. */

const ease = (t) => t < 0.5 ? 4 * t ** 3 : 1 - (-2 * t + 2) ** 3 / 2;
const limit = (y) => Math.max(0, Math.min(y, root.scrollHeight - innerHeight));
let frame = 0;
let set = 0; // Where the last frame put the page. Anything else moving it takes over.
let goal = null;
let settling = 0;

function halt() {
  cancelAnimationFrame(frame);
  clearTimeout(settling);
  goal = null;
}

function move(y) {
  set = y;
  scrollTo({ top: y, behavior: "instant" });
}
const taken = () => Math.abs(scrollY - set) > 2;

export function glide(to) {
  halt();
  const from = set = scrollY;
  const distance = limit(to) - from;
  if (Math.abs(distance) < 1) return;
  const time = Math.min(1300, 520 + Math.abs(distance) * 0.28);
  let began;
  frame = requestAnimationFrame(function next(now) {
    began ??= now;
    if (taken()) return halt();
    const t = Math.min(1, (now - began) / time);
    move(from + distance * ease(t));
    if (t < 1) frame = requestAnimationFrame(next);
  });
}

// Come to rest on a section when the page stops close to one. It has to be ahead, or only just passed:
// a single notch of the wheel must never be taken back.
function settle(way) {
  clearTimeout(settling);
  // Not where a section is taller than the screen: its end has to stay in reach.
  if (innerWidth < 1001 || innerHeight + 1 < 820 * zoom()) return;
  settling = setTimeout(() => {
    const near = [...document.querySelectorAll("main > section")].map((section) => section.getBoundingClientRect().top)
      .find((top) => Math.abs(top) > 1 && Math.abs(top) < innerHeight * (top * way > 0 ? 0.22 : 0.08));
    if (near !== undefined) glide(scrollY + near);
  }, 160);
}

// Something under the pointer that can still scroll by itself, such as a list, keeps the wheel.
function inner(node, by) {
  for (; node && node !== document.body; node = node.parentElement) {
    if (node.scrollHeight <= node.clientHeight + 1 || !/auto|scroll/.test(getComputedStyle(node).overflowY)) continue;
    if (by > 0 ? node.scrollTop + node.clientHeight < node.scrollHeight - 1 : node.scrollTop > 0) return true;
  }
  return false;
}

function follow() {
  let before = performance.now();
  let way = 1;
  set = scrollY;
  frame = requestAnimationFrame(function next(now) {
    if (goal === null || taken()) return halt();
    const left = goal - set;
    if (Math.abs(left) < 0.6) {
      move(goal);
      goal = null;
      return settle(way);
    }
    way = Math.sign(left);
    // The first frame can be stamped earlier than the turn of the wheel that asked for it.
    move(set + left * (1 - Math.exp(-Math.max(0, now - before) / 120)));
    before = Math.max(before, now);
    frame = requestAnimationFrame(next);
  });
}

if (!still) {
  addEventListener("wheel", (event) => {
    if (event.ctrlKey || event.shiftKey || event.defaultPrevented || document.querySelector("dialog[open]")) return;
    // Trackpads send many small steps and are smooth already. Wheels send notches.
    const notch = event.deltaMode !== 0 || (event.deltaX === 0 && Math.abs(event.deltaY) >= 50);
    if (!notch || inner(event.target, event.deltaY)) return halt();
    event.preventDefault();
    const by = event.deltaMode === 1 ? event.deltaY * 34 : event.deltaMode === 2 ? event.deltaY * innerHeight : event.deltaY;
    const next = limit((goal ?? scrollY) + by * 1.15 * zoom());
    const moving = goal !== null;
    if (!moving) halt();
    goal = next;
    if (!moving) follow();
  }, { passive: false });
  for (const name of ["pointerdown", "touchstart"]) addEventListener(name, halt, { passive: true });
  addEventListener("keydown", (event) => { if (/^(Page|Arrow|Home|End)/.test(event.key)) halt(); });

  document.addEventListener("click", (event) => {
    const link = event.target.closest("a[href^='#']");
    // Links opened with the keyboard keep the browser's own jump, which also moves the focus.
    if (!link || event.detail === 0 || event.ctrlKey || event.metaKey || event.shiftKey) return;
    event.preventDefault();
    if (location.hash !== link.hash) history.pushState(null, "", link.hash);
    glide($(link.hash.slice(1)).getBoundingClientRect().top + scrollY);
  });
}

/* When a change makes things jump to another place, they glide there instead. */

export function flow(nodes, change, time = 520) {
  if (still) return change();
  const from = nodes.map((node) => node.getBoundingClientRect().top);
  change();
  for (const node of nodes) node.flowing?.cancel();
  nodes.map((node) => node.getBoundingClientRect().top).forEach((top, at) => {
    const by = from[at] - top;
    if (Math.abs(by) < 0.5 || Math.abs(by) > innerHeight) return;
    nodes[at].flowing = nodes[at].animate({ translate: [`0 ${by}px`, "0 0"] }, { duration: time, easing: "cubic-bezier(.16,1,.3,1)" });
  });
}

// A list of questions, one open at a time.
export function questions(list) {
  for (const one of list) {
    one.querySelector("summary").addEventListener("click", (event) => {
      event.preventDefault();
      // A question that was clicked must not stay chosen, or the next space typed would close it again.
      if (event.detail > 0) event.currentTarget.blur();
      flow(list, () => { for (const other of list) other.open = other === one && !one.open; });
    });
  }
}

/* Entrances. Each part of a section flows in just after the one before it, from the side it is scrolled in from. */

const PARTS = "[data-in]";

if (!still) {
  const sections = [...document.querySelectorAll("main > section, .band, footer")];
  for (const section of sections) {
    [...section.querySelectorAll(PARTS)].forEach((part, at) => {
      part.classList.add("part");
      part.style.setProperty("--i", at);
    });
  }
  root.classList.add("moves");
  const arrive = new IntersectionObserver((entries) => {
    for (const { target, isIntersecting, boundingClientRect } of entries) {
      if (!isIntersecting || target.classList.contains("seen")) continue;
      target.style.setProperty("--from", boundingClientRect.top < -1 ? -1 : 1);
      target.classList.add("seen");
    }
  }, { rootMargin: "-14% 0px -14% 0px" });
  const leave = new IntersectionObserver((entries) => {
    for (const { target, isIntersecting } of entries) if (!isIntersecting) target.classList.remove("seen");
  });
  for (const section of sections) {
    arrive.observe(section);
    leave.observe(section);
  }
}

/* Buttons shaped like keys go down, sound, and come back up like keys */

const DOWN = 110; // Even the quickest click stays down this many milliseconds, so it can be seen.
let held = null;

function lift() {
  if (!held) return;
  const { key, since, loud } = held;
  held = null;
  if (loud) press(13, true, true);
  setTimeout(() => { if (held?.key !== key) key.classList.remove("pressed"); }, Math.max(0, DOWN - (performance.now() - since)));
}

function push(key, loud) {
  lift();
  held = { key, since: performance.now(), loud };
  key.classList.add("pressed");
  if (!loud) return;
  player.wake();
  press(13, false, true);
}

addEventListener("pointerdown", (event) => {
  const key = event.target.closest?.(".keycap");
  // "Press me" makes its own sound.
  if (key && event.button === 0 && !key.dataset.key) push(key, key.id !== "sheetKey" && !("quiet" in key.dataset));
  else if (event.button === 0 && event.target.closest?.("#menu a,.word")) push(event.target.closest("a,button"), !!event.target.closest("#menu"));
});
for (const name of ["pointerup", "pointercancel", "blur"]) addEventListener(name, lift);
// With the keyboard, the key that was typed already makes the sound.
addEventListener("keydown", (event) => {
  const key = event.target.closest?.(".keycap");
  if (key && !event.repeat && (event.key === "Enter" || event.key === " ")) push(key, false);
});
addEventListener("keyup", lift);
