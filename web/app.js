import { $, bus, refresh, state } from "./core.js";
import "./nav.js";
import "./hey.js";
import "./switches.js";
import "./details.js";
import "./typing.js";
import "./watch.js";
import "./computers.js";
import "./world.js";
import "./free.js";
import "./source.js";
import "./copy.js";
import "./footer.js";
import "./count.js";
import "./motion.js";

/* The space bar in the row of keys says which section this is. */

const links = [...document.querySelectorAll("#menu a[href^='#']")];
const spy = new IntersectionObserver((entries) => {
  for (const { target, isIntersecting } of entries) {
    if (!isIntersecting) continue;
    const here = links.find((link) => link.hash === `#${target.id}`);
    for (const link of links) link.toggleAttribute("aria-current", link === here);
    $("where").textContent = here?.querySelector("b").textContent ?? "Menu";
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
