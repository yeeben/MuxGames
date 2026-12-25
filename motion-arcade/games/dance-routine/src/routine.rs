//! Makes a dance for a song: which part of it is played, and which pose
//! falls on which downbeat.
//!
//! A dance is made of phrases of four poses, as long as a phrase of the song.
//! A few new poses are shown, done again, and then danced together with the
//! ones before them, so that by the end everyone knows them. The same song on
//! the same level always gets the same dance, so it can be learnt.

use arcade_sdk::Level;
use arcade_sdk::Rng;
use arcade_sdk::music::{BeatMap, Song};
use arcade_sdk::poses::{Pose, follows, named};

use crate::Tuning;

/// Poses in a phrase.
pub const PHRASE: usize = 4;
/// Music before the first pose: at least this much, in seconds, for people
/// to find their places.
const LEAD_IN: f64 = 6.0;
/// The song goes on for about this long after the last pose, fading out.
const FADE: f64 = 3.0;
/// A bar this loud, against the loudest, is part of the song proper and not
/// of a quiet opening.
const LIVELY: f32 = 0.55;

/// Poses made with the arms, the plainest first.
const ARMS: [&str; 12] = [
    "ARMS UP",
    "LETTER T",
    "LETTER Y",
    "MUSCLES",
    "DISCO",
    "JAZZ HANDS",
    "LETTER L",
    "HANDS ON HEAD",
    "DISCO, OTHER WAY",
    "WAVE HELLO",
    "ONE OUT, ONE UP",
    "LETTER O",
];
/// Poses that take a little more looking at.
const MORE_ARMS: [&str; 5] = ["ROBOT", "SALUTE", "TEAPOT", "LETTER M", "LETTER C"];
/// The letters whose shape is plain at a glance.
const LETTERS: [&str; 5] = ["LETTER I", "LETTER V", "LETTER U", "LETTER W", "LETTER F"];
/// The letters whose arms do two different things, or fold.
const MORE_LETTERS: [&str; 7] = ["LETTER J", "LETTER P", "LETTER D", "LETTER G", "LETTER N", "LETTER S", "LETTER Z"];
/// Close to standing still, so clumsy children are often not given them.
const CLOSE_TO_REST: [&str; 2] = ["HANDS ON HIPS", "PENGUIN"];
/// Feet wide apart: a jump out and in.
const FEET_WIDE: [&str; 4] = ["STAR", "LETTER X", "SUPERSTAR", "CROWN"];
/// A step or a lean.
const STEPS: [&str; 13] = [
    "SIDE LUNGE",
    "THIS WAY",
    "CHARLESTON",
    "BALLERINA",
    "LETTER A",
    "LETTER K",
    "LETTER E",
    "LETTER H",
    "LETTER Q",
    "LETTER R",
    "ON ONE LEG",
    "FLAMINGO",
    "AIRPLANE",
];
/// Balances that are hard to land on a beat.
const BALANCES: [&str; 4] = ["TREE", "STORK", "SIDE KICK", "LETTER B"];

/// What is called out as a phrase begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    New,
    Again,
    Together,
    OnceMore,
    Finish,
}

impl Call {
    pub fn words(self) -> &'static str {
        match self {
            Call::New => "NEW MOVES!",
            Call::Again => "AGAIN!",
            Call::Together => "ALL TOGETHER!",
            Call::OnceMore => "ONE MORE TIME!",
            Call::Finish => "BIG FINISH!",
        }
    }
}

/// One place in the dance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    /// The beat it falls on, as an index into the song's beats.
    pub beat: usize,
    pub phrase: usize,
    /// Which of the poses learnt it is.
    pub step: usize,
}

/// A pose to be learnt, and what to do in its place when the camera cannot
/// see everyone's feet.
#[derive(Clone, Copy)]
pub struct Step {
    pub pose: &'static Pose,
    pub without_legs: &'static Pose,
}

pub struct Routine {
    pub slots: Vec<Slot>,
    pub steps: Vec<Step>,
    pub calls: Vec<Call>,
    /// The part of the song to play, in seconds, and how much of the end of
    /// it fades out.
    pub from: f64,
    pub until: f64,
    pub fade: f64,
}

