// The exploded drawing of the selected switch's build: keycap, switch, plate, and case, coloured by material. Every .layers shows it.
import { bus, element, known, state } from "./core.js";

// The first word found in a material's name decides its colour.
const MATERIALS = { hardwood: "#a9713f", fr4: "#46a877", steel: "#a9b2bd", aluminium: "#d5dae1", copper: "#d9814f", polycarbonate: "#e3f3fa",
  polypropylene: "#f3efe5", brass: "#e6bb50", plastic: "#45434f", ceramic: "#ffffff", metal: "#b9c0c9" };
const colour = (name) => MATERIALS[Object.keys(MATERIALS).find((word) => name?.toLowerCase().includes(word))];

// A box seen from above one corner, 120 units wide. `foot` and `top` are half widths, so a smaller top slopes the sides.
function box(y, height, foot, top, kind = "") {
  const at = (half, level) => [[60 - half, level], [60, level + half / 2], [60 + half, level], [60, level - half / 2]];
  const [low, high] = [at(foot, y), at(top, y - height)];
  const face = (side, points) => `<polygon class="${side} ${kind}" points="${points.join(" ")}"/>`;
  return face("left", [low[0], low[1], high[1], high[0]]) + face("right", [low[1], low[2], high[2], high[1]]) + face("over", high);
}
const hole = (y, half) => `<polygon class="hole" points="${60 - half},${y} 60,${y + half / 2} ${60 + half},${y} 60,${y - half / 2}"/>`;

const SHAPES = {
  cap: `<g class="moves-down">${box(44, 21, 32, 22)}<polygon class="dish" points="43,24 60,32.5 77,24 60,15.500"/></g>`.replace(".500", ".5"),
  switch: `<g class="moves-down">${box(24, 9, 9, 9, "stem")}</g>${box(48, 10, 24, 24)}${box(38, 13, 23, 15, "lid")}<g class="moves-down">${box(26, 9, 8, 8, "stem")}</g>`,
  plate: box(37, 4, 50, 50) + hole(33, 17),
  case: box(40, 14, 52, 52) + `<polygon class="hole" points="16,26 60,48 104,26 60,4"/>` + `<polygon class="floor" points="24,27 60,45 96,27 60,9"/>`,
};

function layer(shape, label, value, note, material) {
  const item = element("li", `of-${shape}`);
  if (material) item.style.setProperty("--m", material);
  const art = element("span", "art");
  art.innerHTML = `<svg viewBox="0 0 120 64" aria-hidden="true">${SHAPES[shape]}</svg>`;
  const text = element("p");
  text.append(element("small", "", label), element("b", "", value));
  if (note) text.append(element("small", "", note));
  item.append(art, text);
  return item;
}

export function drawLayers(host, pack) {
  const layers = [];
  if (known(pack.keycaps)) layers.push(layer("cap", "Keycaps", pack.keycaps, "", colour(pack.keycaps)));
  layers.push(layer("switch", "Switch", known(pack.switchFeel) ? pack.switchFeel : pack.switchModel, known(pack.mods) ? pack.mods : ""));
  if (known(pack.plate)) layers.push(layer("plate", "Plate", pack.plate, "", colour(pack.plate)));
  if (known(pack.caseMaterial)) layers.push(layer("case", "Case", pack.caseMaterial, "", colour(pack.caseMaterial)));
  host.replaceChildren(...layers);
}
const hosts = () => document.querySelectorAll(".layers");
bus.addEventListener("switch", ({ detail }) => hosts().forEach((host) => drawLayers(host, detail)));
bus.addEventListener("key", ({ detail }) => { if (!state.audition) hosts().forEach((host) => host.classList.toggle("down", !detail.release)); });
bus.addEventListener("textend", () => hosts().forEach((host) => host.classList.remove("down")));
