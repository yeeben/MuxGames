//! Sound. Every effect is synthesised from a short recipe (`sdk::Sfx`), so
//! there are no audio files to load and a hit can sound on the frame it lands.
//!
//! `Mixer` turns recipes into samples and knows nothing about the sound card,
//! so tests and the scripted rounds can run it and write the result to a file.
//! `Audio` runs a `Mixer` on the system's output device.
//!
//! A game can also have the host play a song (see `music`). It is mixed in
//! here, under the effects, so that both come out of one clock.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::Mutex;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use arcade_sdk::{Sfx, Wave};

use crate::clock::host_now;
use crate::music::player::{Heard, Noticeboard, Order, Place, Player};

/// Voices playing at once. A new one past this replaces the oldest.
const MAX_VOICES: usize = 48;
const MASTER_VOLUME: f32 = 0.55;
/// Orders on their way to the sound card's thread. The queue's memory is set
/// aside once, so that taking an order from it never has to free any.
const MOST_ORDERS: usize = 512;

struct Voice {
    sfx: Sfx,
    /// Samples since the voice began. Negative while its delay runs.
    at: i64,
    phase: f32,
    /// Filter state, for noise.
    low: f32,
    band: f32,
}

pub struct Mixer {
    rate: f32,
    voices: Vec<Voice>,
    noise: u32,
    /// The song under the effects, if a game is playing one.
    song: Player,
}

impl Mixer {
    pub fn new(sample_rate: f32) -> Self {
        Self { rate: sample_rate, voices: Vec::with_capacity(MAX_VOICES), noise: 0x1234_5678, song: Player::new(sample_rate) }
    }

    pub fn obey(&mut self, order: Order) {
        match order {
            Order::Sfx(sfx) => self.play(sfx),
            Order::Song(order) => self.song.obey(order),
        }
    }

    /// Where the song stands at the start of the next buffer.
    pub fn song_place(&self) -> Place {
        self.song.place()
    }

    pub fn play(&mut self, sfx: Sfx) {
        self.play_in(sfx, 0);
    }

    /// Plays an effect that starts `wait` samples from now.
    fn play_in(&mut self, sfx: Sfx, wait: i64) {
        if !(sfx.seconds > 0.0 && sfx.volume > 0.0) {
            return;
        }
        if self.voices.len() >= MAX_VOICES {
            self.voices.remove(0);
        }
        let at = -((sfx.delay.max(0.0) * self.rate) as i64) - wait;
        self.voices.push(Voice { sfx, at, phase: 0.0, low: 0.0, band: 0.0 });
    }

