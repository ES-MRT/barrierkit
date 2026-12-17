use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub const TILE_SIDE: u32 = 256;
pub const MIN_ZOOM_LEVEL: i32 = -4;
pub const MAX_ZOOM_LEVEL: i32 = 5;
// Each zoom level draws 1.5 times the pixels of the one below, so a pinch re-renders at most once per 50 %.
const LEVEL_STEP: f32 = 1.5;

/// The zoom level whose scale, in pixels per point, is nearest `scale`.
pub fn zoom_level(scale: f32) -> i32 {
    if !scale.is_finite() || scale <= 0.0 {
        return 0;
    }
    (scale.log(LEVEL_STEP).round() as i32).clamp(MIN_ZOOM_LEVEL, MAX_ZOOM_LEVEL)
}

/// The pixels per point a zoom level renders at.
pub fn level_scale(level: i32) -> f32 {
    LEVEL_STEP.powi(level.clamp(MIN_ZOOM_LEVEL, MAX_ZOOM_LEVEL))
}

/// The columns and rows of tiles that cover a page of `size` points at `level`.
pub fn tile_count(size: (f32, f32), level: i32) -> (u32, u32) {
    let scale = level_scale(level);
    let tiles = |points: f32| ((points.max(1.0) * scale).ceil() as u32).div_ceil(TILE_SIDE);
    (tiles(size.0), tiles(size.1))
}

/// A tile of a page at a zoom level: column and row count from the page's top-left corner.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct TileKey {
    pub page: usize,
    pub level: i32,
    pub column: u32,
    pub row: u32,
}

/// Opaque RGBA pixels of a tile, `TILE_SIDE` square or cut at the page's right and bottom edges.
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Rendered tiles up to a byte budget, the least recently used dropped first.
pub struct TileCache {
    tiles: HashMap<TileKey, (Rc<Tile>, u64)>,
    bytes: usize,
    budget: usize,
    clock: u64,
}

impl TileCache {
    pub fn new(budget: usize) -> Self {
        Self {
            tiles: HashMap::new(),
            bytes: 0,
            budget,
            clock: 0,
        }
    }

    pub fn get(&mut self, key: &TileKey) -> Option<Rc<Tile>> {
        self.clock += 1;
        let (tile, used) = self.tiles.get_mut(key)?;
        *used = self.clock;
        Some(tile.clone())
    }

    pub fn insert(&mut self, key: TileKey, tile: Tile) {
        self.clock += 1;
        self.bytes += tile.rgba.len();
        if let Some((old, _)) = self.tiles.insert(key, (Rc::new(tile), self.clock)) {
            self.bytes -= old.rgba.len();
        }
        while self.bytes > self.budget && self.tiles.len() > 1 {
            let Some(oldest) = self
                .tiles
                .iter()
                .filter(|(other, _)| **other != key)
                .min_by_key(|(_, (_, used))| *used)
                .map(|(oldest, _)| *oldest)
            else {
                break;
            };
            if let Some((gone, _)) = self.tiles.remove(&oldest) {
                self.bytes -= gone.rgba.len();
            }
        }
    }

    /// The cached tile at the highest level below `key`'s that covers its top-left corner, to draw scaled up while
    /// `key` renders.
    pub fn nearest_below(&self, key: &TileKey) -> Option<(TileKey, Rc<Tile>)> {
        (MIN_ZOOM_LEVEL..key.level).rev().find_map(|level| {
            let ratio = level_scale(level) / level_scale(key.level);
            let below = TileKey {
                level,
                column: (key.column as f32 * ratio) as u32,
                row: (key.row as f32 * ratio) as u32,
                ..*key
            };
            Some((below, self.tiles.get(&below)?.0.clone()))
        })
    }
}

/// Stops a page's rendering from another thread; the render then fails with `Error::Cancelled`.
#[derive(Clone, Debug, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile(bytes: usize) -> Tile {
        Tile {
            width: 1,
            height: 1,
            rgba: vec![0; bytes],
        }
    }

    fn key(page: usize, level: i32, column: u32, row: u32) -> TileKey {
        TileKey {
            page,
            level,
            column,
            row,
        }
    }

    #[test]
    fn zoom_levels_round_to_the_nearest_step_and_clamp() {
        assert_eq!(zoom_level(1.0), 0);
        assert_eq!(zoom_level(1.2), 0);
        assert_eq!(zoom_level(2.25), 2);
        assert_eq!(zoom_level(0.5), -2);
        assert_eq!(zoom_level(1000.0), MAX_ZOOM_LEVEL);
        assert_eq!(zoom_level(f32::NAN), 0);
        for level in MIN_ZOOM_LEVEL..=MAX_ZOOM_LEVEL {
            assert_eq!(zoom_level(level_scale(level)), level);
        }
    }

    #[test]
    fn tiles_cover_the_page() {
        assert_eq!(tile_count((612.0, 792.0), 0), (3, 4));
        assert_eq!(tile_count((612.0, 792.0), 2), (6, 7));
        assert_eq!(tile_count((0.0, f32::NAN), 0), (1, 1));
    }

    #[test]
    fn the_least_recently_used_tiles_go_past_the_budget() {
        let mut cache = TileCache::new(100);
        for page in 0..3 {
            cache.insert(key(page, 0, 0, 0), tile(40));
        }
        assert!(cache.get(&key(0, 0, 0, 0)).is_none());
        assert!(cache.get(&key(1, 0, 0, 0)).is_some());
        cache.insert(key(3, 0, 0, 0), tile(40));
        assert!(cache.get(&key(2, 0, 0, 0)).is_none());
        assert!(cache.get(&key(1, 0, 0, 0)).is_some());
        cache.insert(key(4, 0, 0, 0), tile(500));
        assert!(cache.get(&key(4, 0, 0, 0)).is_some());
        assert!(cache.get(&key(1, 0, 0, 0)).is_none());
    }

    #[test]
    fn a_tile_falls_back_to_the_nearest_lower_level_that_covers_it() {
        let mut cache = TileCache::new(1000);
        cache.insert(key(0, -1, 2, 0), tile(1));
        cache.insert(key(0, 1, 2, 1), tile(1));
        cache.insert(key(1, 1, 3, 2), tile(1));
        assert_eq!(
            cache.nearest_below(&key(0, 2, 3, 2)).unwrap().0,
            key(0, 1, 2, 1)
        );
        assert_eq!(
            cache.nearest_below(&key(0, 0, 3, 1)).unwrap().0,
            key(0, -1, 2, 0)
        );
        assert!(cache.nearest_below(&key(0, -1, 2, 0)).is_none());
    }
}
