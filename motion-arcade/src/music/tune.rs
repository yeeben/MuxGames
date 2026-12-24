//! The built-in tune: a short original piece, written out below and played
//! by the app's own band. It needs nothing installed and no network, and its
//! beats are known because they are where it was written.
//!
//! It is in G, four in a bar at 112 beats a minute, and is made of parts of
//! eight bars so that a dance routine can follow it: a quiet opening, a
//! verse, a chorus, the two again with more going on, a calm middle, and the
//! chorus twice more to finish.

use arcade_sdk::music::BeatMap;

use super::synth::Tape;

pub const TITLE: &str = "Motion Arcade Theme (Built In)";
pub const BPM: f64 = 112.0;
const PER_BAR: usize = 4;
/// Silence before the first beat, so that it is not cut off.
const LEAD: f64 = 0.25;
const RATE: f32 = 48000.0;

/// A chord: the bass note, then the notes of the keys over it, as MIDI
/// note numbers.
type Chord = (f32, [f32; 3]);
const G: Chord = (43.0, [67.0, 71.0, 74.0]);
const EM: Chord = (40.0, [67.0, 71.0, 76.0]);
const C: Chord = (36.0, [67.0, 72.0, 76.0]);
const D: Chord = (38.0, [66.0, 69.0, 74.0]);
const AM: Chord = (45.0, [69.0, 72.0, 76.0]);
const BM: Chord = (47.0, [66.0, 71.0, 74.0]);

const VERSE: [Chord; 8] = [G, EM, C, D, G, EM, AM, D];
const CHORUS: [Chord; 8] = [C, D, G, EM, C, D, G, G];
const MIDDLE: [Chord; 8] = [EM, BM, C, G, EM, BM, AM, D];

/// A tune over eight bars: (beat it starts on, beats it lasts, MIDI note).
type Line = &'static [(f32, f32, f32)];
const VERSE_LINE: Line = &[
    (0.0, 0.75, 74.0), (0.75, 0.75, 71.0), (1.5, 1.0, 74.0), (3.0, 0.5, 76.0), (3.5, 0.5, 74.0),
    (4.0, 1.5, 71.0), (6.0, 0.5, 67.0), (6.5, 0.5, 69.0), (7.0, 1.0, 71.0),
    (8.0, 0.75, 72.0), (8.75, 0.75, 71.0), (9.5, 1.0, 69.0), (11.0, 1.0, 67.0),
    (12.0, 2.5, 69.0), (15.0, 0.5, 71.0), (15.5, 0.5, 72.0),
    (16.0, 0.75, 74.0), (16.75, 0.75, 71.0), (17.5, 1.0, 74.0), (19.0, 0.5, 76.0), (19.5, 0.5, 78.0),
    (20.0, 1.5, 79.0), (22.0, 0.5, 76.0), (22.5, 0.5, 74.0), (23.0, 1.0, 71.0),
    (24.0, 0.75, 72.0), (24.75, 0.75, 74.0), (25.5, 1.0, 76.0), (27.0, 1.0, 72.0),
    (28.0, 3.0, 74.0),
];
const CHORUS_LINE: Line = &[
    (0.0, 1.0, 79.0), (1.0, 0.5, 76.0), (1.5, 1.0, 79.0), (2.5, 1.5, 76.0),
    (4.0, 1.0, 78.0), (5.0, 0.5, 74.0), (5.5, 1.0, 78.0), (6.5, 1.5, 81.0),
    (8.0, 0.5, 83.0), (8.5, 0.5, 81.0), (9.0, 1.0, 79.0), (10.0, 0.5, 74.0), (10.5, 1.5, 79.0),
    (12.0, 1.0, 76.0), (13.0, 1.0, 79.0), (14.0, 2.0, 83.0),
    (16.0, 1.0, 79.0), (17.0, 0.5, 76.0), (17.5, 1.0, 79.0), (18.5, 1.5, 76.0),
    (20.0, 1.0, 78.0), (21.0, 0.5, 74.0), (21.5, 1.0, 78.0), (22.5, 1.5, 81.0),
    (24.0, 0.5, 83.0), (24.5, 0.5, 81.0), (25.0, 0.5, 79.0), (25.5, 0.5, 78.0), (26.0, 2.0, 79.0),
    (28.0, 0.5, 74.0), (28.5, 0.5, 76.0), (29.0, 0.5, 78.0), (29.5, 1.5, 79.0),
];
const MIDDLE_LINE: Line = &[
    (0.0, 3.0, 71.0), (3.0, 1.0, 74.0), (4.0, 3.0, 78.0), (8.0, 3.0, 76.0), (11.0, 1.0, 74.0), (12.0, 3.0, 71.0),
    (16.0, 3.0, 79.0), (19.0, 1.0, 76.0), (20.0, 3.0, 74.0), (24.0, 3.0, 72.0), (28.0, 1.0, 74.0), (29.0, 1.0, 76.0), (30.0, 1.0, 78.0), (31.0, 1.0, 81.0),
];

/// One part of the piece.
struct Part {
    chords: [Chord; 8],
    bars: usize,
    line: Option<Line>,
    /// How much of the band plays: 0 is keys alone, 1 adds hats and bass, 2
    /// the drums, 3 busier hats and claps.
    band: u8,
}

