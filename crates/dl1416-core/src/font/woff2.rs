//! WOFF2 encoding using the null transform plus whole-stream Brotli.
//!
//! WOFF2 can store `glyf` and `loca` in a packed transform, but the spec also
//! allows a null transform (the original table bytes). We use the null
//! transform for every table and Brotli-compress the concatenated table data as
//! one block. This keeps the encoder small while still producing a valid,
//! browser-loadable `.woff2` file.

use std::io::Write;

use brotli::CompressorWriter;

use super::{pad4, Buf, Font, Tag};

/// Size in bytes of the WOFF2 header.
const HEADER_SIZE: usize = 48;

/// The WOFF2 known-table tags, in index order. Index is the flags low 6 bits.
const KNOWN_TAGS: [&[u8; 4]; 14] = [
    b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name", b"OS/2", b"post", b"cvt ", b"fpgm",
    b"glyf", b"loca", b"prep", b"CFF ",
];

/// Known-table index of the `glyf` table (needs the null-transform marker).
const GLYF_INDEX: u8 = 10;
/// Known-table index of the `loca` table (needs the null-transform marker).
const LOCA_INDEX: u8 = 11;
/// Flags marker meaning a custom tag follows the flags byte.
const CUSTOM_TAG: u8 = 0x3F;
/// Transform-version bits for the null transform on `glyf`/`loca`.
const NULL_TRANSFORM: u8 = 3 << 6;

impl Font {
    /// Encodes the font as a WOFF2 (`.woff2`) file wrapping the TrueType data.
    #[must_use]
    pub fn woff2_bytes(&self) -> Vec<u8> {
        let (flavor, tables) = self.truetype_sfnt();

        woff2(flavor, &tables)
    }
}

/// Builds a WOFF2 file from an SFNT flavor and its tables.
fn woff2(flavor: u32, tables: &[(Tag, Vec<u8>)]) -> Vec<u8> {
    let num_tables = u16::try_from(tables.len()).expect("few tables");

    let mut directory = Buf::new();
    let mut raw = Vec::new();
    for (tag, bytes) in tables {
        write_directory_entry(&mut directory, *tag, bytes.len());
        raw.extend_from_slice(bytes);
    }

    let compressed = brotli(&raw);
    let total_sfnt_size =
        12 + tables.len() * 16 + tables.iter().map(|(_, b)| pad4(b.len())).sum::<usize>();

    let directory = directory.into_vec();
    let total_length = pad4(HEADER_SIZE + directory.len() + compressed.len());

    let mut b = Buf::new();
    b.extend(b"wOF2");
    b.u32(flavor);
    b.u32(u32::try_from(total_length).expect("file fits u32"));
    b.u16(num_tables);
    b.u16(0); // reserved
    b.u32(u32::try_from(total_sfnt_size).expect("sfnt size fits u32"));
    b.u32(u32::try_from(compressed.len()).expect("compressed size fits u32"));
    b.u16(1); // majorVersion
    b.u16(0); // minorVersion
    b.u32(0); // metaOffset
    b.u32(0); // metaLength
    b.u32(0); // metaOrigLength
    b.u32(0); // privOffset
    b.u32(0); // privLength
    b.extend(&directory);
    b.extend(&compressed);

    let mut bytes = b.into_vec();
    bytes.resize(total_length, 0);

    bytes
}

/// Writes one WOFF2 table directory entry for a null-transformed table.
fn write_directory_entry(dir: &mut Buf, tag: Tag, orig_length: usize) {
    match known_index(tag) {
        Some(index @ (GLYF_INDEX | LOCA_INDEX)) => dir.u8(index | NULL_TRANSFORM),
        Some(index) => dir.u8(index),
        None => {
            dir.u8(CUSTOM_TAG);
            dir.extend(&tag);
        }
    }

    uint_base128(u32::try_from(orig_length).expect("table fits u32"), dir);
}

/// Returns the WOFF2 known-table index for a tag, if it has one.
fn known_index(tag: Tag) -> Option<u8> {
    KNOWN_TAGS
        .iter()
        .position(|known| **known == tag)
        .map(|i| u8::try_from(i).expect("index below 64"))
}

/// Appends a value in WOFF2 `UIntBase128` form (big-endian base 128).
fn uint_base128(mut value: u32, out: &mut Buf) {
    let mut digits = [0u8; 5];
    let mut count = 0;
    loop {
        digits[count] = u8::try_from(value & 0x7F).expect("seven-bit digit");
        value >>= 7;
        count += 1;
        if value == 0 {
            break;
        }
    }

    for i in (0..count).rev() {
        let last = i == 0;
        out.u8(digits[i] | if last { 0 } else { 0x80 });
    }
}

/// Compresses data with Brotli at the maximum quality.
fn brotli(data: &[u8]) -> Vec<u8> {
    let mut writer = CompressorWriter::new(Vec::new(), 4096, 11, 22);
    writer
        .write_all(data)
        .expect("writing to an in-memory buffer never fails");

    writer.into_inner()
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;
    use crate::rom::RomOptions;

    #[test]
    fn woff2_header_is_well_formed() {
        let font = Font::build(RomOptions::default(), true, "DL1416");
        let bytes = font.woff2_bytes();

        assert_eq!(&bytes[0..4], b"wOF2", "WOFF2 signature");
        let length = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        assert_eq!(length as usize, bytes.len(), "header length matches file");
    }

    #[test]
    fn brotli_block_round_trips_to_the_table_data() {
        let font = Font::build(RomOptions::default(), false, "DL1416");
        let (_, tables) = font.truetype_sfnt();
        let expected: usize = tables.iter().map(|(_, b)| b.len()).sum();

        let raw: Vec<u8> = tables.iter().flat_map(|(_, b)| b.clone()).collect();
        let compressed = brotli(&raw);

        let mut out = Vec::new();
        brotli::Decompressor::new(compressed.as_slice(), 4096)
            .read_to_end(&mut out)
            .expect("our Brotli stream must decode");
        assert_eq!(out.len(), expected, "decoded table data length matches");
        assert_eq!(out, raw, "decoded table data matches the input");
    }
}
