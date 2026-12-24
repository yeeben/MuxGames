//! Finds the beat of a finished recording: when each beat falls, how many
//! there are to a bar, and which of them starts it.
//!
//! 1. **Onsets.** The sound is cut into short overlapping slices, and each
//!    slice into bands of pitch. Where a band gets suddenly louder, something
//!    was struck. The rises are kept for low, middle and high bands apart,
//!    since a bass drum, a snare and a hi-hat say different things.
//! 2. **Tempo.** The rises are laid over themselves, shifted: they match
//!    best when shifted by a beat, or by a few. Each likely tempo is tried,
//!    with its half and double, and the one kept is the one with most struck
//!    on its beats and least between them (see `worth`).
//! 3. **Beats.** For one tempo, beats are laid through the whole song so
//!    that they fall on strikes where they can and stay evenly spaced where
//!    they cannot (dynamic programming, after Ellis, 2007). The tempo may
//!    drift: it is measured again every second.
//! 4. **Bars.** A bar tends to start with a bass drum and a change of chord,
//!    and not with a snare. The beats are tried in fours from each of the
//!    four, and in threes when the song repeats better by threes.
//!
//! The idea of steps 2 and 3 was first worked out for a melody line in the
//! same owner's transcription project. A full mix gives no notes to start from, so what
//! is here works on the sound itself.

use arcade_sdk::music::BeatMap;

use super::fourier::Fourier;

/// Slices a second.
const SLICES: f64 = 100.0;
const SLOWEST: f64 = 55.0;
const FASTEST: f64 = 200.0;
/// How strongly beats are held to an even spacing.
const EVENNESS: f32 = 100.0;
/// A strike shows in the slices a little after it happens. Measured on
/// made-up drums, in seconds.
const LATE: f64 = 0.003;
/// Fewer seconds than this say too little about the beat.
const SHORTEST: f64 = 6.0;

/// What was struck when. All have one number a slice.
struct Onsets {
    /// How sharply the sound rises, in every band alike, with quiet strikes
    /// counting nearly as much as hard ones. Beats are laid on this.
    all: Vec<f32>,
    /// How hard the low bands are struck, and the rest: a bass drum stands
    /// out in the first and a snare in the second. This tells beats apart.
    thump: Vec<f32>,
    snap: Vec<f32>,
    /// How loud each slice is.
    level: Vec<f32>,
}

/// The sound as one channel at about 24,000 samples a second, which is
/// plenty for finding a beat, and that rate.
pub fn thinned(stereo: &[[i16; 2]], rate: f64) -> (Vec<f32>, f64) {
    let step = (rate / 24000.0).round().max(1.0) as usize;
    let wide = 2 * step;
    let mono: Vec<f32> = stereo.iter().map(|f| (f[0] as f32 + f[1] as f32) / 65536.0).collect();
    // Each kept sample is a weighted average of those round it, so that what
    // is too high to keep does not fold back.
    let weights: Vec<f32> = (0..=2 * wide).map(|i| 0.5 - 0.5 * ((i as f32 + 1.0) / (2 * wide + 2) as f32 * std::f32::consts::TAU).cos()).collect();
    let total: f32 = weights.iter().sum();
    let thin = (0..mono.len())
        .step_by(step)
        .map(|at| {
            let sum: f32 = weights.iter().enumerate().filter_map(|(i, w)| (at + i).checked_sub(wide).and_then(|n| mono.get(n)).map(|s| s * w)).sum();
            sum / total
        })
        .collect();
    (thin, rate / step as f64)
}

/// Finds the beats of a song. `mono` is as `thinned` gives it. Returns
/// `None` when there is too little sound to go on.
pub fn find(mono: &[f32], rate: f64) -> Option<BeatMap> {
    let seconds = mono.len() as f64 / rate;
    if seconds < SHORTEST || mono.iter().fold(0.0f32, |m, s| m.max(s.abs())) < 1e-3 {
        return None;
    }
    let onsets = onsets(mono, rate);
    let tempogram = Tempogram::new(&onsets.all);
    // Each likely tempo is laid through the song three ways: on whatever is
    // struck, on what is struck hard, and half way between the first of
    // those. In club music what falls between the beats is as sharp as the
    // beats are, and only how hard it is struck tells them apart.
    let hard: Vec<f32> = (0..onsets.all.len()).map(|i| 0.4 * onsets.all[i] + 0.5 * (onsets.thump[i] + onsets.snap[i]).min(6.0)).collect();
    let mut readings: Vec<Reading> = tempogram
        .candidates()
        .into_iter()
        .flat_map(|period| {
            let curve = tempogram.curve(period);
            let first = track(&onsets.all, &curve);
            let between = first.windows(2).map(|pair| (pair[0] + pair[1]) / 2.0).collect();
            [first, track(&hard, &curve), between].map(|beats| Reading { worth: worth(&onsets, &tempogram, &beats, period), period, beats })
        })
        .filter(|reading| reading.worth.is_finite())
        .collect();
    readings.sort_by(|a, b| b.worth.total_cmp(&a.worth));
    let best = readings.first()?;
    // The best reading that is not the same beat, or half or twice it.
    let rival = readings.iter().find(|other| !best.agrees_with(other)).map_or(0.0, |other| other.worth);
    finish(mono, rate, &onsets, &best.beats, best.worth - rival, None)
}

/// One way of counting a song.
struct Reading {
    /// Beats in slices, and about how far apart they are.
    beats: Vec<f64>,
    period: f64,
    worth: f32,
}

