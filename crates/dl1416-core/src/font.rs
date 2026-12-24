//! Font assembly shared by the TrueType, WOFF, WOFF2, and OTF encoders.
//!
//! A [`Font`] holds the ordered glyphs (index 0 is `.notdef`), one advance
//! width (the display is monospaced), and the names and metrics. Each encoder
//! submodule turns this into bytes:
//!
//! ```mermaid
//! flowchart LR
//!   Font --> ttf[ttf_bytes]
//!   Font --> otf[otf_bytes]
//!   ttf --> woff[woff_bytes]
//!   ttf --> woff2[woff2_bytes]
//! ```

pub mod otf;
pub mod ttf;
pub mod woff;
pub mod woff2;

use crate::glyph::Glyph;
use crate::rom::{charset, RomOptions, NATIVE_FIRST};
use crate::segments::{Point, ADVANCE, UNITS_PER_EM};

/// A four-byte SFNT table tag.
pub(crate) type Tag = [u8; 4];

/// Distance from the baseline to the top of the design, in font units.
const ASCENDER: i16 = 760;
/// Distance from the baseline to the bottom of the design, in font units.
const DESCENDER: i16 = -80;
/// Height of the uppercase letters, in font units.
const CAP_HEIGHT: i16 = 700;
/// Nominal x-height (top of the lowercase band), in font units.
const X_HEIGHT: i16 = 350;

/// One glyph in the font, with its horizontal metrics.
pub(crate) struct GlyphRecord {
    /// The filled outline of the glyph.
    pub glyph: Glyph,
    /// The horizontal advance width, in font units.
    pub advance: u16,
    /// The left side bearing, in font units.
    pub lsb: i16,
}

/// A complete DL1416 font, ready to encode.
pub struct Font {
    /// The glyphs, in glyph-id order. Index 0 is always `.notdef`.
    records: Vec<GlyphRecord>,
    /// The character-to-glyph-id map, sorted by character.
    cmap: Vec<(char, u16)>,
    /// The font family name, such as `"DL1416"`.
    family: String,
    /// The last mapped character, for the `OS/2` range fields.
    last_char: char,
    /// The font bounding box as `(x_min, y_min, x_max, y_max)`.
    bbox: (i16, i16, i16, i16),
}

impl Font {
    /// Builds a font for the given ROM options and character scope.
    ///
    /// With `extended` true the designed `0x60`..=`0x7F` set is included; with
    /// it false only the native `0x20`..=`0x5F` set is emitted.
    ///
    /// # Panics
    ///
    /// Panics only if the character set exceeds `u16::MAX` glyphs, which the
    /// fixed ROM can never reach.
    #[must_use]
    pub fn build(opts: RomOptions, extended: bool, family: impl Into<String>) -> Self {
        let chars = charset(extended);
        let last_char = chars.last().copied().unwrap_or(NATIVE_FIRST);

        let mut records = Vec::with_capacity(chars.len() + 1);
        records.push(notdef_record());

        let mut cmap = Vec::with_capacity(chars.len());
        for (i, &c) in chars.iter().enumerate() {
            let glyph = Glyph::for_char(c, opts).unwrap_or_default();
            let lsb = glyph.bounds().map_or(0, |b| clamp_i16(b.0));
            let gid = u16::try_from(i + 1).expect("glyph count stays well under u16::MAX");

            records.push(GlyphRecord {
                glyph,
                advance: advance_width(),
                lsb,
            });
            cmap.push((c, gid));
        }

        let bbox = font_bbox(&records);

        Self {
            records,
            cmap,
            family: family.into(),
            last_char,
            bbox,
        }
    }

    /// The number of glyphs, including `.notdef`.
    #[must_use]
    pub fn glyph_count(&self) -> usize {
        self.records.len()
    }

    /// The number of glyphs as a `u16` for the font tables.
    fn num_glyphs(&self) -> u16 {
        u16::try_from(self.records.len()).expect("glyph count stays well under u16::MAX")
    }

