//! Songs on disk: one folder for each, named after its video's id, with its
//! sound as `sound.wav` and what is known about it in `song.txt`. They are
//! kept so that a song is fetched once. Deleting a folder forgets its song.

use std::path::{Path, PathBuf};

use arcade_sdk::music::{BeatMap, Song, SongLine};

use super::player::Samples;

pub const SOUND: &str = "sound.wav";
const FACTS: &str = "song.txt";
/// The start of the name of a folder for a song still being fetched.
const UNFINISHED: &str = ".fetching-";

/// The folder songs are kept in, or `None` if there is no home folder.
pub fn standard_folder() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support/MotionArcade/songs"))
}

/// An id that can be the name of a folder and nothing else.
fn is_plain(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// What `song.txt` holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Facts {
    pub title: String,
    pub seconds: f64,
    pub gain: f32,
    pub beats: BeatMap,
}

impl Facts {
    fn to_text(&self) -> String {
        let title: String = self.title.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        let beats: Vec<String> = self.beats.beats.iter().map(|b| format!("{b:.4}")).collect();
        let loud: Vec<String> = self.beats.loud.iter().map(|l| format!("{l:.3}")).collect();
        format!(
            "title = {title}\nseconds = {:.3}\ngain = {:.4}\nsure = {:.3}\nper_bar = {}\nfirst = {}\nbeats = {}\nloud = {}\n",
            self.seconds,
            self.gain,
            self.beats.sure,
            self.beats.per_bar,
            self.beats.first,
            beats.join(" "),
            loud.join(" ")
        )
    }

    fn from_text(text: &str) -> Option<Facts> {
        let line = |name: &str| text.lines().find_map(|line| line.split_once(" = ").filter(|(n, _)| *n == name).map(|(_, value)| value));
        let numbers = |name: &str| -> Option<Vec<f64>> { line(name)?.split_whitespace().map(|n| n.parse().ok().filter(|n: &f64| n.is_finite())).collect() };
        let number = |name: &str| numbers(name)?.first().copied();
        let beats = BeatMap {
            beats: numbers("beats")?,
            per_bar: number("per_bar")? as usize,
            first: number("first")? as usize,
            loud: numbers("loud")?.iter().map(|&l| l as f32).collect(),
            sure: number("sure")? as f32,
        };
        let good = beats.is_usable() && beats.first < beats.per_bar && beats.beats.windows(2).all(|pair| pair[0] < pair[1]);
        good.then_some(Facts { title: line("title")?.to_string(), seconds: number("seconds")?, gain: number("gain")? as f32, beats })
    }
}

/// The folder with all the songs.
#[derive(Clone)]
pub struct Shelf {
    folder: PathBuf,
}

