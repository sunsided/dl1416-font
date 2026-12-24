//! The DL1416 character ROM: which segments each character lights.
//!
//! The native set (`0x20`..=`0x5F`) follows the standard 16-segment ASCII
//! table, which matches the DL2416/DL1416 family font chart. The DL1416 has no
//! decimal point, so `.` is a half-width underscore (segment `D1`). With the
//! paren quirk on, `(` and `)` render as `<` and `>`, as the chip does.
//!
//! The extended set (`0x60`..=`0x7F`) is a designed extension in the same
//! 16-segment style, for codes the original chip never supported. Lowercase
//! letters are stylized approximations; several alias their uppercase form.
//!
//! Each arm lists the lit segments by name, so a glyph is easy to correct
//! against the datasheet in one line.

use crate::segments::Segment;

/// Options that change how a few characters map to segments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RomOptions {
    /// When `true`, `(` and `)` render as `<` and `>`, matching the DL1416 ROM.
    ///
    /// When `false`, they render as square brackets instead.
    pub paren_quirks: bool,
}

impl Default for RomOptions {
    /// Authentic defaults: the paren quirk is on.
    fn default() -> Self {
        Self { paren_quirks: true }
    }
}

/// First character of the native DL1416 set.
pub const NATIVE_FIRST: char = ' '; // 0x20
/// Last character of the native DL1416 set.
pub const NATIVE_LAST: char = '_'; // 0x5F
/// Last character of the designed extended set.
pub const EXTENDED_LAST: char = '\u{7F}';

/// Returns the characters this ROM can draw, in code-point order.
///
/// With `extended` false, only the native `0x20`..=`0x5F` set is returned.
#[must_use]
pub fn charset(extended: bool) -> Vec<char> {
    let last = if extended { EXTENDED_LAST } else { NATIVE_LAST };

    (u32::from(NATIVE_FIRST)..=u32::from(last))
        .filter_map(char::from_u32)
        .filter(|&c| segments_for(c, RomOptions::default()).is_some())
        .collect()
}

/// Returns the 16-bit segment mask for `c`, or `None` if it is not mapped.
///
/// Bit `i` is set when segment `Segment::ALL[i]` is lit.
#[must_use]
pub fn mask(c: char, opts: RomOptions) -> Option<u16> {
    segments_for(c, opts).map(|segs| segs.iter().fold(0u16, |acc, s| acc | s.bit()))
}

/// Returns the lit segments for `c`, or `None` if it is not mapped.
#[must_use]
pub fn segments_for(c: char, opts: RomOptions) -> Option<&'static [Segment]> {
    // The two paren glyphs depend on the quirk option, so handle them first.
    match c {
        '(' => {
            return Some(if opts.paren_quirks {
                &[Segment::J, Segment::K]
            } else {
                &[Segment::A1, Segment::F, Segment::E, Segment::D1]
            });
        }
        ')' => {
            return Some(if opts.paren_quirks {
                &[Segment::H, Segment::M]
            } else {
                &[Segment::A2, Segment::B, Segment::C, Segment::D2]
            });
        }
        _ => {}
    }

    native_or_extended(c)
}

