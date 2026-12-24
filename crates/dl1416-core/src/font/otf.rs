//! A hand-written OTF encoder: an SFNT with a `CFF ` table.
//!
//! The `CFF ` table is built from scratch: a header, a Name INDEX, a Top DICT,
//! empty String and Global Subr INDEXes, a `CharStrings` INDEX of Type2
//! charstrings, and a small Private DICT. Glyphs are straight lines only, so a
//! charstring is a run of `rmoveto`/`rlineto` operators ended by `endchar`.
//!
//! The glyph order, metrics, and `cmap` come from the shared tables, so the OTF
//! renders the same glyphs as the TrueType build. A predefined `ISOAdobe`
//! charset is used; glyph lookup goes through `cmap`, so the charset names do
//! not affect rendering.

use super::{assemble_sfnt, Buf, Font, GlyphRecord};
use crate::segments::ADVANCE;

/// The SFNT `sfntVersion` for CFF-based OpenType fonts (`OTTO`).
const FLAVOR_CFF: u32 = 0x4F54_544F;

/// Type2 `rmoveto` operator.
const RMOVETO: u8 = 21;
/// Type2 `rlineto` operator.
const RLINETO: u8 = 5;
/// Type2 `endchar` operator.
const ENDCHAR: u8 = 14;

impl Font {
    /// Encodes the font as an OpenType/CFF (`.otf`) file.
    #[must_use]
    pub fn otf_bytes(&self) -> Vec<u8> {
        let mut tables = self.common_tables(true);
        tables.push((*b"CFF ", self.build_cff()));

        assemble_sfnt(FLAVOR_CFF, tables).0
    }

    /// Builds the whole `CFF ` table.
    fn build_cff(&self) -> Vec<u8> {
        let font_name = format!("{}-Regular", self.family.replace(' ', "")).into_bytes();
        let charstrings: Vec<Vec<u8>> = self.records.iter().map(charstring).collect();

        let private = build_private_dict();
        let private_size = i32::try_from(private.len()).expect("private dict is small");

        // The offset operands use the fixed int32 form, so the Top DICT length
        // does not depend on the offset values. Measure it, lay out the parts,
        // then rebuild the Top DICT with the real offsets.
        let header = [1u8, 0, 4, 1];
        let name_index = build_index(&[font_name]);
        let string_index = build_index(&[]);
        let gsubr_index = build_index(&[]);
        let charstrings_index = build_index(&charstrings);

        let probe = build_top_dict(self.bbox, 0, private_size, 0);
        let top_dict_index_len = build_index(&[probe]).len();

        let charstrings_offset = header.len()
            + name_index.len()
            + top_dict_index_len
            + string_index.len()
            + gsubr_index.len();
        let private_offset = charstrings_offset + charstrings_index.len();

        let top_dict = build_top_dict(
            self.bbox,
            i32::try_from(charstrings_offset).expect("offset fits i32"),
            private_size,
            i32::try_from(private_offset).expect("offset fits i32"),
        );
        let top_dict_index = build_index(&[top_dict]);

        let mut cff = Buf::new();
        cff.extend(&header);
        cff.extend(&name_index);
        cff.extend(&top_dict_index);
        cff.extend(&string_index);
        cff.extend(&gsubr_index);
        cff.extend(&charstrings_index);
        cff.extend(&private);

        cff.into_vec()
    }
}

/// Builds a CFF INDEX from its items (count, offsets, then data).
fn build_index(items: &[Vec<u8>]) -> Vec<u8> {
    let count = u16::try_from(items.len()).expect("few INDEX items");
    let mut b = Buf::new();
    b.u16(count);
    if items.is_empty() {
        return b.into_vec();
    }

    let mut offsets = Vec::with_capacity(items.len() + 1);
    let mut acc = 1usize;
    offsets.push(acc);
    for item in items {
        acc += item.len();
        offsets.push(acc);
    }

    let off_size = offset_size(acc);
    b.u8(off_size);
    for offset in &offsets {
        write_offset(&mut b, *offset, off_size);
    }
    for item in items {
        b.extend(item);
    }

    b.into_vec()
}

/// Returns the number of bytes needed to store the largest INDEX offset.
fn offset_size(max_offset: usize) -> u8 {
    match max_offset {
        0..=0xFF => 1,
        0x100..=0xFFFF => 2,
        0x1_0000..=0xFF_FFFF => 3,
        _ => 4,
    }
}

/// Writes an INDEX offset in `size` big-endian bytes.
fn write_offset(b: &mut Buf, offset: usize, size: u8) {
    let bytes = u32::try_from(offset)
        .expect("offset fits u32")
        .to_be_bytes();
    let start = 4 - usize::from(size);
    b.extend(&bytes[start..]);
}

