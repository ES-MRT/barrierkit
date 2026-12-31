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