/// How many bars from one pose to the next: the fewest of 1, 2 and 4 that
/// leave `gap` seconds, whatever the tempo.
pub fn bars_between(beats: &BeatMap, gap: f64) -> usize {
    let bar = beats.bar_seconds();
    // A hair short is not worth twice the wait.
    [1, 2, 4].into_iter().find(|&bars| bars as f64 * bar >= gap * 0.97).unwrap_or(4)
}

/// The bar the dance starts on, as an index into `downbeats`, and the beat
/// the music starts on.
fn start(beats: &BeatMap, downbeats: &[usize]) -> (usize, usize) {
    let loud = |bar: usize| {
        let at = downbeats[bar];
        (at..at + beats.per_bar).map(|beat| beats.loud_at(beat)).sum::<f32>() / beats.per_bar as f32
    };
    let bars = downbeats.len();
    // The first place where the song is properly under way, if that is in
    // its first half.
    let lively = (0..bars / 2).find(|&bar| loud(bar) >= LIVELY && loud(bar + 1) >= LIVELY).unwrap_or(0);
    let time = |bar: usize| beats.beats[downbeats[bar]];
    // Songs are built in fours of bars, so keep in step with them, unless
    // four slow bars are a long time to wait.
    let group = if beats.bar_seconds() * 4.0 > 9.0 { 2 } else { 4 };
    let mut first = lively;
    while time(first) < LEAD_IN && first + group < bars {
        first += group;
    }
    // Start the music a few whole bars before, or at the very start of the
    // song if it is nearly there.
    let mut lead = group;
    while lead < first && time(first) - time(first - lead) < LEAD_IN {
        lead += group;
    }
    (first, if lead >= first { 0 } else { downbeats[first - lead] })
}

/// Which phrases there are, for a dance of this many.
fn calls(phrases: usize) -> Vec<Call> {
    let mut calls: Vec<Call> = (0..phrases).map(|i| [Call::New, Call::Again, Call::New, Call::Together][i % 4]).collect();
    // It ends on something everyone knows.
    if phrases % 4 == 1 && phrases > 1 {
        calls[phrases - 1] = Call::OnceMore;
    }
    if phrases % 4 == 3 {
        calls[phrases - 1] = Call::Together;
    }
    calls
}

/// The poses to pick from as the dance goes on. `stage` counts the times new
/// ones have been shown.
fn pool(level: Level, stage: usize) -> Vec<&'static str> {
    let mut names = Vec::new();
    match level {
        Level::Kids => {
            names.extend(&ARMS[..if stage == 0 { 6 } else { 10 }]);
            if stage >= 1 {
                names.extend(LETTERS);
            }
            if stage >= 2 {
                names.extend(FEET_WIDE);
            }
        }
        Level::Normal => {
            names.extend(ARMS);
            if stage >= 1 {
                names.extend(LETTERS);
                names.extend(MORE_ARMS);
                names.extend(FEET_WIDE);
            }
            if stage >= 2 {
                names.extend(MORE_LETTERS);
                names.extend(STEPS);
            }
        }
        Level::Advanced => {
            names.extend(ARMS);
            names.extend(LETTERS);
            names.extend(MORE_ARMS);
            names.extend(MORE_LETTERS);
            names.extend(CLOSE_TO_REST);
            if stage >= 1 {
                names.extend(FEET_WIDE);
                names.extend(STEPS);
            }
            if stage >= 2 {
                names.extend(BALANCES);
            }
        }
    }
    names
}

/// Each pose may follow the one before it, going round.
fn all_follow(poses: &[&Pose], level: Level) -> bool {
    (0..poses.len()).all(|i| follows(poses[i], poses[(i + 1) % poses.len()], level))
}

