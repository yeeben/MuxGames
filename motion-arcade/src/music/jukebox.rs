//! What a game asks of the host's music, done: songs fetched, listened to,
//! kept, loaded and played. Everything that takes time runs on a thread of
//! its own, one job at a time, so a frame never waits for it.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use arcade_sdk::Out;
use arcade_sdk::music::{Ask, BUILT_IN, BeatMap, Job, Music, Song, SongLine};

use super::fetch::{self, Leash, Programs, Trouble};
use super::player::{Heard, Order, Samples, SongOrder};
use super::songs::{self, Facts, SOUND, Shelf};
use super::{beats, tune};

/// News from the thread that is working.
enum News {
    Job(Job),
    Ready(Song, Samples),
    Beats(BeatMap),
    Failed(Trouble),
}

struct Work {
    news: Receiver<News>,
    leash: Arc<Leash>,
}

struct Playing {
    take: u64,
    from: f64,
    until: f64,
}

pub struct Jukebox {
    shelf: Option<Shelf>,
    /// Stand-ins for yt-dlp and ffmpeg, in tests. Otherwise they are looked
    /// for each time, so that installing them is all it takes.
    programs: Option<Programs>,
    songs: Arc<Vec<SongLine>>,
    job: Job,
    work: Option<Work>,
    song: Option<Arc<Song>>,
    samples: Option<Arc<Samples>>,
    /// Samples the mixer may still be holding. Freeing them is left to this
    /// thread: the sound card's must not.
    kept: Vec<Arc<Samples>>,
    take: u64,
    playing: Option<Playing>,
    held: bool,
    at: f64,
}

impl Jukebox {
    /// `folder` is where songs are kept, if anywhere.
    pub fn new(folder: Option<PathBuf>) -> Self {
        let shelf = folder.map(Shelf::new);
        if let Some(shelf) = &shelf {
            shelf.sweep();
        }
        let mut jukebox = Self {
            shelf,
            programs: None,
            songs: Arc::default(),
            job: Job::None,
            work: None,
            song: None,
            samples: None,
            kept: Vec::new(),
            take: 0,
            playing: None,
            held: false,
            at: 0.0,
        };
        jukebox.list_songs();
        jukebox
    }

    /// Runs these programs instead of the ones installed.
    pub fn with_programs(mut self, programs: Programs) -> Self {
        self.programs = Some(programs);
        self
    }

    fn list_songs(&mut self) {
        let built_in = SongLine { id: BUILT_IN.into(), title: tune::TITLE.into(), seconds: tune::seconds(), bpm: tune::BPM };
        let mut songs = vec![built_in];
        songs.extend(self.shelf.iter().flat_map(Shelf::list));
        self.songs = Arc::new(songs);
    }

    /// Does what a game asked for this frame. `send` passes orders on to the
    /// mixer.
    pub fn heed(&mut self, out: &mut Out, mut send: impl FnMut(Order)) {
        for ask in out.asks.drain(..) {
            match ask {
                Ask::Fetch(link) => self.fetch(&link),
                Ask::Cancel => self.call_off(),
                Ask::Choose(id) => self.choose(&id),
                Ask::Play { from, until, fade } => {
                    if let Some(samples) = &self.samples {
                        self.take += 1;
                        if !self.kept.iter().any(|kept| Arc::ptr_eq(kept, samples)) {
                            self.kept.push(samples.clone());
                        }
                        let until = until.min(samples.seconds());
                        send(Order::Song(SongOrder::Play { take: self.take, samples: samples.clone(), from, until, fade }));
                        (self.playing, self.at) = (Some(Playing { take: self.take, from, until }), from);
                    }
                }
                Ask::Stop => {
                    self.playing = None;
                    send(Order::Song(SongOrder::Stop));
                }
                Ask::Correct(beats) => {
                    if beats.is_usable() {
                        self.set_beats(beats);
                    }
                }
                Ask::Tapped(taps) => self.listen(Some(taps)),
                Ask::Listen => self.listen(None),
            }
        }
        for (at, sfx) in out.cues.drain(..) {
            if self.playing.is_some() {
                send(Order::Song(SongOrder::Cue(at, sfx)));
            }
        }
    }

