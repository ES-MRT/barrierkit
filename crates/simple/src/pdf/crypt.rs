use std::rc::Rc;

use aes::cipher::{Block, BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use aes::{Aes128, Aes256};
use md5::{Digest, Md5};
use sha2::{Sha256, Sha384, Sha512};

use crate::pdf::Error;
use crate::pdf::file::File;
use crate::pdf::object::{Dict, Object, Stream};

// ISO 32000-2 §7.6.4.3.2, Algorithm 2 step a: the padding of every password before revision 5.
const PADDING: [u8; 32] = [
    0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41, 0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01, 0x08,
    0x2E, 0x2E, 0x00, 0xB6, 0xD0, 0x68, 0x3E, 0x80, 0x2F, 0x0C, 0xA9, 0xFE, 0x64, 0x53, 0x69, 0x7A,
];

// PDFDocEncoding's codes that differ from Latin-1 (ISO 32000-2 Annex D.2): 0x18–0x1F and 0x80–0xA0.
const ACCENTS: [char; 8] = ['˘', 'ˇ', 'ˆ', '˙', '˝', '˛', '˚', '˜'];
const PUNCTUATION: [char; 33] = [
    '•', '†', '‡', '…', '—', '–', 'ƒ', '⁄', '‹', '›', '−', '‰', '„', '“', '”', '‘', '’', '‚', '™',
    'ﬁ', 'ﬂ', 'Ł', 'Œ', 'Š', 'Ÿ', 'Ž', 'ı', 'ł', 'œ', 'š', 'ž', '\u{FFFD}', '€',
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Method {
    Identity,
    Rc4,
    Aes,
}

/// The standard security handler (ISO 32000-2 §7.6.4), revisions 2 to 6: RC4 40 to 128 bits, AES-128 and AES-256.
pub(crate) struct Decryptor {
    key: Vec<u8>,
    revision: i64,
    strings: Method,
    streams: Method,
    metadata: bool,
}

impl Decryptor {
    /// The handler of `encrypt` once `password`, the user's or the owner's, opens it: `Encrypted` when it does not, and
    /// `Damaged` when no password would, as with a handler that is not the standard one.
    pub fn new(file: &File, encrypt: &Dict, id: &[u8], password: &str) -> Result<Self, Error> {
        let handler = Self::locked(file, encrypt).ok_or(Error::Damaged)?;
        let key = handler.key(file, encrypt, id, password)?;
        Ok(Self { key, ..handler })
    }

    fn locked(file: &File, encrypt: &Dict) -> Option<Self> {
        let get = |key: &[u8]| file.get(encrypt, key);
        if !get(b"Filter")?.is_name(b"Standard") {
            return None;
        }
        let version = get(b"V").and_then(|version| version.int()).unwrap_or(0);
        let method = |key: &[u8]| -> Option<Method> {
            if version < 4 {
                return Some(Method::Rc4);
            }
            let Some(filter) = crypt_filter(file, encrypt, key)? else {
                return Some(Method::Identity);
            };
            match file.get(filter.dict()?, b"CFM")?.name()? {
                b"V2" => Some(Method::Rc4),
                b"AESV2" | b"AESV3" => Some(Method::Aes),
                _ => Some(Method::Identity),
            }
        };
        Some(Self {
            key: Vec::new(),
            revision: get(b"R")?.int()?,
            strings: method(b"StrF")?,
            streams: method(b"StmF")?,
            metadata: get(b"EncryptMetadata") != Some(Object::Bool(false)),
        })
    }

    fn key(
        &self,
        file: &File,
        encrypt: &Dict,
        id: &[u8],
        password: &str,
    ) -> Result<Vec<u8>, Error> {
        let get = |key: &[u8]| file.get(encrypt, key).ok_or(Error::Damaged);
        let string = |key: &[u8]| Ok(get(key)?.string().ok_or(Error::Damaged)?.to_vec());
        let (owner, user) = (string(b"O")?, string(b"U")?);
        if self.revision >= 5 {
            let password = &password.as_bytes()[..password.len().min(127)];
            let (owner_encrypted, user_encrypted) = (string(b"OE")?, string(b"UE")?);
            return key_v5(
                self.revision,
                password,
                &owner,
                &user,
                &owner_encrypted,
                &user_encrypted,
            )
            .ok_or(Error::Encrypted);
        }
        let length = match self.revision {
            2 => 5,
            _ => key_length(file, encrypt),
        };
        let legacy = Legacy {
            revision: self.revision,
            length,
            owner: &owner,
            user: &user,
            permissions: get(b"P")?.int().ok_or(Error::Damaged)? as i32,
            id,
            metadata: self.metadata,
        };
        // Some writers hash the password as they got it, in UTF-8.
        [
            pdf_doc_encoded(password),
            Some(password.as_bytes().to_vec()),
        ]
        .into_iter()
        .flatten()
        .find_map(|password| {
            legacy
                .key(&password)
                .or_else(|| legacy.key(&legacy.user_password(&password)))
        })
        .ok_or(Error::Encrypted)
    }

    /// `object`, indirect object `number` `generation`, with its strings and its stream's data decrypted.
    pub fn object(&self, number: u32, generation: u16, object: Object) -> Object {
        match object {
            Object::String(bytes) => Object::String(
                self.decrypt(self.strings, number, generation, &bytes)
                    .into(),
            ),
            Object::Array(items) => Object::Array(Rc::new(
                items
                    .iter()
                    .map(|item| self.object(number, generation, item.clone()))
                    .collect(),
            )),
            Object::Dict(dict) => Object::Dict(Rc::new(self.dict(number, generation, &dict))),
            Object::Stream(stream) => {
                let dict = self.dict(number, generation, &stream.dict);
                let name = |key: &[u8], value: &[u8]| {
                    stream.dict.get(key).is_some_and(|kind| kind.is_name(value))
                };
                // An XRef stream is never encrypted; a stream with its own Crypt filter names Identity in practice.
                // shortcut: a Crypt filter naming another crypt filter is read as Identity; decode it when one is seen.
                let crypt = stream.dict.get(&b"Filter"[..]).is_some_and(|filter| {
                    filter.is_name(b"Crypt")
                        || filter.array().is_some_and(|filters| {
                            filters.iter().any(|filter| filter.is_name(b"Crypt"))
                        })
                });
                let plain = name(b"Type", b"XRef")
                    || crypt
                    || (!self.metadata && name(b"Type", b"Metadata"));
                let data = match plain {
                    true => stream.data.clone(),
                    false => self.decrypt(self.streams, number, generation, &stream.data),
                };
                Object::Stream(Rc::new(Stream { dict, data }))
            }
            object => object,
        }
    }

    fn dict(&self, number: u32, generation: u16, dict: &Dict) -> Dict {
        dict.iter()
            .map(|(key, value)| (key.clone(), self.object(number, generation, value.clone())))
            .collect()
    }

    fn decrypt(&self, method: Method, number: u32, generation: u16, data: &[u8]) -> Vec<u8> {
        if method == Method::Identity {
            return data.to_vec();
        }
        let key = match self.revision {
            5.. => self.key.clone(),
            _ => {
                let mut hash = Md5::new();
                hash.update(&self.key);
                hash.update(&number.to_le_bytes()[..3]);
                hash.update(generation.to_le_bytes());
                if method == Method::Aes {
                    hash.update(b"sAlT");
                }
                hash.finalize()[..(self.key.len() + 5).min(16)].to_vec()
            }
        };
        match method {
            Method::Rc4 => rc4(&key, data),
            _ => aes_decrypt(&key, data),
        }
    }
}

/// The crypt filter that `key` (`StmF` or `StrF`) names, or None inside for Identity.
fn crypt_filter(file: &File, encrypt: &Dict, key: &[u8]) -> Option<Option<Object>> {
    let name = file.get(encrypt, key);
    match name.as_ref().and_then(Object::name) {
        None | Some(b"Identity") => Some(None),
        Some(name) => Some(Some(file.get(file.get(encrypt, b"CF")?.dict()?, name)?)),
    }
}

// The file key's bytes, 5 to 16. Without `/Length`, revision 4 takes its crypt filter's, else 128 bits, as pdf.js and
// PDFium; a length under 40 is one in bytes.
fn key_length(file: &File, encrypt: &Dict) -> usize {
    let length = |dict: &Dict| {
        file.get(dict, b"Length")?
            .int()
            .filter(|length| *length > 0)
    };
    let from_filter = || {
        file.get(encrypt, b"V")?
            .int()
            .filter(|version| *version >= 4)?;
        let filter = crypt_filter(file, encrypt, b"StmF").flatten();
        Some(
            filter
                .and_then(|filter| length(filter.dict()?))
                .unwrap_or(128),
        )
    };
    let bits = length(encrypt).or_else(from_filter).unwrap_or(40);
    let bytes = if bits < 40 { bits } else { bits / 8 };
    bytes.clamp(5, 16) as usize
}

fn pdf_doc_encoded(text: &str) -> Option<Vec<u8>> {
    let code = |table: &[char], first: u8, char: char| {
        let index = table.iter().position(|other| *other == char)?;
        Some(first + index as u8)
    };
    text.chars()
        .map(|char| match char {
            '\0'..='\x17' | ' '..='\x7F' | '¡'..='ÿ' => u8::try_from(char).ok(),
            _ => code(&ACCENTS, 0x18, char).or_else(|| code(&PUNCTUATION, 0x80, char)),
        })
        .collect()
}

struct Legacy<'a> {
    revision: i64,
    length: usize,
    owner: &'a [u8],
    user: &'a [u8],
    permissions: i32,
    id: &'a [u8],
    metadata: bool,
}

impl Legacy<'_> {
    // Algorithms 2 and 6: the file key, kept when `password` is the user's.
    fn key(&self, password: &[u8]) -> Option<Vec<u8>> {
        let mut hash = Md5::new();
        hash.update(padded(password));
        hash.update(&self.owner[..self.owner.len().min(32)]);
        hash.update(self.permissions.to_le_bytes());
        hash.update(self.id);
        if self.revision >= 4 && !self.metadata {
            hash.update([0xFF; 4]);
        }
        let mut key = hash.finalize()[..self.length].to_vec();
        if self.revision >= 3 {
            for _ in 0..50 {
                key = Md5::digest(&key)[..self.length].to_vec();
            }
        }
        let check = match self.revision {
            2 => rc4(&key, &PADDING),
            _ => {
                let mut hash = Md5::new();
                hash.update(PADDING);
                hash.update(self.id);
                let mut check = rc4(&key, &hash.finalize());
                for round in 1..=19u8 {
                    check = rc4(&xored(&key, round), &check);
                }
                check
            }
        };
        let compared = check.len().min(if self.revision == 2 { 32 } else { 16 });
        (self.user.get(..compared) == Some(&check[..compared])).then_some(key)
    }

    // Algorithm 7: the user password hidden in O, for an owner password.
    fn user_password(&self, password: &[u8]) -> Vec<u8> {
        let mut key = Md5::digest(padded(password))[..self.length].to_vec();
        if self.revision >= 3 {
            for _ in 0..50 {
                key = Md5::digest(&key)[..self.length].to_vec();
            }
        }
        let owner = &self.owner[..self.owner.len().min(32)];
        match self.revision {
            2 => rc4(&key, owner),
            _ => (0..=19u8).rev().fold(owner.to_vec(), |data, round| {
                rc4(&xored(&key, round), &data)
            }),
        }
    }
}

