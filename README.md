# DL1416 font

Rust tooling that generates a real font (TTF, WOFF, WOFF2, and a hand-written
OTF) for the **Siemens DL1416** 4-digit, 16-segment "intelligent" LED display,
plus a glowing DL1416 lookalike you can type into.

The DL1416 is the display at the heart of
[`esp32-dl1416`](https://github.com/sunsided/esp32-dl1416). It is a 16-segment
part with a native ASCII set of `0x20`..=`0x5F`, no decimal point, and a bright
red (~640 nm) glow.

![the real part showing CRAB](https://raw.githubusercontent.com/sunsided/esp32-dl1416/main/docs/images/first-crab-rust.webp)

## What's here

```
crates/dl1416-core   library: segment geometry + character ROM + font encoders
crates/dl1416-cli    the `dl1416` binary (font / render / web subcommands)
web/                 plain HTML/CSS/SVG lookalike, no build step, no WASM
```

`dl1416-core` is the single source of truth. The 16 segment polygons live in
`segments.rs` and the character ROM (which segments each character lights) in
`rom.rs`. The font encoders, the SVG renderer, and the web app all read from it,
so the font and the lookalike can never disagree.

## Usage

```sh
# Generate DL1416.ttf / .woff / .woff2 / .otf into dist/
cargo run -p dl1416-cli -- font --out dist

# Render a glowing SVG of some text
cargo run -p dl1416-cli -- render "HELLO 8.0" --out hello.svg

# Regenerate the web app's data (web/segments.js)
cargo run -p dl1416-cli -- web --out web/segments.js
```

Flags:

- `--clean` draws real brackets for `(` and `)` instead of the DL1416 `<`/`>`
  quirk.
- `--classic` limits the font to the native `0x20`..=`0x5F` set (no extended
  characters).
- `--columns N` (render only) wraps the text at `N` digits per row.

### The web app

Open `web/index.html` in a browser and type. It draws each digit as an SVG of
16 segments: unlit ones are a faint ember, lit ones a white-hot filament under a
heavy red bloom. It runs straight from `file://` because the data is loaded as a
`<script>` (`web/segments.js`), not fetched. Regenerate that file with the `web`
subcommand after changing any geometry or ROM entry.

## Segment layout

Bit order (bit 0 to 15): `A1 A2 B C D1 D2 E F G1 G2 H I J K L M`.

```
   A1   A2
  F  H I J  B
  F  H I J  B
   G1    G2
  E  M L K  C
  E  M L K  C
   D1   D2
```

## Character set

- **Native (`0x20`..=`0x5F`)** matches the DL2416/DL1416 family font chart.
  `.` is a half-width underscore (there is no decimal point); `(` and `)`
  render as `<`/`>` unless `--clean` is set.
- **Extended (`0x60`..=`0x7F`)** is a designed extension in the same style:
  lowercase letters (several alias their uppercase form), `` ` { | } ~ ``, and
  `U+007F` as an all-segments test glyph.

## Font formats

All four are written by hand in `dl1416-core/src/font/`:

- **TTF** `glyf`/`loca` with straight-line contours.
- **WOFF** the SFNT tables, each zlib-compressed.
- **WOFF2** null-transform tables, Brotli-compressed as one stream.
- **OTF** a from-scratch `CFF ` table with Type2 charstrings.

Generated TTF and OTF are checked against `ttf-parser` in the tests, and all
four were confirmed to render in a browser via `@font-face`.

## Verify

```sh
cargo test              # geometry, ROM, and font round-trips
cargo clippy --all-targets -- -D warnings
```

## Known limitation

Datasheet font charts are page images, so the exact per-segment ROM bits were
not machine-extractable. Native glyphs use the standard 16-segment ASCII table,
which matches the DL2416/DL1416 family; a few symbol glyphs may still differ
from the exact 1977 ROM. Each character is one readable, named-segment arm in
`rom.rs`, so any glyph is a one-line fix against the hardware or the datasheet.

Shape authorities:

- DL2416 datasheet (archive.org `bitsavers_dysanPAT2D_291381`)
- DL-2416 character table: <https://arnowelzel.de/en/led-display-dl-2416-hdlo-2416>
- CC0 reference font "TwentyfourSixteen":
  <https://scruss.com/blog/2016/05/21/twentyfoursixteen-a-17-segment-alpha-lcd-font/>