impl Shelf {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// Every song there is, the one fetched last first.
    pub fn list(&self) -> Vec<SongLine> {
        let Ok(entries) = std::fs::read_dir(&self.folder) else { return Vec::new() };
        let mut found: Vec<(std::time::SystemTime, SongLine)> = entries
            .flatten()
            .filter_map(|entry| {
                let id = entry.file_name().into_string().ok().filter(|id| is_plain(id))?;
                let fetched = entry.path().join(SOUND).metadata().and_then(|sound| sound.modified()).ok()?;
                let facts = self.facts(&id)?;
                Some((fetched, SongLine { id, title: facts.title, seconds: facts.seconds, bpm: facts.beats.bpm() }))
            })
            .collect();
        found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.id.cmp(&b.1.id)));
        found.into_iter().map(|(_, line)| line).collect()
    }

    pub fn has(&self, id: &str) -> bool {
        is_plain(id) && self.folder.join(id).join(SOUND).is_file() && self.facts(id).is_some()
    }

    fn facts(&self, id: &str) -> Option<Facts> {
        Facts::from_text(&std::fs::read_to_string(self.folder.join(id).join(FACTS)).ok()?)
    }

    /// Reads a song.
    pub fn load(&self, id: &str) -> Result<(Song, Samples), String> {
        let lost = || "That song cannot be read any more. Paste its link to fetch it again.".to_string();
        let facts = is_plain(id).then(|| self.facts(id)).flatten().ok_or_else(lost)?;
        let (rate, frames) = read_wav(&self.folder.join(id).join(SOUND)).map_err(|_| lost())?;
        let samples = Samples { rate, frames, gain: facts.gain };
        Ok((Song { id: id.to_string(), title: facts.title, seconds: facts.seconds, beats: facts.beats }, samples))
    }

    /// Keeps new beats for a song that is already here.
    pub fn save_beats(&self, id: &str, beats: &BeatMap) {
        if let Some(facts) = is_plain(id).then(|| self.facts(id)).flatten() {
            let _ = write_facts(&self.folder.join(id), &Facts { beats: beats.clone(), ..facts });
        }
    }

    /// A folder to put a song together in. `finish` moves it into place.
    pub fn begin(&self) -> std::io::Result<PathBuf> {
        static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let count = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let folder = self.folder.join(format!("{UNFINISHED}{}-{count}", std::process::id()));
        std::fs::create_dir_all(&folder)?;
        Ok(folder)
    }

    /// Makes the song put together in `folder` one of the songs here.
    pub fn finish(&self, folder: &Path, id: &str, facts: &Facts) -> std::io::Result<()> {
        write_facts(folder, facts)?;
        let to = self.folder.join(id);
        let _ = std::fs::remove_dir_all(&to);
        std::fs::rename(folder, to)
    }

    /// Removes what is left of songs that were being fetched when an app
    /// ended without clearing up. One still running keeps its own.
    pub fn sweep(&self) {
        for entry in std::fs::read_dir(&self.folder).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(process) = name.strip_prefix(UNFINISHED).and_then(|rest| rest.split('-').next()?.parse::<i32>().ok()) else { continue };
            // SAFETY: signal 0 only asks whether the process is there.
            let running = unsafe { libc::kill(process, 0) == 0 };
            if !running {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }
}

/// Written beside the old one and then swapped for it, so that there is
/// never half a file.
fn write_facts(folder: &Path, facts: &Facts) -> std::io::Result<()> {
    let fresh = folder.join("song.new");
    std::fs::write(&fresh, facts.to_text())?;
    std::fs::rename(fresh, folder.join(FACTS))
}

/// Reads a WAV file of 16-bit samples in two channels: its rate and samples.
pub fn read_wav(path: &Path) -> Result<(f32, Vec<[i16; 2]>), String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let word = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let half = |at: usize| bytes.get(at..at + 2).map(|b| u16::from_le_bytes(b.try_into().unwrap()));
    if bytes.get(..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return Err("not a WAV file".into());
    }
    let (mut at, mut rate) = (12, None);
    while let (Some(name), Some(size)) = (bytes.get(at..at + 4), word(at + 4)) {
        let body = at + 8;
        if name == b"fmt " {
            // The kind, 1 for plain samples or 0xFFFE for "see below".
            let good = matches!(half(body), Some(1 | 0xFFFE)) && half(body + 2) == Some(2) && half(body + 14) == Some(16);
            rate = word(body + 4).filter(|&rate| good && (8000..=192_000).contains(&rate));
        } else if name == b"data" {
            let rate = rate.ok_or("not 16-bit samples in two channels")?;
            // A file written to a pipe does not know its size and says the most.
            let data = &bytes[body..bytes.len().min(body.saturating_add(size as usize))];
            return Ok((rate as f32, data.chunks_exact(4).map(|b| [i16::from_le_bytes([b[0], b[1]]), i16::from_le_bytes([b[2], b[3]])]).collect()));
        }
        at = body + size as usize + size as usize % 2;
    }
    Err("no sound in it".into())
}

/// How much to turn a song up or down so that all play about as loud, and
/// none so loud that it clips.
pub fn gain_for(frames: &[[i16; 2]]) -> f32 {
    let (mut most, mut sum) = (0.0f32, 0.0f64);
    for frame in frames {
        for &sample in frame {
            let s = sample as f32 / 32768.0;
            most = most.max(s.abs());
            sum += (s * s) as f64;
        }
    }
    let usual = (sum / (frames.len().max(1) * 2) as f64).sqrt() as f32;
    (0.15 / usual.max(1e-4)).min(0.9 / most.max(1e-4)).clamp(0.05, 6.0)
}

#[cfg(test)]
mod tests {
    use super::super::fetch::tests::scratch;
    use super::*;