fn padded(password: &[u8]) -> [u8; 32] {
    let mut padded = PADDING;
    let length = password.len().min(32);
    padded[..length].copy_from_slice(&password[..length]);
    padded[length..].copy_from_slice(&PADDING[..32 - length]);
    padded
}

fn xored(key: &[u8], value: u8) -> Vec<u8> {
    key.iter().map(|byte| byte ^ value).collect()
}

// Algorithms 2.A, 11 and 12: the 32-byte file key in UE for the user's password, or in OE for the owner's.
fn key_v5(
    revision: i64,
    password: &[u8],
    owner: &[u8],
    user: &[u8],
    owner_encrypted: &[u8],
    user_encrypted: &[u8],
) -> Option<Vec<u8>> {
    let (owner, user) = (owner.get(..48)?, user.get(..48)?);
    let (file_key, salt, extra) =
        if hash_v5(revision, password, &user[32..40], &[])[..] == user[..32] {
            (user_encrypted, &user[40..48], &[][..])
        } else if hash_v5(revision, password, &owner[32..40], user)[..] == owner[..32] {
            (owner_encrypted, &owner[40..48], user)
        } else {
            return None;
        };
    let key = hash_v5(revision, password, salt, extra);
    cbc_decrypt::<Aes256>(&key, [0; 16], file_key.get(..32)?)
}

