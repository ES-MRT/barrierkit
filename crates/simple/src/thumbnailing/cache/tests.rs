use super::*;

#[test]
fn a_name_is_the_md5_of_the_uri_as_the_spec_shows() {
    // The spec's own example, "Thumbnail Saving".
    assert_eq!(
        name("file:///home/jens/photos/me.png"),
        "c6ee772d9e49320e97ec29a7eb5b1697.png"
    );
}

#[test]
fn candidates_start_at_the_flavor_that_covers_the_pixels() {
    let files = candidates(Path::new("/c"), "file:///home/a/b.png", 200);
    let name = name("file:///home/a/b.png");
    assert_eq!(files.len(), 3);
    assert_eq!(files[0], Path::new("/c/thumbnails/large").join(&name));
    assert_eq!(files[2], Path::new("/c/thumbnails/xx-large").join(&name));
    assert_eq!(candidates(Path::new("/c"), "x", 4096).len(), 1);
    assert_eq!(flavor(1), ("normal", 128));
    assert_eq!(flavor(129), ("large", 256));
    assert_eq!(flavor(5000), ("xx-large", 1024));
}

#[test]
fn text_reads_a_text_chunk_and_skips_the_others() {
    let png = [
        SIGNATURE,
        &chunk(b"IHDR", &[0; 13]),
        &chunk(b"tEXt", b"Thumb::URI\0file:///a"),
        &chunk(b"tEXt", b"Thumb::MTime\x001700000000"),
        &chunk(b"IEND", &[]),
    ]
    .concat();
    assert_eq!(text(&png, "Thumb::MTime"), Some("1700000000"));
    assert_eq!(text(&png, "Thumb::URI"), Some("file:///a"));
    assert_eq!(text(&png, "Thumb::Size"), None);
    assert_eq!(text(b"not a png", "Thumb::URI"), None);
}

#[test]
fn the_cache_is_current_only_for_the_same_uri_and_mtime() {
    let png = [SIGNATURE, &chunk(b"IHDR", &[0; 13]), &chunk(b"IEND", &[])].concat();
    let keyed = with_keys(&png, "file:///a", "17").unwrap();
    assert_eq!(&keyed[12..16], b"IHDR");
    assert!(is_current(&keyed, "file:///a", "17"));
    assert!(!is_current(&keyed, "file:///a", "18"));
    assert!(!is_current(&keyed, "file:///b", "17"));
    assert!(!is_current(&png, "file:///a", "17"));
    assert_eq!(with_keys(b"not a png", "file:///a", "17"), None);
    let failed = failure("file:///a", "17");
    assert_eq!(&failed[12..16], b"IHDR");
    assert!(is_current(&failed, "file:///a", "17"));
    let moved = with_keys(&keyed, "file:///b", "17").unwrap();
    assert!(is_current(&moved, "file:///b", "17"));
    assert_eq!(moved.len(), keyed.len());
}

#[test]
fn a_thumbnail_of_another_size_and_the_failure_of_another_program_do_not_count() {
    let cache = std::env::temp_dir().join(format!("bk-cache-size-{}", std::process::id()));
    fs::create_dir_all(&cache).unwrap();
    let picture = cache.join("picture");
    fs::write(&picture, b"four").unwrap();
    let uri = ctappearance::file_uri(&picture);
    let sized = |size: &str| {
        let header = SIGNATURE.len() + 25;
        let png = encode(1, 1, 6, &[0; 5]);
        let key = chunk(b"tEXt", format!("Thumb::Size\0{size}").as_bytes());
        [&png[..header], &key, &png[header..]].concat()
    };
    write(&cache, &uri, "1", 128, &sized("4")).unwrap();
    assert!(current(&cache, &uri, "1", 128).is_some());
    write(&cache, &uri, "1", 128, &sized("5")).unwrap();
    assert!(current(&cache, &uri, "1", 128).is_none());
    let other = cache.join("thumbnails/fail/other-1.0").join(name(&uri));
    save(&other, &failure(&uri, "1")).unwrap();
    assert!(!failed(&cache, &uri, "1"));
    write_failure(&cache, &uri, "1").unwrap();
    assert!(failed(&cache, &uri, "1"));
    fs::remove_dir_all(cache).unwrap();
}

#[test]
fn keys_after_the_pixels_are_found_too() {
    let cache = std::env::temp_dir().join(format!("bk-cache-keys-{}", std::process::id()));
    let keyed = failure("file:///a", "1");
    let header = SIGNATURE.len() + 25;
    let whole = chunks(&keyed)
        .map(|(_, _, whole)| whole.len())
        .collect::<Vec<_>>();
    let keys = header..header + whole[1] + whole[2];
    let pixels = chunk(b"IDAT", &[0; 2 * HEAD as usize]);
    let png = [
        &keyed[..header],
        &pixels,
        &keyed[keys],
        &chunk(b"IEND", &[]),
    ]
    .concat();
    save(&candidates(&cache, "file:///a", 128)[0], &png).unwrap();
    assert!(current(&cache, "file:///a", "1", 128).is_some());
    fs::remove_dir_all(cache).unwrap();
}

#[test]
fn cleanup_deletes_what_is_gone_or_unused() {
    let cache = std::env::temp_dir().join(format!("bk-cache-{}", std::process::id()));
    let png = [SIGNATURE, &chunk(b"IHDR", &[0; 13]), &chunk(b"IEND", &[])].concat();
    let here = cache.join("here");
    fs::create_dir_all(&here).unwrap();
    let (kept, gone) = (ctappearance::file_uri(&here), "file:///nowhere/gone.png");
    write(&cache, &kept, "1", 100, &png).unwrap();
    write(&cache, gone, "1", 300, &png).unwrap();
    write_failure(&cache, "file:///a", "1").unwrap();
    assert!(current(&cache, &kept, "1", 100).is_some());
    assert!(current(&cache, &kept, "2", 100).is_none());
    assert!(current(&cache, &kept, "1", 200).is_none());
    assert!(failed(&cache, "file:///a", "1"));
    cleanup(&cache, &["file:///nowhere/".to_owned()], None);
    assert!(current(&cache, gone, "1", 300).is_none());
    assert!(current(&cache, &kept, "1", 100).is_some());
    let hours_ago = |hours| SystemTime::now() - std::time::Duration::from_hours(hours);
    let file = candidates(&cache, &kept, 100).remove(0);
    fs::File::open(&file)
        .and_then(|file| file.set_times(fs::FileTimes::new().set_accessed(hours_ago(48))))
        .unwrap();
    cleanup(&cache, &[], Some(hours_ago(72)));
    assert!(file.exists());
    fs::File::open(&file)
        .and_then(|file| file.set_times(fs::FileTimes::new().set_accessed(hours_ago(48))))
        .unwrap();
    cleanup(&cache, &[], Some(hours_ago(24)));
    assert!(!file.exists());
    fs::remove_dir_all(cache).unwrap();
}
