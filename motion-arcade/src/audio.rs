//! Sound. Every effect is synthesised from a short recipe (`sdk::Sfx`), so
//! there are no audio files to load and a hit can sound on the frame it lands.
//!
//! `Mixer` turns recipes into samples and knows nothing about the sound card,
//! so tests and the scripted rounds can run it and write the result to a file.
//! `Audio` runs a `Mixer` on the system's output device.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::sdk::{Sfx, Wave};

/// Voices playing at once. A new one past this replaces the oldest.
const MAX_VOICES: usize = 48;
const MASTER_VOLUME: f32 = 0.55;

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
}

impl Mixer {
    pub fn new(sample_rate: f32) -> Self {
        Self { rate: sample_rate, voices: Vec::new(), noise: 0x1234_5678 }
    }

    pub fn play(&mut self, sfx: Sfx) {
        if !(sfx.seconds > 0.0 && sfx.volume > 0.0) {
            return;
        }
        if self.voices.len() >= MAX_VOICES {
            self.voices.remove(0);
        }
        let at = -((sfx.delay.max(0.0) * self.rate) as i64);
        self.voices.push(Voice { sfx, at, phase: 0.0, low: 0.0, band: 0.0 });
    }

    /// Fills `out` with interleaved samples for `channels` speakers. The first
    /// two channels are left and right; any others stay silent.
    pub fn render(&mut self, out: &mut [f32], channels: usize) {
        let rate = self.rate;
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
            let (left, right) = ((left * MASTER_VOLUME).tanh(), (right * MASTER_VOLUME).tanh());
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
    tx: Option<Sender<Sfx>>,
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
        match Self::open(muted.clone(), frames.clone()) {
            Ok((tx, stream, rate, status)) => Self { tx: Some(tx), muted, frames, rate, _stream: Some(stream), status },
            Err(reason) => {
                Self { tx: None, muted, frames, rate: 1.0, _stream: None, status: format!("no sound ({reason})") }
            }
        }
    }

    /// A stand-in that plays nothing, for runs with no sound card.
    pub fn silent() -> Self {
        Self {
            tx: None,
            muted: Arc::new(AtomicBool::new(true)),
            frames: Arc::new(AtomicU64::new(0)),
            rate: 1.0,
            _stream: None,
            status: "off".into(),
        }
    }

    fn open(muted: Arc<AtomicBool>, frames: Arc<AtomicU64>) -> Result<(Sender<Sfx>, cpal::Stream, f32, String), String> {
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
            let (tx, rx): (Sender<Sfx>, Receiver<Sfx>) = channel();
            let mut mixer = Mixer::new(rate);
            let (muted, frames) = (muted.clone(), frames.clone());
            let built = device.build_output_stream(
                config.clone(),
                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    while let Ok(sfx) = rx.try_recv() {
                        mixer.play(sfx);
                    }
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
        if let Some(tx) = &self.tx {
            // The other end only goes away when the stream does.
            let _ = tx.send(sfx);
        }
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
}