// Algorithm 2.B (revision 6), or one SHA-256 for revision 5.
fn hash_v5(revision: i64, password: &[u8], salt: &[u8], user: &[u8]) -> [u8; 32] {
    let mut key: Vec<u8> = Sha256::new()
        .chain_update(password)
        .chain_update(salt)
        .chain_update(user)
        .finalize()
        .to_vec();
    if revision >= 6 {
        let mut round = 0u32;
        loop {
            let once = [password, &key, user].concat();
            let repeated = once.repeat(64);
            let mut iv = [0; 16];
            iv.copy_from_slice(&key[16..32]);
            let encrypted = cbc_encrypt(&key[..16], iv, &repeated);
            let remainder = encrypted[..16]
                .iter()
                .map(|byte| u32::from(*byte))
                .sum::<u32>()
                % 3;
            key = match remainder {
                0 => Sha256::digest(&encrypted).to_vec(),
                1 => Sha384::digest(&encrypted).to_vec(),
                _ => Sha512::digest(&encrypted).to_vec(),
            };
            round += 1;
            let last = encrypted.last().copied().map_or(0, u32::from);
            if round >= 64 && last <= round - 32 {
                break;
            }
        }
    }
    let mut hash = [0; 32];
    hash.copy_from_slice(&key[..32]);
    hash
}