impl Reading {
    /// The other has this one's beats, or every other one of them, or as
    /// many again between them.
    fn agrees_with(&self, other: &Reading) -> bool {
        let (few, many) = if self.period > other.period { (self, other) } else { (other, self) };
        let near = |at: f64| {
            let i = many.beats.partition_point(|&b| b < at);
            [i.wrapping_sub(1), i].iter().filter_map(|&i| many.beats.get(i)).any(|b| (b - at).abs() <= 7.0)
        };
        few.beats.iter().filter(|&&beat| near(beat)).count() * 10 >= few.beats.len() * 8 && many.period * 2.3 > few.period
    }
}

/// Fits the beats of a song to someone tapping along. `taps` are times in
/// seconds, the first of them on the first beat of a bar. The taps set the
/// tempo, near enough, and which beats are the beats. The music sets exactly
/// where they fall, if it says.
pub fn find_with_taps(mono: &[f32], rate: f64, taps: &[f64], per_bar: usize) -> Option<BeatMap> {
    let mut taps: Vec<f64> = taps.to_vec();
    taps.sort_by(f64::total_cmp);
    taps.dedup_by(|b, a| *b - *a < 0.15);
    let (from, gap) = line_through(&taps)?;
    let onsets = onsets(mono, rate);
    let curve = Tempogram::new(&onsets.all).curve_near(gap * SLICES, 0.04);
    let tracked = follow(&onsets.all, &curve, from * SLICES, gap * SLICES, ((taps[taps.len() - 1] - from) / gap).round() as usize);
    let mut map = finish(mono, rate, &onsets, &tracked, 1.0, Some(per_bar))?;
    map.sure = 1.0;
    let one = map.beat_at(taps[0]).round() as i64;
    map.first = one.rem_euclid(per_bar as i64) as usize;
    Some(map)
}

/// The straight line that best fits taps at a steady beat: where the first
/// one should have been and the time between them. A tap left out in the
/// middle is allowed for.
fn line_through(taps: &[f64]) -> Option<(f64, f64)> {
    if taps.len() < 4 {
        return None;
    }
    let mut gaps: Vec<f64> = taps.windows(2).map(|pair| pair[1] - pair[0]).collect();
    gaps.sort_by(f64::total_cmp);
    let rough = gaps[gaps.len() / 2];
    if !(0.2..=2.5).contains(&rough) {
        return None;
    }
    let mut count = 0.0;
    let places: Vec<(f64, f64)> = taps
        .iter()
        .enumerate()
        .map(|(i, &tap)| {
            if i > 0 {
                count += ((tap - taps[i - 1]) / rough).round().max(1.0);
            }
            (count, tap)
        })
        .collect();
    let n = places.len() as f64;
    let (mx, my) = (places.iter().map(|p| p.0).sum::<f64>() / n, places.iter().map(|p| p.1).sum::<f64>() / n);
    let slope = places.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum::<f64>() / places.iter().map(|p| (p.0 - mx).powi(2)).sum::<f64>();
    Some((my - slope * mx, slope))
}

/// Carries `count` beats that somebody tapped, the first at `from` and each
/// `gap` slices after the last, on to both ends of the song. Each beat is
/// looked for only close to where the one before it says it should be, so
/// that they stay on the beats that were tapped however much is struck
/// between those.
fn follow(all: &[f32], period: &[f64], from: f64, gap: f64, count: usize) -> Vec<f64> {
    // How far from `at` the strikes near it are, and how clear they are.
    let pull = |at: f64| {
        let reach = 0.14 * gap;
        let (mut sum, mut weight) = (0.0, 0.0);
        for i in (at - reach).ceil().max(0.0) as usize..=(at + reach).max(0.0) as usize {
            let height = all.get(i).copied().unwrap_or(0.0) as f64;
            sum += (i as f64 - at) * height * height;
            weight += height * height;
        }
        (sum / (weight + 0.5), weight)
    };
    // Hands are early or late by about as much every time.
    let tapped: Vec<f64> = (0..=count).map(|i| from + i as f64 * gap).collect();
    let pulls: Vec<(f64, f64)> = tapped.iter().map(|&at| pull(at)).collect();
    let shift = pulls.iter().map(|p| p.0 * p.1).sum::<f64>() / (pulls.iter().map(|p| p.1).sum::<f64>() + 1.0);
    let mut beats: Vec<f64> = tapped.iter().map(|at| at + shift).collect();
    let walk = |start: f64, way: f64| {
        let mut found = Vec::new();
        let (mut at, mut stretch) = (start, 1.0);
        loop {
            let here = period[(at.max(0.0) as usize).min(period.len() - 1)];
            at += way * here * stretch;
            if at < 0.0 || at >= all.len() as f64 {
                return found;
            }
            let (off, _) = pull(at);
            at += 0.35 * off;
            stretch = (stretch + way * 0.04 * off / here).clamp(0.97, 1.03);
            found.push(at);
        }
    };
    let mut before = walk(beats[0], -1.0);
    let after = walk(beats[beats.len() - 1], 1.0);
    before.reverse();
    before.append(&mut beats);
    before.extend(after);
    before.retain(|&beat| beat >= 0.0 && beat < all.len() as f64);
    before
}

fn mean(values: &[f32]) -> f32 {
    values.iter().sum::<f32>() / values.len().max(1) as f32
}

/// The average of each number and those within `reach` of it.
fn rolling_mean(values: &[f32], reach: usize) -> Vec<f32> {
    let mut sums = Vec::with_capacity(values.len() + 1);
    let mut total = 0.0f64;
    sums.push(0.0);
    for &value in values {
        total += value as f64;
        sums.push(total);
    }
    (0..values.len())
        .map(|i| {
            let (from, to) = (i.saturating_sub(reach), (i + reach + 1).min(values.len()));
            ((sums[to] - sums[from]) / (to - from) as f64) as f32
        })
        .collect()
}

