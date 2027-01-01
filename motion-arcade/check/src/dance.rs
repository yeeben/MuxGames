//! Dance Routine, with its music: whole rounds to the tune that the app
//! makes itself, danced by stand-ins, with the real jukebox and mixer and no
//! network, no yt-dlp and no sound card. The same music is mixed with and
//! without its clicks, and the two compared, to measure where in the song
//! every click really is.

use std::path::Path;
use std::time::Duration;

use arcade_sdk::music::{BUILT_IN, BeatMap, Job, Music, Song, SongLine};
use arcade_sdk::{Body, Game, Input, Out, device};
use dance_routine::{Call, DanceRoutine, Dancer};
use motion_arcade::audio::Mixer;
use motion_arcade::music::jukebox::Jukebox;
use motion_arcade::music::player::{Heard, Order, SongOrder};
use motion_arcade::packages::Packages;

use crate::stage::{DT, HEIGHT, Recorder, SAMPLE_RATE, width, frame, level, settle};

/// How old the camera's picture is, in seconds, and how often there is one.
const CAMERA: f64 = 0.11;
const PICTURE: f64 = 1.0 / 30.0;
/// The furthest that a click may be from the beat it belongs to, in seconds.
const CLOSE: f64 = 0.002;
const BACKDROP: u32 = 0x2A313C;

/// The app's music, with nobody listening.
struct MusicRoom {
    jukebox: Jukebox,
    /// Two mixers beside the one that is recorded, which play the music and
    /// the clicks on its beats, and the music alone.
    clicking: Mixer,
    plain: Mixer,
    now: f64,
    /// Where in the song each click was heard to begin, in seconds.
    clicks: Vec<f64>,
    since_click: f64,
}

impl MusicRoom {
    /// Ready with the built-in tune in the list and nothing loaded, and the
    /// mixers silent.
    fn new(rec: &mut Recorder) -> Self {
        rec.mixer = Mixer::new(SAMPLE_RATE as f32);
        Self { jukebox: Jukebox::new(None), clicking: Mixer::new(SAMPLE_RATE as f32), plain: Mixer::new(SAMPLE_RATE as f32), now: 0.0, clicks: Vec::new(), since_click: 1.0 }
    }

    /// What the host tells the game this frame.
    fn input(&mut self, rec: &Recorder) -> Input {
        self.now += DT as f64;
        let mut input = frame(self.now, Vec::new(), Vec::new());
        input.latency_ms = CAMERA as f32 * 1000.0;
        input.music = self.jukebox.music(Heard { place: rec.mixer.song_place(), when: self.now }, self.now);
        input
    }

    /// Passes an order on to every mixer, but no click to the plain one.
    fn send(mixers: [&mut Mixer; 3], order: Order) {
        let [recorded, clicking, plain] = mixers;
        match &order {
            Order::Song(SongOrder::Play { take, samples, from, until, fade }) => {
                for mixer in [&mut *clicking, plain] {
                    mixer.obey(Order::Song(SongOrder::Play { take: *take, samples: samples.clone(), from: *from, until: *until, fade: *fade }));
                }
            }
            Order::Song(SongOrder::Stop) => [&mut *clicking, plain].into_iter().for_each(|mixer| mixer.obey(Order::Song(SongOrder::Stop))),
            Order::Song(SongOrder::Hold(held)) => [&mut *clicking, plain].into_iter().for_each(|mixer| mixer.obey(Order::Song(SongOrder::Hold(*held)))),
            Order::Song(SongOrder::Cue(at, sfx)) => clicking.obey(Order::Song(SongOrder::Cue(*at, *sfx))),
            Order::Sfx(_) => {}
        }
        recorded.obey(order);
    }

    fn hold(&mut self, rec: &mut Recorder, held: bool) {
        self.jukebox.hold(held, |order| Self::send([&mut rec.mixer, &mut self.clicking, &mut self.plain], order));
    }

    /// Does what the game asked for, and plays a frame's worth of sound.
    fn hear(&mut self, rec: &mut Recorder, mut out: Out) {
        self.jukebox.heed(&mut out, |order| Self::send([&mut rec.mixer, &mut self.clicking, &mut self.plain], order));
        rec.hear(out);
        let frames = (SAMPLE_RATE as f32 * DT) as usize;
        let play = |mixer: &mut Mixer| {
            let mut sound = vec![0.0; frames * 2];
            mixer.render(&mut sound, 2);
            sound
        };
        let (with, without) = (play(&mut self.clicking), play(&mut self.plain));
        let place = self.clicking.song_place();
        for (i, (a, b)) in with.chunks(2).zip(without.chunks(2)).enumerate() {
            self.since_click += 1.0 / SAMPLE_RATE as f64;
            if (a[0] - b[0]).abs() + (a[1] - b[1]).abs() > 1e-4 {
                if self.since_click > 0.05 && place.moving {
                    self.clicks.push(place.at - (frames - i) as f64 / SAMPLE_RATE as f64);
                }
                self.since_click = 0.0;
            }
        }
    }

