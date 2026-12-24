// The switch library, the panel for the selected switch, sound settings, and "Help me choose".
import {
  $, FEELS, blurbOf, bus, capFor, colorOf, element, favourites, feelOf, fetchPack, known, playText, player, save, select,
  slug, state, stopText, tap, title,
} from "./core.js";

const HEART = '<svg viewBox="0 0 24 24"><path d="M12 20S4 15 4 9.3A4.3 4.3 0 0 1 12 7a4.3 4.3 0 0 1 8 2.3C20 15 12 20 12 20z"/></svg>';
const FILTERS = ["All", ...Object.keys(FEELS), "Recorded", "Favourites"];
let filter = "All";

// Every switch in the order of the tester: linear, tactile, clicky, then recordings.
const ordered = () => [
  ...Object.keys(FEELS).flatMap((feel) => state.packs.filter((pack) => pack.group === "modelled" && feelOf(pack) === feel)),
  ...state.packs.filter((pack) => pack.group === "recorded"),
];

function matches(pack) {
  const query = $("search").value.trim().toLowerCase();
  const kind = filter === "All" || (filter === "Favourites" ? favourites.has(pack.id) :
    filter === "Recorded" ? pack.group === "recorded" : feelOf(pack) === filter);
  return kind && [title(pack), pack.switchFeel, pack.switchMechanism, blurbOf(pack), ...(pack.soundTags ?? [])].join(" ").toLowerCase().includes(query);
}

function renderLibrary() {
  $("library").replaceChildren(...ordered().map(tile));
  renderFilter();
}

// Switches that don't match stay in the tester with their keycap pulled off.
function renderFilter() {
  let count = 0;
  for (const node of $("library").children) {
    const pack = state.packs.find((entry) => entry.id === node.dataset.id);
    const shown = matches(pack);
    count += shown;
    node.classList.toggle("off", !shown);
    node.classList.toggle("kept", favourites.has(pack.id));
    node.disabled = !shown;
  }
  $("none").hidden = count > 0 || !state.packs.length;
  $("none").textContent = filter === "Favourites" && !favourites.size ?
    "No favourites yet. Press the heart on a switch you like to keep it here." : "No switches match. Try a word like deep, bright, or quiet.";
}

function tile(pack) {
  const button = element("button", "tile");
  button.dataset.id = pack.id;
  button.title = title(pack);
  button.setAttribute("aria-label", title(pack));
  button.setAttribute("aria-pressed", pack.id === state.selected?.id);
  const cap = capFor(pack);
  cap.firstChild.textContent = pack.group === "recorded" ? `${pack.switchModel}${known(pack.keycaps) ? ` ${pack.keycaps}` : ""}` : title(pack);
  // The longest word sets the size of the name, so it always fits the cap. The stem below the cap needs its colour too.
  button.style.setProperty("--long", Math.max(...cap.textContent.split(" ").map((word) => word.length)));
  button.style.setProperty("--c", colorOf(pack));
  const heart = element("span", "heart");
  heart.innerHTML = HEART;
  cap.append(heart);
  button.append(cap);
  button.onpointerenter = () => fetchPack(pack).catch(() => {});
  button.onpointerdown = () => button.classList.add("down");
  button.onpointerup = button.onpointerleave = button.onpointercancel = () => button.classList.remove("down");
  button.onclick = async () => {
    player.wake();
    if (await select(pack)) tap();
  };
  return button;
}

// The selected cap moves with every key you type.
const selectedTile = () => $("library").querySelector("[aria-pressed=true]");
bus.addEventListener("key", ({ detail }) => { if (!state.audition) selectedTile()?.classList.toggle("down", !detail.release); });
bus.addEventListener("textend", () => selectedTile()?.classList.remove("down"));

async function step(by) {
  const visible = ordered().filter(matches);
  const list = visible.length ? visible : ordered();
  const at = list.indexOf(state.selected);
  player.wake();
  if (await select(list[at < 0 ? 0 : (at + by + list.length) % list.length])) tap();
}

