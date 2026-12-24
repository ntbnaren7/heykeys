import { $, bus, refresh, state } from "./core.js";
import "./nav.js";
import "./keyboard.js";
import "./switches.js";
import "./build.js";
import "./details.js";
import "./typing.js";
import "./watch.js";
import "./world.js";
import "./computers.js";
import "./open.js";
import "./footer.js";
import "./count.js";
import "./motion.js";

/* Navigation */

const links = [...document.querySelectorAll("#menu a[href^='#']")];
const spy = new IntersectionObserver((entries) => {
  for (const entry of entries) {
    if (!entry.isIntersecting) continue;
    for (const link of links) link.toggleAttribute("aria-current", link.hash === `#${entry.target.id}`);
    $("where").textContent = links.find((link) => link.hasAttribute("aria-current"))?.firstChild.textContent ?? "Menu";
  }
}, { rootMargin: "-45% 0px -50% 0px" });
for (const section of document.querySelectorAll("main > section")) spy.observe(section);

/* Facts that come from the build */

bus.addEventListener("library", () => {
  for (const node of document.querySelectorAll("[data-count]")) node.textContent = state.packs.length;
});

await refresh();
// Coming back to this tab picks up switches that were edited in the meantime.
addEventListener("focus", refresh);
