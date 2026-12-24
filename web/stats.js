// The owner's numbers. Everything here comes from /api/stats, which answers only after the password.
const $ = (id) => document.getElementById(id);
const number = new Intl.NumberFormat("en");
const short = new Intl.NumberFormat("en", { notation: "compact" });
const day = new Intl.DateTimeFormat("en", { day: "numeric", month: "short", timeZone: "UTC" });
const METRICS = {
  downloads: ["Downloads", "Downloads each day"],
  visits: ["Visits", "Visits each day"],
  clicks: ["Clicks", "Clicks each day"],
  keys: ["Keys", "Keys pressed each day"],
};
const SPANS = { 7: "7 days", 30: "30 days", 90: "90 days" };
let metric = "downloads";
let span = 30;
let data = null;
let zones = {};

function element(tag, text, ...children) {
  const made = document.createElement(tag);
  made.append(...(text === "" ? [] : [text]), ...children);
  return made;
}
const add = (list, name) => list.reduce((total, item) => total + item[name], 0);

/* Days */

// GitHub only gives a running total, so a day's downloads are what was added since the last day on record.
function perDay() {
  const known = Object.keys(data.days).filter((date) => data.days[date].app !== undefined).sort();
  const added = {};
  known.forEach((date, at) => { if (at) added[date] = Math.max(0, data.days[date].app - data.days[known[at - 1]].app); });
  return Array.from({ length: span }, (_, at) => {
    const date = new Date(Date.parse(data.today) - (span - 1 - at) * 864e5).toISOString().slice(0, 10);
    const { visits = 0, clicks = 0, keys = 0 } = data.days[date] ?? {};
    return { date, downloads: added[date] ?? 0, visits, clicks, keys };
  });
}

// The top of the axis: a round number that splits evenly in two.
function ceiling(most) {
  const unit = 10 ** Math.floor(Math.log10(Math.max(most, 2)));
  return [2, 3, 4, 5, 6, 8, 10].map((step) => step * unit).find((top) => top >= most && Number.isInteger(top / 2));
}

function drawDays() {
  const days = perDay();
  const top = ceiling(Math.max(...days.map((entry) => entry[metric])));
  $("title").textContent = METRICS[metric][1];
  $("lines").replaceChildren(...[0, 0.5, 1].flatMap((part) => {
    const line = element("i", "");
    const label = element("span", short.format(top * part));
    line.style.bottom = label.style.bottom = `${part * 100}%`;
    return [line, label];
  }));
  $("columns").replaceChildren(...days.map((entry) => {
    const bar = element("i", "");
    bar.style.height = `${entry[metric] / top * 100}%`;
    const column = element("div", "", bar);
    column.onpointerenter = () => point(column, entry);
    return column;
  }));
  $("dates").replaceChildren(...[0, Math.floor(span / 2), span - 1].map((at) => element("span", day.format(new Date(days[at].date)))));
  $("note").textContent = metric === "downloads"
    ? "Days are in UTC. GitHub keeps no history, so this starts the day after the stats page went online."
    : "Days are in UTC.";
  const head = element("thead", "", element("tr", "", ...["Day", ...Object.values(METRICS).map(([name]) => name)].map((name) => element("th", name))));
  $("table").replaceChildren(head, element("tbody", "", ...days.toReversed().map((entry) =>
    element("tr", "", element("td", day.format(new Date(entry.date))), ...Object.keys(METRICS).map((name) => element("td", number.format(entry[name])))))));
}

function point(column, entry) {
  document.querySelector("#columns .on")?.classList.remove("on");
  $("tip").hidden = !column;
  if (!column) return;
  column.classList.add("on");
  $("tip").replaceChildren(element("b", number.format(entry[metric])), day.format(new Date(entry.date)));
  const half = $("tip").offsetWidth / 2;
  const middle = column.offsetLeft + column.offsetWidth / 2;
  $("tip").style.left = `${Math.min(Math.max(middle, half), $("plot").offsetWidth - half)}px`;
}
$("plot").onpointerleave = () => point(null);

function choices(host, names, chosen, choose) {
  host.replaceChildren(...Object.entries(names).map(([value, name]) => {
    const button = element("button", name);
    button.setAttribute("aria-pressed", value === String(chosen()));
    button.onclick = () => {
      choose(value);
      for (const other of host.children) other.setAttribute("aria-pressed", other === button);
      point(null);
      drawDays();
    };
    return button;
  }));
}

/* Totals */

