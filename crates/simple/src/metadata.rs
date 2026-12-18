//! A file's metadata as Spotlight's importers read it: size, pages, duration, title, author, dates, the camera's
//! EXIF and an audio file's ID3 or Vorbis tags, each read within limits (docs/barrierkit/15-backdrops-and-media.md#thumbnails).

mod audio;

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::time::Duration;

use crate::exif::Exif;
use crate::pdf::Document;
use crate::thumbnailing::declared::declared_size;
use crate::thumbnailing::sandbox;

// What a picture's or a song's tags need: the EXIF of a JPEG lies in its first 64 KiB, an ID3 tag with cover art
// rarely passes a few MiB.
const MAX_HEAD: u64 = 16 << 20;
const MAX_TAIL: u64 = 64 << 10;
const MAX_TEXT: usize = 4096;

const EXIF_IFD: u16 = 0x8769;
const MAKE: u16 = 0x010f;
const MODEL: u16 = 0x0110;
const ARTIST: u16 = 0x013b;
const DESCRIPTION: u16 = 0x010e;
const DATE_TIME: u16 = 0x0132;
const WIDTH: u16 = 0x0100;
const HEIGHT: u16 = 0x0101;
const DATE_TIME_ORIGINAL: u16 = 0x9003;
const EXPOSURE_TIME: u16 = 0x829a;
const F_NUMBER: u16 = 0x829d;
const ISO: u16 = 0x8827;
const FOCAL_LENGTH: u16 = 0x920a;
const LENS_MODEL: u16 = 0xa434;
const PIXEL_WIDTH: u16 = 0xa002;
const PIXEL_HEIGHT: u16 = 0xa003;

/// What [`metadata`] finds; a field the file does not hold is None. `width` and `height` are a picture's pixels,
/// upright, or a PDF's first page in points; `created` is ISO 8601 (`2023-01-15T12:30:00`, or only its date).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Metadata {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub pages: Option<u32>,
    pub duration: Option<Duration>,
    pub title: Option<String>,
    pub author: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub track: Option<u32>,
    pub created: Option<String>,
    pub camera: Option<Camera>,
}

/// The camera's EXIF: who made it, its lens and how it exposed the picture.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Camera {
    pub make: Option<String>,
    pub model: Option<String>,
    pub lens: Option<String>,
    /// Seconds, as the fraction EXIF stores (`(1, 250)`).
    pub exposure_time: Option<(u32, u32)>,
    pub f_number: Option<f32>,
    pub iso: Option<u32>,
    /// Millimetres.
    pub focal_length: Option<f32>,
}

/// The metadata of the file at `path` of type `mime`: a PDF's (whole, up to 512 MiB), a picture's or an audio
/// file's (MP3, FLAC, Ogg Vorbis or Opus, WAV; its first 16 MiB and last 64 KiB). The file is untrusted: run it
/// in the sandbox with [`read`].
pub fn metadata(path: &Path, mime: &str) -> Metadata {
    let found = match mime.split('/').next() {
        _ if matches!(mime, "application/pdf" | "application/x-pdf") => path
            .to_str()
            .and_then(sandbox::read_pdf)
            .and_then(|bytes| pdf(&bytes)),
        Some("image") => head(path).map(|bytes| picture(&bytes)),
        Some("audio") => (|| {
            let mut file = File::open(path).ok()?;
            let size = file.metadata().ok()?.len();
            let mut head = Vec::new();
            file.by_ref().take(MAX_HEAD).read_to_end(&mut head).ok()?;
            let mut tail = Vec::new();
            file.seek(SeekFrom::Start(size.saturating_sub(MAX_TAIL)))
                .ok()?;
            file.take(MAX_TAIL).read_to_end(&mut tail).ok()?;
            audio::metadata(&head, &tail, size)
        })(),
        _ => None,
    };
    found.unwrap_or_default()
}

fn head(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(MAX_HEAD)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(bytes)
}

fn pdf(bytes: &[u8]) -> Option<Metadata> {
    let document = Document::new(bytes).ok()?;
    let size = document.page(0).map(|page| page.size());
    Some(Metadata {
        width: size.map(|(width, _)| width.round() as u32),
        height: size.map(|(_, height)| height.round() as u32),
        pages: u32::try_from(document.page_count()).ok(),
        title: document.info("Title").map(capped),
        author: document.info("Author").map(capped),
        created: document.info("CreationDate").as_deref().and_then(iso_date),
        ..Metadata::default()
    })
}

