// The navbar, shared by the website and the docs: the phone menu, and the sound button.
import { $, bus, change, player, slug, state, tap } from "./core.js";

function toggleMenu(open) {
  $("menu").classList.toggle("open", open);
  $("menuButton").setAttribute("aria-expanded", open);
}
$("menuButton").onclick = () => toggleMenu(!$("menu").classList.contains("open"));
$("menu").onclick = (event) => { if (event.target.closest("a")) toggleMenu(false); };
addEventListener("keydown", (event) => { if (event.key === "Escape") toggleMenu(false); });

// The strip behind the navbar comes with the first bit of scrolling, and leaves at the top.
const bar = document.querySelector("body > nav");
const lift = () => bar.classList.toggle("top", scrollY < 12);
addEventListener("scroll", lift, { passive: true });
lift();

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