function bars(host, rows, empty) {
  const most = Math.max(...rows.map(([, count]) => count), 1);
  if (!rows.length) return host.replaceChildren(Object.assign(element("li", empty), { className: "none" }));
  host.replaceChildren(...rows.map(([name, count]) => {
    const bar = element("i", "");
    bar.style.setProperty("--part", `${count / most * 100}%`);
    return element("li", "", element("span", name), element("b", number.format(count)), bar);
  }));
}

function draw() {
  const { site, world, github } = data;
  const releases = github?.releases ?? [];
  const app = add(releases, "app");
  const command = Math.min(add(releases, "command"), app);
  const website = Math.min(site.download, app - command);
  $("tiles").replaceChildren(...[
    ["App downloads", app, releases[0] ? `${number.format(releases[0].app)} of ${releases[0].version}, the newest` : "GitHub hasn’t answered yet"],
    ["Website visits", site.visits, `${number.format(data.days[data.today]?.visits ?? 0)} today`],
    ["People typing", world.people, "each browser counted once"],
    ["Keys pressed", world.keys, `${number.format(data.days[data.today]?.keys ?? 0)} today`],
  ].map(([name, count, more]) => {
    const value = element("dd", count >= 1e6 ? short.format(count) : number.format(count));
    return element("div", "", element("dt", name), value, Object.assign(element("dd", more), { className: "small" }));
  }));
  bars($("sources"), [["Install command", command], ["Website", website], ["Straight from GitHub", app - command - website]]);
  bars($("clicks"), [["All links and buttons", site.clicks], ["Download for Windows", site.download], ["Copied the install line", site.install], ["Opened GitHub", site.github]]);
  $("versions").replaceChildren(
    element("thead", "", element("tr", "", ...["Version", "Released", "By command", "All"].map((name) => element("th", name)))),
    element("tbody", "", ...releases.map((release) => element("tr", "", ...[release.version, day.format(new Date(release.date)), number.format(release.command), number.format(release.app)].map((text) => element("td", text))))));
  const countries = {};
  for (const [zone, { keys }] of Object.entries(world.zones)) {
    const country = zones[zone]?.[2] ?? "Elsewhere";
    countries[country] = (countries[country] ?? 0) + keys;
  }
  bars($("places"), Object.entries(countries).sort((a, b) => b[1] - a[1]).slice(0, 10), "Nobody has pressed a key yet.");
  const at = github && new Date(github.at);
  $("fresh").textContent = at ? `Downloads as of ${at.toLocaleString("en", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" })}` : "";
  drawDays();
}

/* The door */

function door(open) {
  $("door").hidden = open;
  $("stats").hidden = !open;
  if (!open) $("password").focus();
}

async function load() {
  const answer = await fetch("/api/stats", { cache: "no-store" });
  if (answer.status === 401) return door(false);
  if (!answer.ok) throw new Error();
  data = await answer.json();
  door(true);
  draw();
}
const trouble = () => {
  if (!data) door(false);
  $(data ? "fresh" : "wrong").textContent = "Couldn’t reach the numbers. Try again in a moment.";
};

$("door").onsubmit = async (event) => {
  event.preventDefault();
  $("wrong").textContent = "";
  try {
    const answer = await fetch("/api/stats", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ password: $("password").value }) });
    if (answer.ok) {
      $("password").value = "";
      return await load();
    }
    $("wrong").textContent = answer.status === 429 ? "Too many tries. Wait ten minutes." : answer.status === 401 ? "That’s not it." : "Couldn’t reach the numbers. Try again in a moment.";
    $("password").select();
  } catch { trouble(); }
};
$("refresh").onclick = () => { $("fresh").textContent = "Refreshing…"; load().catch(trouble); };
$("leave").onclick = async () => {
  await fetch("/api/stats", { method: "DELETE" }).catch(() => {});
  location.reload();
};
for (const type of ["pointerup", "pointercancel"]) addEventListener(type, () => document.querySelector(".pressed")?.classList.remove("pressed"));
addEventListener("pointerdown", (event) => event.target.closest?.(".keycap")?.classList.add("pressed"));

choices($("metrics"), Object.fromEntries(Object.entries(METRICS).map(([key, [name]]) => [key, name])), () => metric, (value) => { metric = value; });
choices($("spans"), SPANS, () => span, (value) => { span = Number(value); });
zones = await fetch("/map.json").then((answer) => answer.json()).then((map) => map.zones).catch(() => ({}));
load().catch(trouble);