    /// One frame of the game with these people in view.
    fn step(&mut self, rec: &mut Recorder, game: &mut dyn Game, change: impl FnOnce(&mut Input)) -> Input {
        let mut input = self.input(rec);
        change(&mut input);
        let mut out = Out::default();
        game.update(&input, width() as f32, HEIGHT as f32, &mut out);
        self.hear(rec, out);
        input
    }

    /// Runs the game until the built-in tune, which it asks for by itself,
    /// is loaded.
    fn wait_for_the_tune(&mut self, rec: &mut Recorder, game: &mut dyn Game) -> Result<Input, String> {
        for _ in 0..20_000 {
            let input = self.step(rec, game, |_| {});
            if input.music.song.is_some() && input.music.job == Job::None {
                return Ok(input);
            }
            if let Job::Failed(why) = &input.music.job {
                return Err(format!("Dance Routine: the built-in tune failed: {why}"));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        Err("Dance Routine: the built-in tune never loaded.".into())
    }
}

/// Every one of `clicks` is on one of `beats`. Returns the furthest any is
/// from its beat, in seconds.
fn furthest(clicks: &[f64], beats: &[f64]) -> f64 {
    clicks.iter().map(|click| beats.iter().map(|beat| (beat - click).abs()).fold(f64::MAX, f64::min)).fold(0.0, f64::max)
}

/// A moment of a round worth a picture.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Moment {
    /// Before the first pose.
    LeadIn,
    /// Two beats before a pose lands, with another behind it.
    Coming,
    /// A moment after a pose that uses the legs, or any if it is `Hit`.
    Hit,
    LegsHit,
    /// As a phrase that repeats the last one begins.
    Again,
    Results,
}

/// Dances a round to the built-in tune. Saves a picture of each moment in
/// `pictures`. Part of the way through, if `pause`, everything is held for
/// two seconds, as when the players step away.
fn round(rec: &mut Recorder, people: &mut [Dancer], pictures: &[(Moment, &str)], pause: bool) -> Result<DanceRoutine, String> {
    let mut room = MusicRoom::new(rec);
    let mut game = DanceRoutine::new(false, 20261225);
    room.wait_for_the_tune(rec, &mut game)?;
    room.step(rec, &mut game, |input| input.confirm = true);
    (rec.sounds, room.clicks) = (0, Vec::new());
    rec.samples.clear();

    let mut left = pictures.to_vec();
    let mut shoot = |rec: &mut Recorder, moment: Moment, game: &DanceRoutine, input: &Input| match left.iter().position(|(at, _)| *at == moment) {
        Some(at) => rec.shoot_with_camera(left.remove(at).1, &input.bodies, |g| game.render(g, input)),
        None => Ok(()),
    };
    let (mut seen, mut next_picture): (Vec<Body>, f64) = (Vec::new(), 0.0);
    let (mut landed, mut paused, mut beats) = (Vec::new(), !pause, BeatMap::default());
    let mut since_landing = 10.0;
    while game.in_play() {
        let mut input = room.input(rec);
        if room.now > 200.0 {
            return Err("Dance Routine: the round never ended.".into());
        }
        if let Some(song) = &input.music.song {
            beats = song.beats.clone();
        }
        let poses = game.poses();
        if room.now >= next_picture {
            next_picture = room.now + PICTURE;
            let at = input.music.at - CAMERA;
            seen = people.iter_mut().enumerate().map(|(i, one)| one.body(i as u32 + 1, &poses, at)).collect();
        }
        input.bodies = seen.clone();
        let mut out = Out::default();
        game.update(&input, width() as f32, HEIGHT as f32, &mut out);
        room.hear(rec, out);
        rec.roll(&game, &input)?;

        let Some((mark, lands_now)) = game.on_the_mark() else { continue };
        since_landing += DT as f64;
        if lands_now {
            landed.push(input.music.at);
            since_landing = 0.0;
        }
        let beats_left = game.plan().and_then(|plan| plan.slots.get(mark)).map(|slot| slot.beat as f64 - beats.beat_at(input.music.at));
        let again = game.call() == Some(Call::Again);
        let legs = poses.get(mark).is_some_and(|pose| (pose.1[4] - 268.0).abs() > 10.0 || (pose.1[6] - 272.0).abs() > 10.0);
        match beats_left {
            Some(to) if mark == 0 && (5.4..5.6).contains(&to) => shoot(rec, Moment::LeadIn, &game, &input)?,
            Some(to) if mark == 5 && (1.6..1.8).contains(&to) => shoot(rec, Moment::Coming, &game, &input)?,
            Some(to) if again && mark == 4 && (1.0..3.0).contains(&to) => shoot(rec, Moment::Again, &game, &input)?,
            _ if (0.28..0.33).contains(&since_landing) && mark >= 3 => {
                shoot(rec, Moment::Hit, &game, &input)?;
                if legs {
                    shoot(rec, Moment::LegsHit, &game, &input)?;
                }
            }
            _ => {}
        }

        // Everyone steps away for two seconds, between two poses.
        if !paused && mark == 6 && beats_left.is_some_and(|to| to < 1.5) {
            paused = true;
            room.hold(rec, true);
            let (before, start) = (input.music.at, rec.samples.len());
            for _ in 0..(2.0 / DT) as usize {
                let held = room.input(rec);
                if !held.music.playing || (held.music.at - before).abs() > 0.03 {
                    return Err(format!("Dance Routine: while paused, the song went from {before} to {}.", held.music.at));
                }
                room.hear(rec, Out::default());
            }
            let quiet = rec.samples[start + SAMPLE_RATE as usize / 2..].iter().all(|sample| sample.abs() < 0.01);
            if !quiet {
                return Err("Dance Routine: something was heard while the round was paused.".into());
            }
            room.hold(rec, false);
            next_picture = 0.0;
        }
    }
    let mut input = room.input(rec);
    input.bodies = seen;
    game.update(&input, width() as f32, HEIGHT as f32, &mut Out::default());
    settle(&mut game, &mut input, width() as f32, HEIGHT as f32);
    shoot(rec, Moment::Results, &game, &input)?;
    if !rec.quiet && !left.is_empty() {
        return Err(format!("Dance Routine: the moment for {} never came.", left[0].1));
    }

    // Every pose lands on a downbeat of the tune, and is heard to: a count of
    // three before it, and a clap as it lands.
    let plan = game.plan().ok_or("Dance Routine: there was no dance.")?;
    let wanted: Vec<f64> = plan.slots.iter().map(|slot| beats.beats[slot.beat]).collect();
    if landed.len() != wanted.len() || landed.iter().zip(&wanted).any(|(at, time)| !(-0.001..0.02).contains(&(at - time))) {
        return Err(format!("Dance Routine: poses landed at {landed:.2?} and not at {wanted:.2?}."));
    }
    let off = furthest(&room.clicks, &beats.beats);
    let claps = wanted.iter().filter(|time| room.clicks.iter().any(|click| (*time - click).abs() < CLOSE)).count();
    println!("  {} poses in {:.0} s, one every {:.1} s; {} counts and claps heard, {:.1} ms from their beats at most", wanted.len(), plan.until - plan.from, (wanted[wanted.len() - 1] - wanted[0]) / (wanted.len() - 1) as f64, room.clicks.len(), off * 1000.0);
    if off > CLOSE || claps != wanted.len() {
        return Err(format!("Dance Routine: {claps} of {} landings were heard on their beats, and the furthest sound was {off} s out.", wanted.len()));
    }
    Ok(game)
}

/// Songs that nobody made, for the pictures of the set-up screen.
fn made_up() -> (Vec<SongLine>, Song) {
    let line = |id: &str, title: &str, seconds: f64, bpm: f64| SongLine { id: id.into(), title: title.into(), seconds, bpm };
    let songs = vec![
        line(BUILT_IN, "Motion Arcade Theme (Built In)", 132.0, 112.0),
        line("a", "Tidying Up D\u{e9}j\u{e0} Vu \u{2013} The Made-Up Band \u{1f3b5} (Official Test Recording)", 201.0, 124.0),
        line("b", "Sock Drawer Disco", 187.0, 118.0),
        line("c", "\u{6b4c}\u{3068}\u{30c0}\u{30f3}\u{30b9} \u{1f3b6}", 243.0, 96.0),
        line("d", "Eleven Spoons (Slow Version)", 154.0, 72.0),
        line("e", "A Waltz for Nobody", 176.0, 141.0),
        line("f", "Porridge Again", 209.0, 101.0),
    ];
    let mut beats = BeatMap { sure: 0.3, ..BeatMap::steady(0.35, 124.0, 410, 4) };
    for (i, loud) in beats.loud.iter_mut().enumerate() {
        let part = [0.35, 0.6, 0.75, 1.0, 0.7, 1.0, 0.45, 1.0, 0.3][(i * 9 / 410).min(8)];
        *loud = part * (0.82 + 0.18 * ((i * 7919 % 13) as f32 / 13.0));
    }
    let song = Song { id: "a".into(), title: songs[1].title.clone(), seconds: 201.0, beats };
    (songs, song)
}

/// Pictures of the set-up screen as a grown-up goes through it. The songs and
/// the news are made up here: nothing is fetched.
fn set_up(rec: &mut Recorder) -> Result<(), String> {
    let (w, h) = (width() as f32, HEIGHT as f32);
    let mut game = DanceRoutine::new(false, 1);
    let mut room = MusicRoom::new(rec);
    let input = room.wait_for_the_tune(rec, &mut game)?;
    rec.shoot("117-dance-setup", BACKDROP, |g| game.render(g, &input))?;
    if device::touch() {
        // There is no more to it where no song can be added.
        return Ok(());
    }

    let (songs, song) = made_up();
    let mut input = frame(5.0, Vec::new(), Vec::new());
    input.music = Music { songs: input_songs(&songs[..1]), job: Job::Fetching(Some(0.43)), song: input.music.song.clone(), ..Music::default() };
    input.pasted = Some("https://example.test/a-link".into());
    game.update(&input, w, h, &mut Out::default());
    input.pasted = None;
    settle(&mut game, &mut input, w, h);
    rec.shoot("118-dance-setup-fetching", BACKDROP, |g| game.render(g, &input))?;

    input.music.job = Job::Failed("Adding a song needs yt-dlp and ffmpeg, which this Mac does not have. In Terminal, type: brew install yt-dlp ffmpeg  Then try again. The built-in tune works without.".into());
    settle(&mut game, &mut input, w, h);
    rec.shoot("119-dance-setup-failed", BACKDROP, |g| game.render(g, &input))?;

    input.music = Music { songs: input_songs(&songs), song: Some(song.into()), ..Music::default() };
    input.bodies = vec![Dancer::new(w * 0.4, h * 0.42, 140.0, 1).still().body(1, &[], 0.0)];
    settle(&mut game, &mut input, w, h);
    let press = |game: &mut DanceRoutine, input: &mut Input, label: &str| -> Result<(), String> {
        input.click = Some(game.setup_button(label).ok_or(format!("Dance Routine: there is no {label} button."))?);
        game.update(input, w, h, &mut Out::default());
        input.click = None;
        Ok(())
    };
    press(&mut game, &mut input, "HEAR IT")?;
    (input.music.playing, input.music.at) = (true, 24.28);
    settle(&mut game, &mut input, w, h);
    rec.shoot("120-dance-setup-song", BACKDROP, |g| game.render(g, &input))?;

    press(&mut game, &mut input, "TAP ALONG")?;
    for tap in 0..5 {
        input.music.at = 24.0 + tap as f64 * 0.484;
        input.typed = Some('t');
        game.update(&input, w, h, &mut Out::default());
        input.typed = None;
    }
    game.update(&input, w, h, &mut Out::default());
    rec.shoot("121-dance-setup-tapping", BACKDROP, |g| game.render(g, &input))
}

fn input_songs(songs: &[SongLine]) -> std::sync::Arc<Vec<SongLine>> {
    std::sync::Arc::new(songs.to_vec())
}

/// Hears a song with a click on every beat, as the set-up screen plays it.
fn sound_check(rec: &mut Recorder) -> Result<(), String> {
    if device::touch() {
        return Ok(());
    }
    let mut room = MusicRoom::new(rec);
    let mut game = DanceRoutine::new(false, 1);
    let input = room.wait_for_the_tune(rec, &mut game)?;
    let beats = input.music.song.as_ref().map(|song| song.beats.clone()).unwrap_or_default();
    (rec.sounds, room.clicks) = (0, Vec::new());
    rec.samples.clear();
    let at = game.setup_button("HEAR IT").ok_or("Dance Routine: there is no HEAR IT button.")?;
    room.step(rec, &mut game, |input| input.click = Some(at));
    let mut to = 0.0;
    for _ in 0..(20.0 / DT) as usize {
        to = room.step(rec, &mut game, |_| {}).music.at;
    }
    let off = furthest(&room.clicks, &beats.beats);
    let due = beats.beats.iter().filter(|&&beat| beat > 0.0 && beat < to - 0.05).count();
    println!("  the set-up screen clicked on {} of {due} beats in {to:.0} s, {:.1} ms out at most", room.clicks.len(), off * 1000.0);
    if room.clicks.len() < due || off > CLOSE {
        return Err("Dance Routine: the clicks on the set-up screen are not on the beats.".into());
    }
    rec.save_sound("dance-routine-clicks")
}

/// The packed game, loaded as the app loads it, has its music played too:
/// songs, beats and clicks all go between the two.
pub fn packed(rec: &mut Recorder, folder: &Path) -> Result<(), String> {
    let found = Packages::new(vec![folder.to_path_buf()]);
    let package = found.list.iter().find(|package| package.id() == "dance-routine").ok_or("Dance Routine is not among the packages.")?;
    let mut game = package.loaded().ok_or("Dance Routine did not load.")?.create(false, 7);
    let mut room = MusicRoom::new(rec);
    room.wait_for_the_tune(rec, &mut *game)?;
    room.step(rec, &mut *game, |input| input.confirm = true);
    let mut playing = false;
    for _ in 0..(15.0 / DT) as usize {
        playing = room.step(rec, &mut *game, |_| {}).music.playing;
    }
    let MusicRoom { jukebox, clicking, plain, .. } = &mut room;
    jukebox.leave(|order| MusicRoom::send([&mut rec.mixer, clicking, plain], order));
    let after = room.input(rec).music;
    rec.samples.clear();
    println!("  dance-routine played its music from the package: {} sounds on the beat in 15 s", room.clicks.len());
    if !playing || room.clicks.len() < 8 || after.playing || after.song.is_some() {
        return Err("Dance Routine: the packed game should play its music, and it should stop when the game is left.".into());
    }
    Ok(())
}

/// Dance Routine: the set-up screen, one person who dances well, and four
/// together: one in time, one late, one sloppy, and one who never moves.
pub fn dance_routine(rec: &mut Recorder) -> Result<(), String> {
    println!("dance-routine");
    let (w, h) = (width() as f32, HEIGHT as f32);
    rec.samples.clear();
    rec.sounds = 0;
    if !rec.quiet {
        set_up(rec)?;
        sound_check(rec)?;
    }
    let mut solo = [Dancer::new(w * 0.5, h * 0.46, 165.0, 3).sloppy(7.0).uneven(0.15)];
    let pictures = [(Moment::LeadIn, "122-dance-lead-in"), (Moment::Coming, "123-dance"), (Moment::LegsHit, "124-dance-hit"), (Moment::Results, "125-dance-results")];
    // On Kids no pose need use the legs.
    let game = round(rec, &mut solo, &pictures, true)?;
    let poses = game.plan().map_or(0, |plan| plan.slots.len()) as u32;
    let Some(&(score, hits, streak)) = game.standings().first() else {
        return Err("Dance Routine: the stand-in never became a player.".into());
    };
    println!("  one dancer: score {score}, {hits} of {poses} poses, {streak} in a row");
    if hits < poses - 2 || score < 3500 {
        return Err("Dance Routine: somebody who dances well should hit nearly every pose.".into());
    }
    rec.save_sound("dance-routine")?;

    println!("dance-routine, four people");
    let (late, sloppy) = level().pick((0.5, 25.0), (0.36, 22.0), (0.24, 16.0));
    let size = 118.0;
    let mut group = [
        Dancer::new(w * 0.16, h * 0.47, size, 11),
        Dancer::new(w * 0.39, h * 0.45, size, 12).late(late),
        Dancer::new(w * 0.62, h * 0.47, size, 13).sloppy(sloppy).uneven(0.2),
        Dancer::new(w * 0.85, h * 0.46, size, 14).still(),
    ];
    let pictures = [(Moment::Again, "126-dance-group"), (Moment::Hit, "127-dance-group-hit"), (Moment::Results, "128-dance-group-results")];
    let game = round(rec, &mut group, &pictures, false)?;
    let s = game.standings();
    let line: Vec<String> = s.iter().zip(["in time", "late", "sloppy", "still"]).map(|(p, who)| format!("{who} {} ({} poses)", p.0, p.1)).collect();
    println!("  {}", line.join(", "));
    let in_order = s.len() == 4 && s[0].0 > s[1].0 && s[1].0 > s[2].0 && s[2].0 > 0;
    if !in_order || s[3] != (0, 0, 0) {
        return Err(format!("Dance Routine: the one in time should beat the late one, who should beat the sloppy one, and the one who stands still should get nothing; got {s:?}."));
    }
    rec.samples.clear();
    rec.sounds = 0;
    Ok(())
}
