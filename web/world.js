// The live count, on a map of the world made of keys. Every time zone that has typed is lit, and the visitor's own answers each
// press with a wave. The page reports how many keys were pressed and the browser's time zone, never which keys.
import { $, bus, element, tap, whenVisible, zoom } from "./core.js";

const canvas = $("map");
const box = canvas.parentElement;
const paint = canvas.getContext("2d");
const ground = document.createElement("canvas"); // The land as it is between two waves.
const number = new Intl.NumberFormat();
const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
const still = matchMedia("(prefers-reduced-motion:reduce)").matches;
const ROUND = 144; // Cells once around the world, of 2.5 degrees each.
let map = null;
let world = null;
let cells = [];
const spots = new Map();
let mine = null;
let pending = 0;
let sending = false;
let polling = 0;
let frame = 0;
let visible = false;
let waves = [];
let bright = ""; // The colour of what is lit.
// Where the map is: the size of a cell, the edges, and how far it is turned.
let view = { cell: 0, left: 0, top: 0, width: 0, height: 0, turn: 0, whole: true };

const keysOf = (count) => `${number.format(count)} ${count === 1 ? "key" : "keys"}`;
const peopleOf = (count) => `${number.format(count)} ${count === 1 ? "person" : "people"}`;
const turned = (column) => ((column - view.turn) % ROUND + ROUND) % ROUND;
const at = ({ column, row }) => [view.left + (turned(column) + 0.5) * view.cell, view.top + (row + 0.5) * view.cell];
const apart = (a, b) => {
  const across = Math.abs(a.column - b.column) % ROUND;
  return Math.hypot(Math.min(across, ROUND - across), a.row - b.row);
};

/* The places */

// Some time zones have two names, so a place is known by where it is.
function spotOf(name) {
  const place = map.zones[name];
  if (!place) return null;
  const [lat, lon, country] = place;
  const id = `${lat} ${lon}`;
  if (!spots.has(id)) {
    const spot = { country, city: name.split("/").at(-1).replaceAll("_", " "), column: ((lon - map.left + 360) % 360) / map.step, row: (map.top - lat) / map.step, keys: 0, people: 0 };
    const near = cells.map((cell) => [apart(cell, spot), cell]).filter(([far]) => far < 3.2).sort((a, b) => a[0] - b[0]);
    // An island too small for the land still gets a key.
    spot.land = near[0]?.[0] < 1.5 ? near.map(([, cell]) => cell) : [spot];
    spot.node = element("button", "spot");
    spot.node.type = "button";
    spot.tag = element("span", "tag");
    spot.name = element("b");
    spot.told = element("small");
    spot.tag.append(spot.name, spot.told);
    spot.node.append(spot.tag);
    $("spots").append(spot.node);
    spots.set(id, spot);
  }
  return spots.get(id);
}

function claim() {
  mine = spotOf(zone);
  if (!mine) return;
  mine.node.addEventListener("click", () => tap());
}

const totalOf = (spot) => spot.keys + (spot === mine ? pending : 0);
const litOf = (spot) => totalOf(spot) ? spot.land.slice(0, 1 + Math.round(2.4 * Math.log10(totalOf(spot)))) : [];

function name() {
  const seen = {};
  for (const spot of spots.values()) seen[spot.country] = (seen[spot.country] ?? 0) + 1;
  for (const spot of spots.values()) {
    const keys = totalOf(spot);
    spot.name.textContent = `${spot.country}${seen[spot.country] > 1 ? `, ${spot.city} time` : ""}${spot === mine ? " (you)" : ""}`;
    spot.told.textContent = !keys ? "No keys yet" : spot.people ? `${peopleOf(spot.people)} - ${keysOf(keys)}` : keysOf(keys);
  }
}