bus.addEventListener("library", renderLibrary);
bus.addEventListener("switch", ({ detail: pack }) => {
  for (const node of document.querySelectorAll("[data-name]")) node.textContent = title(pack);
  for (const node of document.querySelectorAll("[data-blurb]")) node.textContent = blurbOf(pack);
  for (const node of document.querySelectorAll("[data-cap]")) node.replaceChildren(capFor(pack));
  for (const node of document.querySelectorAll(".tile")) {
    node.setAttribute("aria-pressed", node.dataset.id === pack.id);
    node.classList.remove("down");
  }
  const build = [["Feel", "switchFeel"], ["Keycaps", "keycaps"], ["Plate", "plate"], ["Case", "caseMaterial"], ["Mods", "mods"]]
    .filter(([, field]) => known(pack[field]));
  $("build").replaceChildren(...build.flatMap(([label, field]) => [element("dt", "", label), element("dd", "", pack[field])]));
  renderKeep();
});

function renderKeep() {
  const kept = favourites.has(state.selected?.id);
  $("keep").setAttribute("aria-pressed", kept);
  $("keep").setAttribute("aria-label", kept ? "Remove from favourites" : "Add to favourites");
  $("keep").title = $("keep").getAttribute("aria-label");
}

$("keep").onclick = () => {
  const { selected } = state;
  if (!selected) return;
  if (!favourites.delete(selected.id)) favourites.add(selected.id);
  renderKeep();
  renderFilter();
  save();
};
$("search").oninput = renderFilter;
$("listen").onclick = () => playText("this is how it sounds");
for (const button of document.querySelectorAll("[data-step]")) button.onclick = () => step(Number(button.dataset.step));
for (const name of FILTERS) {
  const button = element("button", "", name);
  button.setAttribute("aria-pressed", name === filter);
  button.onclick = () => {
    filter = name;
    for (const other of $("filters").children) other.setAttribute("aria-pressed", other === button);
    renderFilter();
  };
  $("filters").append(button);
}

/* Sound settings */

function renderSettings() {
  const { settings } = player;
  $("volume").value = Math.round(settings.volume * 100);
  $("volume").style.setProperty("--fill", `${$("volume").value}%`);
  $("release").checked = settings.release;
  $("stereo").checked = settings.stereo;
  for (const button of $("tone").children) button.setAttribute("aria-pressed", Number(button.dataset.tone) === settings.tone);
  $("mute").setAttribute("aria-pressed", settings.muted);
  $("mute").setAttribute("aria-label", settings.muted ? "Turn sound on" : "Turn sound off");
  $("mute").title = $("mute").getAttribute("aria-label");
}

function change(name, value) {
  player.settings[name] = value;
  renderSettings();
  save();
}

$("volume").oninput = () => change("volume", $("volume").value / 100);
$("volume").onchange = () => tap();
$("release").onchange = () => change("release", $("release").checked);
$("stereo").onchange = () => change("stereo", $("stereo").checked);
$("mute").onclick = () => change("muted", !player.settings.muted);
for (const button of $("tone").children) button.onclick = () => { change("tone", Number(button.dataset.tone)); tap(); };
renderSettings();

$("details").onclick = () => {
  const { selected } = state;
  if (!selected) return;
  $("sheetName").textContent = title(selected);
  const rows = [["Mechanism", "switchMechanism"], ["Mount", "mount"], ["Made by", "recordedBy"], ["License", "license"],
    ["Source", "source"], ["Edits", "edits"]].filter(([, field]) => known(selected[field])).map(([label, field]) => [label, selected[field]]);
  if (selected.group === "modelled") rows.unshift(["Sound", "Generated from a model of this build. No recording is used."]);
  $("sheetList").replaceChildren(...rows.flatMap(([label, value]) => [element("dt", "", label), element("dd", "", value)]));
  $("sheetNotice").textContent = selected.licenseNotice ?? "";
  $("sheet").showModal();
};

/* Help me choose: a blind knockout between eight switches. state.audition is set while it is open. */

