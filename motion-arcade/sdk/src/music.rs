//! Music: songs the host plays for a game, and where their beats fall.
//!
//! The host keeps the songs, fetches new ones, finds their beats and plays
//! them. A game says what it wants with `Out::ask` and reads how things
//! stand in `Input::music`. The position given there is worked out from the
//! samples the sound card has taken, so a game that goes by it stays in time
//! with what is heard, however long the song.
//!
//! ```ignore
//! // Choose the tune that is always there, and play it once it is loaded.
//! out.ask(Ask::Choose(BUILT_IN.into()));
//! if let Some(song) = &input.music.song {
//!     out.ask(Ask::Play { from: 0.0, until: song.seconds, fade: 2.0 });
//! }
//! // A sound that starts exactly on beat 8, asked for a little ahead.
//! out.cue(song.beats.time_of(8.0), Sfx::new(Wave::Sine, 880.0, 880.0, 0.05, 0.3));
//! ```
//!
//! While a round is paused the host holds the music where it is, and it
//! stops the music, and any fetch, when the game is left.

use std::sync::Arc;

/// The id of the tune the app makes itself. It is always in the list, needs
/// nothing installed, and its beats are known and not found.
pub const BUILT_IN: &str = "built-in";

/// Where the beats of a song fall.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BeatMap {
    /// When each beat falls, in seconds into the song, in order.
    pub beats: Vec<f64>,
    /// Beats in a bar: 4, or 3 for a waltz.
    pub per_bar: usize,
    /// Which beat starts the first whole bar: 0 up to, not including,
    /// `per_bar`. Every `per_bar`th beat after it is a downbeat too.
    pub first: usize,
    /// How full the music is around each beat, from 0 (silence) to 1 (as
    /// loud as this song gets). As long as `beats`.
    pub loud: Vec<f32>,
    /// How sure the host is of the beats, 0 to 1. Under `UNSURE` it is worth
    /// asking a person to tap along. 1 for beats a person has set.
    pub sure: f32,
}

/// Beats found with less than this in `BeatMap::sure` may well be wrong.
pub const UNSURE: f32 = 0.5;

impl BeatMap {
    /// A steady beat: `count` beats from `start`, `per_bar` to a bar.
    pub fn steady(start: f64, bpm: f64, count: usize, per_bar: usize) -> Self {
        Self { beats: (0..count).map(|i| start + i as f64 * 60.0 / bpm).collect(), per_bar, first: 0, loud: vec![1.0; count], sure: 1.0 }
    }

    /// There are enough beats to work with.
    pub fn is_usable(&self) -> bool {
        self.beats.len() >= 2 && self.per_bar > 0
    }

    /// The typical time from one beat to the next, in seconds.
    pub fn beat_seconds(&self) -> f64 {
        let mut gaps: Vec<f64> = self.beats.windows(2).map(|pair| pair[1] - pair[0]).collect();
        if gaps.is_empty() {
            return 0.5;
        }
        gaps.sort_by(f64::total_cmp);
        gaps[gaps.len() / 2].max(0.05)
    }

    /// The typical tempo, in beats a minute.
    pub fn bpm(&self) -> f64 {
        60.0 / self.beat_seconds()
    }

    /// The typical length of a bar, in seconds.
    pub fn bar_seconds(&self) -> f64 {
        self.beat_seconds() * self.per_bar.max(1) as f64
    }

    /// Where a time falls, counted in beats from the first one: 2.5 is half
    /// way from the third beat to the fourth. Before the first beat and
    /// after the last, the nearest spacing carries on.
    pub fn beat_at(&self, seconds: f64) -> f64 {
        if self.beats.len() < 2 {
            return 0.0;
        }
        let i = self.beats.partition_point(|&beat| beat <= seconds).saturating_sub(1).min(self.beats.len() - 2);
        i as f64 + (seconds - self.beats[i]) / (self.beats[i + 1] - self.beats[i]).max(1e-6)
    }

