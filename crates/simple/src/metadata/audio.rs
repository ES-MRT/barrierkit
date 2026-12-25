//! An audio file's tags and length: ID3v2 and ID3v1 with an MP3's frames, FLAC's STREAMINFO and Vorbis comment, Ogg
//! Vorbis and Opus headers, and a WAV's `fmt ` and `data` chunks.

use std::time::Duration;

use crate::metadata::{Metadata, capped, iso_date};

// A hostile tag may claim millions of comments; real files hold a few dozen.
const MAX_COMMENTS: usize = 10_000;

/// `head` and `tail` are the file's first and last bytes, `size` its length.
pub(crate) fn metadata(head: &[u8], tail: &[u8], size: u64) -> Option<Metadata> {
    match head {
        [b'f', b'L', b'a', b'C', ..] => flac(head),
        [b'O', b'g', b'g', b'S', ..] => ogg(head, tail),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'A',
            b'V',
            b'E',
            ..,
        ] => wav(head),
        _ => mp3(head, tail, size),
    }
}

#[derive(Default)]
struct Tags(Metadata);

impl Tags {
    // A Vorbis comment field or its ID3 frame, by the Vorbis name.
    fn set(&mut self, key: &str, value: &str) {
        let value = value.trim_matches(char::from(0)).trim();
        if value.is_empty() {
            return;
        }
        let tags = &mut self.0;
        match key.to_ascii_uppercase().as_str() {
            "TITLE" => tags.title = tags.title.take().or_else(|| Some(capped(value))),
            "ARTIST" => tags.author = tags.author.take().or_else(|| Some(capped(value))),
            "ALBUM" => tags.album = tags.album.take().or_else(|| Some(capped(value))),
            "GENRE" => tags.genre = tags.genre.take().or_else(|| Some(capped(genre(value)))),
            "DATE" => tags.created = tags.created.take().or_else(|| iso_date(value)),
            "TRACKNUMBER" => {
                tags.track = tags
                    .track
                    .or_else(|| value.split('/').next()?.trim().parse().ok())
            }
            _ => {}
        }
    }
}

// ID3v1's numbered genres, as ID3v2.3 writes them: `(13)` or `13` is Pop; only the common ones are named.
fn genre(value: &str) -> String {
    const NAMES: [&str; 26] = [
        "Blues",
        "Classic Rock",
        "Country",
        "Dance",
        "Disco",
        "Funk",
        "Grunge",
        "Hip-Hop",
        "Jazz",
        "Metal",
        "New Age",
        "Oldies",
        "Other",
        "Pop",
        "R&B",
        "Rap",
        "Reggae",
        "Rock",
        "Techno",
        "Industrial",
        "Alternative",
        "Ska",
        "Death Metal",
        "Pranks",
        "Soundtrack",
        "Euro-Techno",
    ];
    let number = value
        .trim_start_matches('(')
        .split(')')
        .next()
        .unwrap_or(value);
    number
        .parse::<usize>()
        .ok()
        .and_then(|index| NAMES.get(index))
        .map_or_else(|| value.to_owned(), |name| (*name).to_owned())
}

fn le32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

