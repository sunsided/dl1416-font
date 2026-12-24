// Interactive DL1416 lookalike. Reads window.DL1416_DATA (segment polygons and
// the character-to-mask table) and draws each digit as an SVG of 16 segments.
// No build step and no fetch, so it runs straight from file://.
(function () {
  "use strict";

  const data = window.DL1416_DATA;
  const display = document.getElementById("display");
  const entry = document.getElementById("entry");
  const cleanBox = document.getElementById("clean");

  const MARGIN = 50; // Blank border around the glyph, in font units.
  const GLYPH_TOP = data.glyphTop; // Top of the lit area, in font units.
  const VIEW_W = data.advance; // Digit advance width, in font units.
  const VIEW_H = GLYPH_TOP + 2 * MARGIN;
  const MIN_DIGITS = 8; // Always show at least two modules.

  // Pre-render each segment's polygon points, flipping font space (y up) into
  // SVG space (y down): svgY = MARGIN + (GLYPH_TOP - y).
  const segmentPoints = data.segments.map((seg) =>
    seg.points.map(([x, y]) => `${x},${MARGIN + GLYPH_TOP - y}`).join(" ")
  );

  // Code points of the characters whose parens quirk differs, for the toggle.
  const CODE = (ch) => ch.codePointAt(0);
  const BRACKET = { "(": CODE("["), ")": CODE("]") };

  // Returns the 16-bit segment mask for a character, honoring the clean toggle.
  function maskFor(ch) {
    let code = CODE(ch);
    if (cleanBox.checked && (ch === "(" || ch === ")")) {
      code = BRACKET[ch];
    }

    const mask = data.masks[String(code)];
    return mask === undefined ? 0 : mask;
  }

  // Builds the SVG markup for one digit from its segment mask.
  function digitSvg(mask) {
    let on = "";
    let off = "";
    for (const seg of data.segments) {
      const poly = `<polygon points="${segmentPoints[seg.bit]}"/>`;
      if (mask & (1 << seg.bit)) {
        on += poly;
      } else {
        off += poly;
      }
    }

    return (
      `<svg class="digit" viewBox="0 0 ${VIEW_W} ${VIEW_H}" ` +
      `preserveAspectRatio="xMidYMid meet" aria-hidden="true">` +
      `<g class="off">${off}</g><g class="on">${on}</g></svg>`
    );
  }

  // Rebuilds the whole display from the current entry text and caret position.
  function render() {
    const chars = Array.from(entry.value);
    const caret = entry.selectionStart === null ? chars.length : caretIndex(chars);
    const focused = document.activeElement === entry;

    const count = Math.max(MIN_DIGITS, Math.ceil((chars.length + 1) / 4) * 4);
    let html = "";
    for (let i = 0; i < count; i += 1) {
      if (i % 4 === 0) {
        html += i === 0 ? '<div class="module">' : '</div><div class="module">';
      }

      const ch = chars[i];
      const mask = ch === undefined ? 0 : maskFor(ch);
      const active = focused && i === caret ? " active" : "";
      html += `<div class="cell${active}">${digitSvg(mask)}</div>`;
    }
    html += "</div>";

    display.innerHTML = html;
  }

  // Maps the text caret (a UTF-16 offset) to a character cell index.
  function caretIndex(chars) {
    const offset = entry.selectionStart;
    let consumed = 0;
    for (let i = 0; i < chars.length; i += 1) {
      if (consumed >= offset) {
        return i;
      }

      consumed += chars[i].length;
    }

    return chars.length;
  }

  // Keep typing focused on the hidden field whenever the display is clicked.
  display.addEventListener("mousedown", (event) => {
    event.preventDefault();
    entry.focus();
  });

  for (const type of ["input", "keyup", "click", "focus", "blur"]) {
    entry.addEventListener(type, render);
  }
  cleanBox.addEventListener("change", render);

  entry.value = "HELLO";
  entry.focus();
  render();
})();
