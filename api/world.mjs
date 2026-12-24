import { add, answer, read, take } from "./_store.mjs";

export const GET = () => answer(read);
export const POST = (request) => take(request, add);