const PARTS: [Part; 9] = [
    Part { chords: VERSE, bars: 4, line: None, band: 1 },
    Part { chords: VERSE, bars: 8, line: Some(VERSE_LINE), band: 2 },
    Part { chords: CHORUS, bars: 8, line: Some(CHORUS_LINE), band: 3 },
    Part { chords: VERSE, bars: 8, line: Some(VERSE_LINE), band: 3 },
    Part { chords: CHORUS, bars: 8, line: Some(CHORUS_LINE), band: 3 },
    Part { chords: MIDDLE, bars: 8, line: Some(MIDDLE_LINE), band: 1 },
    Part { chords: CHORUS, bars: 8, line: Some(CHORUS_LINE), band: 3 },
    Part { chords: CHORUS, bars: 8, line: Some(CHORUS_LINE), band: 3 },
    Part { chords: [G; 8], bars: 1, line: None, band: 0 },
];

/// The tune's beats, as written, and how much of the band plays on each.
pub fn beats() -> BeatMap {
    let loud: Vec<f32> = PARTS.iter().flat_map(|part| std::iter::repeat_n([0.3, 0.45, 0.85, 1.0][part.band as usize], part.bars * PER_BAR)).collect();
    BeatMap { loud: loud.clone(), ..BeatMap::steady(LEAD, BPM, loud.len(), PER_BAR) }
}

pub fn seconds() -> f64 {
    let map = beats();
    map.time_of(map.beats.len() as f64) + 1.5
}

/// Plays the tune onto a tape. It takes a moment: do it off the main thread.
pub fn play() -> Tape {
    let map = beats();
    let mut tape = Tape::new(RATE, seconds());
    let beat = 60.0 / BPM as f32;
    let mut start = 0.0f64;
    for (p, part) in PARTS.iter().enumerate() {
        for bar in 0..part.bars {
            let (bass, keys) = part.chords[bar];
            let at = |beats: f64| map.time_of(start + (bar * PER_BAR) as f64 + beats);
            let last = p == PARTS.len() - 1;
            if last {
                // One long chord to end on.
                tape.kick(at(0.0), 0.9);
                tape.bass(at(0.0), 4.0 * beat, bass, 0.42);
                keys.iter().enumerate().for_each(|(i, &note)| tape.keys(at(0.0), 5.0 * beat, note, 0.26, i as f32 * 0.4 - 0.4));
                break;
            }
            if part.band >= 2 {
                tape.kick(at(0.0), 0.95);
                tape.kick(at(2.0), 0.85);
                tape.kick(at(2.5), if bar % 2 == 1 { 0.6 } else { 0.0 });
                for back in [1.0, 3.0] {
                    tape.snare(at(back), 0.5);
                    tape.clap(at(back), if part.band >= 3 { 0.7 } else { 0.0 });
                }
                // A run round the drums leads into the next part.
                if bar + 1 == part.bars {
                    for step in 0..4 {
                        tape.snare(at(3.0 + step as f64 * 0.25), 0.25 + step as f32 * 0.08);
                    }
                }
            }
            if part.band >= 1 {
                let steps = if part.band >= 3 { 16 } else { 8 };
                for step in 0..steps {
                    let beats = step as f64 * PER_BAR as f64 / steps as f64;
                    let on_beat = beats.fract() == 0.0;
                    let open = part.band >= 2 && beats == 3.5;
                    tape.hat(at(beats), if on_beat { 0.12 } else if beats.fract() == 0.5 { 0.2 } else { 0.08 }, open);
                }
                for &(on, long, up) in &[(0.0, 0.9, 0.0), (1.5, 0.4, 0.0), (2.0, 0.8, 0.0), (3.0, 0.4, 12.0), (3.5, 0.4, 7.0)] {
                    tape.bass(at(on), long * beat, bass + up, if part.band >= 2 { 0.4 } else { 0.32 });
                }
            }
            // The keys play off the beat in the busy parts and hold in the others.
            if part.band >= 2 {
                for on in [0.0, 1.5, 2.5] {
                    keys.iter().enumerate().for_each(|(i, &note)| tape.keys(at(on), 0.45 * beat, note, 0.13, i as f32 * 0.5 - 0.5));
                }
            } else {
                keys.iter().enumerate().for_each(|(i, &note)| {
                    tape.pad(at(0.0), 4.0 * beat, note - 12.0, 0.1, i as f32 * 0.6 - 0.6);
                    tape.keys(at(0.0), 2.0 * beat, note, 0.12, i as f32 * 0.5 - 0.5);
                });
            }
        }
        for &(on, long, note) in part.line.unwrap_or(&[]) {
            tape.pluck(map.time_of(start + on as f64), long * beat * 0.92, note, 0.24, -0.12);
            if part.band >= 3 {
                tape.keys(map.time_of(start + on as f64), long * beat * 0.8, note + 12.0, 0.05, 0.3);
            }
        }
        start += (part.bars * PER_BAR) as f64;
    }
    tape.level_to(0.9);
    tape
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tune_is_as_long_as_its_beats_and_loud_enough() {
        let (map, tape) = (beats(), play());
        assert_eq!(map.beats.len(), map.loud.len());
        assert!((map.bpm() - BPM).abs() < 1e-6 && map.sure == 1.0);
        assert!((120.0..150.0).contains(&seconds()), "{} s", seconds());
        assert!((tape.peak() - 0.9).abs() < 0.01);
        // Every line fits its part.
        for part in &PARTS {
            for &(on, long, _) in part.line.unwrap_or(&[]) {
                assert!(on + long <= (part.bars * PER_BAR) as f32);
            }
        }
    }
}
