//! Songs with known beats, made by the app's own band, to try the beat
//! finder on. None of them is a real recording: a real one has singing, a
//! room and a mix that this band cannot stand in for.

use arcade_sdk::Rng;

use super::beats;
use super::synth::Tape;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    /// Bass drum on 1 and 3, snare on 2 and 4, hats on every half beat.
    Rock,
    /// Bass drum on every beat and an open hat between.
    Club,
    /// A slow, sparse beat with long chords.
    Ballad,
    /// Bass drum, bass and chords mostly off the beat, busy hats.
    Funk,
    /// Long-short halves on a ride cymbal and a walking bass.
    Swing,
    /// Three in a bar: bass on one, chords on two and three.
    Waltz,
    /// Keys and bass with no drums at all.
    Bare,
}

#[derive(Clone, Copy, Debug)]
pub struct Recipe {
    pub style: Style,
    pub bpm: f64,
    pub bars: usize,
    /// Bars at the start with only soft held chords and hats.
    pub quiet: usize,
    /// Beats of tune before the first whole bar.
    pub pickup: usize,
    /// How much faster it is at the end than at the start: 0.06 is 6%.
    pub drift: f64,
    /// Hiss over everything, against a loudest sample of 1.
    pub noise: f32,
    /// How far each note may be from its place, in seconds.
    pub loose: f32,
    pub seed: u64,
}

impl Recipe {
    pub fn new(style: Style, bpm: f64) -> Self {
        // About a minute and a quarter of music.
        let per_bar = if style == Style::Waltz { 3.0 } else { 4.0 };
        Self { style, bpm, bars: (75.0 * bpm / 60.0 / per_bar) as usize, quiet: 0, pickup: 0, drift: 0.0, noise: 0.0, loose: 0.006, seed: bpm as u64 * 7 + style as u64 }
    }
}

pub struct Song {
    pub mono: Vec<f32>,
    pub rate: f64,
    pub beats: Vec<f64>,
    pub downbeats: Vec<f64>,
}

/// Chords by their lowest note, and whether they are minor.
const PROGRESSIONS: [[(f32, bool); 4]; 4] = [
    [(43.0, false), (40.0, true), (36.0, false), (38.0, false)],
    [(45.0, true), (41.0, false), (36.0, false), (43.0, false)],
    [(38.0, false), (45.0, false), (47.0, true), (43.0, false)],
    [(40.0, true), (40.0, true), (45.0, true), (47.0, false)],
];