fn picture(bytes: &[u8]) -> Metadata {
    let exif = Exif::find(bytes).or_else(|| Exif::new(bytes));
    let Some(exif) = exif else {
        let size = declared_size(bytes);
        return Metadata {
            width: size.and_then(|(width, _)| u32::try_from(width).ok()),
            height: size.and_then(|(_, height)| u32::try_from(height).ok()),
            ..Metadata::default()
        };
    };
    let first = exif.first_ifd();
    let sub = first
        .and_then(|ifd| exif.number(ifd, EXIF_IFD))
        .map(|at| at as usize);
    let text = |ifd: Option<usize>, tag| exif.text(ifd?, tag).map(capped);
    let number = |ifd: Option<usize>, tag| exif.number(ifd?, tag);
    let ratio = |tag| {
        let (numerator, denominator) = exif.fraction(sub?, tag)?;
        (denominator != 0).then(|| numerator as f32 / denominator as f32)
    };
    let size = declared_size(bytes)
        .and_then(|(width, height)| Some((u32::try_from(width).ok()?, u32::try_from(height).ok()?)))
        .or_else(|| Some((number(first, WIDTH)?, number(first, HEIGHT)?)))
        .or_else(|| Some((number(sub, PIXEL_WIDTH)?, number(sub, PIXEL_HEIGHT)?)));
    let upright = match exif.orientation() {
        Some(5..=8) => size.map(|(width, height)| (height, width)),
        _ => size,
    };
    let camera = Camera {
        make: text(first, MAKE),
        model: text(first, MODEL),
        lens: text(sub, LENS_MODEL),
        exposure_time: sub.and_then(|ifd| exif.fraction(ifd, EXPOSURE_TIME)),
        f_number: ratio(F_NUMBER),
        iso: number(sub, ISO),
        focal_length: ratio(FOCAL_LENGTH),
    };
    Metadata {
        width: upright.map(|(width, _)| width),
        height: upright.map(|(_, height)| height),
        title: text(first, DESCRIPTION),
        author: text(first, ARTIST),
        created: text(sub, DATE_TIME_ORIGINAL)
            .or_else(|| text(first, DATE_TIME))
            .as_deref()
            .and_then(iso_date),
        camera: (camera != Camera::default()).then_some(camera),
        ..Metadata::default()
    }
}

/// `text` cut at [`MAX_TEXT`] bytes on a character boundary.
fn capped(text: impl Into<String>) -> String {
    let mut text = text.into();
    let end = (0..=MAX_TEXT.min(text.len()))
        .rev()
        .find(|&at| text.is_char_boundary(at))
        .unwrap_or(0);
    text.truncate(end);
    text
}

// A date as PDF (`D:20230115123000+01'00'`), EXIF (`2023:01:15 12:30:00`) or a tag (`2023-01-15`, `2023`) writes
// it, as ISO 8601: its first 14 digits read as year, month, day, hours, minutes and seconds.
fn iso_date(text: &str) -> Option<String> {
    let text = match text.strip_prefix("D:") {
        Some(pdf) => pdf.split(['+', '-', 'Z', '\'']).next()?,
        None => text,
    };
    let digits: String = text.chars().filter(char::is_ascii_digit).take(14).collect();
    let part = |range: std::ops::Range<usize>| digits.get(range);
    Some(match digits.len() {
        4..=7 => part(0..4)?.to_owned(),
        8..=11 => format!("{}-{}-{}", part(0..4)?, part(4..6)?, part(6..8)?),
        12..=13 => format!(
            "{}-{}-{}T{}:{}",
            part(0..4)?,
            part(4..6)?,
            part(6..8)?,
            part(8..10)?,
            part(10..12)?
        ),
        14 => format!(
            "{}-{}-{}T{}:{}:{}",
            part(0..4)?,
            part(4..6)?,
            part(6..8)?,
            part(8..10)?,
            part(10..12)?,
            part(12..14)?
        ),
        _ => return None,
    })
}

