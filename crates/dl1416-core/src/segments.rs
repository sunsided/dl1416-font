//! The 16 segments of a DL1416 digit: names, bit order, and vector geometry.
//!
//! All geometry is defined once here, in font design units with the Y axis
//! pointing up and the baseline at `y = 0`. The font encoders, the SVG
//! renderer, and the web exporter all read these polygons, so the glyph shapes
//! can never drift between the font and the lookalike.
//!
//! ```text
//!    A1   A2
//!   F  H I J  B      segment layout (one digit)
//!   F  H I J  B
//!    G1    G2
//!   E  M L K  C
//!   E  M L K  C
//!    D1   D2
//! ```

/// Font design units per em. The glyph box is laid out inside this grid.
pub const UNITS_PER_EM: i32 = 1000;

/// Left edge of the lit area, in design units.
const X_LEFT: i32 = 60;
/// Right edge of the lit area, in design units.
const X_RIGHT: i32 = 440;
/// Horizontal center of the lit area, in design units.
const X_CENTER: i32 = (X_LEFT + X_RIGHT) / 2;

/// Baseline (bottom of the lit area), in design units.
const Y_BOTTOM: i32 = 0;
/// Top of the lit area, in design units.
const Y_TOP: i32 = 700;
/// Vertical center of the lit area, in design units.
const Y_MID: i32 = (Y_BOTTOM + Y_TOP) / 2;

/// Full thickness of a straight bar, in design units.
///
/// The real DL1416 segments read as thin filaments, so the bars are narrow.
const THICK: i32 = 34;
/// Half of [`THICK`]. Also the 45-degree chamfer size on bar ends.
const HALF: i32 = THICK / 2;
/// Gap left between adjacent segments at a junction, in design units.
const GAP: i32 = 26;
/// Half thickness of a diagonal bar, in design units.
const DIAG_HALF: i32 = 14;

/// Horizontal advance width of every glyph, in design units.
///
/// The display is monospaced, so every glyph shares one advance. The lit area
/// spans `X_LEFT..=X_RIGHT`; the extra margin becomes the side bearings.
pub const ADVANCE: i32 = 500;

/// Centerline Y of the top horizontal bars (`A1`, `A2`).
const Y_TOP_BAR: i32 = Y_TOP - HALF;
/// Centerline Y of the bottom horizontal bars (`D1`, `D2`).
const Y_BOTTOM_BAR: i32 = Y_BOTTOM + HALF;
/// Centerline X of the left vertical bars (`F`, `E`).
const X_LEFT_BAR: i32 = X_LEFT + HALF;
/// Centerline X of the right vertical bars (`B`, `C`).
const X_RIGHT_BAR: i32 = X_RIGHT - HALF;

/// A point in font design units (Y axis up, baseline at `y = 0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    /// Horizontal position in design units.
    pub x: i32,
    /// Vertical position in design units.
    pub y: i32,
}

impl Point {
    /// Builds a point from its coordinates.
    #[must_use]
    const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// One of the 16 segments of a digit.
///
/// The names follow the common 16-segment convention: `A1`/`A2` top,
/// `B`/`C` right verticals, `D1`/`D2` bottom, `E`/`F` left verticals,
/// `G1`/`G2` middle, `H`/`I`/`J` the upper diagonals and center stem, and
/// `K`/`L`/`M` the lower ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Segment {
    /// Top-left horizontal bar.
    A1 = 0,
    /// Top-right horizontal bar.
    A2 = 1,
    /// Upper-right vertical bar.
    B = 2,
    /// Lower-right vertical bar.
    C = 3,
    /// Bottom-left horizontal bar.
    D1 = 4,
    /// Bottom-right horizontal bar.
    D2 = 5,
    /// Lower-left vertical bar.
    E = 6,
    /// Upper-left vertical bar.
    F = 7,
    /// Middle-left horizontal bar.
    G1 = 8,
    /// Middle-right horizontal bar.
    G2 = 9,
    /// Upper-left diagonal.
    H = 10,
    /// Upper-center vertical stem.
    I = 11,
    /// Upper-right diagonal.
    J = 12,
    /// Lower-right diagonal.
    K = 13,
    /// Lower-center vertical stem.
    L = 14,
    /// Lower-left diagonal.
    M = 15,
}