    /// Fills `out` with interleaved samples for `channels` speakers. The first
    /// two channels are left and right; any others stay silent.
    pub fn render(&mut self, out: &mut [f32], channels: usize) {
        let rate = self.rate;
        let mut due = [None; 8];
        let mut count = 0;
        self.song.due(out.len() / channels.max(1), |sfx, wait| {
            if let Some(slot) = due.get_mut(count) {
                *slot = Some((sfx, wait));
                count += 1;
            }
        });
        due.into_iter().flatten().for_each(|(sfx, wait)| self.play_in(sfx, wait));
        for frame in out.chunks_mut(channels.max(1)) {
            let (mut left, mut right) = (0.0f32, 0.0f32);
            for voice in &mut self.voices {
                voice.at += 1;
                if voice.at <= 0 {
                    continue;
                }
                let sfx = &voice.sfx;
                let seconds = voice.at as f32 / rate;
                let progress = seconds / sfx.seconds;
                if progress >= 1.0 {
                    continue;
                }
                // Pitch glides evenly in musical terms from `from` to `to`.
                let freq = sfx.from * (sfx.to / sfx.from).powf(progress);
                let fade = (1.0 - progress) * (1.0 - progress);
                let level = (seconds / sfx.attack.max(0.0005)).min(1.0) * fade * sfx.volume;
                let sample = match sfx.wave {
                    Wave::Sine => (voice.phase * std::f32::consts::TAU).sin(),
                    Wave::Triangle => 4.0 * (voice.phase - 0.5).abs() - 1.0,
                    Wave::Square => {
                        if voice.phase < 0.5 { 0.45 } else { -0.45 }
                    }
                    Wave::Noise => {
                        // White noise through a band-pass filter centred on `freq`.
                        self.noise ^= self.noise << 13;
                        self.noise ^= self.noise >> 17;
                        self.noise ^= self.noise << 5;
                        let white = self.noise as f32 / u32::MAX as f32 * 2.0 - 1.0;
                        let f = 2.0 * (std::f32::consts::PI * freq.min(rate / 6.5) / rate).sin();
                        voice.low += f * voice.band;
                        let high = white - voice.low - 0.6 * voice.band;
                        voice.band += f * high;
                        voice.band * 0.9
                    }
                };
                voice.phase = (voice.phase + freq / rate).fract();
                let angle = (sfx.pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
                left += sample * level * angle.cos();
                right += sample * level * angle.sin();
            }
            // Many voices at once press gently against the ceiling instead of clipping.
            // A song takes up some of the room under that ceiling, and effects
            // get what is left of it. With no song playing nothing changes.
            let song = self.song.next_frame();
            let over = |sfx: f32, song: f32| {
                let song = song.clamp(-1.0, 1.0);
                song + (sfx * MASTER_VOLUME).tanh() * (1.0 - song.abs())
            };
            let (left, right) = (over(left, song.0), over(right, song.1));
            match frame.len() {
                1 => frame[0] = (left + right) / 2.0,
                _ => {
                    frame.fill(0.0);
                    frame[0] = left;
                    frame[1] = right;
                }
            }
        }
        let rate = self.rate;
        self.voices.retain(|voice| (voice.at as f32) < voice.sfx.seconds * rate);
    }

    #[cfg(test)]
    pub fn voices(&self) -> usize {
        self.voices.len()
    }
}

/// Plays effects on the system's sound output. If no output can be opened the
/// app carries on silently; `status` says what happened.
pub struct Audio {
    tx: Option<SyncSender<Order>>,
    /// Where the song is, as the sound card's thread last said.
    board: Arc<Noticeboard>,
    /// With no sound card, a mixer that nobody hears, so that a song still
    /// moves on and a game played to it can be played. With the time it has
    /// been run up to.
    unheard: Mutex<(Mixer, f64)>,
    muted: Arc<AtomicBool>,
    /// Sample frames the sound card has asked for so far.
    frames: Arc<AtomicU64>,
    rate: f32,
    // Sound stops when the stream is dropped, so it is kept for the app's life.
    _stream: Option<cpal::Stream>,
    pub status: String,
}

impl Audio {
    pub fn start() -> Self {
        let muted = Arc::new(AtomicBool::new(false));
        let frames = Arc::new(AtomicU64::new(0));
        let board = Arc::new(Noticeboard::default());
        match Self::open(muted.clone(), frames.clone(), board.clone()) {
            Ok((tx, stream, rate, status)) => Self { tx: Some(tx), board, muted, frames, rate, _stream: Some(stream), status, ..Self::silent() },
            Err(reason) => Self { muted, status: format!("no sound ({reason})"), ..Self::silent() },
        }
    }

    /// A stand-in that plays nothing, for runs with no sound card.
    pub fn silent() -> Self {
        Self {
            tx: None,
            board: Arc::new(Noticeboard::default()),
            unheard: Mutex::new((Mixer::new(UNHEARD_RATE), host_now())),
            muted: Arc::new(AtomicBool::new(true)),
            frames: Arc::new(AtomicU64::new(0)),
            rate: 1.0,
            _stream: None,
            status: "off".into(),
        }
    }