/// Returns the fixed segment list for `c`, independent of any option.
#[expect(
    clippy::match_same_arms,
    reason = "one arm per character keeps the ROM table editable and documented"
)]
fn native_or_extended(c: char) -> Option<&'static [Segment]> {
    use Segment::{A1, A2, B, C, D1, D2, E, F, G1, G2, H, I, J, K, L, M};

    let segs: &'static [Segment] = match c {
        // Native punctuation (0x20..=0x2F).
        ' ' => &[],
        '!' => &[A2, D1, I, J], // Top-right triangle (A2, I, J) over the bottom-left bar.
        '"' => &[I, B],
        '#' => &[G1, G2, I, L, B, E],
        '$' => &[A1, A2, F, G1, G2, C, D1, D2, I, L],
        '%' => &[J, M, F, C],
        '&' => &[A1, A2, F, H, G1, E, D1, D2, K],
        '\'' => &[J],
        '*' => &[G1, G2, I, L, H, J, K, M],
        '+' => &[G1, G2, I, L],
        ',' => &[M],
        '-' => &[G1, G2],
        '.' => &[D1], // Half-width underscore: the DL1416 has no decimal point.
        '/' => &[J, M],
        // Digits (0x30..=0x39).
        '0' => &[A1, A2, B, C, D1, D2, E, F, J, M], // Slashed zero ("/" via J, M), distinct from 'O'.
        '1' => &[B, C],
        '2' => &[A1, A2, B, G1, G2, E, D1, D2],
        '3' => &[A1, A2, B, C, G1, G2, D1, D2],
        '4' => &[F, B, G1, G2, C],
        '5' => &[A1, A2, F, G1, G2, C, D1, D2],
        '6' => &[A1, A2, F, G1, G2, C, D1, D2, E],
        '7' => &[A1, A2, B, C],
        '8' => &[A1, A2, B, C, D1, D2, E, F, G1, G2],
        '9' => &[A1, A2, B, C, F, G1, G2, D1, D2],
        // Native symbols (0x3A..=0x40).
        ':' => &[I, L],
        ';' => &[I, L, M],
        '<' => &[J, K],
        '=' => &[G1, G2, D1, D2],
        '>' => &[H, M],
        '?' => &[A1, A2, B, G2, L],
        '@' => &[A1, A2, B, C, D1, D2, E, F, G1, I],
        // Uppercase letters (0x41..=0x5A).
        'A' => &[A1, A2, B, C, E, F, G1, G2],
        'B' => &[A1, A2, B, C, D1, D2, G1, G2, I, L],
        'C' => &[A1, A2, F, E, D1, D2],
        'D' => &[A1, A2, B, C, D1, D2, I, L],
        'E' => &[A1, A2, F, E, G1, G2, D1, D2],
        'F' => &[A1, A2, F, E, G1, G2],
        'G' => &[A1, A2, F, E, D1, D2, C, G2],
        'H' => &[F, E, B, C, G1, G2],
        'I' => &[A1, A2, I, L, D1, D2],
        'J' => &[B, C, D1, D2, E],
        'K' => &[F, E, G1, J, K],
        'L' => &[F, E, D1, D2],
        'M' => &[F, E, B, C, H, J],
        'N' => &[F, E, B, C, H, K],
        'O' => &[A1, A2, B, C, D1, D2, E, F],
        'P' => &[A1, A2, B, F, E, G1, G2],
        'Q' => &[A1, A2, B, C, D1, D2, E, F, K],
        'R' => &[A1, A2, B, F, E, G1, G2, K],
        'S' => &[A1, A2, F, G1, G2, C, D1, D2],
        'T' => &[A1, A2, I, L],
        'U' => &[F, E, B, C, D1, D2],
        'V' => &[F, E, M, J],
        'W' => &[F, E, B, C, M, K],
        'X' => &[H, J, K, M],
        'Y' => &[H, J, L],
        'Z' => &[A1, A2, J, M, D1, D2],
        // Native brackets and marks (0x5B..=0x5F).
        '[' => &[A1, F, E, D1],
        '\\' => &[H, K],
        ']' => &[A2, B, C, D2],
        '^' => &[H, J],
        '_' => &[D1, D2],
        // Designed extension (0x60..=0x7F).
        '`' => &[H],
        'a' => &[G1, E, D1, D2, K], // Open lower loop with a tail, so it is not a lowercase 'o'.
        'b' => &[F, E, G1, G2, C, D1, D2],
        'c' => &[E, G1, D1], // Half-width lower-left 'c': left edge, middle, bottom.
        'd' => &[B, C, G1, G2, E, D1, D2],
        'e' => &[E, G1, D1, M], // Lowercase 'c' shape with a diagonal, so it reads as 'e'.
        'f' => &[A1, A2, F, E, G1, G2],
        'g' => &[A1, A2, B, C, D2, F, G1, G2, K], // Lowercase 'y' tail (C, D2, K) with a closed top loop.
        'h' => &[F, E, G1, G2, C],
        'i' => &[L],
        'j' => &[C, D1, D2], // No left edge (E), so it reads as lowercase 'j'.
        'k' => &[F, E, G1, J, K],
        'l' => &[F, E],
        'm' => &[C, E, G1, G2, L], // Three legs (E, L, C) under the middle bar read as 'm'.
        'n' => &[E, G1, G2, C],
        'o' => &[G1, G2, C, E, D1, D2],
        'p' => &[A1, A2, B, F, E, G1, G2],
        'q' => &[A1, A2, B, C, F, G1, G2],
        'r' => &[G1, E],
        's' => &[G2, D2, K], // Small lower-right curve, a compact lowercase 's'.
        't' => &[F, E, G1, G2, D1],
        'u' => &[E, C, D1, D2],
        'v' => &[E, M], // Lower pair only (drop the top), so it is not uppercase 'V'.
        'w' => &[C, E, K, M], // Lower V (M, K) with outer verticals reads as lowercase 'w'.
        'x' => &[H, J, K, M],
        'y' => &[C, D2, K], // Lower-right hook with a tail, a compact lowercase 'y'.
        'z' => &[G1, D1, M], // Small lower-left curve, mirror of lowercase 's'.
        '{' => &[A2, G1, I, L, D2],
        '|' => &[I, L],
        '}' => &[A1, G2, I, L, D1],
        '~' => &[H, G1, G2, K],
        '\u{7F}' => &Segment::ALL, // All segments: a test and template glyph.
        _ => return None,
    };

    Some(segs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::segments::UNITS_PER_EM;

    #[test]
    fn whole_native_set_is_mapped() {
        let opts = RomOptions::default();
        for code in u32::from(NATIVE_FIRST)..=u32::from(NATIVE_LAST) {
            let c = char::from_u32(code).expect("native range is valid scalar values");
            assert!(mask(c, opts).is_some(), "native char {c:?} is unmapped");
        }
    }

    #[test]
    fn masks_fit_sixteen_bits_and_decode() {
        let opts = RomOptions::default();
        for c in charset(true) {
            let m = mask(c, opts).expect("charset only yields mapped chars");
            let segs = segments_for(c, opts).expect("charset only yields mapped chars");

            let rebuilt = segs.iter().fold(0u16, |acc, s| acc | s.bit());
            assert_eq!(m, rebuilt, "mask and segment list disagree for {c:?}");
        }
    }

    #[test]
    fn paren_quirk_matches_angle_brackets() {
        let quirky = RomOptions { paren_quirks: true };
        let clean = RomOptions {
            paren_quirks: false,
        };

        assert_eq!(
            mask('(', quirky),
            mask('<', quirky),
            "( must equal < with quirks"
        );
        assert_eq!(
            mask(')', quirky),
            mask('>', quirky),
            ") must equal > with quirks"
        );
        assert_ne!(
            mask('(', clean),
            mask('<', clean),
            "( must differ from < when clean"
        );
    }

    #[test]
    fn period_is_the_bottom_left_bar() {
        let m = mask('.', RomOptions::default()).expect("'.' is mapped");
        assert_eq!(m, Segment::D1.bit(), "'.' must be only segment D1");
    }

    #[test]
    fn del_lights_everything() {
        let m = mask('\u{7F}', RomOptions::default()).expect("DEL is mapped");
        assert_eq!(m, 0xFFFF, "DEL must light all 16 segments");
    }

    #[test]
    fn glyph_geometry_stays_in_the_em() {
        for c in charset(true) {
            for seg in segments_for(c, RomOptions::default()).expect("mapped") {
                for p in seg.polygon() {
                    assert!(
                        (0..=UNITS_PER_EM).contains(&p.x),
                        "{c:?} segment {seg:?} x out of range"
                    );
                }
            }
        }
    }
}