    /// Builds the shared tables common to the TrueType and CFF flavors.
    ///
    /// `cff` selects the `maxp` version and the `head` loca format. The glyph
    /// outline tables (`glyf`/`loca` or `CFF `) are added by the caller.
    fn common_tables(&self, cff: bool) -> Vec<(Tag, Vec<u8>)> {
        vec![
            (*b"cmap", self.build_cmap()),
            (*b"head", self.build_head(cff)),
            (*b"hhea", self.build_hhea()),
            (*b"hmtx", self.build_hmtx()),
            (*b"maxp", self.build_maxp(cff)),
            (*b"name", self.build_name()),
            (*b"OS/2", self.build_os2()),
            (*b"post", Self::build_post()),
        ]
    }

    /// Builds the `head` table. `cff` sets `indexToLocFormat` to long (0) form.
    fn build_head(&self, cff: bool) -> Vec<u8> {
        let mut b = Buf::new();
        b.u16(1); // majorVersion
        b.u16(0); // minorVersion
        b.u32(0x0001_0000); // fontRevision 1.0 (Fixed)
        b.u32(0); // checkSumAdjustment, patched after assembly
        b.u32(0x5F0F_3CF5); // magicNumber
        b.u16(0b0000_0000_0000_1011); // flags: baseline at 0, lsb at 0, integer ppem
        b.u16(u16::try_from(UNITS_PER_EM).expect("em fits u16"));
        b.u32(0); // created, high
        b.u32(0); // created, low (1904 epoch; left at zero)
        b.u32(0); // modified, high
        b.u32(0); // modified, low
        b.i16(self.bbox.0);
        b.i16(self.bbox.1);
        b.i16(self.bbox.2);
        b.i16(self.bbox.3);
        b.u16(0); // macStyle
        b.u16(8); // lowestRecPPEM
        b.i16(2); // fontDirectionHint
        b.i16(i16::from(!cff)); // indexToLocFormat: long loca (1) for glyf, 0 for CFF
        b.i16(0); // glyphDataFormat

        b.into_vec()
    }

    /// Builds the `hhea` horizontal header table.
    fn build_hhea(&self) -> Vec<u8> {
        let max_extent = self.bbox.2;

        let mut b = Buf::new();
        b.u32(0x0001_0000); // version 1.0
        b.i16(ASCENDER);
        b.i16(DESCENDER);
        b.i16(0); // lineGap
        b.u16(advance_width()); // advanceWidthMax
        b.i16(self.min_lsb()); // minLeftSideBearing
        b.i16(0); // minRightSideBearing
        b.i16(max_extent); // xMaxExtent
        b.i16(1); // caretSlopeRise
        b.i16(0); // caretSlopeRun
        b.i16(0); // caretOffset
        b.i16(0); // reserved x4
        b.i16(0);
        b.i16(0);
        b.i16(0);
        b.i16(0); // metricDataFormat
        b.u16(self.num_glyphs()); // numberOfHMetrics

        b.into_vec()
    }

    /// The smallest left side bearing across the glyphs.
    fn min_lsb(&self) -> i16 {
        self.records.iter().map(|r| r.lsb).min().unwrap_or(0)
    }

    /// Builds the `maxp` table. `cff` selects the 0.5 version (CFF has no glyf).
    fn build_maxp(&self, cff: bool) -> Vec<u8> {
        let mut b = Buf::new();
        if cff {
            b.u32(0x0000_5000); // version 0.5
            b.u16(self.num_glyphs());

            return b.into_vec();
        }

        let max_points = self
            .records
            .iter()
            .map(|r| u16::try_from(r.glyph.point_count()).unwrap_or(u16::MAX))
            .max()
            .unwrap_or(0);
        let max_contours = self
            .records
            .iter()
            .map(|r| u16::try_from(r.glyph.contours.len()).unwrap_or(u16::MAX))
            .max()
            .unwrap_or(0);

        b.u32(0x0001_0000); // version 1.0
        b.u16(self.num_glyphs());
        b.u16(max_points);
        b.u16(max_contours);
        b.u16(0); // maxCompositePoints
        b.u16(0); // maxCompositeContours
        b.u16(1); // maxZones
        b.u16(0); // maxTwilightPoints
        b.u16(0); // maxStorage
        b.u16(0); // maxFunctionDefs
        b.u16(0); // maxInstructionDefs
        b.u16(0); // maxStackElements
        b.u16(0); // maxSizeOfInstructions
        b.u16(0); // maxComponentElements
        b.u16(0); // maxComponentDepth

        b.into_vec()
    }

