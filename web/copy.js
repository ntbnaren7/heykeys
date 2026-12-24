// The Copy buttons beside commands.
export function copies(button, source) {
  button.onclick = async () => {
    try {
      await navigator.clipboard.writeText(source.textContent);
      button.textContent = "Copied";
    } catch {
      getSelection().selectAllChildren(source);
      button.textContent = "Selected";
    }
    setTimeout(() => { button.textContent = "Copy"; }, 1600);
  };
}
for (const line of document.querySelectorAll(".command")) copies(line.lastElementChild, line.firstElementChild);
