//! A plain fast Fourier transform, which is all the beat finder needs of
//! one, so the app does without another library for it.

use std::f32::consts::TAU;

/// Turns stretches of `size` samples into the strength of each frequency.
pub struct Fourier {
    size: usize,
    /// cos and sin of each step round the circle.
    turns: Vec<(f32, f32)>,
    /// Where each sample goes before the first step.
    order: Vec<usize>,
    window: Vec<f32>,
    re: Vec<f32>,
    im: Vec<f32>,
}

impl Fourier {
    /// `size` must be a power of two.
    pub fn new(size: usize) -> Self {
        assert!(size.is_power_of_two() && size >= 4);
        let bits = size.trailing_zeros();
        Self {
            size,
            turns: (0..size / 2).map(|i| (i as f32 / size as f32 * TAU).sin_cos()).map(|(s, c)| (c, -s)).collect(),
            order: (0..size).map(|i| i.reverse_bits() >> (usize::BITS - bits)).collect(),
            window: (0..size).map(|i| 0.5 - 0.5 * (i as f32 / size as f32 * TAU).cos()).collect(),
            re: vec![0.0; size],
            im: vec![0.0; size],
        }
    }

    /// The strengths of the frequencies in `samples` centred on `at`, which
    /// may run off either end. `out` gets `size / 2` of them: number i is
    /// the frequency i times the sample rate over `size`. A steady tone of
    /// height 1 comes out as about 0.5.
    pub fn strengths(&mut self, samples: &[f32], at: i64, out: &mut Vec<f32>) {
        let start = at - (self.size / 2) as i64;
        for (i, &to) in self.order.iter().enumerate() {
            let sample = usize::try_from(start + i as i64).ok().and_then(|n| samples.get(n)).copied().unwrap_or(0.0);
            self.re[to] = sample * self.window[i];
        }
        self.im.fill(0.0);
        let mut half = 1;
        while half < self.size {
            let stride = self.size / (2 * half);
            for block in (0..self.size).step_by(2 * half) {
                for i in 0..half {
                    let (c, s) = self.turns[i * stride];
                    let (a, b) = (block + i, block + i + half);
                    let (re, im) = (self.re[b] * c - self.im[b] * s, self.re[b] * s + self.im[b] * c);
                    (self.re[b], self.im[b]) = (self.re[a] - re, self.im[a] - im);
                    (self.re[a], self.im[a]) = (self.re[a] + re, self.im[a] + im);
                }
            }
            half *= 2;
        }
        let scale = 2.0 / self.size as f32;
        out.clear();
        out.extend((0..self.size / 2).map(|i| self.re[i].hypot(self.im[i]) * scale));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tone_shows_up_at_its_own_frequency() {
        let mut fourier = Fourier::new(1024);
        let mut out = Vec::new();
        for bin in [3usize, 40, 300] {
            let tone: Vec<f32> = (0..4096).map(|i| (i as f32 * bin as f32 / 1024.0 * TAU).sin()).collect();
            fourier.strengths(&tone, 2000, &mut out);
            assert_eq!(out.len(), 512);
            let most = out.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap();
            assert_eq!(most.0, bin);
            assert!((most.1 - 0.5).abs() < 0.01, "{}", most.1);
            assert!(out[bin + 5] < 1e-3);
        }
        // Off the ends of the samples there is silence.
        fourier.strengths(&[1.0; 100], -5000, &mut out);
        assert!(out.iter().all(|&s| s == 0.0));
    }
}