fn be32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(
        bytes.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

// A Vorbis comment block: vendor, then `KEY=value` fields, every length little-endian (Vorbis I spec, 5.2.1).
fn vorbis_comments(block: &[u8], tags: &mut Tags) -> Option<()> {
    let vendor = le32(block, 0)? as usize;
    let mut at = 4usize.checked_add(vendor)?;
    let count = le32(block, at)? as usize;
    at += 4;
    for _ in 0..count.min(MAX_COMMENTS) {
        let length = le32(block, at)? as usize;
        let field = block.get(at + 4..(at + 4).checked_add(length)?)?;
        if let Some((key, value)) = std::str::from_utf8(field)
            .ok()
            .and_then(|field| field.split_once('='))
        {
            tags.set(key, value);
        }
        at += 4 + length;
    }
    Some(())
}

fn flac(head: &[u8]) -> Option<Metadata> {
    let mut tags = Tags::default();
    let mut at = 4;
    while let Some(&[kind, a, b, c]) = head.get(at..at + 4) {
        let length = u32::from_be_bytes([0, a, b, c]) as usize;
        let block = head.get(at + 4..at + 4 + length)?;
        match kind & 0x7f {
            0 if length >= 18 => {
                // STREAMINFO: 20 bits of sample rate, then channels, depth and 36 bits of samples.
                let rate = (u32::from(block[10]) << 12)
                    | (u32::from(block[11]) << 4)
                    | (u32::from(block[12]) >> 4);
                let samples = (u64::from(block[13] & 0x0f) << 32) | u64::from(be32(block, 14)?);
                if rate != 0 && samples != 0 {
                    tags.0.duration =
                        Some(Duration::from_secs_f64(samples as f64 / f64::from(rate)));
                }
            }
            4 => {
                vorbis_comments(block, &mut tags);
            }
            _ => {}
        }
        if kind & 0x80 != 0 {
            break;
        }
        at += 4 + length;
    }
    Some(tags.0)
}

// The packets of an Ogg stream's pages, each joined across its 255-byte lacing values (RFC 3533).
fn ogg_packets(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut packets = Vec::new();
    let mut packet = Vec::new();
    let mut at = 0;
    while bytes.get(at..at + 4) == Some(b"OggS") && packets.len() < 3 {
        let Some(&count) = bytes.get(at + 26) else {
            break;
        };
        let Some(lacing) = bytes.get(at + 27..at + 27 + usize::from(count)) else {
            break;
        };
        let mut data = at + 27 + usize::from(count);
        for &length in lacing {
            let Some(segment) = bytes.get(data..data + usize::from(length)) else {
                return packets;
            };
            packet.extend_from_slice(segment);
            data += usize::from(length);
            if length < 255 {
                packets.push(std::mem::take(&mut packet));
            }
        }
        at = data;
    }
    packets
}

fn ogg(head: &[u8], tail: &[u8]) -> Option<Metadata> {
    let packets = ogg_packets(head);
    let (identification, comments) = (packets.first()?, packets.get(1)?);
    let mut tags = Tags::default();
    let (rate, skip, comment) = if identification.starts_with(b"\x01vorbis") {
        (
            le32(identification, 12)?,
            0,
            comments.strip_prefix(b"\x03vorbis")?,
        )
    } else if identification.starts_with(b"OpusHead") {
        let skip = u16::from_le_bytes(identification.get(10..12)?.try_into().ok()?);
        (48_000, u64::from(skip), comments.strip_prefix(b"OpusTags")?)
    } else {
        return None;
    };
    vorbis_comments(comment, &mut tags);
    // The last page's granule position counts the stream's samples.
    let last = (0..tail.len().saturating_sub(14))
        .rev()
        .find(|&at| tail.get(at..at + 4) == Some(b"OggS"))?;
    let granule = u64::from_le_bytes(tail.get(last + 6..last + 14)?.try_into().ok()?);
    if rate != 0 && granule != u64::MAX {
        let seconds = granule.saturating_sub(skip) as f64 / f64::from(rate);
        tags.0.duration = Duration::try_from_secs_f64(seconds).ok();
    }
    Some(tags.0)
}

fn wav(head: &[u8]) -> Option<Metadata> {
    let mut byte_rate = None;
    let mut at = 12;
    while let Some(kind) = head.get(at..at + 4) {
        let length = le32(head, at + 4)? as usize;
        match kind {
            b"fmt " => byte_rate = le32(head, at + 16),
            b"data" => {
                let rate = byte_rate.filter(|&rate| rate != 0)?;
                return Some(Metadata {
                    duration: Some(Duration::from_secs_f64(length as f64 / f64::from(rate))),
                    ..Metadata::default()
                });
            }
            _ => {}
        }
        at = at.checked_add(8 + length + length % 2)?;
    }
    None
}

// ID3v2's sizes are syncsafe: seven bits per byte.
fn syncsafe(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .fold(0, |size, &byte| size << 7 | usize::from(byte & 0x7f))
}

// An ID3v2 text frame: its encoding byte, then Latin-1, UTF-16 with a BOM, UTF-16BE or UTF-8 (ID3v2.4, 4.2).
fn id3_text(frame: &[u8]) -> Option<String> {
    let (&encoding, text) = frame.split_first()?;
    let utf16 = |text: &[u8], little: bool| {
        let units: Vec<u16> = text
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&pair| match little {
                true => u16::from_le_bytes(pair),
                false => u16::from_be_bytes(pair),
            })
            .take_while(|&unit| unit != 0)
            .collect();
        String::from_utf16_lossy(&units)
    };
    Some(match encoding {
        0 => text
            .iter()
            .take_while(|&&byte| byte != 0)
            .map(|&byte| char::from(byte))
            .collect(),
        1 => match text {
            [0xff, 0xfe, rest @ ..] => utf16(rest, true),
            [0xfe, 0xff, rest @ ..] => utf16(rest, false),
            _ => return None,
        },
        2 => utf16(text, false),
        3 => String::from_utf8_lossy(text.split(|&byte| byte == 0).next()?).into_owned(),
        _ => return None,
    })
}

