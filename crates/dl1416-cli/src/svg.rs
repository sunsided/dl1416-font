//! Renders text as a glowing DL1416 lookalike in a standalone SVG document.
//!
//! Each digit draws all 16 segments. Unlit segments are a dim red; lit segments
//! are bright red behind a gaussian-blur bloom filter. The geometry comes from
//! [`dl1416_core::Segment`], so the SVG matches the font exactly.

use std::fmt::Write;

use dl1416_core::rom::{mask, RomOptions};
use dl1416_core::segments::{Point, Segment, ADVANCE};

/// Horizontal advance of one digit cell, in font units.
const CELL_W: i32 = ADVANCE;
/// Baseline-to-baseline distance between rows, in font units.
const ROW_PITCH: i32 = 900;
/// Height of the lit area (baseline to top), in font units.
const GLYPH_TOP: i32 = 700;
/// Outer margin around the digits, in font units.
const MARGIN: i32 = 70;

/// Background panel color.
const BG: &str = "#0a0708";
/// Fill of an unlit segment (a barely-there ghost).
const OFF: &str = "#180503";
/// Red halo color of a lit segment.
const GLOW: &str = "#ff2412";
/// White-hot filament color at the center of a lit segment.
const CORE: &str = "#ffcdbd";

/// Builds a full SVG document rendering `text`, wrapping at `columns` digits.
///
/// `columns` of `None` lays the whole string out in a single row.
#[must_use]
pub fn render(text: &str, opts: RomOptions, columns: Option<usize>) -> String {
    let chars: Vec<char> = text.chars().collect();
    let cols = columns.unwrap_or(chars.len()).max(1);
    let rows = chars.len().div_ceil(cols).max(1);

    let content_w = i32::try_from(cols).unwrap_or(1) * CELL_W;
    let content_h = (i32::try_from(rows).unwrap_or(1) - 1) * ROW_PITCH + GLYPH_TOP;
    let width = content_w + 2 * MARGIN;
    let height = content_h + 2 * MARGIN;

    let mut off = String::new();
    let mut on = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let col = i32::try_from(i % cols).unwrap_or(0);
        let row = i32::try_from(i / cols).unwrap_or(0);
        let last_row = i32::try_from(rows).unwrap_or(1) - 1;
        let origin = Point {
            x: col * CELL_W,
            y: (last_row - row) * ROW_PITCH,
        };

        draw_digit(c, opts, origin, content_h, &mut off, &mut on);
    }

    document(width, height, &off, &on)
}

/// Draws one digit's segments into the off and on polygon buffers.
fn draw_digit(
    c: char,
    opts: RomOptions,
    origin: Point,
    content_h: i32,
    off: &mut String,
    on: &mut String,
) {
    let lit = mask(c, opts).unwrap_or(0);
    for seg in Segment::ALL {
        let points = seg.polygon();
        let target = if lit & seg.bit() != 0 {
            &mut *on
        } else {
            &mut *off
        };

        write_polygon(target, &points, origin, content_h);
    }
}

/// Writes one `<polygon>` element, flipping font space into SVG space.
fn write_polygon(out: &mut String, points: &[Point], origin: Point, content_h: i32) {
    out.push_str("<polygon points=\"");
    for (i, p) in points.iter().enumerate() {
        if i != 0 {
            out.push(' ');
        }

        let x = origin.x + p.x + MARGIN;
        let y = MARGIN + content_h - (origin.y + p.y);
        let _ = write!(out, "{x},{y}");
    }
    out.push_str("\"/>");
}

/// Wraps the polygon groups in a complete SVG document.
fn document(width: i32, height: i32, off: &str, on: &str) -> String {
    let mut svg = String::new();
    let _ = write!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} {height}\" \
         width=\"{width}\" height=\"{height}\" style=\"background:{BG}\">"
    );
    svg.push_str(
        "<defs>\
         <filter id=\"glow\" x=\"-60%\" y=\"-60%\" width=\"220%\" height=\"220%\">\
         <feGaussianBlur stdDeviation=\"4\" result=\"a\"/>\
         <feGaussianBlur stdDeviation=\"11\" result=\"b\"/>\
         <feGaussianBlur stdDeviation=\"26\" result=\"c\"/>\
         <feGaussianBlur stdDeviation=\"46\" result=\"d\"/>\
         <feMerge>\
         <feMergeNode in=\"d\"/><feMergeNode in=\"c\"/><feMergeNode in=\"b\"/>\
         <feMergeNode in=\"a\"/><feMergeNode in=\"b\"/><feMergeNode in=\"a\"/>\
         </feMerge></filter></defs>",
    );
    let _ = write!(
        svg,
        "<rect width=\"{width}\" height=\"{height}\" fill=\"{BG}\"/>"
    );
    let _ = write!(svg, "<g fill=\"{OFF}\" opacity=\"0.55\">{off}</g>");
    let _ = write!(svg, "<g fill=\"{GLOW}\" filter=\"url(#glow)\">{on}</g>");
    let _ = write!(svg, "<g fill=\"{CORE}\">{on}</g>");
    svg.push_str("</svg>");

    svg
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_draws_every_segment_plus_a_lit_core_layer() {
        let svg = render("AB", RomOptions::default(), None);
        let lit = mask('A', RomOptions::default()).unwrap_or(0).count_ones()
            + mask('B', RomOptions::default()).unwrap_or(0).count_ones();

        // Each digit draws 16 segments once; lit segments draw again as the core.
        let polygons = u32::try_from(svg.matches("<polygon").count()).unwrap_or(0);
        assert_eq!(
            polygons,
            32 + lit,
            "16 per digit plus a core layer for lit ones"
        );
        assert!(
            svg.contains("url(#glow)"),
            "lit group must use the glow filter"
        );
        assert!(svg.starts_with("<svg"), "document is a single SVG root");
    }
}
