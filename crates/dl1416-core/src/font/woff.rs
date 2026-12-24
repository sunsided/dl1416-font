//! WOFF 1.0 encoding: the SFNT tables, each zlib-compressed.
//!
//! WOFF keeps the SFNT table model but compresses every table on its own with
//! zlib. A table is stored uncompressed when compression does not shrink it.

use std::io::Write;

use flate2::write::ZlibEncoder;
use flate2::Compression;

use super::{pad4, table_checksum, Buf, Font, Tag};

/// Size in bytes of the WOFF header.
const HEADER_SIZE: usize = 44;
/// Size in bytes of one WOFF table directory entry.
const ENTRY_SIZE: usize = 20;

impl Font {
    /// Encodes the font as a WOFF 1.0 (`.woff`) file wrapping the TrueType data.
    #[must_use]
    pub fn woff_bytes(&self) -> Vec<u8> {
        let (flavor, tables) = self.truetype_sfnt();

        woff(flavor, &tables)
    }
}

/// Builds a WOFF file from an SFNT flavor and its tables.
fn woff(flavor: u32, tables: &[(Tag, Vec<u8>)]) -> Vec<u8> {
    let num_tables = u16::try_from(tables.len()).expect("few tables");
    let directory_size = HEADER_SIZE + tables.len() * ENTRY_SIZE;

    let total_sfnt_size =
        12 + tables.len() * 16 + tables.iter().map(|(_, b)| pad4(b.len())).sum::<usize>();

    let mut entries = Buf::new();
    let mut body = Vec::new();
    for (tag, bytes) in tables {
        let compressed = zlib(bytes);
        let stored = if compressed.len() < bytes.len() {
            compressed
        } else {
            bytes.clone()
        };

        let offset = directory_size + body.len();
        entries.extend(tag);
        entries.u32(u32::try_from(offset).expect("offset fits u32"));
        entries.u32(u32::try_from(stored.len()).expect("comp length fits u32"));
        entries.u32(u32::try_from(bytes.len()).expect("orig length fits u32"));
        entries.u32(table_checksum(bytes));

        body.extend_from_slice(&stored);
        body.resize(pad4(body.len()), 0);
    }

    let total_length = directory_size + body.len();

    let mut b = Buf::new();
    b.extend(b"wOFF");
    b.u32(flavor);
    b.u32(u32::try_from(total_length).expect("file fits u32"));
    b.u16(num_tables);
    b.u16(0); // reserved
    b.u32(u32::try_from(total_sfnt_size).expect("sfnt size fits u32"));
    b.u16(1); // majorVersion
    b.u16(0); // minorVersion
    b.u32(0); // metaOffset
    b.u32(0); // metaLength
    b.u32(0); // metaOrigLength
    b.u32(0); // privOffset
    b.u32(0); // privLength
    b.extend(&entries.into_vec());
    b.extend(&body);

    b.into_vec()
}

/// Compresses data with zlib at the default level.
fn zlib(data: &[u8]) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
    encoder
        .write_all(data)
        .expect("writing to an in-memory buffer never fails");

    encoder
        .finish()
        .expect("finishing an in-memory zlib stream never fails")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rom::RomOptions;

    #[test]
    fn woff_has_the_right_signature_and_table_count() {
        let font = Font::build(RomOptions::default(), true, "DL1416");
        let bytes = font.woff_bytes();

        assert_eq!(&bytes[0..4], b"wOFF", "WOFF signature");
        let num_tables = u16::from_be_bytes([bytes[12], bytes[13]]);
        assert_eq!(usize::from(num_tables), 10, "ten SFNT tables wrapped");

        let length = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        assert_eq!(length as usize, bytes.len(), "header length matches file");
    }
}