const shuffle = (list) => list.map((entry) => [Math.random(), entry]).sort((a, b) => a[0] - b[0]).map(([, entry]) => entry);

function openDuel() {
  stopText();
  state.audition = {};
  $("duelTitle").textContent = "Find the one you like";
  $("duelText").textContent = "Compare two switches at a time without seeing their names. Seven quick rounds.";
  const scope = element("div", "scope");
  for (const [feel, text] of [["Anything", "A mix of every kind."], ...Object.entries(FEELS)]) {
    const button = element("button");
    button.append(element("b", "", feel), element("span", "", text));
    button.onclick = () => {
      const modelled = state.packs.filter((pack) => pack.group === "modelled");
      const pool = feel === "Anything" ?
        // Three linear, three tactile, two clicky, so a mix is never all one kind.
        Object.keys(FEELS).flatMap((name, at) => shuffle(modelled.filter((pack) => feelOf(pack) === name)).slice(0, [3, 3, 2][at])) :
        modelled.filter((pack) => feelOf(pack) === feel);
      const queue = shuffle(pool).slice(0, 8);
      state.audition = { queue, round: 0, rounds: queue.length - 1 };
      nextRound();
    };
    scope.append(button);
  }
  $("duelBody").replaceChildren(scope);
  if (!$("duel").open) $("duel").showModal();
}

function nextRound() {
  stopText();
  const duel = state.audition;
  duel.cap = null;
  if (duel.queue.length === 1) return finishDuel(duel.queue[0]);
  duel.round++;
  $("duelTitle").textContent = `Round ${duel.round} of ${duel.rounds}`;
  $("duelText").textContent = "Press a key to hear it, then type to try it yourself. Keep the one you prefer.";
  const pair = element("div", "pair");
  duel.queue.slice(0, 2).forEach((pack, at) => {
    const name = "AB"[at];
    const side = element("div", "side");
    const cap = element("button", "cap");
    cap.setAttribute("aria-label", `Hear ${name}`);
    cap.append(element("i", "", name));
    cap.onclick = async () => {
      player.wake();
      try {
        const audio = await fetchPack(pack);
        if (state.audition !== duel || !side.isConnected) return;
        stopText();
        pair.querySelectorAll(".side").forEach((other) => other.classList.toggle("live", other === side));
        duel.cap = cap;
        player.load(audio);
        playText("which one is it");
      } catch {
        $("duelText").textContent = `${name} could not be loaded. Press it again to retry.`;
      }
    };
    const keep = element("button", "solid", `Keep ${name}`);
    keep.onclick = () => {
      duel.queue = [...duel.queue.slice(2), pack];
      nextRound();
    };
    side.append(cap, keep);
    pair.append(side);
    fetchPack(pack).catch(() => {});
  });
  $("duelBody").replaceChildren(pair);
}

function finishDuel(pack) {
  favourites.add(pack.id);
  state.audition = null;
  select(pack).then((ready) => ready && playText("this is the one"));
  renderFilter();
  $("duelTitle").textContent = `It’s ${title(pack)}`;
  $("duelText").textContent = "Selected, and added to your favourites.";
  const winner = element("div", "winner");
  winner.append(capFor(pack), element("p", "", blurbOf(pack)));
  const done = element("button", "solid", "Start typing");
  done.onclick = () => $("duel").close();
  const again = element("button", "quiet", "Try another eight");
  again.onclick = openDuel;
  const actions = element("div", "actions");
  actions.append(done, again);
  $("duelBody").replaceChildren(winner, actions);
}

for (const button of document.querySelectorAll("[data-choose]")) button.onclick = openDuel;
$("duel").addEventListener("close", async () => {
  stopText();
  state.audition = null;
  if (state.selected) player.load(await fetchPack(state.selected).catch(() => null));
});
bus.addEventListener("key", ({ detail }) => state.audition?.cap?.classList.toggle("down", !detail.release));
bus.addEventListener("textend", () => state.audition?.cap?.classList.remove("down"));
