// "Now make some noise": a timed typing test over a keyboard that goes along, while the time drains away behind it. The word is
// as big as fits, and the arrows change the switch. A real text field collects the typing, so phones and input methods work too.
import { $, best, element, save, whenVisible } from "./core.js";
import { board } from "./keyboard.js";
import { step } from "./switches.js";

const WORDS = ("the of and to in is you that it he was for on are as with his they at be this have from or one had by word but not what all " +
  "were we when your can said there use an each which she do how their if will up other about out many then them these so some her would " +
  "make like him into time has look two more write go see number no way could people my than first water been call who oil its now find " +
  "long down day did get come made may part over new sound take only little work know place year live me back give most very after thing " +
  "our just name good sentence man think say great where help through much before line right too mean old any same tell boy follow came " +
  "want show also around form three small set put end does another well large must big even such because turn here why ask went men read " +
  "need land different home us move try kind hand picture again change off play spell air away animal house point page letter mother answer").split(" ");

const field = $("field");
const words = $("words");
let length = 30;
let test;
let ticking = 0;
let visible = false;

function start() {
  clearInterval(ticking);
  test = { at: 0, began: 0, over: false, strokes: 0, wrong: 0, letters: 0, done: 0, previous: "", seconds: [] };
  test.words = Array.from({ length: length * 4 }, () => WORDS[Math.floor(Math.random() * WORDS.length)]);
  test.nodes = test.words.map((word) => {
    const node = element("span");
    node.append(...[...word].map((letter) => element("span", "", letter)));
    return node;
  });
  words.replaceChildren(...test.nodes.flatMap((node) => [node, " "]));
  $("drain").style.transform = "";
  field.value = "";
  $("test").hidden = false;
  $("result").hidden = true;
  $("clock").textContent = length;
  $("wpm").textContent = "0";
  $("accuracy").textContent = "100";
  for (const button of $("lengths").children) button.setAttribute("aria-pressed", Number(button.dataset.length) === length);
  paint();
}

const minutes = () => Math.max(performance.now() - test.began, 1000) / 60000;
const speed = (letters, over) => Math.round(letters / 5 / over);
const accuracy = () => test.strokes ? Math.round(100 * (1 - test.wrong / test.strokes)) : 100;
const matching = (typed, word) => [...typed].filter((letter, at) => letter === word[at]).length;

function paint() {
  const word = test.words[test.at];
  const node = test.nodes[test.at];
  const typed = field.value;
  [...node.children].forEach((letter, at) => {
    letter.className = at < typed.length ? (typed[at] === word[at] ? "hit" : "miss") : "";
  });
  // Letters past the end of the word are shown on it as an error.
  node.classList.toggle("over", typed.length > word.length);
  words.querySelector(".here")?.classList.remove("here");
  words.querySelector(".after")?.classList.remove("after");
  if (typed.length < word.length) node.children[typed.length].classList.add("here");
  else node.classList.add("after");
  follow();
}

// Keep the current line second from the top.
function follow() {
  const line = parseFloat(getComputedStyle(words).lineHeight);
  words.style.transform = `translateY(${-Math.max(0, Math.round(test.nodes[test.at].offsetTop / line) - 1) * line}px)`;
}

function tick() {
  const elapsed = (performance.now() - test.began) / 1000;
  const letters = test.letters + matching(field.value, test.words[test.at]);
  if (elapsed >= test.seconds.length + 1) {
    test.seconds.push(Math.max(0, letters - test.done));
    test.done = letters;
  }
  if (elapsed >= length) return finish(letters);
  $("drain").style.transform = `scaleY(${1 - elapsed / length})`;
  $("clock").textContent = Math.ceil(length - elapsed);
  $("wpm").textContent = speed(letters, minutes());
  $("accuracy").textContent = accuracy();
}

function finish(letters) {
  clearInterval(ticking);
  test.over = true;
  field.blur();
  const result = speed(letters, length / 60);
  const previous = best[length] ?? 0;
  $("finalWpm").textContent = result;
  $("finalAccuracy").textContent = `${accuracy()}%`;
  $("finalKeys").textContent = test.strokes;
  $("finalBest").textContent = `${Math.max(previous, result)} wpm`;
  $("verdict").textContent = result > previous && previous ? `New best, up from ${previous}.` : previous && result <= previous ? "" : "Your first result for this length.";
  if (result > previous) {
    best[length] = result;
    save();
  }
  const peak = Math.max(...test.seconds, 1);
  $("chart").replaceChildren(...test.seconds.map((count, second) => {
    const bar = element("i");
    bar.style.height = `${Math.max(3, 100 * count / peak)}%`;
    bar.title = `Second ${second + 1}: ${count * 12} wpm`;
    return bar;
  }));
  $("test").hidden = true;
  $("result").hidden = false;
  $("drain").style.transform = "scaleY(0)";
}

field.oninput = () => {
  if (test.over) return;
  const typed = field.value.trimStart();
  field.value = typed;
  const word = test.words[test.at];
  if (!typed) return paint();
  if (!test.began) {
    test.began = performance.now();
    ticking = setInterval(tick, 100);
  }
  const added = typed.length - test.previous.length;
  if (added > 0) {
    test.strokes += added;
    for (let at = test.previous.length; at < typed.length; at++) test.wrong += typed[at] !== (word[at] ?? " ");
  }
  if (/\s/.test(typed)) {
    const entry = typed.split(/\s/)[0];
    field.value = entry;
    paint();
    if (entry === word) test.letters += word.length + 1;
    test.at++;
    field.value = test.previous = "";
    if (test.at === test.words.length) return finish(test.letters);
  } else test.previous = typed;
  paint();
};
// The keys on the screen type too.
board($("typingBoard"), (id) => {
  if (id === 37 || id === 39) return step(id - 38);
  if (test.over) return;
  if (id === 8) field.value = field.value.slice(0, -1);
  else if (id === 32) field.value += " ";
  else if (id >= 65 && id <= 90) field.value += String.fromCharCode(id).toLowerCase();
  else return;
  field.oninput();
}, true);
for (const button of document.querySelectorAll("[data-step]")) button.onclick = () => step(Number(button.dataset.step));
addEventListener("keydown", (event) => {
  if (!visible || !/^Arrow(Left|Right)$/.test(event.key) || event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
  if (document.querySelector("dialog[open]") || (event.target !== field && event.target !== document.body)) return;
  event.preventDefault();
  step(event.key === "ArrowLeft" ? -1 : 1);
});
field.onfocus = field.onblur = () => $("test").classList.toggle("focus", document.activeElement === field);
$("wordsBox").onclick = () => field.focus({ preventScroll: true });
for (const button of $("lengths").children) button.onclick = () => { length = Number(button.dataset.length); start(); };
const again = () => { start(); setTimeout(() => field.focus({ preventScroll: true })); };
for (const button of document.querySelectorAll("[data-restart]")) {
  button.onclick = again;
}
addEventListener("keydown", (event) => {
  if (event.key === "Escape" && visible && !document.querySelector("dialog[open]")) again();
});
// Start typing anywhere while the test is on screen.
whenVisible($("typing"), (now) => {
  visible = now;
  if (!now) field.blur();
}, 0.5);
addEventListener("keydown", (event) => {
  if (visible && !test.over && event.target === document.body && event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey) {
    field.focus({ preventScroll: true });
    if (event.key === " " && !field.value) event.preventDefault();
  }
});
addEventListener("resize", follow);
document.fonts.ready.then(follow);
start();
