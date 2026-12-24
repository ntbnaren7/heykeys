// The build notes. tools/notes.py writes the articles from BUILD_NOTES.md; this draws the versions as a stack of boards and joins the two.
import { $, bus, colorOf, element, player, refresh, select, state, tap, textOn, title } from "./core.js";
import "./nav.js";
import "./footer.js";
import "./count.js";
import { glide } from "./motion.js";
import { fill } from "./fit.js";

fill([...document.querySelectorAll(".lead h1 span")]);

const still = matchMedia("(prefers-reduced-motion:reduce)").matches;

/* A board seen from above one corner, with its version on three keycaps. The oldest has no caps yet. */

const K = 44; // One key, in the drawing's units.
const WIDE = 4.2;
const DEEP = 1.6;
const at = (u, v, z = 0) => [(u - v + DEEP) * K, (u + v) / 2 * K - z];
const shape = (kind, ...points) => `<polygon class="${kind}" points="${points.map((point) => point.map((n) => n.toFixed(1)).join()).join(" ")}"/>`;

// A box on the board: `inset` slopes its sides, like a keycap's.
function box(kind, [u, v, w, d], foot, high, inset = 0) {
  const low = [at(u, v + d, foot), at(u + w, v + d, foot), at(u + w, v, foot)];
  const [i, top] = [inset, foot + high];
  const over = [at(u + i, v + d - i, top), at(u + w - i, v + d - i, top), at(u + w - i, v + i, top), at(u + i, v + i, top)];
  return shape(`${kind} left`, low[0], low[1], over[1], over[0]) + shape(`${kind} right`, low[1], low[2], over[2], over[1]) + shape(`${kind} over`, ...over);
}

function draw(parts, raised) {
  const [bed, rim] = [8, 6];
  const floor = [at(0.14, DEEP - 0.14, bed + rim), at(WIDE - 0.14, DEEP - 0.14, bed + rim), at(WIDE - 0.14, 0.14, bed + rim), at(0.14, 0.14, bed + rim)];
  let art = box("shell", [0, 0, WIDE, DEEP], -4, bed + rim + 4) + shape("bed", ...floor);
  parts.forEach((part, index) => {
    const u = 0.3 + index * 1.3;
    if (part === "") {
      const [x, y] = [u + 0.3, 0.6];
      art += shape("stem", at(x, y + 0.4, 14), at(x + 0.4, y + 0.4, 14), at(x + 0.4, y, 14), at(x, y, 14));
      return;
    }
    const [x, y] = at(u + 0.5, 0.8, 32);
    art += `<g class="peg${index === raised ? " raised" : ""}">${box("flank", [u, 0.3, 1, 1], 12, 20, 0.13)}<text transform="matrix(1 .5 -1 .5 ${x.toFixed(1)} ${y.toFixed(1)})" dy=".35em">${part}</text></g>`;
    if (index < 2) {
      const [dx, dy] = at(u + 1.15, 1.18, 15);
      art += `<ellipse class="point" cx="${dx.toFixed(1)}" cy="${dy.toFixed(1)}" rx="4.5" ry="2.8"/>`;
    }
  });
  return `<svg viewBox="0 -20 ${(WIDE + DEEP) * K} ${(WIDE + DEEP) / 2 * K + 26}" aria-hidden="true">${art}</svg>`;
}

const layers = [...document.querySelectorAll("#notes article")].map((article) => {
  const { name, number } = article.dataset;
  const link = element("a", "layer");
  link.href = `#${article.id}`;
  const raised = [...article.querySelectorAll(".version span")].findIndex((cap) => cap.classList.contains("raised"));
  link.innerHTML = draw(number ? number.split(".") : ["", "", ""], raised);
  const label = element("span", "label");
  label.append(element("b", "", name), element("small", "", article.querySelector("h2").textContent));
  link.append(label);
  return { article, link, caps: [...link.querySelectorAll(".peg")] };
});
$("stack").append(...layers.map(({ link }) => link));
$("stack").style.setProperty("--count", layers.length);
layers.forEach(({ link }, index) => link.style.setProperty("--n", index));

/* The board that is pointed at comes out of the stack a little, and lights up */

let up = -1;
let reading = -1; // The version on the screen, or -1 at the top.
let leading = 0; // Until this time the page is on its way to a version, so the ones it passes don't count.

