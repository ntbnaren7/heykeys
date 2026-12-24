import { count, take } from "./_store.mjs";

export const POST = (request) => take(request, count);
