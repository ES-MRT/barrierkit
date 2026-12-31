use super::*;

#[test]
fn the_scan_finds_object_headers_and_skips_endobj() {
    let found = scan_objects(b"%PDF-1.4\n1 0 obj\n<<>>\nendobj\n12 0 obj 5 endobj");
    assert_eq!(found.get(&1), Some(&9));
    assert_eq!(found.get(&12), Some(&29));
    assert_eq!(found.len(), 2);
}

#[test]
fn a_reference_cycle_resolves_to_null() {
    let pdf = b"%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
        2 0 obj 3 0 R endobj\n3 0 obj 2 0 R endobj\ntrailer << /Root 1 0 R >>";
    let file = File::open(pdf, "").unwrap();
    assert_eq!(file.load(2), Object::Ref(3, 0));
}

#[test]
fn a_file_past_its_time_gives_nothing_until_the_next_work() {
    let pdf = b"%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
        2 0 obj << /Kids [] >> endobj\ntrailer << /Root 1 0 R >>";
    let file = File::open(pdf, "").unwrap();
    file.deadline.set(Instant::now());
    std::thread::sleep(std::time::Duration::from_millis(1));
    assert_eq!(file.load(2), Object::Null);
    assert!(matches!(
        decode(&Dict::new(), b"data", Some(&file)),
        Err(Error::Limit(_))
    ));
    file.restart_clock();
    assert!(file.load(2).dict().is_some());
    assert_eq!(decode(&Dict::new(), b"data", Some(&file)).unwrap(), b"data");
}

#[test]
fn streams_without_an_end_are_cached_up_to_the_decoded_limit() {
    let mut pdf = b"%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n".to_vec();
    for number in 10..310 {
        pdf.extend_from_slice(format!("{number} 0 obj<<>>stream\n").as_bytes());
    }
    pdf.resize(1 << 20, b' ');
    let file = File::open(&pdf, "").unwrap();
    for number in 10..310 {
        file.load(number);
    }
    let held: usize = file
        .cache
        .borrow()
        .values()
        .filter_map(Object::stream)
        .map(|stream| stream.data.len())
        .sum();
    assert!(held <= MAX_DECODED);
}

#[test]
fn an_object_stream_is_read_once_even_when_it_is_broken() {
    let mut pdf = b"%PDF-1.5\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
        10 0 obj << /Type /ObjStm /N 2 /First 10 /Length 14 >> stream\n20 0 21 2  7 8 \nendstream endobj\n\
        11 0 obj << /Type /ObjStm /N 1 /First 4 /Filter /Nope /Length 4 >> stream\nnope\nendstream endobj\n"
        .to_vec();
    pdf.extend_from_slice(b"trailer << /Root 1 0 R >>");
    let file = File::open(&pdf, "").unwrap();
    assert_eq!(
        (file.load(20), file.load(21)),
        (Object::Int(7), Object::Int(8))
    );
    assert!(file.streams.borrow()[&11].is_none());
}

#[test]
fn object_streams_stop_decoding_past_the_files_budget() {
    use std::io::Write;
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(&vec![0; 200 << 20]).unwrap();
    let bomb = encoder.finish().unwrap();
    let mut pdf = b"%PDF-1.5\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n".to_vec();
    for number in 10..13 {
        pdf.extend_from_slice(
            format!("{number} 0 obj << /Type /ObjStm /N 0 /First 0 /Filter /FlateDecode /Length {} >> stream\n", bomb.len())
                .as_bytes(),
        );
        pdf.extend_from_slice(&bomb);
        pdf.extend_from_slice(b"\nendstream endobj\n");
    }
    pdf.extend_from_slice(b"trailer << /Root 1 0 R >>");
    let file = File::open(&pdf, "").unwrap();
    let held: usize = (10..13)
        .filter_map(|number| file.object_stream(number))
        .map(|stream| stream.data.len())
        .sum();
    assert!(held <= MAX_DECODED_PER_FILE);
}
