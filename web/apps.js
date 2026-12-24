// The three working apps in "Watch it work". Everything typed or sent stays in this page.
// Each app has an `editor()` to type into, a `script` for the demo, and `begin` and `send` to act it out.
import { $, element } from "./core.js";

const initials = (name) => name.split(" ").slice(0, 2).map((word) => word[0]).join("").toUpperCase();
const clock = () => new Date().toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
const bottom = (node) => { node.scrollTop = node.scrollHeight; };

// Type one character into an editor as if a key had done it.
export function insert(editor, letter) {
  editor.value += letter;
  editor.dispatchEvent(new Event("input"));
  bottom(editor);
}

function person(name, line, side) {
  const row = element("button", "entry");
  const text = element("span", "lines");
  const top = element("span", "first");
  top.append(element("b", "", name), element("small", "", side));
  text.append(top, ...line.map((part) => element("span", "", part)));
  row.append(element("i", "avatar", initials(name)), text);
  return row;
}

/* Mail */

const threads = [
  { name: "Sam Okafor", subject: "New keyboard??", time: "9:41", draft: "", letters: [
    { text: "I could hear you typing from the kitchen and it sounded incredible. Did you finally buy one of those fancy mechanical keyboards?\n\nSam" }] },
  { name: "Ines Moreau", subject: "Lunch on Thursday", time: "9:12", unread: true, draft: "", letters: [
    { text: "Hey,\n\nThe noodle place reopened. Thursday at half past twelve?\n\nInes" }] },
  { name: "Book club", subject: "Next month’s pick", time: "Tue", unread: true, draft: "", letters: [
    { text: "Hi all,\n\nReply with one book you’d like to read next. Short ones are very welcome this time.\n\nSee you on the first!" }] },
  { name: "Theo Lind", subject: "Desk by the window", time: "Mon", draft: "", letters: [
    { text: "The desk by the window is free from next week. Want it before I offer it around?\n\nTheo" }] },
];
for (const entry of threads) entry.letters[0].time = entry.time;
let folder = "inbox";
let thread = threads[0];

const folders = {
  inbox: () => threads.filter((entry) => entry.letters.some((letter) => !letter.mine)),
  sent: () => threads.filter((entry) => entry.letters.some((letter) => letter.mine)),
};

function renderMail() {
  for (const button of $("folders").children) button.setAttribute("aria-pressed", button.dataset.folder === folder);
  $("unread").textContent = threads.filter((entry) => entry.unread).length || "";
  $("sentCount").textContent = folders.sent().length || "";
  const list = folders[folder]();
  $("mailList").replaceChildren(...list.map((entry) => {
    const row = person(entry.name, [entry.subject, entry.letters.at(-1).text.replace(/\s+/g, " ")], entry.time);
    row.classList.toggle("unread", !!entry.unread);
    row.setAttribute("aria-pressed", entry === thread);
    row.onclick = () => openThread(entry);
    return row;
  }));
  if (!list.length) $("mailList").append(element("p", "empty", "Nothing sent yet. Reply to someone and it shows up here."));
  const fresh = !thread.letters.length;
  $("mailFields").hidden = !fresh;
  $("mailThread").hidden = fresh;
  $("mailThread").replaceChildren(element("h3", "", thread.subject), ...thread.letters.map((letter) => {
    const article = element("div", "letter");
    const who = element("p", "who");
    who.append(element("i", "avatar", letter.mine ? "Me" : initials(thread.name)), element("b", "", letter.mine ? "You" : thread.name),
      element("small", "", letter.mine ? `to ${thread.name}, ${letter.time}` : `to you, ${letter.time}`));
    article.append(who, element("p", "text", letter.text));
    return article;
  }));
  $("replyTo").textContent = fresh ? "New message" : `Reply to ${thread.name}`;
  $("mailBody").placeholder = fresh ? "Write your message" : "Type your reply";
  $("mailSend").disabled = !$("mailBody").value.trim();
}

function openThread(entry) {
  thread = entry;
  thread.unread = false;
  $("mailBody").value = thread.draft;
  renderMail();
  $("mailThread").scrollTop = 0;
  focus($("mailBody"));
}

