// The live count. The page reports how many keys were pressed and the browser's time zone, never which keys.
import { $, bus, element, whenVisible, zoom } from "./core.js";

const canvas = $("map");
const number = new Intl.NumberFormat();
const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
let map = null;
let world = null;
let pending = 0;
let pulse = 0;
let polling = 0;
let frame = 0;
let visible = false;

function counted() {
  try { return localStorage.getItem("heykeys-counted") === "yes"; } catch { return true; }
}

function show(data) {
  world = data;
  $("people").textContent = number.format(data.people);
  $("peopleLabel").textContent = data.people === 1 ? "person has clicked here" : "people have clicked here";
  $("keys").textContent = number.format(data.keys + pending);
  $("offline").hidden = true;
  $("counts").hidden = false;
  const countries = {};
  for (const [name, entry] of Object.entries(data.zones)) {
    const country = map?.zones[name]?.[2];
    if (country) countries[country] = (countries[country] ?? 0) + entry.keys;
  }
  $("places").replaceChildren(...Object.entries(countries).sort((a, b) => b[1] - a[1]).slice(0, 5).map(([country, keys]) => {
    const item = element("li", "", country);
    item.append(element("span", "", `${number.format(keys)} keys`));
    return item;
  }));
  draw();
}

function offline() {
  if (world) return;
  $("counts").hidden = true;
  $("offline").hidden = false;
}

async function send() {
  if (!pending) return;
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
  }
}

async function load() {
  try {
    map ??= await (await fetch("map.json")).json();
    draw();
    const response = await fetch("api/world", { cache: "no-store" });
    if (!response.ok) throw new Error();
    show(await response.json());
  } catch {
    offline();
  }
}

function draw() {
  // The canvas reaches past the map on every side, so dots and pulses near the edge are drawn whole.
  const box = { width: canvas.clientWidth, height: canvas.clientHeight };
  if (!map || !box.width) return;
  const scale = Math.min(devicePixelRatio, 2);
  if (canvas.width !== Math.round(box.width * scale)) {
    canvas.width = Math.round(box.width * scale);
    canvas.height = Math.round(box.height * scale);
  }
  const paint = canvas.getContext("2d");
  paint.setTransform(scale, 0, 0, scale, 0, 0);
  paint.clearRect(0, 0, box.width, box.height);
  const big = zoom();
  const edge = 44 * big; // Matches .map in style.css.
  const inside = box.width - 2 * edge;
  const unit = inside / 363;
  const at = (lat, lon) => [edge + ((lon - map.left + 360) % 360 + 1) * unit, edge + (map.top - lat + 1) * unit];
  const dot = (x, y, radius) => { paint.beginPath(); paint.arc(x, y, radius, 0, 7); paint.fill(); };
  paint.fillStyle = paint.strokeStyle = getComputedStyle(canvas).color;
  paint.globalAlpha = 0.24;
  map.land.forEach((row, r) => [...row].forEach((cell, c) => {
    if (cell === "#") dot(...at(map.top - r * map.step, map.left + c * map.step + (r % 2 ? map.step / 2 : 0)), Math.max(0.8, unit * 0.85));
  }));
  paint.globalAlpha = 1;
  for (const [name, entry] of Object.entries(world?.zones ?? {})) {
    const place = map.zones[name];
    if (place) dot(...at(place[0], place[1]), big * Math.min(14, 3 + Math.log10(1 + entry.keys) * 1.6) * Math.max(0.6, inside / big / 1100));
  }
  const age = (performance.now() - pulse) / 900;
  const here = map.zones[zone];
  if (here && pulse && age < 1) {
    paint.globalAlpha = 1 - age;
    paint.lineWidth = 2.5 * big;
    paint.beginPath();
    paint.arc(...at(here[0], here[1]), (6 + age * 34) * big, 0, 7);
    paint.stroke();
    if (visible) frame = requestAnimationFrame(draw);
  }
  paint.globalAlpha = 1;
}

bus.addEventListener("key", ({ detail }) => {
  if (detail.release || detail.scripted) return;
  pending++;
  if (world) $("keys").textContent = number.format(world.keys + pending);
  if (visible) {
    pulse = performance.now();
    cancelAnimationFrame(frame);
    draw();
  }
  if (!counted() && pending === 1) send();
});
bus.addEventListener("switch", () => requestAnimationFrame(draw));
addEventListener("resize", draw);
document.addEventListener("visibilitychange", () => { if (document.hidden) send(); });
setInterval(send, 8000);
whenVisible($("world"), (now) => {
  visible = now;
  clearInterval(polling);
  if (now) {
    load();
    polling = setInterval(load, 10000);
  }
}, 0.15);