impl Routine {
    /// `None` if the song has too few beats for a single phrase.
    pub fn new(song: &Song, level: Level, t: &Tuning) -> Option<Routine> {
        let beats = &song.beats;
        if !beats.is_usable() {
            return None;
        }
        // The last bar may be cut short, so it is left out.
        let downbeats: Vec<usize> = beats.downbeats().filter(|&beat| beats.beats[beat] < song.seconds - 1.0).collect();
        if downbeats.len() < 4 {
            return None;
        }
        let bars = bars_between(beats, t.gap);
        let (first, from_beat) = start(beats, &downbeats);
        let time = |bar: usize| beats.beats[downbeats[bar]];
        // As the song starts, with whatever comes before its first beat.
        let from = if from_beat == 0 { 0.0 } else { (beats.beats[from_beat] - 0.05).max(0.0) };

        // As many phrases as fit, and a last pose on the downbeat after them.
        let phrase_bars = PHRASE * bars;
        let mut phrases = 0;
        while let Some(&end) = downbeats.get(first + (phrases + 1) * phrase_bars) {
            if phrases > 0 && beats.beats[end] - from > t.seconds as f64 {
                break;
            }
            phrases += 1;
        }
        let mut rng = Rng::new(seed(&song.id, level));
        let mut calls = calls(phrases);
        let mut routine = Routine { slots: Vec::new(), steps: Vec::new(), calls: Vec::new(), from, until: 0.0, fade: FADE };
        // The poses shown in the last two phrases of new ones.
        let mut learnt: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
        let mut last: Vec<usize> = Vec::new();
        for (phrase, call) in calls.iter().enumerate() {
            let steps = match call {
                Call::New => {
                    let stage = calls[..phrase].iter().filter(|c| **c == Call::New).count();
                    let fresh = routine.show(level, stage, t.new_poses, last.last().copied(), &mut rng);
                    learnt = [std::mem::take(&mut learnt[1]), fresh.clone()];
                    (0..PHRASE).map(|i| fresh[i % fresh.len()]).collect()
                }
                Call::Together if !learnt[0].is_empty() => routine.together(&learnt, last.last().copied(), level),
                _ => last.clone(),
            };
            for (place, &step) in steps.iter().enumerate() {
                routine.slots.push(Slot { beat: downbeats[first + (phrase * PHRASE + place) * bars], phrase, step });
            }
            last = steps;
        }
        // The big finish: the pose everyone knows best, arms in the air.
        let ending = named(if last.last().is_some_and(|&s| !follows(routine.steps[s].pose, named("ARMS UP"), level)) { "LETTER T" } else { "ARMS UP" });
        let beat = downbeats.get(first + phrases * phrase_bars).copied().unwrap_or(downbeats[downbeats.len() - 1]);
        routine.steps.push(Step { pose: ending, without_legs: ending });
        routine.slots.push(Slot { beat, phrase: phrases, step: routine.steps.len() - 1 });
        calls.push(Call::Finish);
        routine.calls = calls;
        routine.until = (time(downbeats.iter().position(|&b| b == beat).unwrap()) + FADE + 0.5).min(song.seconds);
        Some(routine)
    }

    /// Picks `count` new poses that can be danced round and round, with
    /// `after` before them.
    fn show(&mut self, level: Level, stage: usize, count: usize, after: Option<usize>, rng: &mut Rng) -> Vec<usize> {
        let known: Vec<&str> = self.steps.iter().map(|step| step.pose.name).collect();
        let names = pool(level, stage);
        // Once there are no more new ones, old ones come round again.
        let fresh: Vec<&str> = names.iter().copied().filter(|name| !known.contains(name)).collect();
        let names = if fresh.len() >= count { fresh } else { names };
        let after = after.map(|step| self.steps[step].pose);
        let mut picked: Vec<&'static Pose> = Vec::new();
        for _ in 0..500 {
            let mut left: Vec<&str> = names.clone();
            picked = (0..count).map(|_| named(left.swap_remove(rng.below(left.len())))).collect();
            if all_follow(&picked, level) && after.is_none_or(|after| follows(after, picked[0], level)) {
                break;
            }
        }
        // The same without the legs, where some are needed.
        let plain: Vec<&'static Pose> = ARMS.iter().map(|name| named(name)).filter(|pose| !picked.iter().any(|p| p.name == pose.name)).collect();
        let mut instead = picked.clone();
        for i in 0..count {
            if picked[i].legs.is_none() {
                continue;
            }
            let fits = |pose: &&&'static Pose| {
                let mut tried = instead.clone();
                tried[i] = pose;
                let used = instead.iter().any(|p| p.name == pose.name);
                !used && follows(tried[(i + count - 1) % count], pose, level) && follows(pose, tried[(i + 1) % count], level)
            };
            instead[i] = plain.iter().find(fits).copied().unwrap_or(plain[i]);
        }
        let start = self.steps.len();
        self.steps.extend(picked.into_iter().zip(instead).map(|(pose, without_legs)| Step { pose, without_legs }));
        (start..start + count).collect()
    }

    /// A phrase of poses from the last two that brought new ones, two
    /// neighbours from each, to dance after `after`.
    fn together(&self, learnt: &[Vec<usize>; 2], after: Option<usize>, level: Level) -> Vec<usize> {
        let pose = |step: usize| self.steps[step].pose;
        let pairs = |from: &Vec<usize>| -> Vec<[usize; 2]> { (0..from.len()).map(|i| [from[i], from[(i + 1) % from.len()]]).collect() };
        let mut orders: Vec<[usize; PHRASE]> = Vec::new();
        for a in pairs(&learnt[0]) {
            for b in pairs(&learnt[1]) {
                orders.extend([[a[0], a[1], b[0], b[1]], [b[0], b[1], a[0], a[1]]]);
            }
        }
        let goes = |steps: &&[usize; PHRASE]| all_follow(&steps.map(pose), level) && after.is_none_or(|after| follows(pose(after), pose(steps[0]), level));
        orders.iter().find(goes).unwrap_or(&orders[0]).to_vec()
    }
}