    /// How the music stands. `heard` is where the mixer says the song is.
    pub fn music(&mut self, heard: Heard, now: f64) -> Music {
        self.read_news();
        // The mixer lets go of a song a moment after it is told to. Until
        // then more hold it than this list and `samples`.
        let samples = &self.samples;
        self.kept.retain(|kept| Arc::strong_count(kept) > 1 + usize::from(samples.as_ref().is_some_and(|s| Arc::ptr_eq(s, kept))));
        if let Some(playing) = self.playing.as_ref().filter(|playing| playing.take == heard.place.take) {
            // While it is held the place stays as it was last heard. The
            // mixer's own is a little further on.
            if heard.place.moving || heard.place.over {
                self.at = heard.at(now).clamp(playing.from, playing.until.max(playing.from)).max(self.at);
            }
            if heard.place.over {
                self.playing = None;
            }
        }
        Music { songs: self.songs.clone(), job: self.job.clone(), song: self.song.clone(), playing: self.playing.is_some(), at: self.at }
    }

    /// Holds the song where it is, or lets it carry on. Call it every frame:
    /// it does something only when that changes.
    pub fn hold(&mut self, held: bool, mut send: impl FnMut(Order)) {
        if held != self.held {
            self.held = held;
            send(Order::Song(SongOrder::Hold(held)));
        }
    }

    /// The game was left: the music stops, and so does any fetch.
    pub fn leave(&mut self, mut send: impl FnMut(Order)) {
        self.call_off();
        send(Order::Song(SongOrder::Stop));
        self.hold(false, &mut send);
        (self.playing, self.song, self.samples, self.at) = (None, None, None, 0.0);
    }

    /// The app is ending: whatever is still running outside it is stopped.
    pub fn shut_down(&mut self) {
        self.call_off();
    }

    fn call_off(&mut self) {
        if let Some(work) = self.work.take() {
            work.leash.pull();
        }
        self.job = Job::None;
    }

    fn fail(&mut self, why: String) {
        self.job = Job::Failed(why);
    }

    /// Starts a job on a thread of its own, in place of any other.
    fn start(&mut self, job: Job, work: impl FnOnce(&Sender<News>, &Leash) -> Result<News, Trouble> + Send + 'static) {
        self.call_off();
        let (tx, rx) = channel();
        let leash = Arc::new(Leash::default());
        let held = leash.clone();
        std::thread::spawn(move || {
            let news = work(&tx, &held).unwrap_or_else(News::Failed);
            // Nobody listens any more if it was called off.
            let _ = tx.send(news);
        });
        self.job = job;
        self.work = Some(Work { news: rx, leash });
    }

    fn read_news(&mut self) {
        while let Some(news) = self.work.as_ref().and_then(|work| work.news.try_recv().ok()) {
            let done = !matches!(news, News::Job(_));
            match news {
                News::Job(job) => self.job = job,
                News::Ready(song, samples) => {
                    self.job = Job::None;
                    (self.song, self.samples) = (Some(Arc::new(song)), Some(Arc::new(samples)));
                    self.list_songs();
                }
                News::Beats(beats) => {
                    self.job = Job::None;
                    self.set_beats(beats);
                }
                News::Failed(why) => self.job = why.map_or(Job::None, Job::Failed),
            }
            if done {
                self.work = None;
            }
        }
    }

