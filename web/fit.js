// Lettering that fills a box. The font, Anybody, has every width from very narrow to very wide, so a word is first given the
// width that suits the box, and then scaled the rest of the way.
export const CAPS = 0.675; // The height of a capital, as a part of the font size.
export const FACE = 100; // The font size names and words are measured at.

export function fit(node, width, height, tall = 1, most = 1.5) {
  node.style.fontSize = `${FACE}px`;
  node.style.fontStretch = "100%";
  const wanted = 100 * (width / height) / (node.offsetWidth / (FACE * tall));
  node.style.fontStretch = `${Math.max(50, Math.min(150, wanted))}%`;
  let across = width / node.offsetWidth;
  let up = height / (FACE * tall);
  // Letters may be stretched a little beyond their shape, not a lot.
  up = Math.min(up, across * most);
  across = Math.min(across, up * most);
  node.style.transform = `scale(${across},${up})`;
  return [across * node.offsetWidth, up * FACE * tall];
}

// Lines of big lettering, each a box with one word in it that fills it.
export function fill(lines) {
  const draw = () => { for (const line of lines) fit(line.firstElementChild, line.clientWidth, line.clientHeight, CAPS, 1.9); };
  new ResizeObserver(draw).observe(lines[0]);
  document.fonts.load(`900 ${FACE}px Anybody`).then(draw);
}