fn onsets(mono: &[f32], rate: f64) -> Onsets {
    const SIZE: usize = 1024;
    let mut fourier = Fourier::new(SIZE);
    let count = (mono.len() as f64 / rate * SLICES) as usize;
    let hz = rate as f32 / SIZE as f32;
    // Bands a third of an octave or so wide, and never less than one
    // frequency: their first and last, and which group each is in.
    let mut bands: Vec<(usize, usize, usize)> = Vec::new();
    let mut from = 1;
    while (from as f32 * hz) < 10000.0 && from < SIZE / 2 {
        let to = ((from as f32 * 1.19).ceil() as usize).max(from + 1).min(SIZE / 2);
        let middle = (from + to) as f32 / 2.0 * hz;
        bands.push((from, to, if middle < 160.0 { 0 } else if middle < 2500.0 { 1 } else { 2 }));
        from = to;
    }

    let mut strengths = Vec::new();
    let mut heights: Vec<Vec<f32>> = Vec::with_capacity(count);
    let mut level = Vec::with_capacity(count);
    for i in 0..count {
        fourier.strengths(mono, (i as f64 / SLICES * rate) as i64, &mut strengths);
        let height: Vec<f32> = bands.iter().map(|&(a, b, _)| strengths[a..b].iter().map(|s| s * s).sum::<f32>().sqrt()).collect();
        level.push(height.iter().map(|h| h * h).sum::<f32>().sqrt());
        heights.push(height);
    }
    let usual = mean(&level).max(1e-6);
    let sizes = [0, 1, 2].map(|g| bands.iter().filter(|b| b.2 == g).count().max(1) as f32);
    let mut rises = [vec![0.0f32; count], vec![0.0f32; count], vec![0.0f32; count]];
    let mut hits = [vec![0.0f32; count], vec![0.0f32; count]];
    // Loudness is judged in steps of times, not amounts, as an ear does.
    let felt = |h: f32| (1.0 + 10.0 * h / usual).ln();
    for i in 2..count {
        for (b, &(_, _, group)) in bands.iter().enumerate() {
            // Against the loudest of this band and its neighbours a moment
            // ago, so that a note sliding in pitch is not a strike.
            let before = heights[i - 2][b.saturating_sub(1)..(b + 2).min(bands.len())].iter().fold(0.0f32, |m, &h| m.max(h));
            rises[group][i] += (felt(heights[i][b]) - felt(before)).max(0.0) / sizes[group];
            hits[group.min(1)][i] += (heights[i][b] - before).max(0.0);
        }
    }
    // Each group counts alike, and a quiet passage nearly as much as a loud one.
    for (group, share) in rises.iter_mut().zip([0.35, 0.35, 0.35]).chain(hits.iter_mut().zip([0.5, 0.5])) {
        let usual = mean(group).max(1e-6);
        let round = rolling_mean(group, SLICES as usize);
        let wide = rolling_mean(group, (5.0 * SLICES) as usize);
        for i in 0..count {
            group[i] = (group[i] - round[i]).max(0.0) / (share * usual + (1.0 - share) * wide[i]);
        }
    }
    let ([low, mid, high], [thump, snap]) = (rises, hits);
    let mut all: Vec<f32> = (0..count).map(|i| low[i] + mid[i] + 0.6 * high[i]).collect();
    all = (0..count).map(|i| 0.25 * all[i.saturating_sub(1)] + 0.5 * all[i] + 0.25 * all[(i + 1).min(count - 1)]).collect();
    let spread = (all.iter().map(|a| a * a).sum::<f32>() / count as f32).sqrt().max(1e-6);
    all.iter_mut().for_each(|a| *a = (*a / spread).min(4.0));
    Onsets { all, thump, snap, level }
}

/// How well the onsets match themselves shifted, for every shift up to a
/// little over two seconds, measured in a window round every second.
struct Tempogram {
    /// One row for each second, one number for each shift in slices.
    rows: Vec<Vec<f32>>,
    slices: usize,
}

const LONGEST_SHIFT: usize = 450;

impl Tempogram {
    fn new(all: &[f32]) -> Self {
        let reach = (5.0 * SLICES) as i64;
        let step = SLICES as usize;
        let even: Vec<f32> = {
            let average = mean(all);
            all.iter().map(|a| a - average).collect()
        };
        let rows = (0..all.len().div_ceil(step).max(1))
            .map(|row| {
                let middle = (row * step) as i64;
                let (from, to) = ((middle - reach).max(0) as usize, ((middle + reach) as usize).min(all.len()));
                let part = &even[from..to];
                let own: f32 = part.iter().map(|a| a * a).sum::<f32>().max(1e-6);
                (0..=LONGEST_SHIFT)
                    .map(|shift| {
                        if shift >= part.len() {
                            return 0.0;
                        }
                        let matched: f32 = part[shift..].iter().zip(part).map(|(a, b)| a * b).sum();
                        // Shifted further there is less to compare: make up for it.
                        matched / own * part.len() as f32 / (part.len() - shift).max(part.len() / 3) as f32
                    })
                    .collect()
            })
            .collect();
        Self { rows, slices: all.len() }
    }

    /// The match at a shift that need not be a whole number of slices.
    fn at(row: &[f32], shift: f64) -> f32 {
        let i = shift.floor() as usize;
        match (row.get(i), row.get(i + 1)) {
            (Some(a), Some(b)) => a + (b - a) * (shift - i as f64) as f32,
            _ => 0.0,
        }
    }

