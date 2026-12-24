// The switch library, the panel for the selected switch, sound settings, and "Help me choose".
import {
  $, FEELS, blurbOf, bus, capFor, element, favourites, feelOf, fetchPack, known, playText, player, save, select,
  slug, state, stopText, tap, title,
} from "./core.js";

const HEART = '<svg viewBox="0 0 24 24"><path d="M12 20S4 15 4 9.3A4.3 4.3 0 0 1 12 7a4.3 4.3 0 0 1 8 2.3C20 15 12 20 12 20z"/></svg>';
let filter = "All";

function sections() {
  const query = $("search").value.trim().toLowerCase();
  const matches = state.packs.filter((pack) =>
    (filter === "All" || (filter === "Favourites" ? favourites.has(pack.id) : feelOf(pack) === filter)) &&
    [title(pack), pack.switchFeel, pack.switchMechanism, blurbOf(pack), ...(pack.soundTags ?? [])].join(" ").toLowerCase().includes(query));
  const modelled = matches.filter((pack) => pack.group === "modelled");
  return [
    ...Object.entries(FEELS).map(([feel, text]) => [feel, text, modelled.filter((pack) => feelOf(pack) === feel)]),
    ["Recorded", "Captured from real keyboards.", matches.filter((pack) => pack.group === "recorded")],
  ].filter(([, , entries]) => entries.length);
}

function renderLibrary() {
  $("library").replaceChildren();
  for (const [heading, text, entries] of sections()) {
    const grid = element("div", "grid");
    grid.append(...entries.map(tile));
    $("library").append(element("h3", "", heading), element("p", "", text), grid);
  }
  if (!$("library").children.length) {
    $("library").append(element("p", "empty", filter === "Favourites" && !favourites.size ?
      "No favourites yet. Press the heart on a switch you like to keep it here." : "No switches match. Try a word like deep, bright, or quiet."));
  }
}

function tile(pack) {
  const button = element("button", "tile");
  button.dataset.id = pack.id;
  button.setAttribute("aria-pressed", pack.id === state.selected?.id);
  button.append(capFor(pack), element("span", "", title(pack)));
  if (favourites.has(pack.id)) {
    const heart = element("span", "heart");
    heart.innerHTML = HEART;
    heart.title = "Favourite";
    button.append(heart);
  }
  button.onpointerenter = () => fetchPack(pack).catch(() => {});
  button.onpointerdown = () => button.classList.add("down");
  button.onpointerup = button.onpointerleave = button.onpointercancel = () => button.classList.remove("down");
  button.onclick = async () => {
    player.wake();
    if (await select(pack)) tap();
  };
  return button;
}

async function step(by) {
  const visible = sections().flatMap(([, , entries]) => entries);
  const list = visible.length ? visible : state.packs;
  const at = list.indexOf(state.selected);
  player.wake();
  if (await select(list[at < 0 ? 0 : (at + by + list.length) % list.length])) tap();
}

bus.addEventListener("library", renderLibrary);
bus.addEventListener("switch", ({ detail: pack }) => {
  for (const node of document.querySelectorAll("[data-name]")) node.textContent = title(pack);
  for (const node of document.querySelectorAll("[data-blurb]")) node.textContent = blurbOf(pack);
  for (const node of document.querySelectorAll("[data-cap]")) node.replaceChildren(capFor(pack));
  for (const node of document.querySelectorAll(".tile")) node.setAttribute("aria-pressed", node.dataset.id === pack.id);
  const build = [["Feel", "switchFeel"], ["Keycaps", "keycaps"], ["Plate", "plate"], ["Case", "caseMaterial"], ["Mods", "mods"]]
    .filter(([, field]) => known(pack[field]));
  $("build").replaceChildren(...build.flatMap(([label, field]) => [element("dt", "", label), element("dd", "", pack[field])]));
  const url = new URL(location.href);
  url.searchParams.set("switch", slug(pack));
  history.replaceState(null, "", url);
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
  renderLibrary();
  save();
};
$("search").oninput = renderLibrary;
$("listen").onclick = () => playText("this is how it sounds");
for (const button of document.querySelectorAll("[data-step]")) button.onclick = () => step(Number(button.dataset.step));
for (const name of ["All", ...Object.keys(FEELS), "Favourites"]) {
  const button = element("button", "", name);
  button.setAttribute("aria-pressed", name === filter);
  button.onclick = () => {
    filter = name;
    for (const other of $("filters").children) other.setAttribute("aria-pressed", other === button);
    renderLibrary();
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
  renderLibrary();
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
