//! Plays one song inside the mixer. All of this runs in the sound card's
//! callback, so nothing here blocks, allocates or frees memory: the song's
//! samples are shared with the main thread, which keeps hold of them until
//! this end has let go.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use arcade_sdk::Sfx;

/// The sound of a whole song, two channels.
pub struct Samples {
    /// Samples a second.
    pub rate: f32,
    pub frames: Vec<[i16; 2]>,
    /// What to multiply by so that every song plays about as loud.
    pub gain: f32,
}

impl Samples {
    pub fn seconds(&self) -> f64 {
        self.frames.len() as f64 / self.rate as f64
    }
}

/// What the main thread tells the mixer.
pub enum Order {
    Sfx(Sfx),
    Song(SongOrder),
}

pub enum SongOrder {
    /// Play from one time to another, in seconds, getting quieter over the
    /// last `fade`. `take` tells this playing from the ones before it.
    Play { take: u64, samples: Arc<Samples>, from: f64, until: f64, fade: f64 },
    Stop,
    Hold(bool),
    /// Start a sound when the song reaches a time.
    Cue(f64, Sfx),
}

/// Where the song is: read by the mixer's owner before each buffer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    /// Which playing this is about, or 0 for none yet.
    pub take: u64,
    /// Seconds into the song.
    pub at: f64,
    /// The song is moving on, and not held or at its end.
    pub moving: bool,
    /// It has reached its end or been stopped.
    pub over: bool,
}

/// How long the sound takes to come in or go out when a song starts, stops
/// or is held, so that it does not click.
const RAMP_SECONDS: f32 = 0.012;
/// A cue this late, in seconds, still sounds. One later than that is dropped.
const LATE_CUE: f64 = 0.05;
const MOST_CUES: usize = 64;

struct Playing {
    take: u64,
    samples: Arc<Samples>,
    /// In frames of the song.
    at: f64,
    until: f64,
    fade: f64,
    /// 0 to 1, moving towards 0 while it stops or is held.
    level: f32,
    stopping: bool,
    /// Where it stood when it was held: it carries on from there.
    held_at: Option<f64>,
}

pub struct Player {
    rate: f32,
    playing: Option<Playing>,
    /// Waits for the one before it to go quiet.
    next: Option<Playing>,
    held: bool,
    cues: Vec<(f64, Sfx)>,
    last: Place,
}

impl Player {
    /// `rate` is the sound card's.
    pub fn new(rate: f32) -> Self {
        Self { rate, playing: None, next: None, held: false, cues: Vec::with_capacity(MOST_CUES), last: Place::default() }
    }

    pub fn obey(&mut self, order: SongOrder) {
        match order {
            SongOrder::Play { take, samples, from, until, fade } => {
                let rate = samples.rate as f64;
                let end = until.min(samples.seconds()) * rate;
                let playing = Playing { take, at: (from.max(0.0) * rate).min(end), until: end, fade: fade * rate, level: 0.0, stopping: false, held_at: None, samples };
                self.cues.clear();
                match &mut self.playing {
                    Some(now) => {
                        now.stopping = true;
                        self.next = Some(playing);
                    }
                    None => self.playing = Some(playing),
                }
            }
            SongOrder::Stop => {
                self.next = None;
                self.cues.clear();
                if let Some(playing) = &mut self.playing {
                    playing.stopping = true;
                }
            }
            SongOrder::Hold(held) => {
                self.held = held;
                if let Some(playing) = &mut self.playing {
                    if held {
                        playing.held_at = playing.held_at.or(Some(playing.at));
                    } else if let Some(at) = playing.held_at.take() {
                        playing.at = at;
                    }
                }
            }
            SongOrder::Cue(at, sfx) => {
                if self.cues.len() < MOST_CUES {
                    self.cues.push((at, sfx));
                }
            }
        }
    }