/// A number from the song and the level, the same every time.
fn seed(id: &str, level: Level) -> u64 {
    id.bytes().chain([level as u8]).fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ byte as u64).wrapping_mul(0x0100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning;

    pub fn song(bpm: f64, per_bar: usize, seconds: f64) -> Song {
        let count = (seconds * bpm / 60.0) as usize;
        Song { id: format!("test-{bpm}-{per_bar}"), title: "Test".into(), seconds, beats: BeatMap::steady(0.4, bpm, count, per_bar) }
    }

    fn time(song: &Song, slot: &Slot) -> f64 {
        song.beats.beats[slot.beat]
    }

    #[test]
    fn poses_fall_on_downbeats_with_time_between_them_at_any_tempo() {
        for level in Level::ALL {
            let t = tuning(level);
            for (bpm, per_bar) in [(56.0, 4), (80.0, 4), (112.0, 4), (128.0, 4), (174.0, 4), (200.0, 4), (90.0, 3), (180.0, 3)] {
                let song = song(bpm, per_bar, 240.0);
                let routine = Routine::new(&song, level, &t).unwrap();
                let times: Vec<f64> = routine.slots.iter().map(|slot| time(&song, slot)).collect();
                assert!(routine.slots.iter().all(|slot| song.beats.is_downbeat(slot.beat as i64)));
                for pair in times.windows(2) {
                    let gap = pair[1] - pair[0];
                    assert!(gap >= t.gap * 0.96 && gap < (t.gap * 2.1).max(song.beats.bar_seconds() * 1.01), "{level:?} at {bpm}: {gap}");
                }
                assert!(times[0] - routine.from >= LEAD_IN - 0.1 && times[0] - routine.from < 20.0, "{level:?} at {bpm}: first at {}", times[0] - routine.from);
                let whole = routine.until - routine.from;
                assert!(whole <= t.seconds as f64 + 5.0 && whole > t.seconds as f64 * 0.6, "{level:?} at {bpm}: {whole} s");
                assert!(routine.until - times[times.len() - 1] > t.over() + 0.4, "time to judge the last pose");
            }
        }
    }

    #[test]
    fn no_pose_can_be_had_by_staying_in_the_one_before() {
        for level in Level::ALL {
            for bpm in [70.0, 95.0, 112.0, 123.0, 128.0, 140.0, 175.0] {
                let song = song(bpm, 4, 300.0);
                let routine = Routine::new(&song, level, &tuning(level)).unwrap();
                for pair in routine.slots.windows(2) {
                    let [a, b] = [routine.steps[pair[0].step], routine.steps[pair[1].step]];
                    assert!(follows(a.pose, b.pose, level), "{level:?} at {bpm}: {} then {}", a.pose.name, b.pose.name);
                }
            }
        }
    }

    #[test]
    fn a_dance_shows_new_poses_repeats_them_and_puts_them_together() {
        let song = song(120.0, 4, 200.0);
        let kids = Routine::new(&song, Level::Kids, &tuning(Level::Kids)).unwrap();
        let phrase = |routine: &Routine, i: usize| -> Vec<usize> { routine.slots.iter().filter(|slot| slot.phrase == i).map(|slot| slot.step).collect() };
        assert_eq!(kids.calls[..4], [Call::New, Call::Again, Call::New, Call::Together]);
        assert_eq!(kids.calls.last(), Some(&Call::Finish));
        assert_eq!(phrase(&kids, 0), [0, 1, 0, 1]);
        assert_eq!(phrase(&kids, 1), phrase(&kids, 0));
        assert_eq!(phrase(&kids, 2), [2, 3, 2, 3]);
        let mut together = phrase(&kids, 3);
        together.sort();
        assert_eq!(together, [0, 1, 2, 3]);
        let normal = Routine::new(&song, Level::Normal, &tuning(Level::Normal)).unwrap();
        assert_eq!(phrase(&normal, 0), [0, 1, 2, 3]);
        assert!(normal.slots.len() > kids.slots.len());
        assert_eq!((2..10).map(|n| *calls(n).last().unwrap()).filter(|call| *call == Call::New).count(), 0, "it never ends on something new");
    }

    #[test]
    fn the_poses_suit_the_level_and_start_with_the_arms() {
        for level in Level::ALL {
            for bpm in 60..180 {
                let song = song(bpm as f64, 4, 300.0);
                let routine = Routine::new(&song, level, &tuning(level)).unwrap();
                assert!(routine.slots[..PHRASE].iter().all(|slot| routine.steps[slot.step].pose.legs.is_none()));
                assert!(routine.steps.iter().all(|step| step.without_legs.legs.is_none()));
                for step in &routine.steps {
                    let name = step.pose.name;
                    if level != Level::Advanced {
                        assert!(!CLOSE_TO_REST.contains(&name) && !BALANCES.contains(&name), "{name} on {level:?}");
                    }
                    assert!(level != Level::Kids || ![&STEPS[..], &MORE_ARMS, &MORE_LETTERS].concat().contains(&name), "{name} on Kids");
                }
            }
        }
    }

    #[test]
    fn the_whole_alphabet_can_be_danced_and_no_pose_is_listed_twice() {
        let names = pool(Level::Advanced, 2);
        for letter in 'A'..='Z' {
            assert!(names.contains(&format!("LETTER {letter}").as_str()), "{letter}");
        }
        assert!(names.iter().enumerate().all(|(i, name)| !names[..i].contains(name)), "{names:?}");
    }

    #[test]
    fn the_same_song_gets_the_same_dance_and_another_level_another() {
        let song = song(120.0, 4, 200.0);
        let names = |level| -> Vec<&str> { Routine::new(&song, level, &tuning(Level::Normal)).unwrap().steps.iter().map(|s| s.pose.name).collect() };
        assert_eq!(names(Level::Normal), names(Level::Normal));
        assert_ne!(names(Level::Normal), names(Level::Advanced));
    }

    #[test]
    fn the_dance_begins_when_a_quiet_opening_is_over() {
        let mut song = song(120.0, 4, 200.0);
        // Twelve quiet bars, 24 seconds of them.
        song.beats.loud[..48].fill(0.2);
        let routine = Routine::new(&song, Level::Kids, &tuning(Level::Kids)).unwrap();
        assert_eq!(routine.slots[0].beat, 48);
        let lead = song.beats.beats[48] - routine.from;
        assert!((6.0..9.0).contains(&lead), "the music starts {lead} s before");
    }

    #[test]
    fn a_short_song_gets_a_short_dance_and_too_short_a_one_none() {
        let t = tuning(Level::Kids);
        let routine = Routine::new(&song(120.0, 4, 32.0), Level::Kids, &t).unwrap();
        assert!(routine.slots.len() > PHRASE && routine.until <= 32.0);
        assert!(Routine::new(&song(120.0, 4, 6.0), Level::Kids, &t).is_none());
    }
}