// Put every place where it is. What it says stands above its lit keys, or under them, and shows when it is pointed at.
function settle() {
  const big = zoom();
  for (const spot of spots.values()) {
    const [x, y] = at(spot);
    spot.node.hidden = x < 0 || x > view.width || (spot !== mine && !spot.keys);
    if (spot.node.hidden) continue;
    const lit = [spot, ...litOf(spot)].map(at);
    const [left, right] = [Math.min(...lit.map(([x]) => x)), Math.max(...lit.map(([x]) => x))];
    const [top, bottom] = [Math.min(...lit.map(([, y]) => y)), Math.max(...lit.map(([, y]) => y))];
    // Small places are still easy to point at.
    const more = Math.max(view.cell * 0.75, 10 * big);
    spot.node.style.cssText = `left:${left - more}px;top:${top - more}px;width:${right - left + 2 * more}px;height:${bottom - top + 2 * more}px`;
    const { offsetWidth: width, offsetHeight: height } = spot.tag;
    spot.tag.style.left = `${Math.max(8 * big, Math.min(view.width - width - 8 * big, (left + right - width) / 2)) - left + more}px`;
    spot.tag.classList.toggle("under", top - more < height);
  }
}

/* Drawing */

function layout() {
  const width = box.clientWidth;
  const height = box.clientHeight;
  if (!map || !width || !height) return;
  const rows = map.land.length;
  // The whole world, where it nearly fills the space. Otherwise it is as tall as the space, and can be dragged around.
  const whole = width / ROUND * rows > height * 0.7;
  const cell = whole ? Math.min(width / (ROUND + 1), height / rows) : Math.min(height / rows, width / 46);
  const middle = whole ? 0 : view.whole ? (mine?.column ?? 70) - width / cell / 2 : view.turn;
  view = { cell, width, height, whole, turn: middle, left: whole ? (width - cell * ROUND) / 2 : 0, top: (height - cell * rows) / 2 };
  box.classList.toggle("wide", !whole);
  for (const sheet of [canvas, ground]) {
    sheet.width = Math.round(width * Math.min(devicePixelRatio, 2));
    sheet.height = Math.round(height * Math.min(devicePixelRatio, 2));
  }
  redraw();
}

// How high the sun is over a place: 1 straight above, 0 on the horizon.
function sun() {
  const now = new Date();
  const day = (now - Date.UTC(now.getUTCFullYear(), 0, 0)) / 864e5;
  const tilt = -23.44 * Math.PI / 180 * Math.cos(2 * Math.PI * (day + 10) / 365.25);
  const noon = (12 - now.getUTCHours() - now.getUTCMinutes() / 60) * 15;
  return (lat, lon) => Math.sin(lat * Math.PI / 180) * Math.sin(tilt) + Math.cos(lat * Math.PI / 180) * Math.cos(tilt) * Math.cos((lon - noon) * Math.PI / 180);
}

function key(brush, spot, grow = 1) {
  const [x, y] = at(spot);
  if (x < -view.cell || x > view.width + view.cell) return;
  const size = view.cell * 0.78 * grow;
  brush.beginPath();
  brush.roundRect(x - size / 2, y - size / 2, size, size, size * 0.28);
  brush.fill();
}

function redraw() {
  if (!view.cell) return;
  const { color, borderTopColor } = getComputedStyle(canvas);
  bright = borderTopColor;
  const brush = ground.getContext("2d");
  const scale = canvas.width / view.width;
  brush.setTransform(scale, 0, 0, scale, 0, 0);
  brush.clearRect(0, 0, view.width, view.height);
  brush.fillStyle = color;
  const height = sun();
  for (const cell of cells) {
    const light = Math.max(0, Math.min(1, height(cell.lat, cell.lon) * 4 + 0.5));
    brush.globalAlpha = 0.15 + 0.4 * light;
    key(brush, cell);
  }
  brush.globalAlpha = 1;
  brush.fillStyle = borderTopColor;
  for (const spot of spots.values()) for (const cell of litOf(spot)) key(brush, cell, 1.1);
  settle();
  step();
}

function step() {
  cancelAnimationFrame(frame);
  if (!view.cell) return;
  const scale = canvas.width / view.width;
  const now = performance.now();
  waves = waves.filter(({ start }) => now - start < 1300);
  paint.setTransform(1, 0, 0, 1, 0, 0);
  paint.clearRect(0, 0, canvas.width, canvas.height);
  paint.drawImage(ground, 0, 0);
  if (!waves.length) return;
  paint.setTransform(scale, 0, 0, scale, 0, 0);
  paint.fillStyle = bright;
  for (const cell of cells) {
    let lift = 0;
    for (const { spot, start } of waves) {
      const age = (now - start) / 1300;
      lift = Math.max(lift, (1 - Math.abs(apart(cell, spot) - age * 34) / 2.2) * (1 - age));
    }
    if (lift <= 0.03) continue;
    paint.globalAlpha = Math.min(1, lift * 1.3);
    key(paint, cell, 1 + lift * 0.35);
  }
  paint.globalAlpha = 1;
  if (visible) frame = requestAnimationFrame(step);
}