    /// Where the song stands now.
    pub fn place(&self) -> Place {
        match &self.next {
            Some(next) => Place { take: next.take, at: next.at / next.samples.rate as f64, moving: false, over: false },
            None => match &self.playing {
                Some(p) => Place {
                    take: p.take,
                    at: p.held_at.unwrap_or(p.at) / p.samples.rate as f64,
                    moving: !self.held && !p.stopping,
                    over: p.stopping,
                },
                None => self.last,
            },
        }
    }

    /// Hands over the cues that fall within the next `frames` samples, each
    /// with how many samples to wait before it starts.
    pub fn due(&mut self, frames: usize, mut start: impl FnMut(Sfx, i64)) {
        let Some(playing) = &self.playing else { return };
        if self.held || playing.stopping || self.next.is_some() {
            return;
        }
        let at = playing.at / playing.samples.rate as f64;
        let rate = self.rate as f64;
        self.cues.retain(|&(cue, sfx)| {
            let wait = ((cue - at) * rate).round() as i64;
            if wait >= frames as i64 {
                return true;
            }
            if cue - at > -LATE_CUE {
                start(sfx, wait.max(0));
            }
            false
        });
    }

    /// The next sample of the song, left and right.
    pub fn next_frame(&mut self) -> (f32, f32) {
        let Some(p) = &mut self.playing else { return (0.0, 0.0) };
        let quiet = p.stopping || self.held;
        let step = 1.0 / (RAMP_SECONDS * self.rate);
        p.level = if quiet { (p.level - step).max(0.0) } else { (p.level + step).min(1.0) };
        let over = p.at >= p.until;
        if over || (p.stopping && p.level == 0.0) {
            self.last = Place { take: p.take, at: p.at.min(p.until) / p.samples.rate as f64, moving: false, over: true };
            // This lets go of the samples, which the main thread still has.
            self.playing = self.next.take();
            if over {
                self.cues.clear();
            }
            return (0.0, 0.0);
        }
        if p.level == 0.0 {
            return (0.0, 0.0);
        }
        // An even fade sounds as if it does nothing and then drops: squared,
        // it goes steadily.
        let left = ((p.until - p.at) / p.fade.max(1.0)).min(1.0) as f32;
        let gain = p.samples.gain * p.level * left * left / 32768.0;
        let (l, r) = between(&p.samples.frames, p.at);
        p.at += p.samples.rate as f64 / self.rate as f64;
        (l * gain, r * gain)
    }
}

/// The sound at a place that may be between two samples, by a smooth curve
/// through the four round it.
fn between(frames: &[[i16; 2]], at: f64) -> (f32, f32) {
    let i = at as usize;
    let t = (at - i as f64) as f32;
    let get = |k: usize| frames.get(k).copied().unwrap_or([0, 0]);
    if t == 0.0 {
        let frame = get(i);
        return (frame[0] as f32, frame[1] as f32);
    }
    let four = [get(i.saturating_sub(1)), get(i), get(i + 1), get(i + 2)];
    let curve = |c: usize| {
        let [a, b, c, d] = four.map(|f| f[c] as f32);
        b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
    };
    (curve(0), curve(1))
}

/// Tells the main thread where the song is without either side waiting: the
/// writer is the sound card's callback. An odd `turn` means it is writing.
#[derive(Default)]
pub struct Noticeboard {
    turn: AtomicU64,
    take: AtomicU64,
    at: AtomicU64,
    heard: AtomicU64,
    flags: AtomicU64,
}

/// A place in the song, and when it is heard.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heard {
    pub place: Place,
    /// On the host clock, in seconds.
    pub when: f64,
}

impl Heard {
    /// Where the song has got to at `now`.
    pub fn at(&self, now: f64) -> f64 {
        self.place.at + if self.place.moving { now - self.when } else { 0.0 }
    }
}

