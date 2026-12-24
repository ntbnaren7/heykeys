// The volume, on every knob that turns it: one beside the switches and one on the hero keyboard.
import { bus, change, player, tap } from "./core.js";
import { knob } from "./knob.js";

// Turning the volume while muted means you want to hear it.
function turn(level) {
  player.settings.muted = false;
  change("volume", level / 100);
}

export function volumeKnob(host, readout) {
  const input = host.querySelector("input");
  const render = () => {
    const { muted, volume } = player.settings;
    input.value = Math.round(volume * 100);
    host.style.setProperty("--level", input.value / 100);
    host.classList.toggle("off", muted);
    readout.textContent = muted ? "Muted" : input.value;
  };
  input.oninput = () => turn(Number(input.value));
  input.onchange = () => tap();
  knob({ host, turn, settle: () => tap(), press: () => change("muted", !player.settings.muted) });
  bus.addEventListener("settings", render);
  render();
}