    fn fetch(&mut self, link: &str) {
        self.call_off();
        let Some(id) = fetch::video_id(link) else {
            return self.fail("That is not a link to a YouTube video. Copy the address of the page the video is on, then try again.".into());
        };
        let Some(shelf) = self.shelf.clone() else {
            return self.fail("There is nowhere to keep songs: this Mac gave no home folder.".into());
        };
        if shelf.has(&id) {
            return self.choose(&id);
        }
        let programs = match self.programs.clone().map_or_else(Programs::find, Ok) {
            Ok(programs) => programs,
            Err(why) => return self.fail(why),
        };
        self.start(Job::Fetching(None), move |tx, leash| {
            let folder = shelf.begin().map_err(|e| Some(format!("There is nowhere to put the song: {e}.")))?;
            let made = make_song(&programs, &shelf, &folder, &id, tx, leash);
            // Once it is finished it has been moved, and there is nothing here.
            let _ = std::fs::remove_dir_all(&folder);
            made
        });
    }

    fn choose(&mut self, id: &str) {
        if id == BUILT_IN {
            self.start(Job::Loading, |_, _| {
                let tape = tune::play();
                let frames: Vec<[i16; 2]> = tape.frames.iter().map(|f| f.map(|s| (s.clamp(-1.0, 1.0) * 32767.0) as i16)).collect();
                let samples = Samples { rate: tape.rate, gain: songs::gain_for(&frames), frames };
                let song = Song { id: BUILT_IN.into(), title: tune::TITLE.into(), seconds: samples.seconds(), beats: tune::beats() };
                Ok(News::Ready(song, samples))
            });
        } else if let Some(shelf) = self.shelf.clone() {
            let id = id.to_string();
            self.start(Job::Loading, move |_, _| shelf.load(&id).map(|(song, samples)| News::Ready(song, samples)).map_err(Some));
        }
    }

    /// Finds the beat again, with the taps of someone who tapped along or
    /// without.
    fn listen(&mut self, taps: Option<Vec<f64>>) {
        let (Some(song), Some(samples)) = (self.song.clone(), self.samples.clone()) else { return };
        if taps.is_none() && song.id == BUILT_IN {
            self.call_off();
            return self.set_beats(tune::beats());
        }
        self.start(Job::Listening, move |_, _| {
            let (mono, rate) = beats::thinned(&samples.frames, samples.rate as f64);
            let found = match &taps {
                Some(taps) => beats::find_with_taps(&mono, rate, taps, song.beats.per_bar).ok_or("Those taps were too few or too uneven to go by. Tap along again, at least eight times."),
                None => beats::find(&mono, rate).ok_or("No beat could be heard in that song. Tap along with it to set one."),
            };
            found.map(News::Beats).map_err(|why| Some(why.into()))
        });
    }

    fn set_beats(&mut self, beats: BeatMap) {
        let Some(song) = &self.song else { return };
        if let Some(shelf) = &self.shelf {
            shelf.save_beats(&song.id, &beats);
        }
        let songs = Arc::make_mut(&mut self.songs);
        if let Some(line) = songs.iter_mut().find(|line| line.id == song.id) {
            line.bpm = beats.bpm();
        }
        self.song = Some(Arc::new(Song { beats, ..(**song).clone() }));
    }
}

impl Drop for Jukebox {
    fn drop(&mut self) {
        self.shut_down();
    }
}