    /// Beat lengths worth trying, in slices: the shifts that match best over
    /// the whole song, with their halves, doubles and thirds.
    fn candidates(&self) -> Vec<f64> {
        let average: Vec<f32> = (0..=LONGEST_SHIFT).map(|shift| self.rows.iter().map(|row| row[shift]).sum::<f32>() / self.rows.len() as f32).collect();
        let (shortest, longest) = (60.0 / FASTEST * SLICES, 60.0 / SLOWEST * SLICES);
        let mut peaks: Vec<(f64, f32)> = (shortest as usize / 2..LONGEST_SHIFT)
            .filter(|&s| average[s] > 0.0 && average[s] >= average[s - 1] && average[s] > average[s + 1])
            .map(|s| {
                let (a, b, c) = (average[s - 1], average[s], average[s + 1]);
                let bend = a - 2.0 * b + c;
                (s as f64 + if bend < 0.0 { (0.5 * (a - c) / bend).clamp(-0.5, 0.5) as f64 } else { 0.0 }, b)
            })
            .collect();
        peaks.sort_by(|a, b| b.1.total_cmp(&a.1));
        peaks.truncate(8);
        let mut found: Vec<f64> = Vec::new();
        for times in [1.0, 0.5, 2.0, 0.25, 1.0 / 3.0, 2.0 / 3.0, 1.5] {
            for &(peak, _) in &peaks {
                let period = peak * times;
                if (shortest..=longest).contains(&period) && found.iter().all(|known: &f64| (period / known).ln().abs() > 0.03) {
                    found.push(period);
                }
            }
        }
        found
    }

    /// How well the song repeats after one beat of this length, two, and
    /// three or four, whichever is better: 0 for not at all.
    fn repeats(&self, period: f64) -> f32 {
        let after = |beats: f64| self.rows.iter().map(|row| (-3..=3).map(|k| Self::at(row, beats * period * (1.0 + k as f64 * 0.005))).fold(0.0, f32::max)).sum::<f32>() / self.rows.len() as f32;
        (after(1.0) + after(2.0) + 2.0 * after(3.0).max(after(4.0))) / 4.0
    }

    /// The beat length slice by slice, for a song whose usual one is `period`.
    fn curve(&self, period: f64) -> Vec<f64> {
        self.curve_near(period, 0.16)
    }

    /// The same, allowed to stray from `period` by this share of it. The
    /// path through the seconds of the song that matches best is taken, and
    /// it may only change a little from one second to the next.
    fn curve_near(&self, period: f64, stray: f64) -> Vec<f64> {
        const STEPS: usize = 33;
        let choice = |k: usize| period * (1.0 + stray * (2.0 * k as f64 / (STEPS - 1) as f64 - 1.0));
        // A shift of two beats and of four say it more finely than one.
        let fit = |row: &[f32], k: usize| {
            let p = choice(k);
            let far = if 4.0 * p < LONGEST_SHIFT as f64 { Self::at(row, 4.0 * p) } else { 0.0 };
            Self::at(row, p) + Self::at(row, 2.0 * p) + far
        };
        let mut best: Vec<f32> = (0..STEPS).map(|k| fit(&self.rows[0], k)).collect();
        let mut came: Vec<Vec<usize>> = Vec::new();
        for row in &self.rows[1..] {
            let (next, from): (Vec<f32>, Vec<usize>) = (0..STEPS)
                .map(|k| {
                    let (j, score) = (k.saturating_sub(2)..(k + 3).min(STEPS))
                        .map(|j| (j, best[j] - 0.06 * (j as f32 - k as f32).powi(2)))
                        .max_by(|a, b| a.1.total_cmp(&b.1))
                        .unwrap();
                    (score + fit(row, k), j)
                })
                .unzip();
            best = next;
            came.push(from);
        }
        let mut k = (0..STEPS).max_by(|&a, &b| best[a].total_cmp(&best[b])).unwrap();
        let mut path = vec![choice(k)];
        for from in came.iter().rev() {
            k = from[k];
            path.push(choice(k));
        }
        path.reverse();
        let smooth = rolling_mean(&path.iter().map(|&p| p as f32).collect::<Vec<_>>(), 4);
        (0..self.slices)
            .map(|i| {
                let place = i as f64 / SLICES;
                let row = (place as usize).min(smooth.len() - 1);
                let next = smooth[(row + 1).min(smooth.len() - 1)];
                smooth[row] as f64 + (next - smooth[row]) as f64 * place.fract()
            })
            .collect()
    }
}

/// Lays beats through the song, in slices, following `period` (the beat
/// length at each slice) and landing on onsets where it can.
fn track(all: &[f32], period: &[f64]) -> Vec<f64> {
    let count = all.len();
    let mut score = vec![0.0f32; count];
    let mut came = vec![usize::MAX; count];
    for at in 0..count {
        let ideal = period[at];
        let (nearest, furthest) = (((ideal * 0.6) as usize).max(1), (ideal * 1.6) as usize + 1);
        let mut best = 0.0f32;
        for gap in nearest..=furthest.min(at) {
            let off = (gap as f64 / ideal).ln() as f32;
            let candidate = score[at - gap] - EVENNESS * off * off;
            if candidate > best {
                (best, came[at]) = (candidate, at - gap);
            }
        }
        score[at] = all[at] + best;
    }
    let tail = count.saturating_sub(period[count - 1] as usize + 1);
    let mut at = (tail..count).max_by(|&a, &b| score[a].total_cmp(&score[b])).unwrap_or(0);
    let mut beats = vec![at as f64];
    while came[at] != usize::MAX {
        at = came[at];
        beats.push(at as f64);
    }
    beats.reverse();
    // Carry on to both ends of the song at the spacing found there.
    while beats[0] - period[0] >= 0.0 {
        beats.insert(0, beats[0] - period[beats[0] as usize]);
    }
    while beats[beats.len() - 1] + period[count - 1] < count as f64 {
        beats.push(beats[beats.len() - 1] + period[count - 1]);
    }
    beats.retain(|&beat| beat >= 0.0);
    beats
}

