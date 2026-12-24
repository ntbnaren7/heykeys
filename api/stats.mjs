// The owner's numbers, behind a password that is only in Vercel's settings (STATS_PASSWORD).
import { createHmac, timingSafeEqual } from "node:crypto";
import { PLACE, answer, reply, stats, store, take } from "./_store.mjs";

const password = process.env.STATS_PASSWORD;
const STAY = 90 * 24 * 60 * 60; // Seconds until the browser has to ask again.
const TRIES = 10; // Wrong passwords per address in ten minutes.
// Everything is signed with the password itself, so changing it signs every browser out.
const sign = (text) => createHmac("sha256", password).update(text).digest("hex");
const same = (a, b) => timingSafeEqual(Buffer.from(sign(a)), Buffer.from(sign(b)));
const cookie = (value, age) => ({ "Set-Cookie": `stats=${value}; Path=/api/stats; Max-Age=${age}; HttpOnly; Secure; SameSite=Strict` });

function allowed(request) {
  if (!password) return false;
  const [until, mark] = (/(?:^|;\s*)stats=(\d+)\.([0-9a-f]+)/.exec(request.headers.get("cookie") ?? "") ?? []).slice(1);
  return !!mark && Number(until) > Date.now() / 1000 && same(mark, sign(`session ${until}`));
}

export const GET = (request) => allowed(request) ? answer(stats) : reply({}, 401);

export const POST = (request) => take(request, async ({ password: given }) => {
  if (!password || typeof given !== "string") return null;
  // The address itself isn't kept, only a mark made from it, and that is gone after ten minutes.
  const key = `${PLACE}tries:${sign(request.headers.get("x-real-ip") ?? "").slice(0, 24)}`;
  const [tries] = await store([["INCR", key], ["EXPIRE", key, 600, "NX"]]);
  // Without a count there is no guessing either.
  if (!(tries <= TRIES)) return reply({}, 429);
  if (!same(given.trim(), password)) return reply({}, 401);
  await store([["DEL", key]]);
  const until = Math.floor(Date.now() / 1000) + STAY;
  return reply({}, 200, cookie(`${until}.${sign(`session ${until}`)}`, STAY));
});

export const DELETE = () => reply({}, 200, cookie("", 0));
