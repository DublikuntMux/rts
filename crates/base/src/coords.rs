//! World coordinates.
//!
//! The simulation uses integer world units so every peer computes identical results.
//! One tile is [`TILE`] units. x grows right and y grows down: tile `(0, 0)` is the top-left.

use glam::IVec2;
use serde::{Deserialize, Deserializer, de::Error};

/// World units per tile.
pub const TILE: i32 = 1024;

/// Converts a distance in tiles, as written in data files, to world units.
///
/// Parsing a decimal and scaling it by a power of two are exact, so every platform gets the same
/// result.
#[expect(
    clippy::float_arithmetic,
    clippy::cast_possible_truncation,
    reason = "exact conversion from data files; the range is checked before the cast"
)]
fn tiles_to_units(tiles: f64) -> Option<i32> {
    let units = (tiles * f64::from(TILE)).round();
    if units.abs() <= f64::from(i32::MAX) {
        Some(units as i32)
    } else {
        None
    }
}

/// Deserializes a distance written in tiles into world units.
pub fn de_tiles<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i32, D::Error> {
    let tiles = f64::deserialize(deserializer)?;
    tiles_to_units(tiles).ok_or_else(|| D::Error::custom(format!("{tiles} tiles is out of range")))
}

/// Deserializes a positive duration written in seconds into whole simulation ticks.
#[expect(
    clippy::float_arithmetic,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "exact-enough conversion from data files; the range is checked before the cast"
)]
pub fn de_seconds<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u32, D::Error> {
    let seconds = f64::deserialize(deserializer)?;
    let ticks = (seconds * f64::from(crate::TICK_RATE)).round();
    if ticks.is_finite() && ticks >= 1.0 && ticks <= f64::from(u32::MAX) {
        Ok(ticks as u32)
    } else {
        Err(D::Error::custom(format!(
            "{seconds} seconds must last at least one tick and fit in range"
        )))
    }
}

/// Deserializes a nonnegative terrain speed multiplier into Q10 fixed point.
pub fn de_speed_modifier<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i32, D::Error> {
    let modifier = f64::deserialize(deserializer)?;
    if !modifier.is_finite() || modifier < 0.0 {
        return Err(D::Error::custom(
            "speed_modifier must be finite and nonnegative",
        ));
    }
    let scaled = tiles_to_units(modifier)
        .ok_or_else(|| D::Error::custom("speed_modifier is out of range"))?;
    if modifier > 0.0 && scaled == 0 {
        return Err(D::Error::custom(
            "positive speed_modifier is below Q10 resolution",
        ));
    }
    Ok(scaled)
}

/// Deserializes an `(x, y)` position written in tiles into world units.
pub fn de_tile_pos<'de, D: Deserializer<'de>>(deserializer: D) -> Result<IVec2, D::Error> {
    let (x, y) = <(f64, f64)>::deserialize(deserializer)?;
    match (tiles_to_units(x), tiles_to_units(y)) {
        (Some(x), Some(y)) => Ok(IVec2::new(x, y)),
        _ => Err(D::Error::custom(format!(
            "position ({x}, {y}) is out of range"
        ))),
    }
}

/// The tile containing a world position.
#[must_use]
pub const fn tile_of(pos: IVec2) -> IVec2 {
    IVec2::new(pos.x.div_euclid(TILE), pos.y.div_euclid(TILE))
}

/// Square of tiles covered by a unit. Mobile units and small buildings cover one tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Footprint {
    /// Top-left tile.
    pub origin: IVec2,
    /// Tiles per side.
    pub side: i32,
}

impl Footprint {
    /// The square of `side` tiles whose center lies nearest `pos`: a 1- or 3-tile square is
    /// centered on the tile containing `pos`, a 2-tile square on the nearest tile corner.
    #[must_use]
    pub fn around(pos: IVec2, side: u8) -> Self {
        let side = i32::from(side);
        Self {
            origin: tile_of(pos - IVec2::splat((side - 1) * TILE / 2)),
            side,
        }
    }

    /// World position of the square's center.
    #[must_use]
    pub const fn center(self) -> IVec2 {
        IVec2::new(
            self.origin.x * TILE + self.side * TILE / 2,
            self.origin.y * TILE + self.side * TILE / 2,
        )
    }

    /// The bottom-right tile.
    #[must_use]
    pub fn last(self) -> IVec2 {
        self.origin + IVec2::splat(self.side - 1)
    }