/// The most of a curve within two slices of a place.
fn near(curve: &[f32], at: f64) -> f32 {
    let i = at.round() as i64;
    (i - 2..=i + 2).filter_map(|i| usize::try_from(i).ok().and_then(|i| curve.get(i))).fold(0.0, |m, &v| m.max(v))
}

/// How good a reading of the song these beats are.
///
/// - Something should be struck on every beat: at double the right tempo,
///   every other one is empty.
/// - Less should be struck half way between: at half the right tempo as much
///   falls there as on the beats. Nor at the thirds, where the beats of a
///   waltz lie when a whole bar is taken for a beat.
/// - The song should repeat after one, two and three or four of them.
/// - Low drums and high ones should take turns, as bass drum and snare do.
/// - The beats should be even.
/// - Tempos people like to move to are a little ahead.
fn worth(onsets: &Onsets, tempogram: &Tempogram, beats: &[f64], period: f64) -> f32 {
    if beats.len() < 8 {
        return f32::NEG_INFINITY;
    }
    let struck = |share: f64| -> Vec<f32> {
        beats.windows(2).map(|pair| pair[0] + (pair[1] - pair[0]) * share).map(|at| near(&onsets.thump, at) + near(&onsets.snap, at)).collect()
    };
    let on = struck(0.0);
    let usual = mean(&on).max(1e-6);
    let filled = on.iter().filter(|&&s| s > 0.25 * usual).count() as f32 / on.len() as f32;
    let between = |shares: &[f64]| shares.iter().map(|&share| mean(&struck(share)) / usual).sum::<f32>() / shares.len() as f32;
    let halves = between(&[0.5]);
    let quarters = between(&[0.25, 0.75]);
    let odd = between(&[1.0 / 3.0, 2.0 / 3.0]).max(between(&[0.2, 0.4, 0.6, 0.8])) - quarters;
    let repeats = tempogram.repeats(period);
    let turns = turns(onsets, beats);
    let uneven = beats.windows(3).map(|b| ((b[2] - b[1]) / (b[1] - b[0])).ln().abs() as f32).sum::<f32>() / on.len() as f32;
    let gap = (beats[beats.len() - 1] - beats[0]) / (beats.len() - 1) as f64;
    let bpm = 60.0 * SLICES / gap;
    if !(SLOWEST * 0.95..=FASTEST * 1.05).contains(&bpm) {
        return f32::NEG_INFINITY;
    }
    let octaves = (bpm / 112.0).log2() as f32;
    1.5 * filled - 2.0 * (halves - 0.6).max(0.0) - 1.5 * (quarters - 0.9).max(0.0) - 1.5 * odd.max(0.0) + 1.5 * repeats + 1.6 * turns - 8.0 * uneven - 0.5 * octaves * octaves
}

/// How much low drums and high ones take turns from one beat to the next: 1
/// when they always do, 0 when every beat is alike or empty beats lie between.
fn turns(onsets: &Onsets, beats: &[f64]) -> f32 {
    let (thump, snap): (Vec<f32>, Vec<f32>) = beats.iter().map(|&b| (near(&onsets.thump, b), near(&onsets.snap, b))).unzip();
    let (most_thump, most_snap) = (mean(&thump).max(1e-6), mean(&snap).max(1e-6));
    let lean: Vec<f32> = thump.iter().zip(&snap).map(|(t, s)| t / most_thump - s / most_snap).collect();
    let average = mean(&lean);
    let var = lean.iter().map(|l| (l - average).powi(2)).sum::<f32>() / lean.len() as f32;
    let next = lean.windows(2).map(|p| (p[0] - average) * (p[1] - average)).sum::<f32>() / lean.len() as f32;
    -next / (var + 0.1)
}

/// Turns tracked beats into times, smooths them and finds the bars.
fn finish(mono: &[f32], rate: f64, onsets: &Onsets, tracked: &[f64], lead: f32, per_bar: Option<usize>) -> Option<BeatMap> {
    if tracked.len() < 8 {
        return None;
    }
    let beats = smoothed(&onsets.all, tracked);
    let bars = Bars::new(mono, rate, onsets, &beats);
    let (per_bar, first, margin) = bars.find(per_bar);
    let level = |a: f64, b: f64| {
        let (a, b) = ((a.max(0.0) as usize).min(onsets.level.len() - 1), (b.max(0.0) as usize).min(onsets.level.len()));
        mean(&onsets.level[a..b.max(a + 1)])
    };
    let mut loud: Vec<f32> = (0..beats.len()).map(|i| level(beats[i], beats.get(i + 1).copied().unwrap_or(beats[i] + 40.0))).collect();
    loud = rolling_mean(&loud, 2);
    let mut sorted = loud.clone();
    sorted.sort_by(f32::total_cmp);
    let full = sorted[(sorted.len() * 9 / 10).min(sorted.len() - 1)].max(1e-6);
    loud.iter_mut().for_each(|l| *l = (*l / full).min(1.0));
    let map = BeatMap { beats: beats.iter().map(|beat| beat / SLICES - LATE).collect(), per_bar, first, loud, sure: 0.0 };
    Some(BeatMap { sure: sureness(onsets, &beats, lead, margin), ..map })
}