$("mailBody").oninput = () => {
  thread.draft = $("mailBody").value;
  $("mailSend").disabled = !thread.draft.trim();
};
$("mailBody").onkeydown = (event) => {
  if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) $("mailForm").requestSubmit();
};
$("mailForm").onsubmit = (event) => {
  event.preventDefault();
  const text = $("mailBody").value.trim();
  if (!text) return;
  if (!thread.letters.length) {
    const to = $("mailTo").value.trim();
    if (!to) return $("mailTo").focus({ preventScroll: true });
    thread = { name: to, subject: $("mailSubject").value.trim() || "(no subject)", letters: [] };
    folder = "sent";
  }
  thread.letters.push({ mine: true, text, time: clock() });
  thread.time = clock();
  thread.draft = "";
  // The thread that was just answered moves to the top of the list.
  if (threads.includes(thread)) threads.splice(threads.indexOf(thread), 1);
  threads.unshift(thread);
  $("mailBody").value = "";
  renderMail();
  $("mailThread").lastChild.classList.add("fresh");
  bottom($("mailThread"));
};
for (const button of $("folders").children) button.onclick = () => { folder = button.dataset.folder; renderMail(); };
$("newMail").onclick = () => {
  $("mailTo").value = $("mailSubject").value = $("mailBody").value = "";
  thread = { name: "", subject: "", time: "", draft: "", letters: [] };
  renderMail();
  focus($("mailTo"));
};

/* Chat */

const chats = [
  { name: "Maya", status: "Online", draft: "", at: 0, lines: [{ text: "hey, quick question" }, { text: "did you get a new keyboard??" }],
    replies: ["wait what. how much", "ok downloading right now", "omg it works", "I can’t stop typing", "my cat is confused"] },
  { name: "Leo", status: "Online", draft: "", at: 0, lines: [{ text: "which switch are you using" }, { mine: true, text: "changes every hour honestly" }, { text: "ok but which one right now" }],
    replies: ["good choice", "I’m more of a clicky person", "don’t tell the office"] },
  { name: "Desk club", status: "4 members", draft: "", at: 0, lines: [{ text: "photo of the week goes to whoever hid their cables best" }],
    replies: ["voting closes tonight", "that’s a strong entry", "someone screenshot this"] },
];
let chat = chats[0];

function bubble(line) {
  return element("p", line.mine ? "me" : "them", line.text);
}

function renderPeople() {
  $("people-list").replaceChildren(...chats.map((entry) => {
    const last = entry.lines.at(-1);
    const row = person(entry.name, [entry.typing ? "typing…" : `${last.mine ? "You: " : ""}${last.text}`], "");
    row.classList.toggle("unread", !!entry.unread);
    row.setAttribute("aria-pressed", entry === chat);
    row.onclick = () => openChat(entry);
    return row;
  }));
}

function openChat(entry) {
  chat = entry;
  chat.unread = false;
  $("chatName").textContent = chat.name;
  $("chatStatus").textContent = chat.status;
  $("chatAvatar").textContent = initials(chat.name);
  $("chatInput").value = chat.draft;
  $("chatInput").placeholder = `Message ${chat.name}`;
  $("bubbles").replaceChildren(...chat.lines.map(bubble));
  if (chat.typing) showDots();
  $("chatSend").disabled = !chat.draft.trim();
  renderPeople();
  bottom($("bubbles"));
  focus($("chatInput"));
}

function showDots() {
  const dots = element("p", "them dots");
  dots.setAttribute("aria-label", "Typing");
  dots.append(element("i"), element("i"), element("i"));
  $("bubbles").append(dots);
}

function say(entry, line) {
  entry.lines.push(line);
  if (entry === chat) {
    $("bubbles").querySelector(".dots")?.remove();
    const node = bubble(line);
    node.classList.add("fresh");
    $("bubbles").append(node);
    if (entry.typing) showDots();
    bottom($("bubbles"));
  } else entry.unread = true;
  renderPeople();
}

function answer(entry) {
  if (entry.typing) return; // Already writing back; several quick messages get one answer.
  setTimeout(() => {
    if (entry === chat) { showDots(); bottom($("bubbles")); }
    renderPeople();
  }, 450);
  entry.typing = true;
  setTimeout(() => {
    entry.typing = false;
    say(entry, { text: entry.replies[entry.at++ % entry.replies.length] });
  }, 1700);
}

$("chatInput").oninput = () => {
  chat.draft = $("chatInput").value;
  $("chatSend").disabled = !chat.draft.trim();
};
$("chatForm").onsubmit = (event) => {
  event.preventDefault();
  const text = $("chatInput").value.trim();
  if (!text) return;
  $("chatInput").value = "";
  $("chatInput").oninput();
  say(chat, { mine: true, text });
  answer(chat);
};

/* Code */

const START = `import { play, lift } from "./sound";

// Every key that is down right now.
const held = new Set();

export function release(key) {
  if (!held.delete(key)) return;
  lift(key, { volume: 0.6 });
}

`;
const ICONS = { js: "JS", json: "{ }", md: "#" };
const files = {
  "press.js": START,
  "switch.json": `{
  "name": "My first switch",
  "feel": "Linear",
  "plate": "Brass",
  "mods": ["Lube", "Foam"]
}
`,
  "notes.md": `# Things to try

- Try a softer plate
- Compare it to Butterscotch
- `,
};
let file = "press.js";
const TOKENS = /(\/\/.*)|("(?:[^"\\\n]|\\.)*"?|`[^`]*`?|'(?:[^'\\\n]|\\.)*'?)|\b(import|from|export|const|let|function|return|if|else|for|of|in|while|new|class|async|await|true|false|null)\b|\b(\d+(?:\.\d+)?)\b|([A-Za-z_$][\w$]*)(?=\()/g;
const KINDS = ["t-note", "t-text", "t-word", "t-number", "t-call"];