    /// Builds the `hmtx` horizontal metrics table (one record per glyph).
    fn build_hmtx(&self) -> Vec<u8> {
        let mut b = Buf::new();
        for r in &self.records {
            b.u16(r.advance);
            b.i16(r.lsb);
        }

        b.into_vec()
    }

    /// Builds a `cmap` table with one Unicode BMP format-4 subtable.
    fn build_cmap(&self) -> Vec<u8> {
        let subtable = self.build_cmap_format4();
        let num_encodings: u16 = 2;
        let subtable_offset = 4 + u32::from(num_encodings) * 8;

        let mut b = Buf::new();
        b.u16(0); // version
        b.u16(num_encodings);
        b.u16(3); // platform Windows
        b.u16(1); // encoding Unicode BMP
        b.u32(subtable_offset);
        b.u16(0); // platform Unicode
        b.u16(3); // encoding Unicode BMP
        b.u32(subtable_offset);
        b.extend(&subtable);

        b.into_vec()
    }

    /// Builds the format-4 `cmap` subtable from the character map.
    fn build_cmap_format4(&self) -> Vec<u8> {
        let mut segments = contiguous_segments(&self.cmap);
        segments.push(CmapSegment {
            start: 0xFFFF,
            end: 0xFFFF,
            delta: 1,
        });

        let seg_count = u16::try_from(segments.len()).expect("few cmap segments");
        let seg_count_x2 = seg_count * 2;
        let entry_selector = seg_count.ilog2();
        let search_range = 2 * (1u16 << entry_selector);
        let range_shift = seg_count_x2 - search_range;

        let mut b = Buf::new();
        b.u16(4); // format
        b.u16(0); // length, patched below
        b.u16(0); // language
        b.u16(seg_count_x2);
        b.u16(search_range);
        b.u16(u16::try_from(entry_selector).expect("tiny value"));
        b.u16(range_shift);
        for s in &segments {
            b.u16(s.end);
        }
        b.u16(0); // reservedPad
        for s in &segments {
            b.u16(s.start);
        }
        for s in &segments {
            b.i16(s.delta);
        }
        for _ in &segments {
            b.u16(0); // idRangeOffset
        }

        let mut bytes = b.into_vec();
        let len = u16::try_from(bytes.len()).expect("cmap subtable fits u16");
        bytes[2..4].copy_from_slice(&len.to_be_bytes());

        bytes
    }

    /// Builds the `name` table with the Windows Unicode name records.
    fn build_name(&self) -> Vec<u8> {
        let full = format!("{} Regular", self.family);
        let unique = format!("DL1416;{}", self.family);
        let postscript = format!("{}-Regular", self.family.replace(' ', ""));
        let entries: [(u16, &str); 6] = [
            (1, &self.family),
            (2, "Regular"),
            (3, &unique),
            (4, &full),
            (5, "Version 1.000"),
            (6, &postscript),
        ];

        let mut records = Buf::new();
        let mut strings = Buf::new();
        for (name_id, value) in entries {
            let utf16: Vec<u8> = value.encode_utf16().flat_map(u16::to_be_bytes).collect();
            let offset = u16::try_from(strings.len()).expect("name strings fit u16");
            let length = u16::try_from(utf16.len()).expect("one name fits u16");

            records.u16(3); // platform Windows
            records.u16(1); // encoding Unicode BMP
            records.u16(0x0409); // language US English
            records.u16(name_id);
            records.u16(length);
            records.u16(offset);
            strings.extend(&utf16);
        }

        let count = u16::try_from(entries.len()).expect("six records");
        let string_offset = 6 + count * 12;

        let mut b = Buf::new();
        b.u16(0); // format
        b.u16(count);
        b.u16(string_offset);
        b.extend(&records.into_vec());
        b.extend(&strings.into_vec());

        b.into_vec()
    }