/// Puts each beat where a straight line through its neighbours has it, the
/// neighbours counting by how clearly something was struck on them, so that
/// beats move smoothly and one early note does not drag its beat along.
fn smoothed(all: &[f32], tracked: &[f64]) -> Vec<f64> {
    const REACH: usize = 5;
    // First each beat on its own: the middle of the bump it sits on.
    let places: Vec<(f64, f64)> = tracked
        .iter()
        .map(|&beat| {
            let (mut sum, mut weight) = (0.0, 0.0);
            for i in (beat - 4.0).max(0.0) as usize..=(beat + 4.0) as usize {
                let height = all.get(i).copied().unwrap_or(0.0) as f64;
                sum += i as f64 * height * height;
                weight += height * height;
            }
            if weight > 0.2 { (sum / weight, weight.sqrt().min(3.0) + 0.05) } else { (beat, 0.05) }
        })
        .collect();
    let mut smooth: Vec<f64> = (0..places.len())
        .map(|i| {
            let (from, to) = (i.saturating_sub(REACH), (i + REACH + 1).min(places.len()));
            let part = &places[from..to];
            let total: f64 = part.iter().map(|p| p.1).sum();
            let mx = part.iter().enumerate().map(|(k, p)| k as f64 * p.1).sum::<f64>() / total;
            let my = part.iter().map(|p| p.0 * p.1).sum::<f64>() / total;
            let top: f64 = part.iter().enumerate().map(|(k, p)| p.1 * (k as f64 - mx) * (p.0 - my)).sum();
            let bottom: f64 = part.iter().enumerate().map(|(k, p)| p.1 * (k as f64 - mx).powi(2)).sum();
            my + top / bottom.max(1e-9) * ((i - from) as f64 - mx)
        })
        .collect();
    // Beats must stay in order whatever the fit did at the ends.
    for i in 1..smooth.len() {
        smooth[i] = smooth[i].max(smooth[i - 1] + 5.0);
    }
    smooth
}

/// What says where the bars start, beat by beat.
struct Bars {
    /// Which notes sound through each beat: the twelve notes of the scale
    /// from the middle of the sound, and again from the bass.
    notes: Vec<[[f32; 12]; 2]>,
    /// How hard the low bands and the others are struck on each beat.
    kick: Vec<f32>,
    struck: Vec<f32>,
}

/// Measures values against their own average and spread, within reason.
fn standard(mut values: Vec<f32>) -> Vec<f32> {
    let average = mean(&values);
    let spread = (values.iter().map(|v| (v - average).powi(2)).sum::<f32>() / values.len().max(1) as f32).sqrt().max(1e-6);
    values.iter_mut().for_each(|v| *v = ((*v - average) / spread).clamp(-2.5, 2.5));
    values
}

impl Bars {
    fn new(mono: &[f32], rate: f64, onsets: &Onsets, beats: &[f64]) -> Self {
        const SIZE: usize = 4096;
        let mut fourier = Fourier::new(SIZE);
        let hz = rate / SIZE as f64;
        let mut strengths = Vec::new();
        let notes = (0..beats.len())
            .map(|i| {
                let gap = if i + 1 < beats.len() { beats[i + 1] - beats[i] } else { beats[i] - beats[i - 1] };
                let mut sound = [[0.0f32; 12]; 2];
                for share in [0.3, 0.5, 0.7] {
                    fourier.strengths(mono, ((beats[i] + gap * share) / SLICES * rate) as i64, &mut strengths);
                    for (k, &strength) in strengths.iter().enumerate().skip(1) {
                        let freq = k as f64 * hz;
                        if !(40.0..2000.0).contains(&freq) {
                            continue;
                        }
                        let note = (12.0 * (freq / 440.0).log2()).round().rem_euclid(12.0) as usize % 12;
                        sound[usize::from(freq < 200.0)][note] += (1.0 + 300.0 * strength).ln();
                    }
                }
                for part in &mut sound {
                    let average = part.iter().sum::<f32>() / 12.0;
                    part.iter_mut().for_each(|n| *n -= average);
                }
                sound
            })
            .collect();
        Self {
            notes,
            kick: standard(beats.iter().map(|&b| near(&onsets.thump, b)).collect()),
            struck: standard(beats.iter().map(|&b| near(&onsets.snap, b)).collect()),
        }
    }

    /// How different the notes of the `reach` beats from each beat on are
    /// from those of as many before it.
    fn change(&self, part: usize, reach: usize) -> Vec<f32> {
        let count = self.notes.len();
        let sum = |range: std::ops::Range<usize>| {
            let mut total = [0.0f32; 12];
            self.notes[range].iter().for_each(|beat| total.iter_mut().zip(&beat[part]).for_each(|(t, n)| *t += n));
            total
        };
        let size = |v: &[f32; 12]| v.iter().map(|x| x * x).sum::<f32>().sqrt();
        let changes = (0..count)
            .map(|i| {
                if i == 0 {
                    return 0.0;
                }
                let (a, b) = (sum(i.saturating_sub(reach)..i), sum(i..(i + reach).min(count)));
                1.0 - a.iter().zip(&b).map(|(x, y)| x * y).sum::<f32>() / (size(&a) * size(&b)).max(1e-6)
            })
            .collect();
        standard(changes)
    }