/// Fetches a song, finds its beat and puts it on the shelf.
fn make_song(programs: &Programs, shelf: &Shelf, folder: &std::path::Path, id: &str, tx: &Sender<News>, leash: &Leash) -> Result<News, Trouble> {
    let tell = |job| drop(tx.send(News::Job(job)));
    let (fetched, title) = fetch::fetch(programs, id, folder, leash, |share| tell(Job::Fetching(share)))?;
    tell(Job::Decoding);
    let sound = folder.join(SOUND);
    fetch::decode(programs, &fetched, &sound, leash)?;
    let _ = std::fs::remove_file(&fetched);
    let (rate, frames) = songs::read_wav(&sound).map_err(|_| Some("The sound of that video could not be read. Choose another one.".to_string()))?;
    let samples = Samples { rate, gain: songs::gain_for(&frames), frames };
    if samples.seconds() < SHORTEST_SECONDS {
        return Err(Some(format!("That video is only {:.0} seconds long. Choose one of at least {SHORTEST_SECONDS:.0}.", samples.seconds())));
    }
    if leash.is_pulled() {
        return Err(None);
    }
    tell(Job::Listening);
    let (mono, thin_rate) = beats::thinned(&samples.frames, rate as f64);
    // With no beat to be heard, a made-up one leaves something to correct.
    let beats = beats::find(&mono, thin_rate).unwrap_or_else(|| BeatMap { sure: 0.0, ..BeatMap::steady(0.0, 120.0, (samples.seconds() * 2.0) as usize, 4) });
    let title = if title.trim().is_empty() { "Song without a title".to_string() } else { title };
    let facts = Facts { title: title.clone(), seconds: samples.seconds(), gain: samples.gain, beats: beats.clone() };
    if leash.is_pulled() {
        return Err(None);
    }
    shelf.finish(folder, id, &facts).map_err(|e| Some(format!("The song could not be kept: {e}. Is the disk full?")))?;
    println!("Music: fetched a song of {:.0} seconds at {:.0} beats a minute, {:.0}% sure of the beat.", facts.seconds, beats.bpm(), beats.sure * 100.0);
    Ok(News::Ready(Song { id: id.to_string(), title, seconds: facts.seconds, beats }, samples))
}