    /// The time of a position in beats: the reverse of `beat_at`.
    pub fn time_of(&self, beat: f64) -> f64 {
        if self.beats.len() < 2 {
            return 0.0;
        }
        let i = (beat.floor().max(0.0) as usize).min(self.beats.len() - 2);
        self.beats[i] + (beat - i as f64) * (self.beats[i + 1] - self.beats[i])
    }

    /// Whether the beat with this index starts a bar.
    pub fn is_downbeat(&self, beat: i64) -> bool {
        (beat - self.first as i64).rem_euclid(self.per_bar.max(1) as i64) == 0
    }

    /// The indexes of the beats that start a bar, in order.
    pub fn downbeats(&self) -> impl Iterator<Item = usize> + '_ {
        (self.first..self.beats.len()).step_by(self.per_bar.max(1))
    }

    /// How full the music is around this beat, 0 to 1.
    pub fn loud_at(&self, beat: usize) -> f32 {
        self.loud.get(beat).copied().unwrap_or(1.0)
    }

    /// The same song counted twice as fast, with a new beat half way between
    /// each two.
    pub fn doubled(&self) -> Self {
        let mut to = Self { beats: Vec::new(), loud: Vec::new(), first: (self.first * 2) % self.per_bar.max(1), per_bar: self.per_bar, sure: 1.0 };
        for (i, &beat) in self.beats.iter().enumerate() {
            to.beats.push(beat);
            to.loud.push(self.loud_at(i));
            if let Some(next) = self.beats.get(i + 1) {
                to.beats.push((beat + next) / 2.0);
                to.loud.push((self.loud_at(i) + self.loud_at(i + 1)) / 2.0);
            }
        }
        to
    }

    /// The same song counted half as fast: every other beat goes, and the
    /// beats that start a bar stay.
    pub fn halved(&self) -> Self {
        let odd = self.first % 2;
        let keep = |i: &usize| i % 2 == odd;
        let kept: Vec<usize> = (0..self.beats.len()).filter(keep).collect();
        Self {
            beats: kept.iter().map(|&i| self.beats[i]).collect(),
            loud: kept.iter().map(|&i| self.loud_at(i)).collect(),
            per_bar: self.per_bar,
            first: (self.first / 2) % self.per_bar.max(1),
            sure: 1.0,
        }
    }

    /// With every bar starting one beat later.
    pub fn with_the_one_moved(&self) -> Self {
        Self { first: (self.first + 1) % self.per_bar.max(1), sure: 1.0, ..self.clone() }
    }

    /// With this many beats in a bar.
    pub fn with_bars_of(&self, per_bar: usize) -> Self {
        Self { per_bar: per_bar.max(1), first: self.first % per_bar.max(1), sure: 1.0, ..self.clone() }
    }

    /// With every beat this many seconds later, or earlier if it is negative.
    pub fn nudged(&self, seconds: f64) -> Self {
        Self { beats: self.beats.iter().map(|beat| beat + seconds).collect(), sure: 1.0, ..self.clone() }
    }
}

/// A song the host has, as a line in a list to choose from.
#[derive(Clone, Debug, PartialEq)]
pub struct SongLine {
    pub id: String,
    /// It can hold any character. `plain` makes it one that can be drawn.
    pub title: String,
    pub seconds: f64,
    pub bpm: f64,
}

/// The song that is loaded and ready to play.
#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    pub id: String,
    pub title: String,
    pub seconds: f64,
    pub beats: BeatMap,
}

/// What the host is busy with for the game, one thing at a time.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Job {
    #[default]
    None,
    /// Fetching a song: how much of it is here, 0 to 1, once that is known.
    Fetching(Option<f32>),
    /// Turning what was fetched into plain sound.
    Decoding,
    /// Listening to it to find the beat.
    Listening,
    /// Reading a song that was fetched before.
    Loading,
    /// The last one failed. Says what happened and what to do about it. It
    /// stays until the game asks for something else.
    Failed(String),
}

impl Job {
    pub fn is_busy(&self) -> bool {
        !matches!(self, Job::None | Job::Failed(_))
    }
}