// The tag's frames, and where the audio after it starts.
fn id3v2(head: &[u8], tags: &mut Tags) -> usize {
    let Some(header) = head.get(..10).filter(|header| header.starts_with(b"ID3")) else {
        return 0;
    };
    let (version, flags) = (header[3], header[5]);
    let end = (10 + syncsafe(&header[6..10])).min(head.len());
    let mut at = 10;
    if flags & 0x40 != 0 {
        at += match version {
            4 => head.get(10..14).map_or(end, syncsafe),
            _ => be32(head, 10).map_or(end, |size| size as usize + 4),
        };
    }
    let (id_length, header_length) = if version == 2 { (3, 6) } else { (4, 10) };
    while let Some(frame_header) = head
        .get(at..(at + header_length).min(end))
        .filter(|header| header.len() == header_length)
    {
        let size = match version {
            2 => {
                u32::from_be_bytes([0, frame_header[3], frame_header[4], frame_header[5]]) as usize
            }
            3 => be32(frame_header, 4).map_or(0, |size| size as usize),
            _ => syncsafe(&frame_header[4..8]),
        };
        if frame_header[0] == 0 || size == 0 {
            break;
        }
        let Some(frame) =
            head.get(at + header_length..(at + header_length).saturating_add(size).min(end))
        else {
            break;
        };
        // A compressed or encrypted frame is skipped, not misread.
        let hidden =
            version >= 3 && frame_header[9] & (if version == 3 { 0xc0 } else { 0x0c }) != 0;
        let key = match &frame_header[..id_length] {
            b"TIT2" | b"TT2" => "TITLE",
            b"TPE1" | b"TP1" => "ARTIST",
            b"TALB" | b"TAL" => "ALBUM",
            b"TCON" | b"TCO" => "GENRE",
            b"TRCK" | b"TRK" => "TRACKNUMBER",
            b"TDRC" | b"TYER" | b"TYE" => "DATE",
            _ => "",
        };
        if !key.is_empty()
            && !hidden
            && let Some(text) = id3_text(frame)
        {
            tags.set(key, &text);
        }
        at += header_length + size;
    }
    end
}

// ID3v1: the last 128 bytes, `TAG` then 30 bytes each of title, artist and album, and 4 of year, in Latin-1.
fn id3v1(tail: &[u8], tags: &mut Tags) -> bool {
    let Some(tag) = tail
        .len()
        .checked_sub(128)
        .and_then(|at| tail.get(at..))
        .filter(|tag| tag.starts_with(b"TAG"))
    else {
        return false;
    };
    let latin1 = |field: &[u8]| -> String {
        field
            .iter()
            .take_while(|&&byte| byte != 0)
            .map(|&byte| char::from(byte))
            .collect()
    };
    tags.set("TITLE", &latin1(&tag[3..33]));
    tags.set("ARTIST", &latin1(&tag[33..63]));
    tags.set("ALBUM", &latin1(&tag[63..93]));
    tags.set("DATE", &latin1(&tag[93..97]));
    true
}