function pull(index) {
  if (index === up || index < 0) return;
  up = index;
  layers.forEach(({ link }, other) => link.classList.toggle("up", other === index));
}
const board = (event) => layers.findIndex(({ link }) => link === event.target.closest("a"));
$("stack").addEventListener("pointermove", (event) => pull(board(event)));
$("stack").addEventListener("focusin", (event) => pull(board(event)));
pull(0);

function show(index) {
  reading = index;
  layers.forEach(({ link }, other) => link.toggleAttribute("aria-current", other === index));
  $("where").textContent = layers[index]?.article.dataset.name ?? "Build notes";
}

function visit(index) {
  if (index >= 0) pull(index);
  show(index);
  history.replaceState(null, "", layers[index]?.link.hash ?? location.pathname + location.search);
  const top = index < 0 ? 0 : layers[index].article.getBoundingClientRect().top + scrollY;
  leading = performance.now() + 1400;
  if (still) scrollTo({ top, behavior: "instant" });
  else glide(top);
}

function follow() {
  if (performance.now() < leading) return;
  const past = layers.findLastIndex(({ article }) => !article.hidden && article.getBoundingClientRect().top < innerHeight * 0.4);
  if (past !== reading) show(past);
}
addEventListener("scroll", follow, { passive: true });
for (const name of ["wheel", "touchmove"]) addEventListener(name, () => { leading = 0; }, { passive: true });
follow();

$("stack").addEventListener("click", (event) => {
  const index = board(event);
  if (index < 0 || event.ctrlKey || event.metaKey || event.shiftKey) return;
  event.preventDefault();
  event.stopPropagation();
  if (event.detail) tap();
  visit(index);
});
addEventListener("keydown", (event) => {
  const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
  if (!step || document.querySelector("dialog[open]") || event.ctrlKey || event.altKey || event.metaKey) return;
  let next = reading + step;
  while (layers[next]?.article.hidden) next += step;
  if (next >= -1 && next < layers.length) visit(next);
});

// The keys of the open board go down with yours, each one of yours on a key of its own.
bus.addEventListener("key", ({ detail: { id, release } }) => {
  // A key can come up after the page has moved on to another board.
  if (release) for (const { caps } of layers) caps[id % caps.length]?.classList.remove("down");
  else layers[up].caps[id % 3]?.classList.add("down");
});
const lift = () => layers.forEach(({ caps }) => caps.forEach((cap) => cap.classList.remove("down")));
bus.addEventListener("textend", lift);

/* Only what matters on your system */

const choices = [...document.querySelectorAll("[data-for]")];
for (const choice of choices) {
  choice.onclick = () => {
    const system = choice.dataset.for;
    const other = system && (system === "mac" ? "windows" : "mac");
    for (const each of choices) each.setAttribute("aria-pressed", each === choice);
    for (const item of document.querySelectorAll("#notes [data-on]")) item.hidden = item.dataset.on === other;
    for (const topic of document.querySelectorAll("#notes .topic")) topic.hidden = !topic.querySelector("li:not([hidden])");
    for (const { article, link } of layers) {
      article.hidden = !!system && !article.dataset.systems.includes(system);
      link.classList.toggle("dim", article.hidden);
      link.inert = article.hidden;
    }
    lift();
    if (layers[up].article.hidden) pull(layers.findIndex(({ article }) => !article.hidden));
    leading = 0;
    follow();
    tap();
  };
}

/* The switches that came with the first versions, to play right there */

const gallery = element("div", "gallery");
gallery.setAttribute("role", "group");
gallery.setAttribute("aria-label", "The 53 modelled switches");
document.querySelector("#before .new").after(gallery);
bus.addEventListener("library", () => {
  gallery.replaceChildren(...state.packs.filter((pack) => pack.group === "modelled").map((pack) => {
    const key = element("button");
    key.style.setProperty("--c", colorOf(pack));
    key.style.setProperty("--l", textOn(colorOf(pack)));
    key.title = title(pack);
    key.setAttribute("aria-label", title(pack));
    key.append(element("i", "", title(pack)[0]));
    key.onclick = async () => {
      player.wake();
      if (await select(pack)) tap();
    };
    return key;
  }));
  dress();
});
const dress = () => [...gallery.children].forEach((key) => key.setAttribute("aria-pressed", key.title === title(state.selected)));
bus.addEventListener("switch", () => { if (gallery.childElementCount) dress(); });

await refresh();
// The switches in the oldest version arrive later than the page, so a link to a version is followed again now.
if (location.hash) layers.find(({ link }) => link.hash === location.hash)?.article.scrollIntoView({ behavior: "instant" });
