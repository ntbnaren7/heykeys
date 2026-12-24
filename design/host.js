// Stands in for the program in the browser preview. window.js and the desktop send it these, and preview.js acts on them:
//   min, zoom, close, import, link address, grant
let chosen = {};
try { chosen = JSON.parse(localStorage.getItem("heykeys-preview")) ?? {}; } catch { /* start fresh */ }
export const ui = { look: "now", theme: "", on: true, grow: true, login: true, ...chosen, os: "mac", view: "switches" };

export const isDark = () => (ui.theme || document.documentElement.dataset.theme || (matchMedia("(prefers-color-scheme:dark)").matches ? "dark" : "light")) === "dark";

export const program = {};
export const send = (type, value) => program[type]?.(value);
