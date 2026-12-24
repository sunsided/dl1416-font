// Segment editor for the DL1416. Reads window.DL1416_DATA (the same segment
// geometry the display uses) and lets you click segments to read off their
// names, the canonical bit order, the mask, and a Rust `&[...]` snippet. The
// optional DL2416 decimal point is a separate dot, reported on its own.
(function () {
  "use strict";

  const data = window.DL1416_DATA;
  if (!data) {
    return;
  }

  const MARGIN = 50; // Blank border around the glyph, in font units.
  const GLYPH_TOP = data.glyphTop; // Top of the lit area, in font units.
  const VIEW_W = data.advance;
  const VIEW_H = GLYPH_TOP + 2 * MARGIN;

  // Font space has y up; SVG has y down.
  const flipY = (y) => MARGIN + GLYPH_TOP - y;

  // DL2416 decimal point: a dot in the lower-center-right gap, between the
  // center stem (L), the lower-right diagonal (K), and the bottom-right bar (D2).
  const DP = { cx: 318, cy: flipY(125), r: 24 };

  const pad = document.getElementById("pad");
  const outEl = document.getElementById("out");
  const gridEl = document.getElementById("grid");
  const clearBtn = document.getElementById("clear");
  const allBtn = document.getElementById("all");
  const labelsBox = document.getElementById("labels");
  const dpBox = document.getElementById("dp");

  // Segments in canonical bit order (bit 0 first), for output and the grid.
  const byBit = [...data.segments].sort((a, b) => a.bit - b.bit);

  const lit = new Set(); // Set of lit bit indices.
  let dpOn = false;

  // Returns the SVG points string for a segment polygon, flipped into SVG space.
  function polyPoints(seg) {
    return seg.points.map(([x, y]) => `${x},${flipY(y)}`).join(" ");
  }

  // Returns the SVG-space centroid of a segment, for its label.
  function centroid(seg) {
    let cx = 0;
    let cy = 0;
    for (const [x, y] of seg.points) {
      cx += x;
      cy += y;
    }

    const n = seg.points.length;
    return [cx / n, flipY(cy / n)];
  }

  // Builds the clickable pad: one polygon plus a name label per segment, then
  // the DL2416 dot.
  function buildSvg() {
    pad.setAttribute("viewBox", `0 0 ${VIEW_W} ${VIEW_H}`);
    let html = "";
    for (const seg of data.segments) {
      const [lx, ly] = centroid(seg);
      html +=
        `<polygon class="seg" data-bit="${seg.bit}" points="${polyPoints(seg)}">` +
        `<title>${seg.name} (bit ${seg.bit})</title></polygon>`;
      html += `<text class="seg-label" x="${lx}" y="${ly}">${seg.name}</text>`;
    }
    html +=
      `<circle class="dp" data-dp="1" cx="${DP.cx}" cy="${DP.cy}" r="${DP.r}">` +
      `<title>DP (DL2416 dot)</title></circle>`;
    html += `<text class="dp-label" x="${DP.cx}" y="${DP.cy}">DP</text>`;
    pad.innerHTML = html;
  }

  // Builds the bit-order grid of all 16 segments; each chip toggles its bit.
  function buildGrid() {
    let html = "";
    for (const seg of byBit) {
      html +=
        `<div class="chip" data-bit="${seg.bit}">` +
        `<span>${seg.name}</span><span class="b">${seg.bit}</span></div>`;
    }
    gridEl.innerHTML = html;
  }

  // Returns the 16-bit mask of the lit segments.
  function maskValue() {
    let m = 0;
    for (const b of lit) {
      m |= 1 << b;
    }

    return m >>> 0;
  }

  // Redraws the lit state across the pad, the grid, and the output panel.
  function render() {
    for (const node of pad.querySelectorAll(".seg")) {
      node.classList.toggle("lit", lit.has(Number(node.dataset.bit)));
    }
    pad.querySelector(".dp").classList.toggle("lit", dpOn);
    pad.classList.toggle("no-labels", !labelsBox.checked);

    for (const chip of gridEl.children) {
      chip.classList.toggle("lit", lit.has(Number(chip.dataset.bit)));
    }

    const names = byBit.filter((s) => lit.has(s.bit)).map((s) => s.name);
    const bits = byBit.filter((s) => lit.has(s.bit)).map((s) => s.bit);
    const m = maskValue();
    const rust = `&[${names.join(", ")}]`;
    const hex = `0x${m.toString(16).toUpperCase().padStart(4, "0")}`;
    const bin = `0b${m.toString(2).padStart(16, "0")}`;

    outEl.innerHTML =
      `<div><span class="k">rust</span> <span class="rust">${rust}</span>` +
      `<button class="copy" id="copy" type="button">copy</button></div>` +
      `<div><span class="k">segments</span> ${names.join(" ") || "(none)"}</div>` +
      `<div><span class="k">bits</span> ${bits.join(", ") || "(none)"}</div>` +
      `<div><span class="k">mask</span> ${m} &middot; ${hex} &middot; ${bin}</div>` +
      `<div><span class="k">DL2416 dot</span> ${dpOn ? "on" : "off"}</div>`;

    document.getElementById("copy").addEventListener("click", () => {
      if (navigator.clipboard) {
        navigator.clipboard.writeText(rust);
      }
    });
  }

  // Flips one segment bit on or off.
  function toggleBit(b) {
    if (lit.has(b)) {
      lit.delete(b);
    } else {
      lit.add(b);
    }
  }

  pad.addEventListener("click", (event) => {
    const seg = event.target.closest(".seg");
    if (seg) {
      toggleBit(Number(seg.dataset.bit));
      render();
      return;
    }

    const dot = event.target.closest(".dp");
    if (dot) {
      dpOn = !dpOn;
      dpBox.checked = dpOn;
      render();
    }
  });

  gridEl.addEventListener("click", (event) => {
    const chip = event.target.closest(".chip");
    if (chip) {
      toggleBit(Number(chip.dataset.bit));
      render();
    }
  });

  clearBtn.addEventListener("click", () => {
    lit.clear();
    dpOn = false;
    dpBox.checked = false;
    render();
  });

  allBtn.addEventListener("click", () => {
    for (const seg of data.segments) {
      lit.add(seg.bit);
    }

    render();
  });

  labelsBox.addEventListener("change", render);
  dpBox.addEventListener("change", () => {
    dpOn = dpBox.checked;
    render();
  });

  buildSvg();
  buildGrid();
  render();
})();