    fn open(muted: Arc<AtomicBool>, frames: Arc<AtomicU64>, board: Arc<Noticeboard>) -> Result<(SyncSender<Order>, cpal::Stream, f32, String), String> {
        let device = cpal::default_host().default_output_device().ok_or("no output device")?;
        let supported = device.default_output_config().map_err(|e| e.to_string())?;
        if supported.sample_format() != cpal::SampleFormat::F32 {
            return Err(format!("unsupported sample format {}", supported.sample_format()));
        }
        let mut config: cpal::StreamConfig = supported.into();
        let (rate, channels) = (config.sample_rate as f32, config.channels as usize);

        // A small buffer keeps the delay between a hit and its sound short. Not
        // every device takes one, so fall back to the device's own size.
        let mut last_error = String::new();
        for buffer in [cpal::BufferSize::Fixed(256), cpal::BufferSize::Default] {
            config.buffer_size = buffer;
            let (tx, rx): (SyncSender<Order>, Receiver<Order>) = sync_channel(MOST_ORDERS);
            let mut mixer = Mixer::new(rate);
            let (muted, frames, board) = (muted.clone(), frames.clone(), board.clone());
            let built = device.build_output_stream(
                config.clone(),
                move |data: &mut [f32], info: &cpal::OutputCallbackInfo| {
                    while let Ok(order) = rx.try_recv() {
                        mixer.obey(order);
                    }
                    // What is mixed now is heard a little later: the system
                    // says how much later, for the device in use.
                    let times = info.timestamp();
                    let wait = times.playback.saturating_duration_since(times.callback).as_secs_f64();
                    board.post(Heard { place: mixer.song_place(), when: host_now() + wait });
                    mixer.render(data, channels);
                    frames.fetch_add((data.len() / channels.max(1)) as u64, Ordering::Relaxed);
                    if muted.load(Ordering::Relaxed) {
                        data.fill(0.0);
                    }
                },
                |error| eprintln!("Sound: {error}"),
                None,
            );
            match built.and_then(|stream| stream.play().map(|_| stream)) {
                Ok(stream) => {
                    let frames = if buffer == cpal::BufferSize::Default { "default".to_string() } else { "256-frame".to_string() };
                    return Ok((tx, stream, rate, format!("{rate:.0} Hz, {channels} channels, {frames} buffer")));
                }
                Err(e) => last_error = e.to_string(),
            }
        }
        Err(last_error)
    }

    pub fn play(&self, sfx: Sfx) {
        self.send(Order::Sfx(sfx));
    }

    /// Passes an order on to the mixer.
    pub fn send(&self, order: Order) {
        match &self.tx {
            // It is full only if the sound card has stopped taking sound,
            // and then nothing would be heard anyway.
            Some(tx) => drop(tx.try_send(order)),
            None => self.unheard.lock().unwrap().0.obey(order),
        }
    }

    /// Where the song is, and when that place is heard.
    pub fn heard(&self) -> Heard {
        if self.tx.is_some() {
            return self.board.read();
        }
        let mut unheard = self.unheard.lock().unwrap();
        let (mixer, until) = &mut *unheard;
        let now = host_now();
        let frames = (((now - *until) as f32 * UNHEARD_RATE) as usize).min(UNHEARD_RATE as usize);
        mixer.render(&mut vec![0.0; frames], 1);
        *until = now;
        Heard { place: mixer.song_place(), when: now }
    }

    /// Seconds of sound the sound card has taken so far. If this stays at zero
    /// while the app runs, the output stream is not running.
    pub fn seconds_played(&self) -> f32 {
        self.frames.load(Ordering::Relaxed) as f32 / self.rate
    }

    pub fn is_on(&self) -> bool {
        self.tx.is_some() && !self.muted.load(Ordering::Relaxed)
    }