    /// Beats in a bar, which beat starts one, and how clear that is, 0 to 1.
    fn find(&self, per_bar: Option<usize>) -> (usize, usize, f32) {
        let (chord, bass) = (self.change(0, 2), self.change(1, 2));
        // How alike beats this far apart are.
        let alike = |gap: usize| {
            let pairs = self.kick.len().saturating_sub(gap);
            let marks = [&chord, &bass, &self.kick, &self.struck];
            marks.iter().map(|m| (0..pairs).map(|i| m[i] * m[i + gap]).sum::<f32>()).sum::<f32>() / pairs.max(1) as f32
        };
        let threes = (alike(3) + alike(6) + alike(9)) / 3.0;
        let fours = (alike(4) + alike(8) + alike(2).max(alike(4) * 0.5)) / 3.0;
        let per_bar = per_bar.unwrap_or(if threes > fours + 0.25 { 3 } else { 4 });
        // Chords tend to change with the bar. Over a whole bar a bass line
        // that walks about evens out.
        let whole = self.change(0, per_bar);
        let one: Vec<f32> = (0..self.kick.len()).map(|i| 0.5 * chord[i] + whole[i] + 0.5 * bass[i] + 0.6 * self.kick[i] - 0.3 * self.struck[i]).collect();
        let average = |phase: usize| mean(&one.iter().skip(phase).step_by(per_bar).copied().collect::<Vec<_>>());
        let mut order: Vec<(usize, f32)> = (0..per_bar).map(|phase| (phase, average(phase))).collect();
        order.sort_by(|a, b| b.1.total_cmp(&a.1));
        (per_bar, order[0].0, ((order[0].1 - order[1].1) / 0.8).clamp(0.0, 1.0))
    }
}

