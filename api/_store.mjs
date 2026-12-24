// The website's counters, for when it is hosted on Vercel. tools/web.py does the same on your own computer: keep the two in step.
import { readFileSync } from "node:fs";

const { zones } = JSON.parse(readFileSync(new URL("../web/map.json", import.meta.url), "utf8"));
const COUNTED = ["visits", "clicks", "download", "install", "github"]; // What web/count.js adds up.
export const PLACE = process.env.VERCEL_ENV === "production" ? "" : "preview:"; // Previews must not touch the real totals.
const WORLD = `${PLACE}world`;
const SITE = `${PLACE}site`;
const DAYS = `${PLACE}days`; // "2026-12-24:visits" and so on, in UTC. The download counts in it are running totals.
const GITHUB = `${PLACE}github`;
const today = () => new Date().toISOString().slice(0, 10);
const whole = (value, most) => Number.isInteger(value) && value >= 1 && value <= most;

export async function store(commands) {
  const answer = await fetch(`${process.env.KV_REST_API_URL}/multi-exec`, {
    method: "POST",
    headers: { Authorization: `Bearer ${process.env.KV_REST_API_TOKEN}` },
    body: JSON.stringify(commands),
    signal: AbortSignal.timeout(5000),
  });
  if (!answer.ok) throw new Error(`The store answered ${answer.status}`);
  return (await answer.json()).map(({ result }) => result);
}

function unpackFlat(flat) {
  const totals = {};
  for (let at = 0; at < flat.length; at += 2) totals[flat[at]] = Number(flat[at + 1]);
  return totals;
}

// The hash holds "people", "keys", "people:Asia/Kolkata", "keys:Asia/Kolkata", and so on.
function unpack(flat) {
  const world = { people: 0, keys: 0, zones: {} };
  for (let at = 0; at < flat.length; at += 2) {
    const [name, zone] = flat[at].split(":");
    const count = Number(flat[at + 1]);
    if (zone) (world.zones[zone] ??= { people: 0, keys: 0 })[name] = count;
    else world[name] = count;
  }
  return world;
}

export const read = async () => unpack((await store([["HGETALL", WORLD]]))[0]);

/** Add a visitor's key presses, or return null if the message is not valid. */
export async function add({ keys, zone, new: first }) {
  if (!whole(keys, 400)) return null;
  const counts = [["keys", keys], ...(first === true ? [["people", 1]] : [])];
  const known = typeof zone === "string" && Object.hasOwn(zones, zone);
  const commands = counts.flatMap(([name, by]) => [
    ["HINCRBY", WORLD, name, by],
    ...(known ? [["HINCRBY", WORLD, `${name}:${zone}`, by]] : []),
    ["HINCRBY", DAYS, `${today()}:${name}`, by],
  ]);
  return unpack((await store([...commands, ["HGETALL", WORLD]])).at(-1));
}

/** Add to the site's own totals, which only the owner sees, at /stats and with tools/stats.py. */
export async function count(counts) {
  const entries = Object.entries(counts);
  if (!entries.length || entries.some(([name, by]) => !COUNTED.includes(name) || !whole(by, 1000))) return null;
  await store(entries.flatMap(([name, by]) => [["HINCRBY", SITE, name, by], ["HINCRBY", DAYS, `${today()}:${name}`, by]]));
  return {};
}

/** Ask GitHub for the download counts and keep them, so that there is a history and an answer when GitHub is busy. */
export async function snapshot() {
  const answer = await fetch("https://api.github.com/repos/ntbnaren7/heykeys/releases?per_page=100", {
    headers: { "User-Agent": "heykeys-stats", Accept: "application/vnd.github+json" },
    signal: AbortSignal.timeout(8000),
  });
  if (!answer.ok) throw new Error(`GitHub answered ${answer.status}`);
  const releases = (await answer.json()).filter(({ draft }) => !draft).map(({ tag_name: version, published_at: date, assets }) => {
    const of = (file) => assets.find(({ name }) => name === file)?.download_count ?? 0;
    // Only the install line and `heykeys update` fetch heykeys.ps1 or heykeys.sh, once each, so their count is the command's share.
    return { version, date, app: of("HeyKeys.exe") + of("HeyKeys-macOS.zip"), command: of("heykeys.ps1") + of("heykeys.sh"), looks: of("heykeys.json") };
  });
  const github = { at: new Date().toISOString(), releases };
  const sum = (name) => releases.reduce((total, release) => total + release[name], 0);
  await store([
    ["SET", GITHUB, JSON.stringify(github)],
    ["HSET", DAYS, `${today()}:app`, sum("app"), `${today()}:command`, sum("command")],
  ]);
  return github;
}

/** Everything the stats page shows. */
export async function stats() {
  await snapshot().catch((error) => console.error(error.message));
  const [world, site, days, github] = await store([["HGETALL", WORLD], ["HGETALL", SITE], ["HGETALL", DAYS], ["GET", GITHUB]]);
  const list = {};
  for (let at = 0; at < days.length; at += 2) {
    const [date, name] = days[at].split(":");
    (list[date] ??= {})[name] = Number(days[at + 1]);
  }
  return { today: today(), world: unpack(world), site: { ...Object.fromEntries(COUNTED.map((name) => [name, 0])), ...unpackFlat(site) }, days: list, github: JSON.parse(github) };
}

export const reply = (body, status = 200, headers = {}) => Response.json(body, { status, headers: { "Cache-Control": "no-store", ...headers } });

export async function answer(work) {
  try {
    const body = await work();
    if (body instanceof Response) return body;
    return body ? reply(body) : reply({}, 400);
  } catch (error) {
    console.error(error.message);
    return reply({}, 503);
  }
}

// How often each address asked in this minute. It is only in this server's memory, and empty again a minute later.
const asked = new Map();
let minute = 0;

/** Whether an address asks far more often than a room full of people would. That keeps one script from filling the counters. */
export function busy(request) {
  const now = Math.floor(Date.now() / 60_000);
  if (now !== minute) asked.clear();
  minute = now;
  const address = request.headers.get("x-real-ip") ?? "";
  asked.set(address, (asked.get(address) ?? 0) + 1);
  return asked.get(address) > 240;
}

/** Read a short JSON object and pass it on, or refuse it. */
export async function take(request, work) {
  if (busy(request)) return reply({}, 429);
  const text = await request.text();
  let message = null;
  if (text.length <= 500 && request.headers.get("content-type")?.startsWith("application/json")) {
    try { message = JSON.parse(text); } catch { /* refused below */ }
  }
  if (!message || typeof message !== "object" || Array.isArray(message)) return reply({}, 400);
  return answer(() => work(message));
}
