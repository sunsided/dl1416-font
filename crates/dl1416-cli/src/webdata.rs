//! Exports the segment geometry and character ROM as JSON for the web app.
//!
//! The web app is plain HTML/CSS/SVG with no build step, so it reads this file
//! to learn the 16 segment polygons and the character-to-mask table. The data
//! comes from [`dl1416_core`], so the web lookalike matches the font.

use std::fmt::Write;

use dl1416_core::rom::{charset, mask, RomOptions};
use dl1416_core::segments::{Segment, ADVANCE, UNITS_PER_EM};

/// Builds the `segments.json` document for the given ROM options.
#[must_use]
pub fn build(opts: RomOptions) -> String {
    let mut out = String::new();
    out.push('{');

    let _ = write!(out, "\"unitsPerEm\":{UNITS_PER_EM},");
    let _ = write!(out, "\"advance\":{ADVANCE},");
    out.push_str("\"glyphTop\":700,");
    out.push_str("\"colors\":{\"bg\":\"#0a0708\",\"off\":\"#180503\",\"core\":\"#ffcdbd\",\"glow\":\"#ff2412\"},");

    write_segments(&mut out);
    out.push(',');
    write_masks(&mut out, opts);

    out.push('}');

    out
}

/// Writes the `"segments"` array: one entry per segment with its polygon.
fn write_segments(out: &mut String) {
    out.push_str("\"segments\":[");
    for (i, seg) in Segment::ALL.iter().enumerate() {
        if i != 0 {
            out.push(',');
        }

        let _ = write!(
            out,
            "{{\"name\":\"{}\",\"bit\":{},\"points\":[",
            seg.name(),
            seg.index()
        );
        for (j, p) in seg.polygon().iter().enumerate() {
            if j != 0 {
                out.push(',');
            }

            let _ = write!(out, "[{},{}]", p.x, p.y);
        }
        out.push_str("]}");
    }
    out.push(']');
}

/// Writes the `"masks"` object: code point (as a string) to 16-bit mask.
fn write_masks(out: &mut String, opts: RomOptions) {
    out.push_str("\"masks\":{");
    for (i, c) in charset(true).into_iter().enumerate() {
        if i != 0 {
            out.push(',');
        }

        let bits = mask(c, opts).unwrap_or(0);
        let _ = write!(out, "\"{}\":{}", u32::from(c), bits);
    }
    out.push('}');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_has_sixteen_segments_and_the_space_mask() {
        let json = build(RomOptions::default());
        assert_eq!(json.matches("\"name\":").count(), 16, "16 segment entries");
        assert!(json.contains("\"32\":0"), "space maps to an empty mask");
        assert!(json.contains("\"unitsPerEm\":1000"));
    }
}
