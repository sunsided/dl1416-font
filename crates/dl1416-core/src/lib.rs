//! Core library for the DL1416 16-segment display font and lookalike.
//!
//! This crate is the single source of truth for two things:
//!
//! - the vector geometry of the 16 segments ([`segments`]), and
//! - which segments each character lights ([`rom`]).
//!
//! Everything else is built from those: glyph outlines ([`glyph`]), the font
//! encoders ([`font`]) for TTF, WOFF, WOFF2, and OTF, and the data the CLI
//! exports for the SVG renderer and the web app.
#![forbid(unsafe_code)]

pub mod font;
pub mod glyph;
pub mod rom;
pub mod segments;

pub use glyph::Glyph;
pub use rom::{charset, mask, segments_for, RomOptions};
pub use segments::{Point, Segment, ADVANCE, UNITS_PER_EM};