impl Segment {
    /// Every segment, in bit order (bit 0 to bit 15).
    pub const ALL: [Segment; 16] = [
        Segment::A1,
        Segment::A2,
        Segment::B,
        Segment::C,
        Segment::D1,
        Segment::D2,
        Segment::E,
        Segment::F,
        Segment::G1,
        Segment::G2,
        Segment::H,
        Segment::I,
        Segment::J,
        Segment::K,
        Segment::L,
        Segment::M,
    ];

    /// The bit index of this segment in a 16-bit mask (0 to 15).
    #[must_use]
    pub const fn index(self) -> u8 {
        self as u8
    }

    /// The single-bit mask for this segment.
    #[must_use]
    pub const fn bit(self) -> u16 {
        1u16 << self.index()
    }

    /// The short name of this segment, such as `"A1"` or `"G2"`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Segment::A1 => "A1",
            Segment::A2 => "A2",
            Segment::B => "B",
            Segment::C => "C",
            Segment::D1 => "D1",
            Segment::D2 => "D2",
            Segment::E => "E",
            Segment::F => "F",
            Segment::G1 => "G1",
            Segment::G2 => "G2",
            Segment::H => "H",
            Segment::I => "I",
            Segment::J => "J",
            Segment::K => "K",
            Segment::L => "L",
            Segment::M => "M",
        }
    }

    /// The filled polygon of this segment, as a closed contour.
    ///
    /// The vertices are wound clockwise in the Y-up design space, which is the
    /// filled-contour direction TrueType expects. The contour is implicitly
    /// closed from the last point back to the first.
    #[must_use]
    pub fn polygon(self) -> Vec<Point> {
        let raw = match self {
            Segment::A1 => hbar(X_LEFT_BAR, X_CENTER - GAP, Y_TOP_BAR),
            Segment::A2 => hbar(X_CENTER + GAP, X_RIGHT_BAR, Y_TOP_BAR),
            Segment::G1 => hbar(X_LEFT_BAR, X_CENTER - GAP, Y_MID),
            Segment::G2 => hbar(X_CENTER + GAP, X_RIGHT_BAR, Y_MID),
            Segment::D1 => hbar(X_LEFT_BAR, X_CENTER - GAP, Y_BOTTOM_BAR),
            Segment::D2 => hbar(X_CENTER + GAP, X_RIGHT_BAR, Y_BOTTOM_BAR),
            Segment::F => vbar(Y_MID + GAP, Y_TOP_BAR - GAP, X_LEFT_BAR),
            Segment::E => vbar(Y_BOTTOM_BAR + GAP, Y_MID - GAP, X_LEFT_BAR),
            Segment::B => vbar(Y_MID + GAP, Y_TOP_BAR - GAP, X_RIGHT_BAR),
            Segment::C => vbar(Y_BOTTOM_BAR + GAP, Y_MID - GAP, X_RIGHT_BAR),
            Segment::I => vbar(Y_MID + GAP, Y_TOP_BAR - GAP, X_CENTER),
            Segment::L => vbar(Y_BOTTOM_BAR + GAP, Y_MID - GAP, X_CENTER),
            Segment::H => diag(
                Point::new(X_LEFT_BAR + GAP, Y_TOP_BAR - GAP),
                Point::new(X_CENTER - GAP, Y_MID + GAP),
            ),
            Segment::J => diag(
                Point::new(X_RIGHT_BAR - GAP, Y_TOP_BAR - GAP),
                Point::new(X_CENTER + GAP, Y_MID + GAP),
            ),
            Segment::K => diag(
                Point::new(X_CENTER + GAP, Y_MID - GAP),
                Point::new(X_RIGHT_BAR - GAP, Y_BOTTOM_BAR + GAP),
            ),
            Segment::M => diag(
                Point::new(X_CENTER - GAP, Y_MID - GAP),
                Point::new(X_LEFT_BAR + GAP, Y_BOTTOM_BAR + GAP),
            ),
        };

        clockwise(raw)
    }
}