fn rc4(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut state: [u8; 256] = std::array::from_fn(|index| index as u8);
    let mut j = 0u8;
    for i in 0..256 {
        j = j.wrapping_add(state[i]).wrapping_add(key[i % key.len()]);
        state.swap(i, usize::from(j));
    }
    let (mut i, mut j) = (0u8, 0u8);
    data.iter()
        .map(|byte| {
            i = i.wrapping_add(1);
            j = j.wrapping_add(state[usize::from(i)]);
            state.swap(usize::from(i), usize::from(j));
            byte ^ state[usize::from(state[usize::from(i)].wrapping_add(state[usize::from(j)]))]
        })
        .collect()
}

// AESV2 and AESV3 data: a 16-byte IV, then CBC blocks padded as PKCS #5; damaged padding keeps the bytes as they are.
fn aes_decrypt(key: &[u8], data: &[u8]) -> Vec<u8> {
    let Some((iv, rest)) = data.split_first_chunk::<16>() else {
        return Vec::new();
    };
    let blocks = &rest[..rest.len() - rest.len() % 16];
    let decrypted = match key.len() {
        32 => cbc_decrypt::<Aes256>(key, *iv, blocks),
        _ => cbc_decrypt::<Aes128>(key, *iv, blocks),
    };
    let mut decrypted = decrypted.unwrap_or_default();
    let pad = usize::from(decrypted.last().copied().unwrap_or(0));
    if (1..=16).contains(&pad)
        && decrypted.len() >= pad
        && decrypted[decrypted.len() - pad..]
            .iter()
            .all(|byte| usize::from(*byte) == pad)
    {
        decrypted.truncate(decrypted.len() - pad);
    }
    decrypted
}

fn cbc_decrypt<C: KeyInit + BlockCipherDecrypt>(
    key: &[u8],
    iv: [u8; 16],
    data: &[u8],
) -> Option<Vec<u8>> {
    let cipher = C::new_from_slice(key).ok()?;
    let mut previous = iv;
    let mut output = Vec::with_capacity(data.len());
    for chunk in data.as_chunks::<16>().0 {
        let mut block = Block::<C>::try_from(&chunk[..]).ok()?;
        cipher.decrypt_block(&mut block);
        output.extend(block.iter().zip(previous).map(|(byte, mask)| byte ^ mask));
        previous = *chunk;
    }
    Some(output)
}

fn cbc_encrypt(key: &[u8], iv: [u8; 16], data: &[u8]) -> Vec<u8> {
    let cipher = Aes128::new_from_slice(key).expect("an AES-128 key is 16 bytes");
    let mut previous = iv;
    let mut output = Vec::with_capacity(data.len());
    for chunk in data.as_chunks::<16>().0 {
        let mut block = Block::<Aes128>::default();
        for (slot, (byte, mask)) in block.iter_mut().zip(chunk.iter().zip(previous)) {
            *slot = byte ^ mask;
        }
        cipher.encrypt_block(&mut block);
        previous.copy_from_slice(&block);
        output.extend_from_slice(&block);
    }
    output
}

#[cfg(test)]
mod tests {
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
        let hex =
            |bytes: &[u8]| -> String { bytes.iter().map(|byte| format!("{byte:02x}")).collect() };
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
}