    fn facts(title: &str) -> Facts {
        Facts { title: title.into(), seconds: 61.5, gain: 0.75, beats: BeatMap { first: 2, sure: 0.5, ..BeatMap::steady(0.5, 120.0, 40, 4) } }
    }

    fn put(shelf: &Shelf, id: &str, title: &str) {
        let folder = shelf.begin().unwrap();
        let sound: Vec<f32> = (0..9600).map(|i| (i as f32 * 0.01).sin() * 0.5).collect();
        crate::audio::write_wav(&folder.join(SOUND), 48000, &sound).unwrap();
        shelf.finish(&folder, id, &facts(title)).unwrap();
    }

    #[test]
    fn a_song_comes_back_as_it_was_kept_whatever_is_in_its_title() {
        let shelf = Shelf::new(scratch("shelf"));
        assert!(shelf.list().is_empty() && !shelf.has("one"));
        put(&shelf, "one", "beats = 1 = \"Ça\"\nper_bar = 9");
        let (song, samples) = shelf.load("one").unwrap();
        assert_eq!(song.title, "beats = 1 = \"Ça\" per_bar = 9");
        assert_eq!(song.beats, facts("").beats);
        assert_eq!((samples.rate, samples.frames.len(), samples.gain), (48000.0, 4800, 0.75));
        assert_eq!(samples.frames[100][0], ((200.0f32 * 0.01).sin() * 0.5 * 32767.0) as i16);

        shelf.save_beats("one", &song.beats.nudged(0.02));
        assert_eq!(shelf.load("one").unwrap().0.beats.beats[0], 0.52);
        assert_eq!(shelf.list().len(), 1);
        for id in ["", "..", "a/b", ".fetching-1-1"] {
            assert!(!shelf.has(id) && shelf.load(id).is_err(), "{id}");
        }
        let _ = std::fs::remove_dir_all(&shelf.folder);
    }

    #[test]
    fn the_newest_song_is_first_and_damaged_ones_are_left_out() {
        let shelf = Shelf::new(scratch("order"));
        for id in ["old", "new", "damaged", "empty"] {
            put(&shelf, id, id);
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        std::fs::write(shelf.folder.join("damaged").join(FACTS), "title = x\nbeats = 1 2 oops\n").unwrap();
        std::fs::remove_file(shelf.folder.join("empty").join(SOUND)).unwrap();
        let ids: Vec<String> = shelf.list().into_iter().map(|line| line.id).collect();
        assert_eq!(ids, ["new", "old"]);
        let _ = std::fs::remove_dir_all(&shelf.folder);
    }

    #[test]
    fn what_an_app_that_has_ended_left_behind_is_swept_up() {
        let shelf = Shelf::new(scratch("sweep"));
        let own = shelf.begin().unwrap();
        // No process has a number this high.
        let left = shelf.folder.join(format!("{UNFINISHED}99999999-0"));
        std::fs::create_dir_all(&left).unwrap();
        put(&shelf, "kept", "kept");
        shelf.sweep();
        assert!(own.exists() && !left.exists() && shelf.has("kept"));
        let _ = std::fs::remove_dir_all(&shelf.folder);
    }

    #[test]
    fn files_that_are_not_such_sound_are_refused() {
        let folder = scratch("wav");
        let path = folder.join("x.wav");
        for bytes in [&b""[..], b"RIFF", b"RIFF\0\0\0\0WAVEdata\x04\0\0\0abcd", b"RIFF\0\0\0\0WAVEfmt \xff\xff\xff\xff"] {
            std::fs::write(&path, bytes).unwrap();
            assert!(read_wav(&path).is_err());
        }
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn quiet_songs_are_turned_up_and_loud_ones_down() {
        let tone = |size: f32| -> Vec<[i16; 2]> { (0..48000).map(|i| [((i as f32 * 0.05).sin() * size * 32767.0) as i16; 2]).collect() };
        assert!(gain_for(&tone(0.02)) > 5.0 && gain_for(&tone(1.0)) < 0.25);
        // A quiet song with one loud crack is not turned up into clipping.
        let mut cracked = tone(0.02);
        cracked[10] = [32767, 0];
        assert!(gain_for(&cracked) <= 0.91);
        assert!(gain_for(&[]).is_finite());
    }
}