    pub fn toggle_mute(&self) {
        self.muted.fetch_xor(true, Ordering::Relaxed);
    }
}

/// Samples a second for sound that nobody hears.
const UNHEARD_RATE: f32 = 4000.0;

/// Writes interleaved stereo samples as a 16-bit WAV file.
pub fn write_wav(path: &Path, sample_rate: u32, stereo: &[f32]) -> Result<(), String> {
    let data_bytes = stereo.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&2u16.to_le_bytes()); // channels
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 4).to_le_bytes()); // bytes per second
    out.extend_from_slice(&4u16.to_le_bytes()); // bytes per frame
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for sample in stereo {
        out.extend_from_slice(&((sample.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    std::fs::write(path, out).map_err(|e| format!("Could not write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::player::{Samples, SongOrder};

    fn render(sfx: &[Sfx], seconds: f32) -> Vec<f32> {
        let mut mixer = Mixer::new(48000.0);
        sfx.iter().for_each(|s| mixer.play(*s));
        let mut out = vec![0.0; (seconds * 48000.0) as usize * 2];
        mixer.render(&mut out, 2);
        assert_eq!(mixer.voices(), 0, "every voice should have finished");
        out
    }

    fn peak(samples: &[f32]) -> f32 {
        samples.iter().fold(0.0f32, |m, s| m.max(s.abs()))
    }

    #[test]
    fn every_wave_makes_sound_and_then_stops() {
        for wave in [Wave::Sine, Wave::Triangle, Wave::Square, Wave::Noise] {
            let out = render(&[Sfx::new(wave, 600.0, 300.0, 0.2, 0.8)], 0.5);
            let (sounding, after) = out.split_at(9600 * 2);
            assert!(peak(sounding) > 0.05, "{wave:?} is silent: peak {}", peak(sounding));
            assert_eq!(peak(after), 0.0, "{wave:?} did not stop");
            assert!(out.iter().all(|s| s.is_finite()));
        }
    }

    #[test]
    fn a_delayed_sound_waits() {
        let out = render(&[Sfx::new(Wave::Sine, 440.0, 440.0, 0.1, 0.8).after(0.2)], 0.5);
        assert_eq!(peak(&out[..9000 * 2]), 0.0);
        assert!(peak(&out[9700 * 2..14000 * 2]) > 0.05);
    }

    #[test]
    fn pan_moves_sound_between_the_speakers() {
        let out = render(&[Sfx::new(Wave::Sine, 440.0, 440.0, 0.1, 0.8).pan(-1.0)], 0.2);
        let left = peak(&out.iter().step_by(2).copied().collect::<Vec<_>>());
        let right = peak(&out.iter().skip(1).step_by(2).copied().collect::<Vec<_>>());
        assert!(left > 0.1 && right < 0.001, "left {left}, right {right}");
    }

    #[test]
    fn many_loud_sounds_at_once_do_not_clip() {
        let burst: Vec<Sfx> = (0..40).map(|i| Sfx::new(Wave::Square, 200.0 + i as f32 * 30.0, 100.0, 0.3, 1.0)).collect();
        let out = render(&burst, 0.4);
        assert!(peak(&out) <= 1.0, "peak {}", peak(&out));
    }

    #[test]
    fn a_loud_song_under_loud_effects_does_not_clip_and_both_are_heard() {
        let mut mixer = Mixer::new(48000.0);
        let frames = (0..48000).map(|i| [((i as f32 * 0.03).sin() * 32000.0) as i16; 2]).collect();
        let samples = Arc::new(Samples { rate: 48000.0, frames, gain: 1.0 });
        mixer.obey(Order::Song(SongOrder::Play { take: 1, samples, from: 0.0, until: 1.0, fade: 0.0 }));
        for i in 0..40 {
            mixer.play(Sfx::new(Wave::Square, 200.0 + i as f32 * 30.0, 100.0, 0.3, 1.0).after(0.5));
        }
        let mut out = vec![0.0; 48000 * 2];
        mixer.render(&mut out, 2);
        assert!(peak(&out) <= 1.0 && peak(&out[..48000]) > 0.9, "peak {}", peak(&out));
        // The effects change what is heard, even with the song at its loudest.
        let song = |i: usize| (i as f32 * 0.03).sin() * 32000.0 / 32768.0;
        let changed = (26000..30000).map(|i| (out[i * 2] - song(i)).abs()).fold(0.0, f32::max);
        assert!(changed > 0.3, "{changed}");
    }

    #[test]
    fn a_cue_sounds_on_its_sample_whatever_the_buffer_size() {
        for buffer in [64, 256, 1000] {
            let mut mixer = Mixer::new(48000.0);
            let samples = Arc::new(Samples { rate: 48000.0, frames: vec![[0; 2]; 96000], gain: 1.0 });
            mixer.obey(Order::Song(SongOrder::Play { take: 1, samples, from: 0.25, until: 2.0, fade: 0.0 }));
            mixer.obey(Order::Song(SongOrder::Cue(0.75, Sfx::new(Wave::Square, 2000.0, 2000.0, 0.1, 1.0))));
            let mut out = vec![0.0; 48000 * 2];
            out.chunks_mut(buffer * 2).for_each(|part| mixer.render(part, 2));
            let first = out.iter().position(|s| s.abs() > 1e-4).unwrap() / 2;
            assert!((24000..24010).contains(&first), "buffer {buffer}: {first}");
        }
    }

    #[test]
    fn with_no_sound_card_a_song_still_moves_on() {
        let audio = Audio::silent();
        let samples = Arc::new(Samples { rate: 48000.0, frames: vec![[0; 2]; 96000], gain: 1.0 });
        audio.send(Order::Song(SongOrder::Play { take: 7, samples, from: 0.5, until: 2.0, fade: 0.0 }));
        audio.heard();
        std::thread::sleep(std::time::Duration::from_millis(60));
        let heard = audio.heard();
        assert!(heard.place.take == 7 && heard.place.moving && heard.place.at > 0.54 && heard.place.at < 1.0, "{heard:?}");
    }
}
