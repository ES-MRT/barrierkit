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
