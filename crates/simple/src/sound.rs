use std::f32::consts::TAU;
use std::io::{self, Read};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Samples a second of the sound a [`Spectrum`] hears, one channel.
pub const RATE: u32 = 16_000;

const WINDOW: usize = 1024;
const LOWEST_PITCH: f32 = 60.0;
const HIGHEST_PITCH: f32 = 7_000.0;
const QUIETEST: f32 = 0.003;
const LOUDEST_HALVES_IN: f32 = 3.0;
const GRAVITY: f32 = 9.0;
const LONGEST_STEP: Duration = Duration::from_millis(100);
const SILENT_AFTER: Duration = Duration::from_millis(150);

/// The bars of a sound's spectrum, as an audio visualizer draws them.
pub struct Spectrum {
    heard: Vec<f32>,
    next: usize,
    fresh: bool,
    taper: Vec<f32>,
    turns: Vec<(f32, f32)>,
    real: Vec<f32>,
    imaginary: Vec<f32>,
    edges: Vec<usize>,
    bars: Vec<f32>,
    falls: Vec<f32>,
    loudest: f32,
    drawn: Option<Instant>,
    heard_at: Option<Instant>,
}

impl Spectrum {
    pub fn new(bars: usize) -> Self {
        let turn = |step: usize| TAU * step as f32 / WINDOW as f32;
        let edge = |bar: usize| {
            let pitch =
                LOWEST_PITCH * (HIGHEST_PITCH / LOWEST_PITCH).powf(bar as f32 / bars as f32);
            (pitch * WINDOW as f32 / RATE as f32).round() as usize
        };
        Self {
            heard: vec![0.0; WINDOW],
            next: 0,
            fresh: false,
            taper: (0..WINDOW)
                .map(|step| 0.5 - 0.5 * turn(step).cos())
                .collect(),
            turns: (0..WINDOW / 2)
                .map(|step| (turn(step).cos(), -turn(step).sin()))
                .collect(),
            real: vec![0.0; WINDOW],
            imaginary: vec![0.0; WINDOW],
            edges: (0..=bars).map(edge).collect(),
            bars: vec![0.0; bars],
            falls: vec![0.0; bars],
            loudest: QUIETEST,
            drawn: None,
            heard_at: None,
        }
    }

    /// Takes the next samples of the sound, from −1 to 1 at [`RATE`].
    pub fn hear(&mut self, samples: &[f32]) {
        for sample in samples {
            self.heard[self.next] = *sample;
            self.next = (self.next + 1) % WINDOW;
        }
        self.fresh |= !samples.is_empty();
    }

    /// Each bar's height from 0 to 1 at `now`, the lowest pitch first; the loudest of the last seconds reaches 1.
    pub fn bars(&mut self, now: Instant) -> &[f32] {
        let step = self
            .drawn
            .replace(now)
            .map_or(Duration::ZERO, |drawn| now.saturating_duration_since(drawn))
            .min(LONGEST_STEP)
            .as_secs_f32();
        if std::mem::take(&mut self.fresh) {
            self.heard_at = Some(now);
        } else if self
            .heard_at
            .is_none_or(|at| now.saturating_duration_since(at) > SILENT_AFTER)
        {
            self.heard.fill(0.0);
        }
        for (index, (real, imaginary)) in self.real.iter_mut().zip(&mut self.imaginary).enumerate()
        {
            *real = self.heard[(self.next + index) % WINDOW] * self.taper[index];
            *imaginary = 0.0;
        }
        transform(&mut self.real, &mut self.imaginary, &self.turns);
        let (real, imaginary) = (&self.real, &self.imaginary);
        let loudness = |band: &[usize]| {
            (band[0]..band[1].max(band[0] + 1))
                .map(|bin| real[bin].powi(2) + imaginary[bin].powi(2))
                .sum::<f32>()
                .sqrt()
                * 4.0
                / WINDOW as f32
        };
        let peak = self.edges.windows(2).map(loudness).fold(0.0, f32::max);
        self.loudest = (self.loudest * 0.5f32.powf(step / LOUDEST_HALVES_IN))
            .max(peak)
            .max(QUIETEST);
        for ((bar, fall), band) in self
            .bars
            .iter_mut()
            .zip(&mut self.falls)
            .zip(self.edges.windows(2))
        {
            let level = (loudness(band) / self.loudest).sqrt();
            *fall = if level >= *bar {
                0.0
            } else {
                *fall + GRAVITY * step
            };
            *bar = level.max(*bar - *fall * step);
        }
        &self.bars
    }
}

fn transform(real: &mut [f32], imaginary: &mut [f32], turns: &[(f32, f32)]) {
    let size = real.len();
    let mut mirrored = 0;
    for index in 1..size {
        let mut bit = size >> 1;
        while mirrored & bit != 0 {
            mirrored ^= bit;
            bit >>= 1;
        }
        mirrored |= bit;
        if index < mirrored {
            real.swap(index, mirrored);
            imaginary.swap(index, mirrored);
        }
    }
    let mut span = 2;
    while span <= size {
        for start in (0..size).step_by(span) {
            for step in 0..span / 2 {
                let (cos, sin) = turns[step * (size / span)];
                let (low, high) = (start + step, start + step + span / 2);
                let turned = (
                    real[high] * cos - imaginary[high] * sin,
                    real[high] * sin + imaginary[high] * cos,
                );
                real[high] = real[low] - turned.0;
                imaginary[high] = imaginary[low] - turned.1;
                real[low] += turned.0;
                imaginary[low] += turned.1;
            }
        }
        span *= 2;
    }
}

