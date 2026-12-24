// The row of keys at the bottom of every page: its space bar says where you are and opens the menu, which fills the screen.
import { $, bus, change, player, slug, state, tap } from "./core.js";

const bar = $("bar");
const menu = $("menu");
$("menuButton").onclick = () => menu.showModal();
menu.addEventListener("click", (event) => { if (event.target.closest("a")) menu.close(); });

// It leaves when the footer arrives, which has links of its own.
new IntersectionObserver(([entry]) => bar.classList.toggle("away", entry.isIntersecting), { rootMargin: "0px 0px -30% 0px" }).observe(document.querySelector("footer"));

// The space bar fills up as the page goes by.
const along = () => bar.style.setProperty("--along", Math.min(1, scrollY / Math.max(1, document.documentElement.scrollHeight - innerHeight)));
addEventListener("scroll", along, { passive: true });
addEventListener("resize", along);
along();
bus.addEventListener("key", ({ detail }) => { if (detail.id === 32) $("menuButton").classList.toggle("pressed", !detail.release); });
bus.addEventListener("textend", () => $("menuButton").classList.remove("pressed"));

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
