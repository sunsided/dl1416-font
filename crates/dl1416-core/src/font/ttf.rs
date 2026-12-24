//! TrueType (`glyf`/`loca`) encoding for a [`Font`](super::Font).
//!
//! Every glyph is a set of straight-line contours, so the `glyf` records hold
//! only on-curve points with 16-bit coordinate deltas. There are no composite
//! glyphs and no hinting instructions.

use super::{assemble_sfnt, pad4, Buf, Font, GlyphRecord, Tag};

/// The TrueType `sfntVersion` for `glyf`-based fonts.
const FLAVOR_TRUETYPE: u32 = 0x0001_0000;

/// Flag bit marking an on-curve point in a `glyf` contour.
const ON_CURVE: u8 = 0x01;

impl Font {
    /// Encodes the font as a TrueType (`.ttf`) file.
    #[must_use]
    pub fn ttf_bytes(&self) -> Vec<u8> {
        assemble_sfnt(FLAVOR_TRUETYPE, self.truetype_tables()).0
    }

    /// The TrueType flavor and its table set, with the `head` checksum patched.
    ///
    /// The WOFF encoders reuse this so their embedded tables match the SFNT.
    pub(crate) fn truetype_sfnt(&self) -> (u32, Vec<(Tag, Vec<u8>)>) {
        let (_, tables) = assemble_sfnt(FLAVOR_TRUETYPE, self.truetype_tables());

        (FLAVOR_TRUETYPE, tables)
    }

    /// Builds the full TrueType table set (common tables plus `glyf`/`loca`).
    fn truetype_tables(&self) -> Vec<(Tag, Vec<u8>)> {
        let (glyf, loca) = self.build_glyf_and_loca();
        let mut tables = self.common_tables(false);
        tables.push((*b"glyf", glyf));
        tables.push((*b"loca", loca));

        tables
    }

    /// Builds the `glyf` table and its long-format `loca` offset table.
    fn build_glyf_and_loca(&self) -> (Vec<u8>, Vec<u8>) {
        let mut glyf = Buf::new();
        let mut loca = Buf::new();

        for record in &self.records {
            let offset = u32::try_from(glyf.len()).expect("glyf stays under 4 GiB");
            loca.u32(offset);

            let bytes = encode_glyph(record);
            glyf.extend(&bytes);
            for _ in bytes.len()..pad4(bytes.len()) {
                glyf.u8(0);
            }
        }

        let end = u32::try_from(glyf.len()).expect("glyf stays under 4 GiB");
        loca.u32(end);

        (glyf.into_vec(), loca.into_vec())
    }
}

/// Encodes one glyph as a simple `glyf` record, or empty bytes if blank.
fn encode_glyph(record: &GlyphRecord) -> Vec<u8> {
    if record.glyph.is_empty() {
        return Vec::new();
    }

    let (x_min, y_min, x_max, y_max) = record.glyph.bounds().expect("non-empty glyph has bounds");

    let mut end_points = Vec::new();
    let mut running = 0u16;
    for contour in &record.glyph.contours {
        running += u16::try_from(contour.len()).expect("few points per contour");
        end_points.push(running - 1);
    }

    let mut b = Buf::new();
    b.i16(i16::try_from(record.glyph.contours.len()).expect("few contours"));
    b.i16(clamp(x_min));
    b.i16(clamp(y_min));
    b.i16(clamp(x_max));
    b.i16(clamp(y_max));
    for end in &end_points {
        b.u16(*end);
    }
    b.u16(0); // instructionLength

    let points: Vec<_> = record.glyph.contours.iter().flatten().collect();
    for _ in &points {
        b.u8(ON_CURVE);
    }

    let mut prev_x = 0i32;
    for p in &points {
        b.i16(delta(p.x, &mut prev_x));
    }
    let mut prev_y = 0i32;
    for p in &points {
        b.i16(delta(p.y, &mut prev_y));
    }

    b.into_vec()
}

/// Returns the delta from `prev` to `value`, updating `prev`.
///
/// Coordinates stay inside the em, so every delta fits in `i16`.
fn delta(value: i32, prev: &mut i32) -> i16 {
    let d = value - *prev;
    *prev = value;

    i16::try_from(d).expect("coordinate delta fits i16 inside the em")
}

/// Clamps a coordinate into `i16` range for a bounding-box field.
fn clamp(v: i32) -> i16 {
    i16::try_from(v.clamp(i32::from(i16::MIN), i32::from(i16::MAX))).expect("clamped")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rom::RomOptions;

    #[test]
    fn truetype_parses_and_maps_every_glyph() {
        let font = Font::build(RomOptions::default(), true, "DL1416");
        let bytes = font.ttf_bytes();

        let face = ttf_parser::Face::parse(&bytes, 0).expect("generated TTF must parse");
        assert_eq!(usize::from(face.number_of_glyphs()), font.glyph_count());
        assert_eq!(face.units_per_em(), 1000);

        for c in crate::rom::charset(true) {
            let gid = face
                .glyph_index(c)
                .unwrap_or_else(|| panic!("no glyph for {c:?}"));
            assert_eq!(face.glyph_hor_advance(gid), Some(500), "advance for {c:?}");
        }
    }

    #[test]
    fn digit_eight_has_outline_contours() {
        let font = Font::build(RomOptions::default(), false, "DL1416");
        let bytes = font.ttf_bytes();
        let face = ttf_parser::Face::parse(&bytes, 0).expect("TTF parses");

        let gid = face.glyph_index('8').expect("glyph for 8");
        let mut counter = ContourCounter::default();
        let bbox = face.outline_glyph(gid, &mut counter);
        assert!(bbox.is_some(), "'8' must produce an outline");
        assert_eq!(counter.contours, 10, "'8' lights ten segments");
    }

    /// Counts closed contours while walking a glyph outline.
    #[derive(Default)]
    struct ContourCounter {
        /// Number of `close` operations seen so far.
        contours: usize,
    }

    impl ttf_parser::OutlineBuilder for ContourCounter {
        fn move_to(&mut self, _x: f32, _y: f32) {}
        fn line_to(&mut self, _x: f32, _y: f32) {}
        fn quad_to(&mut self, _x1: f32, _y1: f32, _x: f32, _y: f32) {}
        fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _x: f32, _y: f32) {}
        fn close(&mut self) {
            self.contours += 1;
        }
    }
}