export function highlight(text, name = file) {
  if (name.endsWith(".md")) return text.split(/(?<=\n)/).map((line) => element("span", /^#/.test(line) ? "t-word" : "", line));
  const parts = [];
  let from = 0;
  for (const match of text.matchAll(TOKENS)) {
    parts.push(text.slice(from, match.index), element("span", KINDS[match.slice(1).findIndex(Boolean)], match[0]));
    from = match.index + match[0].length;
  }
  return [...parts, text.slice(from)];
}

function renderCode() {
  const text = $("codeInput").value;
  files[file] = text;
  renderFiles();
  $("codeText").replaceChildren(...highlight(text), "\n");
  const count = text.split("\n").length;
  if ($("gutter").childElementCount !== count) $("gutter").replaceChildren(...Array.from({ length: count }, (_, at) => element("span", "", at + 1)));
  renderCaret();
}

function renderCaret() {
  const before = $("codeInput").value.slice(0, $("codeInput").selectionStart).split("\n");
  $("caret").textContent = `Line ${before.length}, column ${before.at(-1).length + 1}`;
  [...$("gutter").children].forEach((line, at) => line.classList.toggle("here", at === before.length - 1));
  $("codeScroll").style.setProperty("--at", before.length - 1);
}

function renderFiles() {
  for (const button of $("files").children) {
    const count = files[button.dataset.file].trimEnd().split("\n").length;
    button.querySelector("small").textContent = `${count} line${count === 1 ? "" : "s"}`;
  }
}

function openFile(name) {
  file = name;
  $("codeInput").value = files[name];
  $("fileName").textContent = name;
  for (const button of $("files").children) button.setAttribute("aria-pressed", button.dataset.file === name);
  renderCode();
  bottom($("codeScroll"));
  focus($("codeInput"));
}

for (const name of Object.keys(files)) {
  const button = element("button", "entry");
  const text = element("span", "lines");
  text.append(element("b", "", name), element("small"));
  button.append(element("i", "avatar", ICONS[name.split(".")[1]]), text);
  button.dataset.file = name;
  button.onclick = () => openFile(name);
  $("files").append(button);
}
$("codeInput").oninput = renderCode;
$("codeInput").onselect = $("codeInput").onkeyup = $("codeInput").onclick = renderCaret;
$("codeInput").onkeydown = (event) => {
  const { value, selectionStart: from, selectionEnd: to } = $("codeInput");
  const put = (text) => {
    event.preventDefault();
    // execCommand keeps the browser's own undo history working.
    if (!document.execCommand("insertText", false, text)) $("codeInput").setRangeText(text, from, to, "end");
    renderCode();
  };
  if (event.key === "Escape") $("codeInput").blur(); // Tab indents, so Esc is the way out with a keyboard.
  else if (event.key === "Tab" && !event.shiftKey) put("  ");
  else if (event.key === "Enter" && !event.isComposing) {
    const line = value.slice(value.lastIndexOf("\n", from - 1) + 1, from);
    put(`\n${line.match(/^\s*/)[0]}${/[{([]\s*$/.test(line) ? "  " : ""}`);
  }
};

/* What the page needs to know about each app */

// Focusing on a phone would throw its keyboard over the demo, so only do it where there is a real one.
export function focus(editor) {
  if (started && matchMedia("(hover:hover) and (pointer:fine)").matches) editor.focus({ preventScroll: true });
}
let started = false;

export const apps = {
  mail: {
    editor: () => $("mailBody"),
    script: ["Hi Sam,\n\nSame old laptop, I promise. It just sounds like a better one now. It’s called HeyKeys, and it’s free.\n\nTry Butterscotch first."],
    begin() { folder = "inbox"; openThread(threads.find((entry) => entry.name === "Sam Okafor")); },
    send() { $("mailForm").requestSubmit(); },
  },
  chat: {
    editor: () => $("chatInput"),
    script: ["nope, same old laptop", "it just sounds expensive now", "free. go get it"],
    begin() { chats[0].at = 0; openChat(chats[0]); },
    send() { $("chatForm").requestSubmit(); },
  },
  code: {
    editor: () => $("codeInput"),
    script: ["export function press(key) {\n  if (held.has(key)) return;\n  held.add(key);\n  play(key);\n}\n"],
    begin() { files["press.js"] = START; openFile("press.js"); },
    send() {},
    typed() { bottom($("codeScroll")); },
  },
};

renderMail();
openChat(chat);
openFile(file);
started = true;
