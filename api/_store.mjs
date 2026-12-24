// The website's counters, for when it is hosted on Vercel. tools/web.py does the same on your own computer: keep the two in step.
import { readFileSync } from "node:fs";

const { zones } = JSON.parse(readFileSync(new URL("../web/map.json", import.meta.url), "utf8"));
const COUNTED = ["visits", "clicks", "download", "install", "github"]; // What web/count.js adds up.
const PLACE = process.env.VERCEL_ENV === "production" ? "" : "preview:"; // Previews must not touch the real totals.
const WORLD = `${PLACE}world`;
const SITE = `${PLACE}site`;
const whole = (value, most) => Number.isInteger(value) && value >= 1 && value <= most;

async function store(commands) {
  const answer = await fetch(`${process.env.KV_REST_API_URL}/multi-exec`, {
    method: "POST",
    headers: { Authorization: `Bearer ${process.env.KV_REST_API_TOKEN}` },
    body: JSON.stringify(commands),
    signal: AbortSignal.timeout(5000),
  });
  if (!answer.ok) throw new Error(`The store answered ${answer.status}`);
  return (await answer.json()).map(({ result }) => result);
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
  ]);
  return unpack((await store([...commands, ["HGETALL", WORLD]])).at(-1));
}

/** Add to the site's own totals, which only tools/stats.py shows. */
export async function count(counts) {
  const entries = Object.entries(counts);
  if (!entries.length || entries.some(([name, by]) => !COUNTED.includes(name) || !whole(by, 1000))) return null;
  await store(entries.map(([name, by]) => ["HINCRBY", SITE, name, by]));
  return {};
}

const reply = (body, status = 200) => Response.json(body, { status, headers: { "Cache-Control": "no-store" } });

export async function answer(work) {
  try {
    const body = await work();
    return body ? reply(body) : reply({}, 400);
  } catch (error) {
    console.error(error.message);
    return reply({}, 503);
  }
}

/** Read a short JSON object and pass it on, or refuse it. */
export async function take(request, work) {
  const text = await request.text();
  let message = null;
  if (text.length <= 500 && request.headers.get("content-type")?.startsWith("application/json")) {
    try { message = JSON.parse(text); } catch { /* refused below */ }
  }
  if (!message || typeof message !== "object" || Array.isArray(message)) return reply({}, 400);
  return answer(() => work(message));
}
