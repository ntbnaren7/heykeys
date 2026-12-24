// The row of keys at the bottom of every page: its space bar says where you are and opens the menu, which fills the screen.
import { $, bus, change, player, slug, state, tap } from "./core.js";

const bar = $("bar");
const menu = $("menu");
// A closing dialog gives the focus back to what had it. After a click that must not be this key, or the next space typed
// would open the menu again.
$("menuButton").onclick = (event) => {
  if (event.detail > 0) $("menuButton").blur();
  menu.classList.remove("gone");
  menu.showModal();
};

// Closing it without going anywhere plays the opening backwards: the last band leaves first, each to the side it came from.
let leaving = null;
function leave() {
  if (leaving) return;
  if (matchMedia("(prefers-reduced-motion:reduce)").matches) return menu.close();
  const bands = [...menu.querySelectorAll("li")];
  const last = (bands.length - 1) * 32 + 560;
  const fade = { duration: 320, delay: last - 320, easing: "ease-in", fill: "forwards" };
  leaving = bands.map((band, at) => band.animate(
    // It may be closed before it has quite opened.
    { translate: [getComputedStyle(band).translate, `${at % 2 ? 100 : -100}% 0`] },
    { duration: 560, delay: (bands.length - 1 - at) * 32, easing: "cubic-bezier(.6,0,.8,.3)", fill: "forwards" }));
  leaving.push(menu.animate({ opacity: [1, 0] }, fade), menu.animate({ opacity: [1, 0] }, { ...fade, pseudoElement: "::backdrop" }));
  Promise.all(leaving.map(({ finished }) => finished)).then(() => {
    menu.classList.add("gone");
    menu.close();
  }, () => {}); // A band was clicked after all.
}
menu.addEventListener("close", () => {
  for (const part of leaving ?? []) part.cancel();
  leaving = null;
  $("menuButton").blur();
});
menu.addEventListener("cancel", (event) => { event.preventDefault(); leave(); });
menu.querySelector("form").addEventListener("submit", (event) => { event.preventDefault(); leave(); });
menu.addEventListener("click", (event) => { if (event.target.closest("a")) menu.close(); });

// It leaves when the footer arrives, which has links of its own.
new IntersectionObserver(([entry]) => bar.classList.toggle("away", entry.isIntersecting), { rootMargin: "0px 0px -30% 0px" }).observe(document.querySelector("footer"));

// The space bar fills up as the page goes by.
const along = () => bar.style.setProperty("--along", Math.min(1, scrollY / Math.max(1, document.documentElement.scrollHeight - innerHeight)));
addEventListener("scroll", along, { passive: true });
addEventListener("resize", along);
along();

function renderMute() {
  const { muted } = player.settings;
  $("mute").setAttribute("aria-pressed", muted);
  $("mute").setAttribute("aria-label", muted ? "Turn sound on" : "Turn sound off");
  $("mute").title = $("mute").getAttribute("aria-label");
}
$("mute").onclick = () => {
  change("muted", !player.settings.muted);
  if (!player.settings.muted) tap();
};
// The speaker jumps with every sound.
bus.addEventListener("key", ({ detail }) => $("mute").classList.toggle("hit", !detail.release && !!detail.sound));
bus.addEventListener("textend", () => $("mute").classList.remove("hit"));
bus.addEventListener("settings", renderMute);
renderMute();

// Links between the website and the docs carry the selected switch along.
const across = [...document.querySelectorAll("a[data-page]")].map((link) => [link, new URL(link.getAttribute("href"), location.href)]);
bus.addEventListener("switch", () => {
  for (const [link, url] of across) {
    url.searchParams.set("switch", slug(state.selected));
    link.href = url.href;
  }
});