    /// Builds a version-4 `OS/2` table.
    fn build_os2(&self) -> Vec<u8> {
        let first = u16::try_from(u32::from(NATIVE_FIRST)).expect("0x20 fits u16");
        let last = u16::try_from(u32::from(self.last_char)).expect("code point fits u16");

        let mut b = Buf::new();
        b.u16(4); // version
        b.i16(i16::try_from(ADVANCE).expect("advance fits i16")); // xAvgCharWidth
        b.u16(400); // usWeightClass (normal)
        b.u16(5); // usWidthClass (medium)
        b.u16(0); // fsType (installable)
        b.i16(650); // ySubscriptXSize
        b.i16(600); // ySubscriptYSize
        b.i16(0); // ySubscriptXOffset
        b.i16(75); // ySubscriptYOffset
        b.i16(650); // ySuperscriptXSize
        b.i16(600); // ySuperscriptYSize
        b.i16(0); // ySuperscriptXOffset
        b.i16(350); // ySuperscriptYOffset
        b.i16(50); // yStrikeoutSize
        b.i16(315); // yStrikeoutPosition
        b.i16(0); // sFamilyClass
        b.extend(&[2, 11, 6, 9, 0, 0, 0, 0, 0, 0]); // PANOSE: monospaced Latin text
        b.u32(0b11); // ulUnicodeRange1: Basic Latin + Latin-1
        b.u32(0);
        b.u32(0);
        b.u32(0);
        b.extend(b"DL16"); // achVendID
        b.u16(0x0040); // fsSelection: REGULAR
        b.u16(first); // usFirstCharIndex
        b.u16(last); // usLastCharIndex
        b.i16(ASCENDER); // sTypoAscender
        b.i16(DESCENDER); // sTypoDescender
        b.i16(0); // sTypoLineGap
        b.u16(u16::try_from(ASCENDER).expect("ascender positive")); // usWinAscent
        b.u16(u16::try_from(-DESCENDER).expect("descent positive")); // usWinDescent
        b.u32(1); // ulCodePageRange1: Latin 1
        b.u32(0);
        b.i16(X_HEIGHT); // sxHeight
        b.i16(CAP_HEIGHT); // sCapHeight
        b.u16(0); // usDefaultChar
        b.u16(first); // usBreakChar (space)
        b.u16(1); // usMaxContext

        b.into_vec()
    }

    /// Builds a version-3 `post` table (no glyph names, fixed pitch).
    fn build_post() -> Vec<u8> {
        let mut b = Buf::new();
        b.u32(0x0003_0000); // version 3.0
        b.u32(0); // italicAngle
        b.i16(-DESCENDER); // underlinePosition
        b.i16(50); // underlineThickness
        b.u32(1); // isFixedPitch (monospaced)
        b.u32(0); // minMemType42
        b.u32(0); // maxMemType42
        b.u32(0); // minMemType1
        b.u32(0); // maxMemType1

        b.into_vec()
    }
}

/// The advance width shared by every glyph, as a `u16`.
fn advance_width() -> u16 {
    u16::try_from(ADVANCE).expect("advance fits u16")
}

/// Clamps a design-unit coordinate into `i16` range for a metric field.
fn clamp_i16(v: i32) -> i16 {
    i16::try_from(v.clamp(i32::from(i16::MIN), i32::from(i16::MAX))).expect("clamped to i16 range")
}

/// Builds the `.notdef` glyph: a hollow rectangle over the lit area.
fn notdef_record() -> GlyphRecord {
    let outer = vec![
        Point { x: 60, y: 0 },
        Point { x: 60, y: 700 },
        Point { x: 440, y: 700 },
        Point { x: 440, y: 0 },
    ];
    let inner = vec![
        Point { x: 110, y: 50 },
        Point { x: 390, y: 50 },
        Point { x: 390, y: 650 },
        Point { x: 110, y: 650 },
    ];

    GlyphRecord {
        glyph: Glyph {
            contours: vec![outer, inner],
        },
        advance: advance_width(),
        lsb: 60,
    }
}