impl Metadata {
    /// One `key\tvalue` line per field it holds, as the sandbox sends it.
    pub fn encode(&self) -> String {
        let camera = self.camera.clone().unwrap_or_default();
        let fields: [(&str, Option<String>); 17] = [
            ("width", self.width.map(|value| value.to_string())),
            ("height", self.height.map(|value| value.to_string())),
            ("pages", self.pages.map(|value| value.to_string())),
            (
                "duration",
                self.duration.map(|value| value.as_millis().to_string()),
            ),
            ("title", self.title.clone()),
            ("author", self.author.clone()),
            ("album", self.album.clone()),
            ("genre", self.genre.clone()),
            ("track", self.track.map(|value| value.to_string())),
            ("created", self.created.clone()),
            ("make", camera.make),
            ("model", camera.model),
            ("lens", camera.lens),
            (
                "exposure_time",
                camera
                    .exposure_time
                    .map(|(numerator, denominator)| format!("{numerator}/{denominator}")),
            ),
            ("f_number", camera.f_number.map(|value| value.to_string())),
            ("iso", camera.iso.map(|value| value.to_string())),
            (
                "focal_length",
                camera.focal_length.map(|value| value.to_string()),
            ),
        ];
        fields
            .into_iter()
            .filter_map(|(key, value)| {
                Some(format!(
                    "{key}\t{}\n",
                    value?.replace(['\t', '\n', '\r'], " ")
                ))
            })
            .collect()
    }

    /// The fields of [`Metadata::encode`]'s lines; the sandboxed side is not trusted, so each value is checked and
    /// cut at 4 KiB.
    pub fn decode(lines: &str) -> Self {
        let mut metadata = Self::default();
        let mut camera = Camera::default();
        for (key, value) in lines.lines().filter_map(|line| line.split_once('\t')) {
            let text = || Some(capped(value));
            let number = || value.parse::<u32>().ok();
            let real = || value.parse::<f32>().ok().filter(|value| value.is_finite());
            match key {
                "width" => metadata.width = number(),
                "height" => metadata.height = number(),
                "pages" => metadata.pages = number(),
                "duration" => metadata.duration = value.parse().ok().map(Duration::from_millis),
                "title" => metadata.title = text(),
                "author" => metadata.author = text(),
                "album" => metadata.album = text(),
                "genre" => metadata.genre = text(),
                "track" => metadata.track = number(),
                "created" => metadata.created = text(),
                "make" => camera.make = text(),
                "model" => camera.model = text(),
                "lens" => camera.lens = text(),
                "exposure_time" => {
                    camera.exposure_time =
                        value.split_once('/').and_then(|(numerator, denominator)| {
                            Some((numerator.parse().ok()?, denominator.parse().ok()?))
                        })
                }
                "f_number" => camera.f_number = real(),
                "iso" => camera.iso = number(),
                "focal_length" => camera.focal_length = real(),
                _ => {}
            }
        }
        metadata.camera = (camera != Camera::default()).then_some(camera);
        metadata
    }
}

/// The hidden subcommand that reads a file's metadata in the sandbox: `PROGRAM --read-metadata FILE MIME` prints
/// [`Metadata::encode`].
pub const READ_METADATA: &str = "--read-metadata";

/// The metadata of `file`, read by `program` (which calls [`read_in_sandbox`] for `READ_METADATA`) in the
/// sandbox; None without a sandbox or when the run fails.
pub fn read(program: &Path, file: &Path, mime: &str) -> Option<Metadata> {
    let input = Path::new(sandbox::INPUT);
    let arguments = [
        std::ffi::OsStr::new(READ_METADATA),
        input.as_os_str(),
        std::ffi::OsStr::new(mime),
    ];
    let output = sandbox::run(program, &arguments, file, input)?;
    Some(Metadata::decode(&String::from_utf8_lossy(
        &output.read("stdout")?,
    )))
}