/// How the music stands, this frame.
#[derive(Clone, Debug, Default)]
pub struct Music {
    /// The songs there are, the built-in one first and then the newest.
    /// Empty only when there is no host to play music.
    pub songs: Arc<Vec<SongLine>>,
    pub job: Job,
    /// The song that is loaded, if one is.
    pub song: Option<Arc<Song>>,
    /// True from an `Ask::Play` until the song reaches the end asked for or
    /// is stopped, and also while a paused round holds it.
    pub playing: bool,
    /// The place in the song that is being heard now, in seconds. The time
    /// the sound takes to come out of the speakers is already allowed for.
    /// It holds its last value once the song has stopped.
    pub at: f64,
}

/// What a game asks of the host's music.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Fetch the sound of the video at this link, find its beat, and load it.
    /// A song that was fetched before is loaded at once.
    Fetch(String),
    /// Give up the job in progress, or clear a failure.
    Cancel,
    /// Load a song from the list, by its id.
    Choose(String),
    /// Play the loaded song from one time to another, in seconds, getting
    /// quieter over the last `fade` of them.
    Play { from: f64, until: f64, fade: f64 },
    Stop,
    /// Use these beats for the loaded song from now on, and save them.
    Correct(BeatMap),
    /// Someone tapped along with the loaded song, at these times in seconds,
    /// the first on the first beat of a bar. Fit its beats to that.
    Tapped(Vec<f64>),
    /// Find the loaded song's beats afresh, forgetting any corrections.
    Listen,
}

