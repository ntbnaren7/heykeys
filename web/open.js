// "Free. All of it." prints a receipt, and "Open source" is spelled in keys above what the selected switch is made of.
import { $, RIGHT, bus, element, fetchPack, player, press, state, title } from "./core.js";
import { drawBars } from "./details.js";
import { clipIndex } from "./engine.js";

/* The headline, spelled in keys that play */

const keys = [];
for (const word of ["OPEN", "SOURCE"]) {
  const row = element("span", "letters");
  for (const letter of word) keys.push([letter.charCodeAt(0), row.appendChild(element("span", "keycap plain", undefined))]);
  [...row.children].forEach((key, at) => key.append(element("span", "", word[at])));
  if (word === "OPEN") {
    const enter = element("span", "keycap wide");
    enter.append(element("span", "", "so make it yours"));
    keys.push([13, row.appendChild(enter)]);
  }
  $("spelled").append(row);
}
for (const [id, key] of keys) {
  key.dataset.key = id;
  key.onpointerdown = (event) => {
    if (event.button !== 0) return;
    key.setPointerCapture(event.pointerId);
    player.wake();
    press(id, false, true);
  };
  key.onpointerup = key.onpointercancel = () => press(id, true, true);
}
// They go down with the real keys too.
bus.addEventListener("key", ({ detail }) => {
  for (const [id, key] of keys) if (id === (detail.id & ~RIGHT)) key.classList.toggle("pressed", !detail.release);
  $("tones").classList.toggle("ringing", !detail.release);
});
bus.addEventListener("textend", () => {
  for (const [, key] of keys) key.classList.remove("pressed");
  $("tones").classList.remove("ringing");
});

/* What a switch is made of: each part rings around one pitch, as wide and as loud as its numbers say */

const PARTS = [["caseBank", "Case"], ["plateBank", "Plate"], ["capBank", "Keycap"], ["housingBank", "Housing"]];
const SHOWN = ["id", "action", "contact", ...PARTS.map(([name]) => name)];
const [LOW, HIGH] = [90, 9000];
const across = (hertz) => 400 * Math.log2(hertz / LOW) / Math.log2(HIGH / LOW);

function bell([centre, spread, , , level], loudest) {
  const middle = across(centre);
  const width = spread * 400 / Math.log2(HIGH / LOW);
  const points = [];
  for (let at = -2.6; at <= 2.6; at += 0.2) points.push(`${(middle + at * width).toFixed(1)},${(140 - 128 * level / loudest * Math.exp(-at * at)).toFixed(1)}`);
  return `<polygon points="${points.join(" ")}"/>`;
}

function describe(model) {
  $("source").textContent = `{\n${SHOWN.map((name) => `  "${name}": ${JSON.stringify(model[name]).replaceAll(",", ", ")}`).join(",\n")}\n}`;
  $("sourceName").textContent = model.name;
  const loudest = Math.max(...PARTS.map(([name]) => model[name][4]));
  $("tones").innerHTML = PARTS.map(([name]) => bell(model[name], loudest)).join("");
  $("pitches").replaceChildren(...PARTS.map(([name, label]) => {
    const item = element("li", "", label);
    item.append(element("b", "", `${Math.round(model[name][0]).toLocaleString("en")} Hz`));
    return item;
  }));
}

/* Both sections draw the selected switch's own sound */

bus.addEventListener("switch", async ({ detail: pack }) => {
  // A recording has no numbers behind it, so the first modelled switch stands in for it.
  const model = pack.model ?? state.packs.find((entry) => entry.model)?.model;
  if (model) describe(model);
  $("printedName").textContent = title(pack);
  const audio = await fetchPack(pack).catch(() => null);
  if (!audio || state.selected !== pack) return;
  const clip = audio.clips[clipIndex(pack.mode, 0, false, 0)];
  drawBars($("printed"), clip);
  drawBars($("recorded"), clip);
});