/// How far the beats can be trusted, 0 to 1: how much more is struck on
/// them than elsewhere and in how much of the song, but no more than `lead`
/// allows, which is by how much they beat the best other way of counting.
/// `margin` is how clear the start of the bar is.
///
/// Set so that what is unlikely to be right falls under `UNSURE`. Taking
/// every other beat, or twice as many, does not count as another way: the
/// finder cannot tell when it has done that.
fn sureness(onsets: &Onsets, beats: &[f64], lead: f32, margin: f32) -> f32 {
    let usual = mean(&onsets.all).max(1e-6);
    // In stretches of 16 beats, so that one loud part does not speak for all.
    let stretches: Vec<f32> = beats
        .chunks(16)
        .filter(|part| part.len() >= 8)
        .map(|part| {
            let on = part.iter().map(|&b| near(&onsets.all, b)).sum::<f32>() / part.len() as f32;
            (on / usual / 3.0).min(1.0)
        })
        .collect();
    let clear = mean(&stretches);
    (clear * (0.75 + 0.25 * margin)).min(0.2 + lead).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use arcade_sdk::Rng;
    use arcade_sdk::music::UNSURE;

    use super::super::testing::{Marks, Recipe, Style, mark, play};
    use super::super::tune;
    use super::*;

    /// Plays and marks songs, several at once, and prints how each went.
    fn try_all(name: &str, recipes: &[Recipe]) -> Vec<Marks> {
        let next = std::sync::atomic::AtomicUsize::new(0);
        let marks = std::sync::Mutex::new(vec![None; recipes.len()]);
        std::thread::scope(|scope| {
            for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
                scope.spawn(|| {
                    while let Some(r) = recipes.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        let marked = mark(&play(*r), r.bpm * (1.0 + r.drift / 2.0));
                        let i = recipes.iter().position(|other| std::ptr::eq(other, r)).unwrap();
                        marks.lock().unwrap()[i] = Some(marked);
                    }
                });
            }
        });
        let marks: Vec<Marks> = marks.into_inner().unwrap().into_iter().map(Option::unwrap).collect();
        println!("{name}");
        for (r, m) in recipes.iter().zip(&marks) {
            println!(
                "  {:?} {:>3} -> {:5.1} bpm, {} in a bar, beats {:3.0}%, downbeats {:3.0}%, {:+3.0} ms, sure {:.2}{}",
                r.style,
                r.bpm,
                m.found_bpm,
                m.per_bar,
                m.beats * 100.0,
                m.downbeats * 100.0,
                m.late_ms,
                m.sure,
                if m.tempo { "" } else if m.tempo_or_octave { "   half or double" } else { "   WRONG TEMPO" }
            );
        }
        let share = |what: &dyn Fn(&Marks) -> bool| format!("{} of {}", marks.iter().filter(|m| what(m)).count(), marks.len());
        println!(
            "  = tempo {}, or its half or double {}; beats {}; downbeats {}; said to be unsure {}",
            share(&|m| m.tempo),
            share(&|m| m.tempo_or_octave),
            share(&|m| m.beats > 0.9),
            share(&|m| m.downbeats > 0.9),
            share(&|m| m.sure < UNSURE)
        );
        marks
    }

    fn count(marks: &[Marks], what: impl Fn(&Marks) -> bool) -> usize {
        marks.iter().filter(|m| what(m)).count()
    }

    #[test]
    fn finds_the_beat_at_every_tempo_from_60_to_180() {
        // What it gets wrong is held here too, so that a change that makes
        // it worse is noticed. The README says what these add up to.
        for (style, tempos, downbeats) in [
            (Style::Rock, 6, 6),
            (Style::Club, 4, 4),
            (Style::Ballad, 5, 5),
            (Style::Funk, 1, 1),
            (Style::Swing, 4, 4),
            (Style::Waltz, 7, 7),
            (Style::Bare, 5, 5),
        ] {
            let recipes: Vec<Recipe> = [60.0, 80.0, 100.0, 120.0, 140.0, 160.0, 180.0].map(|bpm| Recipe::new(style, bpm)).to_vec();
            let marks = try_all(&format!("{style:?}"), &recipes);
            assert!(count(&marks, |m| m.beats > 0.9 && m.tempo) >= tempos, "{style:?}");
            assert!(count(&marks, |m| m.downbeats > 0.9) >= downbeats, "{style:?}");
            assert_eq!(count(&marks, |m| m.tempo_or_octave), marks.len(), "{style:?}");
            // Beats that are found are found closely.
            assert!(marks.iter().all(|m| m.beats < 0.5 || m.late_ms.abs() < 10.0));
        }
    }

    #[test]
    fn finds_the_beat_through_pickups_drift_noise_and_loose_playing() {
        use Style::*;
        let base = |style, bpm| Recipe::new(style, bpm);
        let mut pickups = Vec::new();
        for pickup in 1..4 {
            pickups.extend([base(Rock, 96.0), base(Club, 124.0), base(Ballad, 84.0), base(Bare, 110.0)].map(|r| Recipe { pickup, ..r }));
        }
        pickups.extend([1, 2].map(|pickup| Recipe { pickup, ..base(Waltz, 130.0) }));
        let marks = try_all("a pickup of one to three beats", &pickups);
        assert_eq!(count(&marks, |m| m.beats > 0.9 && m.downbeats > 0.9), marks.len());

        let five = [base(Rock, 96.0), base(Club, 124.0), base(Ballad, 84.0), base(Bare, 110.0), base(Swing, 130.0)];
        let drifting: Vec<Recipe> = [-0.1, -0.05, 0.05, 0.1].iter().flat_map(|&drift| five.map(|r| Recipe { drift, ..r })).collect();
        let marks = try_all("5% and 10% slower or faster by the end", &drifting);
        assert!(count(&marks, |m| m.beats > 0.9 && m.downbeats > 0.9) >= 18);

        let noisy: Vec<Recipe> = [0.05, 0.15, 0.4].iter().flat_map(|&noise| five.map(|r| Recipe { noise, ..r })).collect();
        let marks = try_all("hiss at 5%, 15% and 40% of the loudest sample", &noisy);
        assert!(count(&marks, |m| m.beats > 0.9 && m.downbeats > 0.9) >= 12);

        let loose = [Rock, Club, Ballad, Funk, Swing, Waltz, Bare].map(|style| Recipe { loose: 0.025, ..base(style, 108.0) });
        let marks = try_all("every note up to 25 ms out", &loose);
        assert!(count(&marks, |m| m.beats > 0.9 && m.downbeats > 0.9) >= 6);

        let quiet = [base(Rock, 104.0), base(Club, 126.0), base(Ballad, 72.0), base(Funk, 112.0)].map(|r| Recipe { quiet: 8, ..r });
        let marks = try_all("eight quiet bars first", &quiet);
        assert!(count(&marks, |m| m.beats > 0.75 && m.downbeats > 0.75) >= 3);
    }

    #[test]
    fn the_built_in_tune_is_heard_as_it_is_written() {
        let tape = tune::play();
        let map = tune::beats();
        let stereo: Vec<[i16; 2]> = tape.frames.iter().map(|f| f.map(|s| (s * 32000.0) as i16)).collect();
        let (mono, rate) = thinned(&stereo, 48000.0);
        let clock = std::time::Instant::now();
        let found = find(&mono, rate).unwrap();
        let right = found.downbeats().filter(|&i| map.downbeats().any(|d| (map.beats[d] - found.beats[i]).abs() < 0.03)).count();
        println!("{:.0} s of music took {:.2} s; {right} of {} downbeats right; sure {:.2}", tune::seconds(), clock.elapsed().as_secs_f32(), found.downbeats().count(), found.sure);
        assert!((found.bpm() - tune::BPM).abs() < 0.5 && found.sure > 0.8);
        assert!(right * 100 >= found.downbeats().count() * 95);
    }

    #[test]
    fn tapping_along_sets_right_what_was_found_wrong() {
        // Counted at half its tempo, and off the beat, without help.
        for (style, bpm) in [(Style::Funk, 160.0), (Style::Funk, 140.0), (Style::Rock, 60.0), (Style::Swing, 160.0), (Style::Waltz, 120.0)] {
            let song = play(Recipe::new(style, bpm));
            let per_bar = if style == Style::Waltz { 3 } else { 4 };
            // Sixteen taps from the tenth bar on, each up to 45 ms out.
            let mut rng = Rng::new(5);
            let taps: Vec<f64> = song.beats[9 * per_bar..9 * per_bar + 16].iter().map(|t| t + rng.range(-0.045, 0.045) as f64).collect();
            let map = find_with_taps(&song.mono, song.rate, &taps, per_bar).unwrap();
            assert!((map.bpm() / bpm - 1.0).abs() < 0.02, "{style:?} {bpm}: {}", map.bpm());
            let near = |times: &[f64], t: f64| times.iter().any(|f| (f - t).abs() < 0.07);
            let ones: Vec<f64> = map.downbeats().map(|i| map.beats[i]).collect();
            let hit = song.downbeats.iter().filter(|&&t| near(&ones, t)).count();
            println!("{style:?} {bpm}: {:.1} bpm, {hit} of {} downbeats", map.bpm(), song.downbeats.len());
            assert!(hit * 10 >= song.downbeats.len() * 9, "{style:?} {bpm}: {hit} of {}", song.downbeats.len());
        }
    }

    #[test]
    fn too_little_to_go_on_is_said_and_not_guessed() {
        assert!(find(&vec![0.0; 24000 * 20], 24000.0).is_none(), "silence");
        assert!(find(&vec![0.5; 24000 * 3], 24000.0).is_none(), "three seconds");
        let song = play(Recipe::new(Style::Rock, 100.0));
        assert!(find_with_taps(&song.mono, song.rate, &[1.0, 1.6, 2.2], 4).is_none(), "three taps");
        assert!(find_with_taps(&song.mono, song.rate, &[], 4).is_none(), "no taps");
        // Hiss alone has no beat, whatever is made of it.
        let mut rng = Rng::new(3);
        let hiss: Vec<f32> = (0..24000 * 60).map(|_| rng.range(-0.3, 0.3)).collect();
        let sure = find(&hiss, 24000.0).map_or(0.0, |map| map.sure);
        assert!(sure < UNSURE, "hiss is called {sure}");
    }
}