function wave(spot) {
  if (still || !visible) return;
  waves.push({ spot, start: performance.now() });
  if (waves.length > 10) waves.shift();
  step();
}

/* Turning it, where all of it doesn't fit */

let held = null;
canvas.addEventListener("pointerdown", (event) => {
  if (view.whole) return;
  held = { x: event.clientX, turn: view.turn };
  canvas.setPointerCapture(event.pointerId);
});
canvas.addEventListener("pointermove", (event) => {
  if (!held) return;
  view.turn = held.turn - (event.clientX - held.x) / view.cell;
  redraw();
});
for (const end of ["pointerup", "pointercancel"]) canvas.addEventListener(end, () => { held = null; });

/* The count */

function counted() {
  try { return localStorage.getItem("heykeys-counted") === "yes"; } catch { return true; }
}

function headline() {
  const some = world.keys + pending > 0;
  $("counts").hidden = !some;
  $("everyone").hidden = some;
  const people = peopleOf(world.people);
  const keys = keysOf(world.keys + pending);
  $("people").textContent = people;
  $("keys").textContent = keys;
  $("counts").style.setProperty("--long", people.length + keys.length + 3);
}

function show(data) {
  const before = world;
  world = data;
  $("offline").hidden = true;
  if (map) {
    const old = new Map([...spots.values()].map((spot) => [spot, spot.keys]));
    for (const spot of spots.values()) spot.keys = spot.people = 0;
    for (const [name, entry] of Object.entries(data.zones)) {
      const spot = spotOf(name);
      if (!spot) continue;
      spot.keys += entry.keys;
      spot.people += entry.people;
    }
    // Somebody else typed since the last look.
    if (before) for (const spot of spots.values()) if (spot !== mine && spot.keys > (old.get(spot) ?? 0)) wave(spot);
  }
  tell();
}

function tell() {
  if (world) headline();
  if (!map) return;
  name();
  redraw();
}

function offline() {
  if (world) return;
  $("offline").hidden = false;
}

async function send() {
  // One at a time: until the first answer, every report would count this browser as somebody new.
  if (!pending || sending) return;
  sending = true;
  const keys = Math.min(pending, 400);
  const first = !counted();
  pending -= keys;
  try {
    const response = await fetch("api/world", {
      method: "POST", keepalive: true, headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ keys, zone, new: first }),
    });
    if (!response.ok) throw new Error();
    if (first) localStorage.setItem("heykeys-counted", "yes");
    show(await response.json());
  } catch {
    pending = Math.min(pending + keys, 4000);
    offline();
  } finally {
    sending = false;
  }
}

async function chart() {
  if (map) return;
  const drawn = await (await fetch("map.json")).json();
  if (map) return;
  map = drawn;
  map.land.forEach((line, row) => [...line].forEach((cell, column) => {
    // Every other row is half a key further, like on a keyboard.
    if (cell === "#") cells.push({ column: column + (row % 2) / 2, row, lat: map.top - row * map.step, lon: map.left + (column + (row % 2) / 2) * map.step });
  }));
  claim();
  name();
  layout();
  new ResizeObserver(layout).observe(box);
}

async function load() {
  try {
    await chart();
    const response = await fetch("api/world", { cache: "no-store" });
    if (!response.ok) throw new Error();
    const data = await response.json();
    // This can be a few seconds older than the answer to the last report. The counts only ever grow.
    if (!world || data.keys >= world.keys) show(data);
  } catch {
    offline();
  }
}

bus.addEventListener("key", ({ detail }) => {
  if (detail.release || detail.scripted) return;
  pending++;
  if (visible) {
    tell();
    if (mine) wave(mine);
  }
  if (!counted() && pending === 1) send();
});
bus.addEventListener("switch", () => { if (visible) redraw(); });
document.addEventListener("visibilitychange", () => { if (document.hidden) send(); });
setInterval(send, 8000);
whenVisible($("world"), (now) => {
  visible = now;
  clearInterval(polling);
  if (now) {
    // One wave shows the visitor where they are.
    load().then(() => { if (mine) wave(mine); });
    polling = setInterval(load, 10000);
  }
}, 0);