/// The sandboxed side of `READ_METADATA`, given the arguments after it: its exit code.
pub fn read_in_sandbox(arguments: &[String]) -> i32 {
    let [input, mime] = arguments else {
        return 2;
    };
    sandbox::limit_memory();
    print!("{}", metadata(Path::new(input), mime).encode());
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_of_every_writer_become_iso() {
        assert_eq!(
            iso_date("D:20230115123000+01'00'").as_deref(),
            Some("2023-01-15T12:30:00")
        );
        assert_eq!(iso_date("D:20230115+01'00'").as_deref(), Some("2023-01-15"));
        assert_eq!(
            iso_date("2023:01:15 12:30:00").as_deref(),
            Some("2023-01-15T12:30:00")
        );
        assert_eq!(
            iso_date("2023-01-15T12:30").as_deref(),
            Some("2023-01-15T12:30")
        );
        assert_eq!(iso_date("2023").as_deref(), Some("2023"));
        assert_eq!(iso_date("soon"), None);
    }

    #[test]
    fn a_pdf_gives_its_pages_size_and_info() {
        let file = b"%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
            2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n\
            3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] >> endobj\n\
            4 0 obj << /Title (Hola) /Author <FEFF0041006E0061> /CreationDate (D:20230115123000Z) >> endobj\n\
            trailer << /Root 1 0 R /Info 4 0 R >>";
        let found = pdf(file).unwrap();
        assert_eq!(
            (found.width, found.height, found.pages),
            (Some(200), Some(100), Some(1))
        );
        assert_eq!(found.title.as_deref(), Some("Hola"));
        assert_eq!(found.author.as_deref(), Some("Ana"));
        assert_eq!(found.created.as_deref(), Some("2023-01-15T12:30:00"));
    }

    #[test]
    fn a_picture_gives_its_upright_size_and_camera() {
        // IFD0: Orientation 6, Model "Cam", the Exif IFD at 50 with ISO 200 and FNumber 28/10.
        let mut tiff = b"MM\0*\0\0\0\x08\0\x03".to_vec();
        tiff.extend([0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0]);
        tiff.extend([0x01, 0x10, 0, 2, 0, 0, 0, 4, b'C', b'a', b'm', 0]);
        tiff.extend([0x87, 0x69, 0, 4, 0, 0, 0, 1, 0, 0, 0, 50]);
        tiff.extend(0u32.to_be_bytes());
        tiff.extend([0, 2]);
        tiff.extend([0x88, 0x27, 0, 3, 0, 0, 0, 1, 0, 200, 0, 0]);
        tiff.extend([0x82, 0x9d, 0, 5, 0, 0, 0, 1, 0, 0, 0, 80]);
        tiff.extend(0u32.to_be_bytes());
        tiff.extend(28u32.to_be_bytes());
        tiff.extend(10u32.to_be_bytes());
        let mut jpeg = vec![0xff, 0xd8, 0xff, 0xe1];
        jpeg.extend(((tiff.len() + 8) as u16).to_be_bytes());
        jpeg.extend(b"Exif\0\0");
        jpeg.extend(&tiff);
        jpeg.extend([0xff, 0xc0, 0, 17, 8, 0, 30, 0, 40]);
        let found = picture(&jpeg);
        assert_eq!((found.width, found.height), (Some(30), Some(40)));
        let camera = found.camera.unwrap();
        assert_eq!(camera.model.as_deref(), Some("Cam"));
        assert_eq!((camera.iso, camera.f_number), (Some(200), Some(2.8)));
        let plain = picture(b"GIF89a\x0a\0\x05\0");
        assert_eq!(
            (plain.width, plain.height, plain.camera),
            (Some(10), Some(5), None)
        );
    }

    #[test]
    fn encode_and_decode_carry_every_field_and_refuse_bad_values() {
        let metadata = Metadata {
            width: Some(10),
            pages: Some(3),
            duration: Some(Duration::from_millis(61_500)),
            title: Some("a\tb\nc".to_owned()),
            track: Some(4),
            created: Some("2023".to_owned()),
            camera: Some(Camera {
                exposure_time: Some((1, 250)),
                f_number: Some(2.8),
                ..Camera::default()
            }),
            ..Metadata::default()
        };
        let decoded = Metadata::decode(&metadata.encode());
        assert_eq!(decoded.title.as_deref(), Some("a b c"));
        assert_eq!(
            Metadata {
                title: metadata.title.clone(),
                ..decoded
            },
            metadata
        );
        let hostile = format!("width\t-1\nf_number\tNaN\ntitle\t{}\n", "é".repeat(5000));
        let decoded = Metadata::decode(&hostile);
        assert_eq!((decoded.width, decoded.camera), (None, None));
        assert_eq!(decoded.title.map(|title| title.len()), Some(4096));
    }
}