/// Computes the font bounding box across every glyph.
fn font_bbox(records: &[GlyphRecord]) -> (i16, i16, i16, i16) {
    let mut bbox = (0i32, 0i32, 0i32, 0i32);
    let mut seen = false;
    for r in records {
        if let Some((x0, y0, x1, y1)) = r.glyph.bounds() {
            if seen {
                bbox = (
                    bbox.0.min(x0),
                    bbox.1.min(y0),
                    bbox.2.max(x1),
                    bbox.3.max(y1),
                );
            } else {
                bbox = (x0, y0, x1, y1);
                seen = true;
            }
        }
    }

    (
        clamp_i16(bbox.0),
        clamp_i16(bbox.1),
        clamp_i16(bbox.2),
        clamp_i16(bbox.3),
    )
}

/// A single `cmap` format-4 segment of contiguous codes and glyph ids.
struct CmapSegment {
    /// First character code in the segment.
    start: u16,
    /// Last character code in the segment.
    end: u16,
    /// Value added to a code to get its glyph id (modulo 2^16).
    delta: i16,
}

/// Groups a sorted character map into runs where code and glyph id both step
/// by one.
fn contiguous_segments(cmap: &[(char, u16)]) -> Vec<CmapSegment> {
    let mut segments = Vec::new();
    let mut iter = cmap.iter().copied();
    let Some((first_char, first_gid)) = iter.next() else {
        return segments;
    };

    let mut run_start = first_char as u32;
    let mut run_start_gid = first_gid;
    let mut prev = first_char as u32;
    let mut prev_gid = first_gid;

    for (c, gid) in iter {
        let code = c as u32;
        if code == prev + 1 && gid == prev_gid + 1 {
            prev = code;
            prev_gid = gid;

            continue;
        }

        segments.push(segment(run_start, prev, run_start_gid));
        run_start = code;
        run_start_gid = gid;
        prev = code;
        prev_gid = gid;
    }

    segments.push(segment(run_start, prev, run_start_gid));

    segments
}

/// Builds one [`CmapSegment`] from a code run and its first glyph id.
fn segment(start: u32, end: u32, start_gid: u16) -> CmapSegment {
    let code = u16::try_from(start).expect("BMP code point");

    // `idDelta` is defined modulo 2^16, so a wrapping narrow is the semantics.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "idDelta is a 16-bit modular value"
    )]
    let delta = (i32::from(start_gid) - i32::from(code)) as i16;

    CmapSegment {
        start: code,
        end: u16::try_from(end).expect("BMP code point"),
        delta,
    }
}

/// A growable big-endian byte buffer for font tables.
pub(crate) struct Buf {
    /// The accumulated bytes.
    bytes: Vec<u8>,
}

impl Buf {
    /// Creates an empty buffer.
    pub(crate) fn new() -> Self {
        Self { bytes: Vec::new() }
    }

    /// The current length in bytes.
    pub(crate) fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Appends one byte.
    pub(crate) fn u8(&mut self, v: u8) {
        self.bytes.push(v);
    }

    /// Appends a big-endian `u16`.
    pub(crate) fn u16(&mut self, v: u16) {
        self.bytes.extend_from_slice(&v.to_be_bytes());
    }

    /// Appends a big-endian `i16`.
    pub(crate) fn i16(&mut self, v: i16) {
        self.bytes.extend_from_slice(&v.to_be_bytes());
    }

    /// Appends a big-endian `u32`.
    pub(crate) fn u32(&mut self, v: u32) {
        self.bytes.extend_from_slice(&v.to_be_bytes());
    }

    /// Appends a raw byte slice.
    pub(crate) fn extend(&mut self, data: &[u8]) {
        self.bytes.extend_from_slice(data);
    }

    /// Consumes the buffer and returns the bytes.
    pub(crate) fn into_vec(self) -> Vec<u8> {
        self.bytes
    }
}

