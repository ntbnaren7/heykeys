import { $, bus, refresh, state } from "./core.js";
import "./keyboard.js";
import "./switches.js";
import "./build.js";
import "./details.js";
import "./typing.js";
import "./watch.js";
import "./world.js";
import { mark } from "./motion.js";

/* Navigation */

const links = [...document.querySelectorAll("#menu a[href^='#']")];
const spy = new IntersectionObserver((entries) => {
  for (const entry of entries) {
    if (!entry.isIntersecting) continue;
    for (const link of links) link.toggleAttribute("aria-current", link.hash === `#${entry.target.id}`);
    mark(links.find((link) => link.hasAttribute("aria-current")));
  }
}, { rootMargin: "-45% 0px -50% 0px" });
for (const section of document.querySelectorAll("main > section")) spy.observe(section);

// The navbar wears the switch's colour, and changes to a light tint of it over sections that already wear it.
const nav = document.querySelector("nav");
function dressNav() {
  const under = [...document.querySelectorAll("main > section")].findLast((section) => section.getBoundingClientRect().top <= nav.offsetHeight / 2);
  nav.classList.toggle("contrast", !under || under.matches(".hero, #world"));
}
addEventListener("scroll", dressNav, { passive: true });
addEventListener("resize", () => {
  dressNav();
  mark(links.find((link) => link.hasAttribute("aria-current")));
});
dressNav();

function toggleMenu(open) {
  $("menu").classList.toggle("open", open);
  $("menuButton").setAttribute("aria-expanded", open);
}
$("menuButton").onclick = () => toggleMenu(!$("menu").classList.contains("open"));
$("menu").onclick = (event) => { if (event.target.closest("a")) toggleMenu(false); };
addEventListener("keydown", (event) => { if (event.key === "Escape") toggleMenu(false); });

/* Facts that come from the build */

bus.addEventListener("library", () => {
  for (const node of document.querySelectorAll("[data-count]")) node.textContent = state.packs.length;
  const { windows } = state.downloads;
  $("getWindows").hidden = !windows;
  $("buildWindows").hidden = !!windows;
  if (windows) {
    $("getWindows").href = windows.url;
    $("windowsSize").textContent = `${(windows.bytes / 1e6).toFixed(0)} MB, Windows 10 and 11`;
  }
});

/* The open source section shows the real definition of the selected switch */

const HIDDEN = new Set(["blurb", "tags", "mechanism", "mount", "case", "plate", "caps", "mods"]);
bus.addEventListener("switch", ({ detail: pack }) => {
  const model = pack.model ?? state.packs.find((entry) => entry.model)?.model;
  if (!model) return;
  $("source").textContent = `{\n${Object.entries(model).filter(([name]) => !HIDDEN.has(name))
    .map(([name, value]) => `  "${name}": ${JSON.stringify(value).replaceAll(",", ", ")}`).join(",\n")}\n}`;
});

await refresh();
// Coming back to this tab picks up switches that were edited in the meantime.
addEventListener("focus", refresh);
