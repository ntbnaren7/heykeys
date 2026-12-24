// Adds up visits and clicks, and sends only the totals: nothing about who clicked, and nothing that is typed.
const RELEASE = "/releases/latest/download/";
let waiting = {};
const add = (name) => { waiting[name] = (waiting[name] ?? 0) + 1; };

async function send() {
  if (!Object.keys(waiting).length) return;
  const body = JSON.stringify(waiting);
  waiting = {};
  // Without the counter, such as on a static copy, the page works the same.
  try { await fetch("api/count", { method: "POST", keepalive: true, headers: { "Content-Type": "application/json" }, body }); } catch { /* not counted */ }
}

document.addEventListener("click", (event) => {
  // The page's own demo clicks don't count.
  const target = event.isTrusted && event.target.closest?.("a,button");
  if (!target) return;
  add("clicks");
  const link = target.href ?? "";
  if (link.includes(RELEASE)) add("download");
  else if (link.startsWith("https://github.com/")) add("github");
  else if (target.matches(".copy") && target.parentElement.textContent.match(/install\.(ps1|sh)/)) add("install");
}, true);
document.addEventListener("visibilitychange", () => { if (document.hidden) send(); });
setInterval(send, 8000);
add("visits");