/// Rounds a length up to the next multiple of four.
pub(crate) fn pad4(len: usize) -> usize {
    (len + 3) & !3
}

/// The SFNT table checksum: the big-endian `u32` sum over the zero-padded data.
pub(crate) fn table_checksum(data: &[u8]) -> u32 {
    let mut sum = 0u32;
    let mut i = 0;
    while i < data.len() {
        let mut word = [0u8; 4];
        let n = (data.len() - i).min(4);
        word[..n].copy_from_slice(&data[i..i + n]);
        sum = sum.wrapping_add(u32::from_be_bytes(word));
        i += 4;
    }

    sum
}

/// Assembles an SFNT font from its tables.
///
/// Tables are sorted by tag, laid out on four-byte boundaries, and the `head`
/// table `checkSumAdjustment` is patched to make the whole-file checksum valid.
/// Returns the font bytes and the sorted tables with the patched `head`, so the
/// WOFF encoders can reuse the exact same table bytes.
pub(crate) fn assemble_sfnt(
    flavor: u32,
    mut tables: Vec<(Tag, Vec<u8>)>,
) -> (Vec<u8>, Vec<(Tag, Vec<u8>)>) {
    tables.sort_by_key(|(tag, _)| *tag);

    let num_tables = u16::try_from(tables.len()).expect("few tables");
    let entry_selector = u32::from(num_tables).ilog2();
    let search_range = (1u16 << entry_selector) * 16;
    let range_shift = num_tables * 16 - search_range;

    let dir_size = 12 + usize::from(num_tables) * 16;
    let mut data_offset = dir_size;
    let mut records = Vec::with_capacity(tables.len());
    for (tag, bytes) in &tables {
        let checksum = table_checksum(bytes);
        records.push((*tag, checksum, data_offset, bytes.len()));
        data_offset += pad4(bytes.len());
    }

    let mut b = Buf::new();
    b.u32(flavor);
    b.u16(num_tables);
    b.u16(search_range);
    b.u16(u16::try_from(entry_selector).expect("tiny value"));
    b.u16(range_shift);
    for (tag, checksum, offset, length) in &records {
        b.extend(tag);
        b.u32(*checksum);
        b.u32(u32::try_from(*offset).expect("font smaller than 4 GiB"));
        b.u32(u32::try_from(*length).expect("table smaller than 4 GiB"));
    }
    for (_, bytes) in &tables {
        b.extend(bytes);
        for _ in bytes.len()..pad4(bytes.len()) {
            b.u8(0);
        }
    }

    let mut font = b.into_vec();
    patch_head_checksum(&mut font, &records, &mut tables);

    (font, tables)
}

/// Patches the `head` `checkSumAdjustment` field in the assembled font.
fn patch_head_checksum(
    font: &mut [u8],
    records: &[(Tag, u32, usize, usize)],
    tables: &mut [(Tag, Vec<u8>)],
) {
    let Some((_, _, head_offset, _)) = records.iter().find(|r| r.0 == *b"head") else {
        return;
    };

    let adjustment = 0xB1B0_AFBAu32.wrapping_sub(table_checksum(font));
    let field = head_offset + 8;
    font[field..field + 4].copy_from_slice(&adjustment.to_be_bytes());

    if let Some((_, bytes)) = tables.iter_mut().find(|t| t.0 == *b"head") {
        bytes[8..12].copy_from_slice(&adjustment.to_be_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notdef_is_first_and_hollow() {
        let font = Font::build(RomOptions::default(), true, "DL1416");
        assert_eq!(font.glyph_count(), 97, "notdef plus 96 extended glyphs");
        assert_eq!(font.records[0].glyph.contours.len(), 2, ".notdef is a ring");
    }

    #[test]
    fn cmap_segments_are_one_run_for_contiguous_sets() {
        let font = Font::build(RomOptions::default(), false, "DL1416");
        let segments = contiguous_segments(&font.cmap);
        assert_eq!(segments.len(), 1, "native set is one contiguous run");
        assert_eq!(segments[0].start, 0x20);
        assert_eq!(segments[0].end, 0x5F);
    }
}