/// Plays a recipe.
pub fn play(r: Recipe) -> Song {
    let per_bar = if r.style == Style::Waltz { 3 } else { 4 };
    let total = r.pickup + r.bars * per_bar;
    // Beat times, with the drift spread evenly over the song.
    let mut beats = vec![0.7f64];
    for i in 0..total {
        let bpm = r.bpm * (1.0 + r.drift * i as f64 / total as f64);
        beats.push(beats[i] + 60.0 / bpm);
    }
    let mut rng = Rng::new(r.seed + 11);
    let mut tape = Tape::new(24000.0, beats[total] + 1.0);
    let at = |beat: f64| {
        let i = (beat as usize).min(total - 1);
        beats[i] + (beats[i + 1] - beats[i]) * (beat - i as f64)
    };
    let progression = PROGRESSIONS[rng.below(4)];
    let beat = (60.0 / r.bpm) as f32;
    let swing = if r.style == Style::Swing { 0.66 } else { 0.5 };
    let scale = [0.0, 2.0, 4.0, 7.0, 9.0];
    let mut loose = {
        let mut rng = Rng::new(r.seed + 99);
        move || rng.range(-r.loose, r.loose) as f64
    };
    // The tune leads in before the first bar.
    for i in 0..r.pickup {
        tape.pluck(at(i as f64) + loose(), beat * 0.8, 74.0 + i as f32 * 2.0, 0.3, 0.0);
    }
    for bar in 0..r.bars {
        let start = (r.pickup + bar * per_bar) as f64;
        let mut t = |b: f64| at(start + b) + loose();
        let (root, minor) = progression[bar % 4];
        let chord = [root + 24.0, root + 24.0 + if minor { 3.0 } else { 4.0 }, root + 31.0];
        if bar < r.quiet {
            chord.iter().for_each(|&n| tape.pad(t(0.0), beat * per_bar as f32, n, 0.05, 0.0));
            (0..per_bar).for_each(|b| tape.hat(t(b as f64), 0.03, false));
            continue;
        }
        let tune = |tape: &mut Tape, rng: &mut Rng, t: &mut dyn FnMut(f64) -> f64, places: &[f64], volume: f32| {
            for &place in places {
                if rng.unit() < 0.75 {
                    let note = root + 36.0 + scale[rng.below(5)];
                    tape.pluck(t(place), beat * 0.6, note, volume, 0.1);
                }
            }
        };
        match r.style {
            Style::Rock => {
                [0.0, 2.0].iter().for_each(|&b| tape.kick(t(b), 0.9));
                if bar % 2 == 1 {
                    tape.kick(t(2.5), 0.7);
                }
                [1.0, 3.0].iter().for_each(|&b| tape.snare(t(b), 0.7));
                (0..8).for_each(|i| tape.hat(t(i as f64 / 2.0), 0.14, false));
                (0..8).for_each(|i| tape.bass(t(i as f64 / 2.0), beat * 0.45, root, 0.3));
                chord.iter().for_each(|&n| tape.keys(t(0.0), beat * 3.5, n, 0.12, 0.0));
                tune(&mut tape, &mut rng, &mut t, &[0.0, 0.5, 1.5, 2.0, 3.0, 3.5], 0.18);
            }
            Style::Club => {
                (0..4).for_each(|i| tape.kick(t(i as f64), 0.95));
                [1.0, 3.0].iter().for_each(|&b| tape.clap(t(b), 0.8));
                (0..4).for_each(|i| tape.hat(t(i as f64 + 0.5), 0.3, true));
                (0..4).for_each(|i| tape.bass(t(i as f64 + 0.5), beat * 0.4, root, 0.4));
                [0.0, 0.75, 1.5, 2.5, 3.25].iter().for_each(|&b| chord.iter().for_each(|&n| tape.keys(t(b), beat * 0.3, n, 0.09, 0.2)));
                tune(&mut tape, &mut rng, &mut t, &[0.0, 0.75, 1.5, 2.0, 2.75, 3.5], 0.15);
            }
            Style::Ballad => {
                tape.kick(t(0.0), 0.7);
                tape.kick(t(2.5), 0.4);
                [1.0, 3.0].iter().for_each(|&b| tape.snare(t(b), 0.35));
                (0..8).for_each(|i| tape.hat(t(i as f64 / 2.0), 0.07, false));
                tape.bass(t(0.0), beat * 1.9, root, 0.3);
                tape.bass(t(2.0), beat * 1.9, root + 7.0, 0.25);
                chord.iter().for_each(|&n| tape.pad(t(0.0), beat * 4.0, n, 0.08, 0.0));
                chord.iter().enumerate().for_each(|(i, &n)| tape.keys(t(i as f64), beat * 2.0, n, 0.14, 0.0));
                tune(&mut tape, &mut rng, &mut t, &[0.0, 1.0, 1.5, 2.0, 3.0], 0.2);
            }
            Style::Funk => {
                [0.0, 0.75, 2.5].iter().for_each(|&b| tape.kick(t(b), 0.9));
                [1.0, 3.0].iter().for_each(|&b| tape.snare(t(b), 0.7));
                tape.snare(t(1.75), 0.15);
                tape.snare(t(2.25), 0.15);
                (0..16).for_each(|i| tape.hat(t(i as f64 / 4.0), if i % 2 == 0 { 0.14 } else { 0.09 }, i == 10));
                for (b, up) in [(0.0, 0.0), (0.75, 12.0), (1.5, 0.0), (2.5, 7.0), (3.25, 10.0), (3.5, 12.0)] {
                    tape.bass(t(b), beat * 0.3, root + up, 0.4);
                }
                [0.5, 1.75, 2.75].iter().for_each(|&b| chord.iter().for_each(|&n| tape.keys(t(b), beat * 0.2, n + 12.0, 0.12, 0.3)));
                tune(&mut tape, &mut rng, &mut t, &[0.25, 0.75, 1.5, 2.25, 3.5], 0.15);
            }
            Style::Swing => {
                (0..4).for_each(|i| tape.hat(t(i as f64), 0.3, true));
                [1.0 + swing, 3.0 + swing].iter().for_each(|&b| tape.hat(t(b), 0.24, false));
                [1.0, 3.0].iter().for_each(|&b| tape.snare(t(b), 0.2));
                (0..4).for_each(|i| tape.kick(t(i as f64), 0.3));
                for (i, up) in [0.0, 4.0, 7.0, 9.0].into_iter().enumerate() {
                    tape.bass(t(i as f64), beat * 0.9, root + up, 0.45);
                }
                [swing, 2.0 + swing].iter().for_each(|&b| chord.iter().for_each(|&n| tape.keys(t(b), beat * 0.4, n, 0.12, 0.2)));
                tune(&mut tape, &mut rng, &mut t, &[0.0, swing, 1.0, 1.0 + swing, 2.0, 3.0, 3.0 + swing], 0.18);
            }
            Style::Waltz => {
                tape.kick(t(0.0), 0.7);
                tape.bass(t(0.0), beat * 1.4, root, 0.45);
                [1.0, 2.0].iter().for_each(|&b| {
                    chord.iter().for_each(|&n| tape.keys(t(b), beat * 0.6, n, 0.13, 0.0));
                    tape.hat(t(b), 0.2, false);
                });
                tune(&mut tape, &mut rng, &mut t, &[0.0, 1.0, 1.5, 2.0], 0.2);
            }
            Style::Bare => {
                tape.bass(t(0.0), beat * 1.8, root, 0.4);
                tape.bass(t(2.0), beat * 1.8, root + 7.0, 0.35);
                (0..8).for_each(|i| tape.keys(t(i as f64 / 2.0), beat * 0.9, chord[[0, 1, 2, 1, 0, 2, 1, 2][i]], 0.2, 0.0));
                tune(&mut tape, &mut rng, &mut t, &[0.0, 1.0, 2.0, 2.5, 3.0], 0.25);
            }
        }
    }
    tape.level_to(0.9);
    let mut hiss = Rng::new(r.seed + 5);
    let mono = tape.frames.iter().map(|f| (f[0] + f[1]) / 2.0 + if r.noise > 0.0 { hiss.range(-r.noise, r.noise) } else { 0.0 }).collect();
    let downbeats = (0..r.bars).map(|bar| beats[r.pickup + bar * per_bar]).collect();
    beats.truncate(total);
    Song { mono, rate: 24000.0, beats, downbeats }
}