/// A title as the built-in font can draw it, in at most `most` characters:
/// capitals, with accents taken off, and without what the font lacks. A
/// longer one is cut short and ends in two dots.
pub fn plain(title: &str, most: usize) -> String {
    let mut text = String::new();
    for ch in title.chars() {
        let drawn: &str = match ch {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '.' | ',' | ':' | '-' | '+' | '=' | '/' | '%' | '!' | '[' | ']' | '(' | ')' => {
                text.push(ch.to_ascii_uppercase());
                continue;
            }
            '&' => " AND ",
            '{' => "(",
            '}' => ")",
            ';' => ",",
            '\u{2010}'..='\u{2015}' | '~' | '|' | '\u{2022}' | '\u{b7}' => "-",
            '_' | '\u{2026}' => " ",
            // An apostrophe is left out, so that a word stays one word.
            '\'' | '\u{2018}' | '\u{2019}' | '`' | '"' | '\u{201c}' | '\u{201d}' => "",
            'À'..='Å' | 'à'..='å' | 'Ā'..='ą' => "A",
            'Æ' | 'æ' => "AE",
            'Ç' | 'ç' | 'Ć'..='č' => "C",
            'Ð' | 'ð' | 'Ď'..='đ' => "D",
            'È'..='Ë' | 'è'..='ë' | 'Ē'..='ě' => "E",
            'Ĝ'..='ģ' => "G",
            'Ĥ'..='ħ' => "H",
            'Ì'..='Ï' | 'ì'..='ï' | 'Ĩ'..='ı' => "I",
            'Ĵ'..='ĵ' => "J",
            'Ķ'..='ĸ' => "K",
            'Ĺ'..='ł' => "L",
            'Ñ' | 'ñ' | 'Ń'..='ŋ' => "N",
            'Ò'..='Ö' | 'Ø' | 'ò'..='ö' | 'ø' | 'Ō'..='ő' => "O",
            'Œ' | 'œ' => "OE",
            'Ŕ'..='ř' => "R",
            'ß' => "SS",
            'Ś'..='š' => "S",
            'Ţ'..='ŧ' => "T",
            'Ù'..='Ü' | 'ù'..='ü' | 'Ũ'..='ų' => "U",
            'Ŵ'..='ŵ' => "W",
            'Ý' | 'ý' | 'ÿ' | 'Ŷ'..='Ÿ' => "Y",
            'Ź'..='ž' => "Z",
            _ => " ",
        };
        text.push_str(drawn);
    }
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if !text.chars().any(|ch| ch.is_ascii_alphanumeric()) {
        return "A SONG WITH NO TITLE TO SHOW".chars().take(most).collect();
    }
    if text.len() <= most {
        return text;
    }
    format!("{}..", text[..most.saturating_sub(2)].trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_are_made_fit_to_draw() {
        assert_eq!(plain("Don\u{2019}t \u{201c}Stop\u{201d} | caf\u{e9} & cr\u{e8}me_(Live)", 60), "DONT STOP - CAFE AND CREME (LIVE)");
        assert_eq!(plain("a very long title that goes on and on", 16), "A VERY LONG TI..");
        assert_eq!(plain("a very long, title", 15).len(), 14, "no space is left before the dots");
        // Emoji and scripts the font has no letters for.
        assert_eq!(plain("\u{1f3b5} \u{6b4c} 2 \u{6b4c}", 40), "2");
        assert_eq!(plain("\u{6b4c}\u{1f3b5}", 40), "A SONG WITH NO TITLE TO SHOW");
        assert_eq!(plain("", 6), "A SONG");
    }

    #[test]
    fn beats_and_times_convert_both_ways() {
        let map = BeatMap { beats: vec![1.0, 1.5, 2.0, 2.6], per_bar: 4, first: 0, loud: vec![1.0; 4], sure: 1.0 };
        assert!((map.beat_at(1.75) - 1.5).abs() < 1e-9);
        assert!((map.beat_at(2.3) - 2.5).abs() < 1e-9);
        // Outside the beats the nearest spacing carries on.
        assert!((map.beat_at(0.5) + 1.0).abs() < 1e-9);
        assert!((map.beat_at(3.2) - 4.0).abs() < 1e-9);
        for beat in [-1.0, 0.0, 0.25, 1.5, 2.5, 4.0] {
            assert!((map.beat_at(map.time_of(beat)) - beat).abs() < 1e-9);
        }
        assert!((map.bpm() - 120.0).abs() < 1e-6);
        assert!(!BeatMap::default().is_usable() && map.is_usable());
    }

    #[test]
    fn downbeats_are_every_bar_from_the_first() {
        let map = BeatMap { first: 2, ..BeatMap::steady(0.0, 120.0, 12, 4) };
        assert_eq!(map.downbeats().collect::<Vec<_>>(), [2, 6, 10]);
        assert!(map.is_downbeat(6) && map.is_downbeat(-2) && !map.is_downbeat(0));
        assert_eq!(map.with_the_one_moved().first, 3);
        assert_eq!(map.with_the_one_moved().with_the_one_moved().first, 0);
        assert_eq!(BeatMap { first: 3, ..map.clone() }.with_bars_of(3).first, 0);
    }

    #[test]
    fn half_and_double_time_keep_the_downbeats_and_undo_each_other() {
        let map = BeatMap { first: 1, ..BeatMap::steady(0.3, 100.0, 17, 4) };
        let bars = |map: &BeatMap| map.downbeats().map(|i| map.beats[i]).collect::<Vec<_>>();
        let double = map.doubled();
        assert!((double.bpm() - 200.0).abs() < 1e-6);
        assert!(bars(&map).iter().all(|t| bars(&double).iter().any(|d| (t - d).abs() < 1e-9)), "every old downbeat is still one");
        let half = map.halved();
        assert!((half.bpm() - 50.0).abs() < 1e-6);
        assert!(bars(&half).iter().all(|t| bars(&map).iter().any(|d| (t - d).abs() < 1e-9)), "every new downbeat was one before");
        assert_eq!(double.halved().beats, map.beats);
        assert_eq!(double.beats.len(), double.loud.len());
        assert_eq!(half.beats.len(), half.loud.len());
    }

    #[test]
    fn a_nudge_moves_every_beat_and_nothing_else() {
        let map = BeatMap { sure: 0.2, ..BeatMap::steady(0.0, 120.0, 8, 4) };
        let later = map.nudged(0.02);
        assert!(later.beats.iter().zip(&map.beats).all(|(a, b)| (a - b - 0.02).abs() < 1e-9));
        assert_eq!((later.per_bar, later.first, later.sure), (4, 0, 1.0));
    }
}
