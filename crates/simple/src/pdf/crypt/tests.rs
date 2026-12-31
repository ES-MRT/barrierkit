use super::*;
use crate::pdf::lexer::Lexer;

#[test]
fn rc4_matches_the_classic_test_vector() {
    assert_eq!(
        rc4(b"Key", b"Plaintext"),
        [0xBB, 0xF3, 0x16, 0xE8, 0xD9, 0x40, 0xAF, 0x0A, 0xD3]
    );
}

// A revision 2 file whose Catalog is in an encrypted object stream.
fn with_packed_catalog(password: &[u8]) -> Vec<u8> {
    let owner = [9; 32];
    let legacy = |user| Legacy {
        revision: 2,
        length: 5,
        owner: &owner,
        user,
        permissions: -4,
        id: b"id",
        metadata: true,
    };
    let mut hash = Md5::new();
    hash.update(padded(password));
    hash.update(owner);
    hash.update((-4i32).to_le_bytes());
    hash.update(b"id");
    let key = hash.finalize()[..5].to_vec();
    let user = rc4(&key, &PADDING);
    assert_eq!(legacy(&user).key(password), Some(key.clone()));
    let handler = Decryptor {
        key,
        revision: 2,
        strings: Method::Rc4,
        streams: Method::Rc4,
        metadata: true,
    };
    let packed = handler.decrypt(Method::Rc4, 10, 0, b"1 0 << /Type /Catalog /Pages 2 0 R >>");
    let hex = |bytes: &[u8]| -> String { bytes.iter().map(|byte| format!("{byte:02x}")).collect() };
    [
        b"%PDF-1.5\n10 0 obj << /Type /ObjStm /N 1 /First 4 /Length 37 >> stream\n",
        &packed[..],
        format!(
            "\nendstream endobj\ntrailer << /Root 1 0 R /ID [(id)] /Encrypt \
             << /Filter /Standard /V 1 /R 2 /P -4 /O <{}> /U <{}> >> >>",
            hex(&owner),
            hex(&user)
        )
        .as_bytes(),
    ]
    .concat()
}

#[test]
fn a_catalog_packed_in_an_encrypted_object_stream_is_found() {
    let pdf = with_packed_catalog(b"");
    assert!(File::open(&pdf, "").unwrap().catalog().is_some());
}

#[test]
fn passwords_past_latin_1_open_in_pdf_doc_encoding_or_utf_8() {
    for written in [&b"\xA0uro\x88"[..], "€uro‹".as_bytes()] {
        let pdf = with_packed_catalog(written);
        assert!(File::open(&pdf, "€uro‹").is_ok());
        assert!(matches!(File::open(&pdf, "euro"), Err(Error::Encrypted)));
    }
}

#[test]
fn a_key_length_is_bits_or_bytes_and_revision_4_defaults_to_128_bits() {
    let pdf = with_packed_catalog(b"");
    let file = File::open(&pdf, "").unwrap();
    for (encrypt, bytes) in [
        ("/V 2", 5),
        ("/V 2 /Length 128", 16),
        ("/V 4", 16),
        ("/V 4 /StmF /A /CF << /A << /Length 5 >> >>", 5),
        ("/V 4 /StmF /A /CF << /A << /Length 128 >> >>", 16),
    ] {
        let dict = Lexer::new(format!("<< {encrypt} >>").as_bytes())
            .object()
            .unwrap();
        assert_eq!(key_length(&file, dict.dict().unwrap()), bytes, "{encrypt}");
    }
}

#[test]
fn aes_cbc_round_trips_and_strips_its_padding() {
    let key = [7; 16];
    let iv = [3; 16];
    let mut data = b"hello, encrypted".to_vec();
    data.extend_from_slice(&[16; 16]);
    let encrypted = [&iv[..], &cbc_encrypt(&key, iv, &data)].concat();
    assert_eq!(aes_decrypt(&key, &encrypted), b"hello, encrypted");
    assert!(aes_decrypt(&key, &encrypted[..10]).is_empty());
}