impl Noticeboard {
    pub fn post(&self, heard: Heard) {
        let turn = self.turn.load(Ordering::Relaxed);
        self.turn.store(turn + 1, Ordering::SeqCst);
        self.take.store(heard.place.take, Ordering::SeqCst);
        self.at.store(heard.place.at.to_bits(), Ordering::SeqCst);
        self.heard.store(heard.when.to_bits(), Ordering::SeqCst);
        self.flags.store(heard.place.moving as u64 | (heard.place.over as u64) << 1, Ordering::SeqCst);
        self.turn.store(turn + 2, Ordering::SeqCst);
    }

    /// The last thing posted.
    pub fn read(&self) -> Heard {
        loop {
            let turn = self.turn.load(Ordering::SeqCst);
            let flags = self.flags.load(Ordering::SeqCst);
            let heard = Heard {
                place: Place {
                    take: self.take.load(Ordering::SeqCst),
                    at: f64::from_bits(self.at.load(Ordering::SeqCst)),
                    moving: flags & 1 != 0,
                    over: flags & 2 != 0,
                },
                when: f64::from_bits(self.heard.load(Ordering::SeqCst)),
            };
            if turn % 2 == 0 && self.turn.load(Ordering::SeqCst) == turn {
                return heard;
            }
            std::hint::spin_loop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48000.0;

    fn samples(rate: f32, seconds: f64, wave: impl Fn(f64) -> f64) -> Arc<Samples> {
        let frames = (0..(seconds * rate as f64) as usize).map(|i| [(wave(i as f64 / rate as f64) * 32767.0) as i16; 2]).collect();
        Arc::new(Samples { rate, frames, gain: 1.0 })
    }

    fn play(player: &mut Player, samples: &Arc<Samples>, take: u64, from: f64, until: f64, fade: f64) {
        player.obey(SongOrder::Play { take, samples: samples.clone(), from, until, fade });
    }

    fn run(player: &mut Player, seconds: f64) -> Vec<f32> {
        (0..(seconds * RATE as f64) as usize).map(|_| player.next_frame().0).collect()
    }

    #[test]
    fn a_song_plays_from_where_it_is_asked_and_stops_at_the_end_it_is_given() {
        let song = samples(RATE, 4.0, |t| if t < 2.0 { 0.25 } else { 0.5 });
        let mut player = Player::new(RATE);
        play(&mut player, &song, 1, 1.5, 3.0, 0.0);
        let out = run(&mut player, 1.2);
        assert_eq!(out[0].max(out[3]), out[3], "it comes in and does not click");
        assert!((out[(0.4 * RATE) as usize] - 0.25).abs() < 0.01 && (out[(0.6 * RATE) as usize] - 0.5).abs() < 0.01);
        let place = player.place();
        assert!(place.moving && place.take == 1 && (place.at - 2.7).abs() < 1e-3, "{place:?}");
        assert!(run(&mut player, 0.5)[(0.32 * RATE) as usize..].iter().all(|&s| s == 0.0));
        assert_eq!(player.place(), Place { take: 1, at: 3.0, moving: false, over: true });
        assert_eq!(Arc::strong_count(&song), 1, "the player let go of it");
    }

    #[test]
    fn a_song_at_another_rate_keeps_its_pitch_and_its_time() {
        // 440 Hz at 44,100 samples a second, played at 48,000.
        let song = samples(44100.0, 3.0, |t| (t * 440.0 * std::f64::consts::TAU).sin() * 0.5);
        let mut player = Player::new(RATE);
        play(&mut player, &song, 1, 0.0, 3.0, 0.0);
        let out = run(&mut player, 2.0);
        assert!((player.place().at - 2.0).abs() < 1e-3);
        let part = &out[4800..];
        let off = part.iter().enumerate().map(|(i, &s)| (s as f64 - (i as f64 / 48000.0 + 0.1) .mul_add(440.0 * std::f64::consts::TAU, 0.0).sin() * 0.5).abs()).fold(0.0, f64::max);
        assert!(off < 0.005, "off by {off}");
    }

    #[test]
    fn holding_a_song_keeps_its_place_to_the_sample() {
        let song = samples(RATE, 4.0, |t| t / 8.0);
        let mut player = Player::new(RATE);
        play(&mut player, &song, 1, 0.0, 4.0, 0.0);
        run(&mut player, 1.0);
        player.obey(SongOrder::Hold(true));
        let at = player.place().at;
        let held = run(&mut player, 1.0);
        assert!(held[0] > 0.1 && held[(0.02 * RATE) as usize..].iter().all(|&s| s == 0.0), "it goes quiet without a click");
        assert_eq!(player.place(), Place { take: 1, at, moving: false, over: false });
        player.obey(SongOrder::Hold(false));
        assert!(player.place().moving && player.place().at == at);
        run(&mut player, 0.5);
        assert!((player.place().at - at - 0.5).abs() < 1e-3);
    }

    #[test]
    fn a_new_playing_takes_over_from_the_one_before() {
        let song = samples(RATE, 4.0, |_| 0.5);
        let mut player = Player::new(RATE);
        play(&mut player, &song, 1, 0.0, 4.0, 0.0);
        run(&mut player, 1.0);
        play(&mut player, &song, 2, 3.0, 4.0, 0.0);
        // At once it speaks for the new one, though that waits for the old to fade.
        assert_eq!((player.place().take, player.place().at), (2, 3.0));
        let out = run(&mut player, 0.2);
        assert!(out.windows(2).all(|p| (p[1] - p[0]).abs() < 0.02), "no click between them");
        assert!(player.place().at > 3.15 && player.place().moving);
        player.obey(SongOrder::Stop);
        assert!(player.place().over);
        run(&mut player, 0.1);
        assert!(player.playing.is_none() && player.place().take == 2);
    }

    #[test]
    fn a_song_fades_out_at_its_end() {
        let song = samples(RATE, 4.0, |_| 0.5);
        let mut player = Player::new(RATE);
        play(&mut player, &song, 1, 0.0, 3.0, 2.0);
        let out = run(&mut player, 3.0);
        let at = |t: f64| out[(t * RATE as f64) as usize];
        assert!((at(0.9) - 0.5).abs() < 0.01 && (at(2.0) - 0.125).abs() < 0.01 && at(2.9) < 0.01);
    }

    #[test]
    fn cues_wait_for_their_sample_and_old_ones_are_dropped() {
        let song = samples(RATE, 9.0, |_| 0.0);
        let mut player = Player::new(RATE);
        play(&mut player, &song, 1, 1.0, 9.0, 0.0);
        let beep = Sfx::new(arcade_sdk::Wave::Sine, 440.0, 440.0, 0.1, 0.5);
        for at in [0.5, 0.98, 1.0, 1.001, 1.5] {
            player.obey(SongOrder::Cue(at, beep));
        }
        let mut waits = Vec::new();
        player.due(256, |_, wait| waits.push(wait));
        assert_eq!(waits, [0, 0, 48], "one long gone is dropped, one just gone sounds at once");
        run(&mut player, 0.4999);
        waits.clear();
        player.due(256, |_, wait| waits.push(wait));
        assert!(matches!(waits[..], [0..=6]), "{waits:?}");
    }

    #[test]
    fn the_noticeboard_never_shows_half_a_message() {
        let board = Arc::new(Noticeboard::default());
        let writer = board.clone();
        let thread = std::thread::spawn(move || {
            for i in 0..200_000u64 {
                writer.post(Heard { place: Place { take: i, at: i as f64, moving: i % 2 == 0, over: i % 2 == 1 }, when: i as f64 });
            }
        });
        while !thread.is_finished() {
            let read = board.read();
            assert!(read.place.at == read.when && read.place.take as f64 == read.when, "{read:?}");
        }
        thread.join().unwrap();
        assert_eq!(board.read().at(200_000.0), 199_999.0);
    }
}
