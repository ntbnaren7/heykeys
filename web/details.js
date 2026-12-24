// "More about it": the selected switch's real press and release, its build, and where the sound comes from.
import { $, blurbOf, bus, element, feelOf, fetchPack, known, player, press, state, title } from "./core.js";
import { clipIndex } from "./engine.js";

const BARS = 44;
const SPAN = 0.12 * 48000; // 120 ms across

// Draw a clip as bars, reusing the ones already there so that they can move.
export function drawBars(host, clip) {
  if (!host.childElementCount) host.append(...Array.from({ length: BARS }, () => element("i")));
  [...host.children].forEach((bar, at) => {
    let peak = 0;
    for (let i = Math.floor(at * SPAN / BARS); i < (at + 1) * SPAN / BARS; i++) peak = Math.max(peak, Math.abs(clip[i] ?? 0));
    bar.style.height = `${Math.max(5, 100 * Math.sqrt(peak / 32768))}%`;
  });
}

function trace(side, clip) {
  drawBars($(`${side}Bars`), clip);
  $(`${side}Time`).textContent = `${Math.round(clip.length / 48)} ms`;
}

function facts(pack) {
  const made = pack.group === "modelled";
  $("sheetName").textContent = title(pack);
  $("sheetBlurb").textContent = blurbOf(pack);
  $("sheetTags").replaceChildren(...[feelOf(pack), ...(pack.soundTags ?? [])].filter((tag) => tag !== "Other").map((tag) => element("li", "", tag)));
  const rows = [["Mechanism", "switchMechanism"], ["Keycaps", "keycaps"], ["Mount", "mount"], ["Plate", "plate"], ["Case", "caseMaterial"], ["Mods", "mods"]]
    .filter(([, field]) => known(pack[field]));
  $("sheetList").replaceChildren(...rows.map(([label, field]) => {
    const row = element("div");
    row.append(element("dt", "", label), element("dd", "", pack[field]));
    return row;
  }));
  $("originTitle").textContent = made ? "Built from numbers" : `Recorded by ${pack.recordedBy}`;
  $("originText").textContent = made ? "HeyClicks works this sound out from a model of the build. There’s no recording behind it." : known(pack.edits) ? pack.edits : "";
  // Recordings credit where they came from, one link per line of the source field.
  const links = (pack.source ?? "").split("\n").filter((line) => /^https:\/\//.test(line));
  $("originLinks").replaceChildren(...links.map((url) => {
    const link = element("a", "", new URL(url).pathname.split("/").slice(1, 3).join("/") || new URL(url).host);
    link.href = url;
    return link;
  }));
  $("licenseName").textContent = `${pack.license} license`;
  $("sheetNotice").textContent = pack.licenseNotice ?? "";
  $("license").hidden = !pack.licenseNotice;
  $("license").open = false;
}

$("details").onclick = async () => {
  const pack = state.selected;
  if (!pack) return;
  facts(pack);
  $("releaseTrace").hidden = pack.mode === "typing-demo";
  $("sheet").showModal();
  $("sheet").scrollTop = 0;
  const audio = await fetchPack(pack).catch(() => null);
  if (!audio || state.selected !== pack) return;
  trace("press", audio.clips[clipIndex(pack.mode, 0, false, 0)]);
  if (pack.mode !== "typing-demo") trace("release", audio.clips[clipIndex(pack.mode, 0, true, 0)]);
};

// Every key that plays while this is open draws the take that was heard.
bus.addEventListener("key", ({ detail }) => {
  if ($("sheet").open && detail.sound) trace(detail.release ? "release" : "press", detail.sound.clip);
});

let down = false;
const lift = () => {
  if (down) press(70, true);
  down = false;
};
$("sheetKey").onpointerdown = (event) => {
  if (event.button !== 0) return;
  $("sheetKey").setPointerCapture(event.pointerId);
  player.wake();
  down = true;
  press(70, false);
};
$("sheetKey").onpointerup = $("sheetKey").onpointercancel = lift;
$("sheet").addEventListener("close", lift);
// A click outside the window closes it.
$("sheet").addEventListener("click", (event) => { if (event.target === $("sheet")) $("sheet").close(); });
