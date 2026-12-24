//! Glyph outlines built from the lit segments of a character.
//!
//! A glyph is the union of its lit segment polygons. TrueType and CFF both fill
//! with the non-zero winding rule, and every segment polygon is wound the same
//! way (clockwise), so overlapping segments simply merge. No boolean union step
//! is needed.

use crate::rom::{segments_for, RomOptions};
use crate::segments::Point;

/// The filled contours of one glyph, each a closed clockwise polygon.
///
/// The space character and any unmapped character produce zero contours.
#[derive(Debug, Clone, Default)]
pub struct Glyph {
    /// The closed contours that fill the glyph.
    pub contours: Vec<Vec<Point>>,
}

impl Glyph {
    /// Builds the glyph for `c`, or `None` if `c` is not in the ROM.
    #[must_use]
    pub fn for_char(c: char, opts: RomOptions) -> Option<Self> {
        let segs = segments_for(c, opts)?;
        let contours = segs.iter().map(|s| s.polygon()).collect();

        Some(Self { contours })
    }

    /// Returns `true` when the glyph has no contours (blank, like space).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.contours.is_empty()
    }

    /// The total number of points across every contour.
    #[must_use]
    pub fn point_count(&self) -> usize {
        self.contours.iter().map(Vec::len).sum()
    }

    /// The tight bounding box as `(x_min, y_min, x_max, y_max)`.
    ///
    /// Returns `None` for an empty glyph, which has no extent.
    #[must_use]
    pub fn bounds(&self) -> Option<(i32, i32, i32, i32)> {
        let mut pts = self.contours.iter().flatten();
        let first = pts.next()?;

        let mut bounds = (first.x, first.y, first.x, first.y);
        for p in pts {
            bounds.0 = bounds.0.min(p.x);
            bounds.1 = bounds.1.min(p.y);
            bounds.2 = bounds.2.max(p.x);
            bounds.3 = bounds.3.max(p.y);
        }

        Some(bounds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn space_is_empty() {
        let glyph = Glyph::for_char(' ', RomOptions::default()).expect("space is mapped");
        assert!(glyph.is_empty(), "space must have no contours");
        assert_eq!(glyph.point_count(), 0);
    }

    #[test]
    fn digit_eight_has_ten_segments() {
        let glyph = Glyph::for_char('8', RomOptions::default()).expect("'8' is mapped");
        assert_eq!(glyph.contours.len(), 10, "'8' lights ten segments");

        let (x0, y0, x1, y1) = glyph.bounds().expect("'8' has extent");
        assert!(x0 < x1 && y0 < y1, "bounds must be non-degenerate");
    }
}