/// Hears what the default output plays, through `parec`, until it drops.
pub struct Listener {
    parec: Child,
    heard: Arc<Mutex<Vec<f32>>>,
}

impl Listener {
    /// Fails where there is no `parec`; `client` is the name the sound server shows for the stream.
    pub fn start(client: &str) -> io::Result<Self> {
        let mut parec = Command::new("parec")
            .args(["--format=s16le", "--channels=1", "--latency-msec=20"])
            .arg("--device=@DEFAULT_MONITOR@")
            .arg(format!("--rate={RATE}"))
            .arg(format!("--client-name={client}"))
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let heard = Arc::new(Mutex::new(Vec::with_capacity(2 * WINDOW)));
        if let Some(mut sound) = parec.stdout.take() {
            let heard = heard.clone();
            std::thread::spawn(move || {
                let mut chunk = [0; 256];
                while sound.read_exact(&mut chunk).is_ok() {
                    let mut heard = heard.lock().unwrap_or_else(PoisonError::into_inner);
                    if heard.len() >= WINDOW {
                        heard.clear();
                    }
                    heard.extend(samples(&chunk));
                }
            });
        }
        Ok(Self { parec, heard })
    }

    /// Moves what was heard since the last call into `spectrum`.
    pub fn pour(&self, spectrum: &mut Spectrum) {
        let mut heard = self.heard.lock().unwrap_or_else(PoisonError::into_inner);
        spectrum.hear(&heard);
        heard.clear();
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.parec.kill();
        let _ = self.parec.wait();
    }
}

fn samples(bytes: &[u8]) -> impl Iterator<Item = f32> {
    bytes
        .as_chunks()
        .0
        .iter()
        .map(|sample| f32::from(i16::from_le_bytes(*sample)) / f32::from(i16::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(pitch: f32, loudness: f32) -> Vec<f32> {
        (0..WINDOW)
            .map(|step| loudness * (TAU * pitch * step as f32 / RATE as f32).sin())
            .collect()
    }

    fn tallest(bars: &[f32]) -> usize {
        (0..bars.len())
            .max_by(|a, b| bars[*a].total_cmp(&bars[*b]))
            .unwrap()
    }

    #[test]
    fn a_tone_lifts_the_bar_of_its_pitch_to_the_top_and_leaves_the_others_low() {
        let now = Instant::now();
        for (pitch, bar) in [(90.0, 0), (440.0, 2), (1_000.0, 3), (5_000.0, 5)] {
            let mut spectrum = Spectrum::new(6);
            spectrum.hear(&tone(pitch, 0.5));
            let bars = spectrum.bars(now);
            assert_eq!(tallest(bars), bar, "{pitch} Hz");
            assert!((bars[bar] - 1.0).abs() < 1e-3);
            assert!(bars.iter().filter(|height| **height > 0.4).count() == 1);
        }
    }

    #[test]
    fn a_quiet_tone_reaches_the_top_as_a_loud_one_and_silence_stays_flat() {
        let now = Instant::now();
        let mut quiet = Spectrum::new(6);
        quiet.hear(&tone(440.0, 0.02));
        assert!((quiet.bars(now)[2] - 1.0).abs() < 1e-3);
        let mut silent = Spectrum::new(6);
        silent.hear(&tone(440.0, 0.0001));
        assert!(silent.bars(now).iter().all(|height| *height < 0.25));
    }

    #[test]
    fn a_bar_falls_faster_and_faster_once_its_sound_ends() {
        let start = Instant::now();
        let mut spectrum = Spectrum::new(6);
        spectrum.hear(&tone(440.0, 0.5));
        spectrum.bars(start);
        spectrum.hear(&vec![0.0; WINDOW]);
        let frame = Duration::from_millis(16);
        let first = 1.0 - spectrum.bars(start + frame)[2];
        spectrum.hear(&[0.0]);
        let second = 1.0 - first - spectrum.bars(start + 2 * frame)[2];
        assert!(first > 0.0 && second > first);
        for frames in 3..40 {
            spectrum.hear(&[0.0]);
            spectrum.bars(start + frames * frame);
        }
        assert_eq!(spectrum.bars(start + 40 * frame)[2], 0.0);
    }

    #[test]
    fn a_sound_that_stops_arriving_counts_as_silence() {
        let start = Instant::now();
        let mut spectrum = Spectrum::new(6);
        spectrum.hear(&tone(440.0, 0.5));
        spectrum.bars(start);
        let mut at = start;
        for _ in 0..60 {
            at += Duration::from_millis(16);
            spectrum.bars(at);
        }
        assert_eq!(spectrum.bars(at)[2], 0.0);
    }

    #[test]
    fn recorded_bytes_are_little_endian_samples_from_minus_one_to_one() {
        let heard: Vec<f32> = samples(&[0xff, 0x7f, 0x00, 0x00, 0x01, 0x80, 0x09]).collect();
        assert_eq!(heard, [1.0, 0.0, -1.0]);
    }
}