/// Builds a horizontal chamfered bar (a hexagon) centered on `y_center`.
///
/// The bar runs from `x_start` to `x_end`; its ends are cut at 45 degrees.
fn hbar(x_start: i32, x_end: i32, y_center: i32) -> Vec<Point> {
    let h = HALF;
    let c = HALF;

    vec![
        Point::new(x_start, y_center),
        Point::new(x_start + c, y_center + h),
        Point::new(x_end - c, y_center + h),
        Point::new(x_end, y_center),
        Point::new(x_end - c, y_center - h),
        Point::new(x_start + c, y_center - h),
    ]
}

/// Builds a vertical chamfered bar (a hexagon) centered on `x_center`.
///
/// The bar runs from `y_start` to `y_end`; its ends are cut at 45 degrees.
fn vbar(y_start: i32, y_end: i32, x_center: i32) -> Vec<Point> {
    let h = HALF;
    let c = HALF;

    vec![
        Point::new(x_center, y_start),
        Point::new(x_center + h, y_start + c),
        Point::new(x_center + h, y_end - c),
        Point::new(x_center, y_end),
        Point::new(x_center - h, y_end - c),
        Point::new(x_center - h, y_start + c),
    ]
}

/// Builds a diagonal bar as a quadrilateral from `start` to `end`.
///
/// The bar has half width [`DIAG_HALF`] on each side of the center line. The
/// width offset is computed in floating point and rounded to the nearest unit.
fn diag(start: Point, end: Point) -> Vec<Point> {
    let dx = f64::from(end.x - start.x);
    let dy = f64::from(end.y - start.y);
    let len = dx.hypot(dy).max(1.0);

    // Unit normal to the bar axis, scaled to the half width.
    let nx = -dy / len * f64::from(DIAG_HALF);
    let ny = dx / len * f64::from(DIAG_HALF);

    vec![
        offset(start, nx, ny),
        offset(end, nx, ny),
        offset(end, -nx, -ny),
        offset(start, -nx, -ny),
    ]
}

/// Offsets a point by a floating-point vector, rounding to the nearest unit.
fn offset(p: Point, dx: f64, dy: f64) -> Point {
    Point::new(
        round_unit(f64::from(p.x) + dx),
        round_unit(f64::from(p.y) + dy),
    )
}

/// Rounds a design-unit coordinate to the nearest integer unit.
///
/// The input is a bar offset bounded by the em size, so it stays far inside
/// `i32` range; the rounded value is exact in `f64`.
#[expect(
    clippy::cast_possible_truncation,
    reason = "value is a bounded design-unit coordinate, rounded then cast"
)]
fn round_unit(v: f64) -> i32 {
    v.round() as i32
}

/// Returns the signed area times two of a closed polygon (positive if counter
/// clockwise in a Y-up space).
fn signed_area_2x(points: &[Point]) -> i64 {
    let mut sum: i64 = 0;
    for i in 0..points.len() {
        let a = points[i];
        let b = points[(i + 1) % points.len()];

        sum += i64::from(a.x) * i64::from(b.y) - i64::from(b.x) * i64::from(a.y);
    }

    sum
}

/// Normalizes a polygon to clockwise winding (as TrueType fills expect).
fn clockwise(mut points: Vec<Point>) -> Vec<Point> {
    if signed_area_2x(&points) > 0 {
        points.reverse();
    }

    points
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bit_order_is_unique_and_dense() {
        let mut seen = 0u16;
        for (i, seg) in Segment::ALL.iter().enumerate() {
            assert_eq!(usize::from(seg.index()), i, "segment {seg:?} out of order");
            assert_eq!(seen & seg.bit(), 0, "duplicate bit for {seg:?}");

            seen |= seg.bit();
        }

        assert_eq!(seen, 0xFFFF, "16 segments must cover all 16 bits");
    }

    #[test]
    fn polygons_are_clockwise_and_inside_the_em() {
        for seg in Segment::ALL {
            let poly = seg.polygon();
            assert!(poly.len() >= 4, "{seg:?} needs a real polygon");
            assert!(signed_area_2x(&poly) < 0, "{seg:?} must be wound clockwise");

            for p in poly {
                assert!(
                    (0..=UNITS_PER_EM).contains(&p.x) && (0..=UNITS_PER_EM).contains(&p.y),
                    "{seg:?} point {p:?} escapes the em box"
                );
            }
        }
    }
}