const BITRATES: [[u16; 15]; 5] = [
    [
        0, 32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448,
    ],
    [
        0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384,
    ],
    [
        0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ],
    [
        0, 32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256,
    ],
    [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
];

struct Frame {
    // Samples per second, samples per frame, bits per second.
    rate: u32,
    samples: u32,
    bitrate: u32,
    side_info: usize,
}

// An MPEG audio frame header (ISO 11172-3, 2.4.1.3): 11 sync bits, version, layer, bitrate and sample rate.
fn frame(word: u32) -> Option<Frame> {
    if word >> 21 != 0x7ff {
        return None;
    }
    let version = (word >> 19) & 3;
    let layer = (word >> 17) & 3;
    let bitrate = ((word >> 12) & 0xf) as usize;
    let rate_index = ((word >> 10) & 3) as usize;
    if version == 1 || layer == 0 || bitrate == 0 || bitrate == 15 || rate_index == 3 {
        return None;
    }
    let mpeg1 = version == 3;
    let table = match (mpeg1, layer) {
        (true, 3) => 0,
        (true, 2) => 1,
        (true, _) => 2,
        (false, 3) => 3,
        (false, _) => 4,
    };
    let rate = [44_100, 48_000, 32_000][rate_index]
        >> match version {
            3 => 0,
            2 => 1,
            _ => 2,
        };
    let samples = match (layer, mpeg1) {
        (3, _) => 384,
        (2, _) | (1, true) => 1152,
        _ => 576,
    };
    let mono = (word >> 6) & 3 == 3;
    let side_info = match (mpeg1, mono) {
        (true, false) => 32,
        (true, true) | (false, false) => 17,
        (false, true) => 9,
    };
    Some(Frame {
        rate,
        samples,
        bitrate: u32::from(BITRATES[table][bitrate]) * 1000,
        side_info,
    })
}

fn mp3(head: &[u8], tail: &[u8], size: u64) -> Option<Metadata> {
    let mut tags = Tags::default();
    let start = id3v2(head, &mut tags);
    let has_v1 = id3v1(tail, &mut tags);
    // The first frame within 64 KiB of the tag, so a file that is no MP3 is not read as one.
    let (at, first) = (start..head.len().min(start + (64 << 10))).find_map(|at| {
        Some((
            at,
            frame(u32::from_be_bytes(head.get(at..at + 4)?.try_into().ok()?))?,
        ))
    })?;
    let header = at + 4;
    let xing = head
        .get(header + first.side_info..header + first.side_info + 12)
        .filter(|info| info.starts_with(b"Xing") || info.starts_with(b"Info"))
        .filter(|info| info[7] & 1 != 0)
        .and_then(|info| be32(info, 8));
    let vbri = head
        .get(header + 32..header + 32 + 18)
        .filter(|info| info.starts_with(b"VBRI"))
        .and_then(|info| be32(info, 14));
    let duration = match xing.or(vbri) {
        Some(frames) => f64::from(frames) * f64::from(first.samples) / f64::from(first.rate),
        None => {
            let audio = size.saturating_sub(at as u64 + if has_v1 { 128 } else { 0 });
            audio as f64 * 8.0 / f64::from(first.bitrate)
        }
    };
    tags.0.duration = Some(Duration::from_secs_f64(duration));
    Some(tags.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn comment_block(fields: &[&str]) -> Vec<u8> {
        let mut block = 3u32.to_le_bytes().to_vec();
        block.extend(b"enc");
        block.extend((fields.len() as u32).to_le_bytes());
        for field in fields {
            block.extend((field.len() as u32).to_le_bytes());
            block.extend(field.as_bytes());
        }
        block
    }

    #[test]
    fn flac_gives_its_length_and_vorbis_comments() {
        let mut flac = b"fLaC\0\0\0\x22".to_vec();
        let mut info = [0u8; 34];
        // 44,100 Hz and 88,200 samples: two seconds.
        info[10..13].copy_from_slice(&[0x0a, 0xc4, 0x40]);
        info[14..18].copy_from_slice(&88_200u32.to_be_bytes());
        flac.extend(info);
        let comments = comment_block(&[
            "TITLE=Canción",
            "artist=Ana",
            "TRACKNUMBER=3/12",
            "DATE=2021-05-02",
        ]);
        flac.push(0x84);
        flac.extend(&(comments.len() as u32).to_be_bytes()[1..]);
        flac.extend(comments);
        let found = metadata(&flac, &[], 0).unwrap();
        assert_eq!(found.duration, Some(Duration::from_secs(2)));
        assert_eq!(
            (found.title.as_deref(), found.author.as_deref()),
            (Some("Canción"), Some("Ana"))
        );
        assert_eq!(
            (found.track, found.created.as_deref()),
            (Some(3), Some("2021-05-02"))
        );
    }

    fn page(granule: u64, packets: &[&[u8]]) -> Vec<u8> {
        let mut page = b"OggS\0\0".to_vec();
        page.extend(granule.to_le_bytes());
        page.extend([0; 12]);
        let lacing: Vec<u8> = packets
            .iter()
            .flat_map(|packet| {
                let mut values = vec![255; packet.len() / 255];
                values.push((packet.len() % 255) as u8);
                values
            })
            .collect();
        page.push(lacing.len() as u8);
        page.extend(&lacing);
        packets.iter().for_each(|packet| page.extend(*packet));
        page
    }

    #[test]
    fn ogg_opus_reads_its_tags_across_lacing_and_its_length_from_the_last_page() {
        let mut head = b"OpusHead\x01\x02".to_vec();
        head.extend(312u16.to_le_bytes());
        let long_title = format!("TITLE={}", "x".repeat(300));
        let tags = [
            b"OpusTags".as_slice(),
            &comment_block(&[&long_title, "ALBUM=Disco"]),
        ]
        .concat();
        let file = [
            page(0, &[&head]),
            page(0, &[&tags]),
            page(96_312, &[b"audio"]),
        ]
        .concat();
        let found = metadata(&file, &file, file.len() as u64).unwrap();
        assert_eq!(found.duration, Some(Duration::from_secs(2)));
        assert_eq!(found.title.map(|title| title.len()), Some(300));
        assert_eq!(found.album.as_deref(), Some("Disco"));
    }

    #[test]
    fn an_ogg_length_too_long_for_a_duration_is_left_out() {
        let mut head = b"\x01vorbis".to_vec();
        head.extend([0; 5]);
        head.extend(1u32.to_le_bytes());
        let tags = [b"\x03vorbis".as_slice(), &comment_block(&["ALBUM=Disco"])].concat();
        let file = [
            page(0, &[&head]),
            page(0, &[&tags]),
            page(u64::MAX - 1, &[b"audio"]),
        ]
        .concat();
        let found = metadata(&file, &file, file.len() as u64).unwrap();
        assert_eq!(found.duration, None);
        assert_eq!(found.album.as_deref(), Some("Disco"));
    }

    #[test]
    fn wav_length_comes_from_its_byte_rate() {
        let mut wav = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0".to_vec();
        let mut format = [0u8; 16];
        format[8..12].copy_from_slice(&176_400u32.to_le_bytes());
        wav.extend(format);
        wav.extend(b"data");
        wav.extend(352_800u32.to_le_bytes());
        assert_eq!(
            metadata(&wav, &[], 0).unwrap().duration,
            Some(Duration::from_secs(2))
        );
    }

    #[test]
    fn mp3_reads_id3v2_frames_and_a_cbr_length() {
        let mut frames = Vec::new();
        for (id, text) in [
            (b"TIT2", "\x03Título"),
            (b"TCON", "\x00(13)"),
            (b"TRCK", "\x007"),
        ] {
            frames.extend(id);
            frames.extend((text.len() as u32).to_be_bytes());
            frames.extend([0, 0]);
            frames.extend(text.as_bytes());
        }
        frames.extend(b"TPE1");
        frames.extend(7u32.to_be_bytes());
        frames.extend([0, 0, 1, 0xff, 0xfe, b'A', 0, b'n', 0]);
        let mut mp3 = b"ID3\x03\0\0".to_vec();
        mp3.extend((frames.len() as u32).to_be_bytes().map(|byte| byte & 0x7f));
        mp3.extend(&frames);
        let start = mp3.len();
        // MPEG-1 layer III, 128 kb/s, 44.1 kHz: 16,000 bytes a second.
        mp3.extend([0xff, 0xfb, 0x90, 0x00]);
        mp3.resize(start + 32_000, 0);
        let found = metadata(&mp3, &mp3, mp3.len() as u64).unwrap();
        assert_eq!(found.duration, Some(Duration::from_secs(2)));
        assert_eq!(found.title.as_deref(), Some("Título"));
        assert_eq!(found.author.as_deref(), Some("An"));
        assert_eq!(
            (found.genre.as_deref(), found.track),
            (Some("Pop"), Some(7))
        );
        assert!(metadata(b"plain text, no frames", &[], 21).is_none());
    }
}