/// A song shorter than this has no room for a round.
const SHORTEST_SECONDS: f64 = 30.0;

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::{Duration, Instant};

    use arcade_sdk::music::UNSURE;
    use arcade_sdk::{Sfx, Wave};

    use super::super::fetch::tests::{TAKE_ARGUMENTS, is_running, scratch, stand_ins};
    use super::super::testing::{Recipe, Style, play};
    use super::*;
    use crate::audio::{Mixer, write_wav};

    const LINK: &str = "https://youtu.be/abcDEF123-_";

    /// A jukebox and a mixer with no sound card, run by hand.
    struct Room {
        jukebox: Jukebox,
        mixer: Mixer,
        now: f64,
        heard: Vec<f32>,
    }

    impl Room {
        fn new(jukebox: Jukebox) -> Self {
            Self { jukebox, mixer: Mixer::new(48000.0), now: 0.0, heard: Vec::new() }
        }

        fn ask(&mut self, asks: Vec<Ask>) {
            let mixer = &mut self.mixer;
            self.jukebox.heed(&mut Out { asks, ..Out::default() }, |order| mixer.obey(order));
        }

        fn music(&mut self) -> Music {
            self.jukebox.music(Heard { place: self.mixer.song_place(), when: self.now }, self.now)
        }

        fn run(&mut self, seconds: f64) {
            let mut out = vec![0.0; (seconds * 48000.0) as usize * 2];
            self.mixer.render(&mut out, 2);
            self.heard.extend(out);
            self.now += seconds;
        }

        /// Waits for the job to be over, noting what it said on the way.
        fn wait(&mut self) -> (Music, Vec<Job>) {
            let (clock, mut jobs) = (Instant::now(), Vec::new());
            loop {
                let music = self.music();
                if !music.job.is_busy() {
                    return (music, jobs);
                }
                if jobs.last() != Some(&music.job) {
                    jobs.push(music.job);
                }
                assert!(clock.elapsed() < Duration::from_secs(60), "{jobs:?}");
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }

    /// Stand-ins that "fetch" a song made here, and count how often.
    fn with_a_song(folder: &Path, recipe: Recipe) -> Programs {
        let song = play(recipe);
        let stereo: Vec<f32> = song.mono.iter().flat_map(|&s| [s, s, s, s]).collect();
        write_wav(&folder.join("made.wav"), 48000, &stereo).unwrap();
        let made = folder.join("made.wav").display().to_string();
        let fetch = format!(
            "{TAKE_ARGUMENTS}\necho ran >> '{0}/runs.txt'\necho 'title=The Test Tune'\necho progress=50/100/NA\nsleep 0.05\n: > \"$out/fetched.m4a\"\necho \"saved=$out/fetched.m4a\"",
            folder.display()
        );
        // ffmpeg's last argument is the file to write.
        stand_ins(folder, &fetch, &format!("for to in \"$@\"; do :; done\ncp '{made}' \"$to\""))
    }

    fn runs(folder: &Path) -> usize {
        std::fs::read_to_string(folder.join("runs.txt")).map_or(0, |text| text.lines().count())
    }

    #[test]
    fn a_link_becomes_a_song_with_its_beat_found_and_is_fetched_once() {
        let folder = scratch("jukebox");
        let recipe = Recipe::new(Style::Rock, 110.0);
        let programs = with_a_song(&folder, recipe);
        let mut room = Room::new(Jukebox::new(Some(folder.join("songs"))).with_programs(programs.clone()));
        assert_eq!(room.music().songs.len(), 1, "the built-in tune is always there");
        room.ask(vec![Ask::Fetch(LINK.into())]);
        let (music, jobs) = room.wait();
        assert_eq!(music.job, Job::None);
        let place = |job: &Job| jobs.iter().position(|j| j == job);
        assert!(place(&Job::Fetching(Some(0.5))) < place(&Job::Listening), "{jobs:?}");
        let song = music.song.unwrap();
        assert_eq!((song.id.as_str(), song.title.as_str()), ("abcDEF123-_", "The Test Tune"));
        assert!((song.beats.bpm() - 110.0).abs() < 0.5 && song.beats.sure > UNSURE);
        assert_eq!(music.songs.iter().map(|line| line.id.as_str()).collect::<Vec<_>>(), [BUILT_IN, "abcDEF123-_"]);

        // Corrected, and fetched again by another run of the app: it is read
        // from the disk, corrections and all.
        room.ask(vec![Ask::Correct(song.beats.with_the_one_moved())]);
        assert_ne!(room.music().song.unwrap().beats.first, song.beats.first);
        let mut room = Room::new(Jukebox::new(Some(folder.join("songs"))).with_programs(programs));
        assert_eq!(room.music().songs.len(), 2);
        room.ask(vec![Ask::Fetch(format!("{LINK}?si=xyz"))]);
        let (music, _) = room.wait();
        assert_eq!(music.song.unwrap().beats.first, (song.beats.first + 1) % 4);
        assert_eq!(runs(&folder), 1);

        // Listening again forgets the correction; tapping sets a new one.
        room.ask(vec![Ask::Listen]);
        assert_eq!(room.wait().0.song.unwrap().beats.first, song.beats.first);
        let taps: Vec<f64> = (0..12).map(|i| song.beats.beats[song.beats.first + 5 + i]).collect();
        room.ask(vec![Ask::Tapped(taps)]);
        let tapped = room.wait().0.song.unwrap();
        assert_eq!((tapped.beats.first, tapped.beats.sure), ((song.beats.first + 1) % 4, 1.0));
        room.ask(vec![Ask::Tapped(vec![1.0, 2.0])]);
        assert!(matches!(room.wait().0.job, Job::Failed(why) if why.contains("Tap along again")));
        assert_eq!(room.music().song.unwrap().beats, tapped.beats, "and the song is still there");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_failure_is_said_and_leaves_nothing_behind() {
        let folder = scratch("jukebox-fails");
        let programs = stand_ins(&folder, "echo 'ERROR: [youtube] Video unavailable' >&2; exit 1", "");
        let mut room = Room::new(Jukebox::new(Some(folder.join("songs"))).with_programs(programs));
        room.ask(vec![Ask::Fetch("not a link".into())]);
        assert!(matches!(room.music().job, Job::Failed(why) if why.contains("not a link")));
        room.ask(vec![Ask::Fetch(LINK.into())]);
        assert!(matches!(room.wait().0.job, Job::Failed(why) if why.contains("cannot be watched")));
        assert_eq!(std::fs::read_dir(folder.join("songs")).unwrap().count(), 0);
        // It stays until the game asks for something else.
        assert!(matches!(room.music().job, Job::Failed(_)));
        room.ask(vec![Ask::Choose(BUILT_IN.into())]);
        assert!(room.wait().0.song.is_some());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn leaving_the_game_or_ending_the_app_stops_a_fetch() {
        let folder = scratch("jukebox-leaves");
        let script = format!("{TAKE_ARGUMENTS}\necho $$ > '{}/process.txt'\nexec sleep 60", folder.display());
        let programs = stand_ins(&folder, &script, "");
        for way in 0..3 {
            let note = folder.join("process.txt");
            let _ = std::fs::remove_file(&note);
            let mut room = Room::new(Jukebox::new(Some(folder.join("songs"))).with_programs(programs.clone()));
            room.ask(vec![Ask::Fetch(LINK.into())]);
            let clock = Instant::now();
            let process = loop {
                if let Some(process) = std::fs::read_to_string(&note).ok().and_then(|text| text.trim().parse::<i32>().ok()) {
                    break process;
                }
                assert!(clock.elapsed() < Duration::from_secs(10));
                std::thread::sleep(Duration::from_millis(5));
            };
            assert!(is_running(process) && room.music().job.is_busy());
            match way {
                0 => room.jukebox.leave(|_| {}),
                1 => room.jukebox.shut_down(),
                _ => room.ask(vec![Ask::Cancel]),
            }
            assert_eq!(room.music().job, Job::None);
            let clock = Instant::now();
            while is_running(process) {
                assert!(clock.elapsed() < Duration::from_secs(2), "still running, way {way}");
                std::thread::sleep(Duration::from_millis(2));
            }
        }
        // The threads clear up what was fetched so far.
        let clock = Instant::now();
        while std::fs::read_dir(folder.join("songs")).unwrap().count() > 0 {
            assert!(clock.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_song_plays_on_through_a_hold_and_its_place_never_goes_back() {
        let mut room = Room::new(Jukebox::new(None));
        room.ask(vec![Ask::Play { from: 0.0, until: 5.0, fade: 0.0 }]);
        assert!(!room.music().playing, "nothing is loaded");
        room.ask(vec![Ask::Choose(BUILT_IN.into())]);
        let song = room.wait().0.song.unwrap();
        room.ask(vec![Ask::Play { from: 2.0, until: 6.0, fade: 1.0 }]);
        let mut last = room.music().at;
        assert_eq!(last, 2.0);
        for step in 0..520 {
            let mixer = &mut room.mixer;
            room.jukebox.hold((100..200).contains(&step), |order| mixer.obey(order));
            room.run(0.01);
            let music = room.music();
            assert!(music.at >= last && music.at <= 6.0);
            if (105..200).contains(&step) {
                assert!(music.playing && (music.at - 3.0).abs() < 0.02, "held at {}", music.at);
            }
            last = music.at;
        }
        let music = room.music();
        assert!(!music.playing && music.at == 6.0, "{} {}", music.playing, music.at);
        assert!(song.seconds > 60.0);
        // Once the mixer has let go, only the jukebox has the samples.
        room.music();
        assert!(room.jukebox.kept.is_empty());
    }

    #[test]
    fn a_cue_falls_on_the_beat_it_was_asked_for() {
        let mut room = Room::new(Jukebox::new(None));
        room.ask(vec![Ask::Choose(BUILT_IN.into())]);
        let song = room.wait().0.song.unwrap();
        // Play the end of the tune, which is silent, so that only the cue is heard.
        let at = song.seconds - 0.3;
        room.ask(vec![Ask::Play { from: at - 0.4, until: song.seconds, fade: 0.0 }]);
        let mixer = &mut room.mixer;
        room.jukebox.heed(&mut Out { cues: vec![(at, Sfx::new(Wave::Square, 3000.0, 3000.0, 0.05, 1.0))], ..Out::default() }, |order| mixer.obey(order));
        room.run(0.7);
        let first = room.heard.iter().step_by(2).position(|s| s.abs() > 0.02).unwrap() as f64 / 48000.0;
        assert!((first - 0.4).abs() < 0.001, "{first}");
    }
}
