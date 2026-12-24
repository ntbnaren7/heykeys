// Vercel calls this every hour (see vercel.json) to keep a history of the download counts, which GitHub doesn't.
import { answer, reply, snapshot } from "./_store.mjs";

export function GET(request) {
  const secret = process.env.CRON_SECRET;
  if (!secret || request.headers.get("authorization") !== `Bearer ${secret}`) return reply({}, 401);
  return answer(async () => (await snapshot(), { ok: true }));
}
