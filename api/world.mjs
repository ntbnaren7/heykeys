import { add, answer, busy, read, reply, take } from "./_store.mjs";

// Vercel keeps an answer for a few seconds, so that many visitors looking at once are one question to the store.
const KEPT = { "Cache-Control": "public, max-age=0, s-maxage=5" };

export const GET = (request) => busy(request) ? reply({}, 429) : answer(async () => reply(await read(), 200, KEPT));
export const POST = (request) => take(request, add);