    #[must_use]
    pub fn contains(self, tile: IVec2) -> bool {
        tile.cmpge(self.origin).all() && tile.cmple(self.last()).all()
    }

    #[must_use]
    pub fn overlaps(self, other: Self) -> bool {
        self.origin.cmple(other.last()).all() && other.origin.cmple(self.last()).all()
    }

    /// Covered tiles in row-major order.
    pub fn tiles(self) -> impl Iterator<Item = IVec2> {
        (0..self.side)
            .flat_map(move |y| (0..self.side).map(move |x| self.origin + IVec2::new(x, y)))
    }

    /// Tiles sharing an edge with the square, in row-major order: for one tile, the tiles
    /// above, left, right, and below.
    pub fn neighbors(self) -> impl Iterator<Item = IVec2> {
        let Self { origin, side } = self;
        let row = move |y| (0..side).map(move |x| IVec2::new(origin.x + x, y));
        let sides = (0..side).flat_map(move |y| {
            let y = origin.y + y;
            [IVec2::new(origin.x - 1, y), IVec2::new(origin.x + side, y)]
        });
        row(origin.y - 1).chain(sides).chain(row(origin.y + side))
    }

    /// Whether `tile` lies outside the square and shares an edge with it.
    #[must_use]
    pub fn touches(self, tile: IVec2) -> bool {
        let gap = (self.origin - tile)
            .max(tile - self.last())
            .max(IVec2::ZERO);
        gap.x + gap.y == 1
    }

    /// The center of the covered tile nearest `pos`.
    #[must_use]
    pub fn nearest_tile_center(self, pos: IVec2) -> IVec2 {
        let half = IVec2::splat(TILE / 2);
        pos.clamp(self.origin * TILE + half, self.last() * TILE + half)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn footprints_center_on_tiles_or_corners() {
        let pos = IVec2::new(5 * TILE + 300, 7 * TILE + 900);
        let one = Footprint::around(pos, 1);
        assert_eq!(one.origin, IVec2::new(5, 7));
        assert_eq!(one.tiles().count(), 1);
        let two = Footprint::around(pos, 2);
        assert_eq!(two.origin, IVec2::new(4, 7));
        assert_eq!(two.center(), IVec2::new(5 * TILE, 8 * TILE));
        let three = Footprint::around(pos, 3);
        assert_eq!(three.origin, IVec2::new(4, 6));
        assert_eq!(Footprint::around(three.center(), 3), three);
        assert_eq!(Footprint::around(two.center(), 2), two);
    }

    #[test]
    fn single_tile_neighbors_keep_their_order() {
        let one = Footprint::around(IVec2::splat(TILE / 2), 1);
        assert_eq!(
            one.neighbors().collect::<Vec<_>>(),
            [IVec2::NEG_Y, IVec2::NEG_X, IVec2::X, IVec2::Y]
        );
        let two = Footprint {
            origin: IVec2::ZERO,
            side: 2,
        };
        let neighbors: Vec<_> = two.neighbors().collect();
        assert_eq!(neighbors.len(), 8);
        assert!(neighbors.iter().all(|&tile| two.touches(tile)));
        assert!(!two.touches(IVec2::new(-1, -1)));
        assert!(!two.touches(IVec2::new(1, 1)));
        assert!(two.overlaps(Footprint {
            origin: IVec2::new(1, -1),
            side: 2
        }));
        assert!(!two.overlaps(Footprint {
            origin: IVec2::new(2, 0),
            side: 1
        }));
    }

    #[test]
    fn converts_tiles_exactly() {
        assert_eq!(tiles_to_units(1.0), Some(TILE));
        assert_eq!(tiles_to_units(0.5), Some(TILE / 2));
        assert_eq!(tiles_to_units(-2.25), Some(-2 * TILE - TILE / 4));
        assert_eq!(tiles_to_units(f64::NAN), None);
        assert_eq!(tiles_to_units(1e12), None);
    }

    #[test]
    fn finds_containing_tile() {
        assert_eq!(tile_of(IVec2::new(0, TILE - 1)), IVec2::new(0, 0));
        assert_eq!(tile_of(IVec2::new(TILE, 3 * TILE + 5)), IVec2::new(1, 3));
        assert_eq!(tile_of(IVec2::new(-1, -1)), IVec2::new(-1, -1));
    }
}