/// Builds the Top DICT with the given bounding box and offsets.
///
/// Offsets use the int32 operand form so the encoded length is constant.
fn build_top_dict(
    bbox: (i16, i16, i16, i16),
    charstrings_offset: i32,
    private_size: i32,
    private_offset: i32,
) -> Vec<u8> {
    let mut b = Buf::new();

    dict_int(i32::from(bbox.0), &mut b);
    dict_int(i32::from(bbox.1), &mut b);
    dict_int(i32::from(bbox.2), &mut b);
    dict_int(i32::from(bbox.3), &mut b);
    b.u8(5); // FontBBox

    dict_int32(charstrings_offset, &mut b);
    b.u8(17); // CharStrings

    dict_int(private_size, &mut b);
    dict_int32(private_offset, &mut b);
    b.u8(18); // Private

    b.into_vec()
}

/// Builds a minimal Private DICT with the default and nominal widths.
fn build_private_dict() -> Vec<u8> {
    let mut b = Buf::new();
    dict_int(ADVANCE, &mut b);
    b.u8(20); // defaultWidthX
    dict_int(0, &mut b);
    b.u8(21); // nominalWidthX

    b.into_vec()
}

/// Encodes a Type2 charstring for one glyph.
///
/// The width is omitted, so it defaults to the Private DICT `defaultWidthX`.
/// The authoritative advance for OpenType comes from `hmtx` regardless.
fn charstring(record: &GlyphRecord) -> Vec<u8> {
    let mut b = Buf::new();
    if record.glyph.is_empty() {
        b.u8(ENDCHAR);

        return b.into_vec();
    }

    let mut cur = (0i32, 0i32);
    for contour in &record.glyph.contours {
        let Some((first, rest)) = contour.split_first() else {
            continue;
        };

        charstring_int(first.x - cur.0, &mut b);
        charstring_int(first.y - cur.1, &mut b);
        b.u8(RMOVETO);
        cur = (first.x, first.y);

        for p in rest {
            charstring_int(p.x - cur.0, &mut b);
            charstring_int(p.y - cur.1, &mut b);
            cur = (p.x, p.y);
        }
        b.u8(RLINETO);
    }
    b.u8(ENDCHAR);

    b.into_vec()
}

/// Encodes a Type2 integer operand.
fn charstring_int(v: i32, b: &mut Buf) {
    if (-107..=107).contains(&v) {
        b.u8(byte(v + 139));
    } else if (108..=1131).contains(&v) {
        let v = v - 108;
        b.u8(byte(v / 256 + 247));
        b.u8(byte(v % 256));
    } else if (-1131..=-108).contains(&v) {
        let v = -v - 108;
        b.u8(byte(v / 256 + 251));
        b.u8(byte(v % 256));
    } else {
        b.u8(28);
        b.i16(i16::try_from(v).expect("coordinate delta fits i16"));
    }
}

/// Encodes a CFF DICT integer operand (the same number forms as Type2, plus a
/// 32-bit form).
fn dict_int(v: i32, b: &mut Buf) {
    if (-107..=107).contains(&v) {
        b.u8(byte(v + 139));
    } else if (108..=1131).contains(&v) {
        let v = v - 108;
        b.u8(byte(v / 256 + 247));
        b.u8(byte(v % 256));
    } else if (-1131..=-108).contains(&v) {
        let v = -v - 108;
        b.u8(byte(v / 256 + 251));
        b.u8(byte(v % 256));
    } else {
        dict_int32(v, b);
    }
}

/// Encodes a CFF DICT integer in the fixed 32-bit form (operator 29).
fn dict_int32(v: i32, b: &mut Buf) {
    b.u8(29);
    b.extend(&v.to_be_bytes());
}

/// Narrows a small non-negative operand byte value to `u8`.
fn byte(v: i32) -> u8 {
    u8::try_from(v).expect("operand byte stays in 0..=255 by construction")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rom::RomOptions;

    #[test]
    fn otf_parses_and_outlines_glyphs() {
        let font = Font::build(RomOptions::default(), true, "DL1416");
        let bytes = font.otf_bytes();

        let face = ttf_parser::Face::parse(&bytes, 0).expect("generated OTF must parse");
        assert_eq!(usize::from(face.number_of_glyphs()), font.glyph_count());
        assert!(face.tables().cff.is_some(), "OTF must carry a CFF table");

        let gid = face.glyph_index('8').expect("glyph for 8");
        let mut counter = ContourCounter::default();
        face.outline_glyph(gid, &mut counter)
            .expect("'8' has an outline");
        assert_eq!(counter.contours, 10, "'8' lights ten segments");
        assert_eq!(face.glyph_hor_advance(gid), Some(500), "advance via hmtx");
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