/// How well the finder did on one song.
#[derive(Clone, Copy, Debug)]
pub struct Marks {
    pub found_bpm: f64,
    pub per_bar: usize,
    pub sure: f32,
    /// The tempo is within 4%.
    pub tempo: bool,
    /// The tempo is, or half or twice it is.
    pub tempo_or_octave: bool,
    /// The share of the song's beats with a found beat within 70 ms, less
    /// for beats found where there are none.
    pub beats: f64,
    /// The same for the beats that start a bar.
    pub downbeats: f64,
    /// The typical distance from a beat to the one found for it, in
    /// milliseconds: later is positive.
    pub late_ms: f64,
}

fn agreement(truth: &[f64], found: &[f64]) -> f64 {
    let (from, to) = (truth[0] - 0.07, truth[truth.len() - 1] + 0.07);
    let found: Vec<f64> = found.iter().copied().filter(|t| (from..=to).contains(t)).collect();
    let hits = truth.iter().filter(|t| found.iter().any(|f| (*t - f).abs() <= 0.07)).count() as f64;
    2.0 * hits / (truth.len() + found.len()) as f64
}

pub fn mark(song: &Song, bpm: f64) -> Marks {
    let map = beats::find(&song.mono, song.rate).expect("some beats");
    let ratio = map.bpm() / bpm;
    let downbeats: Vec<f64> = map.downbeats().map(|i| map.beats[i]).collect();
    let mut off: Vec<f64> = song.beats.iter().filter_map(|t| map.beats.iter().map(|f| f - t).min_by(|a, b| a.abs().total_cmp(&b.abs()))).filter(|d| d.abs() < 0.07).collect();
    off.sort_by(f64::total_cmp);
    Marks {
        found_bpm: map.bpm(),
        per_bar: map.per_bar,
        sure: map.sure,
        tempo: (ratio - 1.0).abs() < 0.04,
        tempo_or_octave: [0.5, 1.0, 2.0].iter().any(|r| (ratio / r - 1.0).abs() < 0.04),
        beats: agreement(&song.beats, &map.beats),
        downbeats: agreement(&song.downbeats, &downbeats),
        late_ms: off.get(off.len() / 2).copied().unwrap_or(0.0) * 1000.0,
    }
}
