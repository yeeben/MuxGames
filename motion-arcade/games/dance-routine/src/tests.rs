//! Whole rounds and visits to the set-up screen, with a pretend host that
//! plays a song nobody hears.

use arcade_sdk::Joint;
use arcade_sdk::music::{BUILT_IN, BeatMap, Music, SongLine};
use arcade_sdk::poses::{ARM_POSES, AT_REST, POSES, body_in_pose};
use arcade_sdk::Rng;

use super::*;

const W: f32 = 1440.0;
const H: f32 = 900.0;
const DT: f32 = 1.0 / 120.0;
/// How old the camera's picture is, in seconds, and how often there is one.
const CAMERA: f64 = 0.11;
const FRAME: f64 = 1.0 / 30.0;

/// The host, as far as this game can tell.
struct Host {
    game: DanceRoutine,
    level: Level,
    music: Music,
    until: f64,
    now: f64,
    /// Everything the game asked of it, and the sounds it wanted on a beat.
    asks: Vec<Ask>,
    cues: Vec<(f64, Sfx)>,
    left: bool,
}

impl Host {
    fn new(level: Level, song: Song) -> Self {
        let line = SongLine { id: BUILT_IN.into(), title: "The first".into(), seconds: 60.0, bpm: 100.0 };
        let mine = SongLine { id: song.id.clone(), title: song.title.clone(), seconds: song.seconds, bpm: song.beats.bpm() };
        Self {
            game: DanceRoutine::new(false, 7),
            level,
            music: Music { songs: Arc::new(vec![line, mine]), song: Some(Arc::new(song)), ..Music::default() },
            until: 0.0,
            now: 0.0,
            asks: Vec::new(),
            cues: Vec::new(),
            left: false,
        }
    }

    fn step(&mut self, change: impl FnOnce(&mut Input)) {
        self.now += DT as f64;
        if self.music.playing {
            self.music.at += DT as f64;
            if self.music.at >= self.until {
                (self.music.playing, self.music.at) = (false, self.until);
            }
        }
        let mut input = Input { now: self.now, dt: DT, level: self.level, latency_ms: CAMERA as f32 * 1000.0, music: self.music.clone(), ..Input::default() };
        change(&mut input);
        let mut out = Out::default();
        self.game.update(&input, W, H, &mut out);
        // Every screen can be drawn at every moment.
        if (self.now / DT as f64) as u64 % 97 == 0 {
            self.game.render(&mut Shapes::new(W, H), &input);
        }
        self.left |= out.leave;
        self.cues.extend(out.cues);
        for ask in out.asks {
            match &ask {
                Ask::Play { from, until, .. } => (self.music.playing, self.music.at, self.until) = (true, *from, *until),
                Ask::Stop => self.music.playing = false,
                Ask::Correct(beats) => {
                    let song = Song { beats: beats.clone(), ..(**self.music.song.as_ref().unwrap()).clone() };
                    self.music.song = Some(Arc::new(song));
                }
                Ask::Cancel => self.music.job = Job::None,
                _ => {}
            }
            self.asks.push(ask);
        }
    }

    fn click(&mut self, label: &str) {
        self.step(|_| {});
        let at = self.game.setup_button(label).unwrap_or_else(|| panic!("no {label} button"));
        self.step(|input| (input.click, input.mouse) = (Some(at), Some(at)));
        self.step(|_| {});
    }

    /// Plays a round to its end. `people` gives everyone in view at a moment
    /// of the song, as the camera saw them then.
    fn round(&mut self, mut people: impl FnMut(&DanceRoutine, f64) -> Vec<Body>) {
        self.step(|input| input.confirm = true);
        assert!(self.game.in_play());
        let (mut seen, mut next) = (Vec::new(), 0.0);
        while self.game.in_play() {
            if self.now >= next {
                next = self.now + FRAME;
                seen = people(&self.game, self.music.at - CAMERA);
            }
            let bodies = seen.clone();
            self.step(|input| input.bodies = bodies);
            assert!(self.now < 400.0, "the round never ended");
        }
    }
}

fn song(bpm: f64) -> Song {
    Song { id: format!("test-{bpm}"), title: "Test".into(), seconds: 200.0, beats: BeatMap::steady(0.4, bpm, (bpm * 3.3) as usize, 4) }
}

fn dance(level: Level, bpm: f64, mut people: Vec<Dancer>) -> Vec<(u32, u32, u32)> {
    let mut host = Host::new(level, song(bpm));
    host.round(|game, at| people.iter_mut().enumerate().map(|(i, one)| one.body(i as u32 + 1, &game.poses(), at)).collect());
    host.game.standings()
}

fn dancer(x: f32) -> Dancer {
    Dancer::new(W * x, 400.0, 140.0, (x * 1000.0) as u64)
}

#[test]
fn someone_in_time_beats_someone_late_who_beats_someone_sloppy_and_standing_still_gets_nothing() {
    for level in Level::ALL {
        let t = tuning(level);
        for bpm in [84.0, 112.0, 128.0, 150.0] {
            let late = t.spot_on + 0.5 * (t.late - t.spot_on);
            let sloppy = t.leniency.arms.average * 0.72;
            let s = dance(level, bpm, vec![dancer(0.15), dancer(0.38).late(late), dancer(0.62).sloppy(sloppy), dancer(0.85).still()]);
            println!("{level:?} at {bpm}: {s:?}");
            assert!(s[0].0 > s[1].0 && s[1].0 > s[2].0 && s[2].0 > 0, "{level:?} at {bpm}: {s:?}");
            assert_eq!(s[3], (0, 0, 0), "{level:?} at {bpm}");
        }
    }
}

#[test]
fn a_dance_done_well_is_worth_about_the_same_whatever_the_song() {
    for level in Level::ALL {
        for bpm in [62.0, 90.0, 112.0, 133.0, 176.0] {
            let mut host = Host::new(level, song(bpm));
            let mut one = Dancer::new(700.0, 400.0, 140.0, 5).sloppy(1.0);
            host.round(|game, at| vec![one.body(1, &game.poses(), at)]);
            let poses = host.game.plan().unwrap().slots.len() as u32;
            let (score, hits, streak) = host.game.standings()[0];
            assert_eq!((hits, streak), (poses, poses), "{level:?} at {bpm}");
            assert!((4500..=FULL_SCORE).contains(&score), "{level:?} at {bpm}: {score}");
        }
    }
}

/// What a real camera makes of a body: every joint trembles, and a wrist or
/// an ankle is lost now and then, for a few frames.
struct Shaky {
    rng: Rng,
    lost: [u32; Joint::COUNT],
}

impl Shaky {
    fn see(&mut self, mut body: Body) -> Body {
        for (joint, lost) in body.joints.iter_mut().zip(&mut self.lost) {
            let far = if self.rng.unit() < 0.01 { 0.15 } else { 0.03 } * 140.0;
            if let Some(at) = joint {
                *at = (at.0 + self.rng.range(-far, far), at.1 + self.rng.range(-far, far));
            }
            if *lost > 0 {
                *lost -= 1;
                *joint = None;
            }
        }
        for often_lost in [Joint::LeftWrist, Joint::RightWrist, Joint::LeftAnkle, Joint::RightAnkle] {
            if self.rng.unit() < 0.03 {
                self.lost[often_lost as usize] = 1 + self.rng.below(5) as u32;
            }
        }
        body
    }
}

#[test]
fn a_child_who_copies_roughly_and_is_often_late_still_gets_most_poses() {
    let share = |level: Level, sloppy: f32, late: f64, uneven: f64| {
        let (mut got, mut of) = (0, 0);
        for seed in 1..=6u64 {
            let mut host = Host::new(level, song([96.0, 110.0, 124.0][seed as usize % 3]));
            let mut child = Dancer::new(700.0, 400.0, 140.0, seed * 31).sloppy(sloppy).late(late).uneven(uneven);
            let mut camera = Shaky { rng: Rng::new(seed), lost: [0; Joint::COUNT] };
            host.round(|game, at| vec![camera.see(child.body(1, &game.poses(), at))]);
            got += host.game.standings()[0].1;
            of += host.game.plan().unwrap().slots.len() as u32;
        }
        println!("{level:?}, out by about {sloppy} degrees, {late} s late give or take {uneven}: {got} of {of} poses");
        got as f32 / of as f32
    };
    assert!(share(Level::Kids, 13.0, 0.2, 0.4) > 0.95);
    assert!(share(Level::Kids, 20.0, 0.3, 0.4) > 0.85);
    assert!(share(Level::Normal, 13.0, 0.15, 0.3) > 0.9);
    assert!(share(Level::Normal, 20.0, 0.15, 0.3) > 0.6);
    assert!(share(Level::Advanced, 8.0, 0.0, 0.2) > 0.9);
}

/// Somebody waving their arms about, who takes no notice of the poses.
#[derive(Clone, Copy, Debug)]
enum Waving {
    /// Round and round, or up and down, each arm at its own pace.
    Round,
    /// From one thing to another, with a stop at each.
    Stopping,
    /// Up and down with both arms, like jumping jacks.
    Flapping,
}

#[test]
fn waving_your_arms_about_collects_hardly_any_poses() {
    for level in Level::ALL {
        for how in [Waving::Round, Waving::Stopping, Waving::Flapping] {
            let (mut got, mut of, mut score) = (0, 0, 0);
            for seed in 1..=8u64 {
                let mut rng = Rng::new(seed * 7919);
                let mut host = Host::new(level, song([95.0, 112.0, 126.0, 104.0][seed as usize % 4]));
                let paces: [f32; 4] = std::array::from_fn(|_| rng.range(0.5, 1.4));
                let (mut from, mut to, mut started, mut moving, mut stop) = (AT_REST, AT_REST, 0.0, 0.3, 0.2);
                host.round(|_, at| {
                    let mut limbs = AT_REST;
                    let turn = |i: usize| ((at as f32 * paces[i] + i as f32 * 0.3) * std::f32::consts::TAU).sin();
                    match how {
                        Waving::Round => {
                            (limbs[0], limbs[2]) = (180.0 + 85.0 * turn(0), 85.0 * turn(1));
                            (limbs[1], limbs[3]) = (limbs[0] + 60.0 * turn(2), limbs[2] + 60.0 * turn(3));
                        }
                        Waving::Flapping => {
                            (limbs[0], limbs[2]) = (180.0 - 80.0 * turn(0), 80.0 * turn(0));
                            (limbs[1], limbs[3]) = (limbs[0], limbs[2]);
                        }
                        Waving::Stopping => {
                            if at > started + moving + stop {
                                (from, to, started) = (to, POSES[rng.below(ARM_POSES)].limbs(), at);
                                (moving, stop) = (rng.range(0.3, 0.8) as f64, rng.range(0.0, 0.6) as f64);
                            }
                            let through = ((at - started) / moving).clamp(0.0, 1.0) as f32;
                            limbs = std::array::from_fn(|i| from[i] + ((to[i] - from[i] + 180.0).rem_euclid(360.0) - 180.0) * through);
                        }
                    }
                    vec![body_in_pose(1, 700.0, 400.0, 140.0, limbs)]
                });
                got += host.game.standings()[0].1;
                score += host.game.standings()[0].0;
                of += host.game.plan().unwrap().slots.len() as u32;
            }
            let share = got as f32 / of as f32;
            println!("{how:?} on {level:?}: {got} of {of} poses, {} points", score / 8);
            assert!(share < 0.15 && score / 8 < FULL_SCORE / 10, "{how:?} on {level:?}: {got} of {of}, {} points", score / 8);
        }
    }
}

#[test]
fn poses_that_use_the_legs_come_only_while_feet_are_in_view() {
    let uses_legs = |feet: bool| {
        let mut host = Host::new(Level::Normal, song(120.0));
        let mut one = dancer(0.5);
        let mut any = false;
        host.round(|game, at| {
            any |= game.round.as_ref().is_some_and(|round| round.shown.iter().any(|pose| pose.legs.is_some()));
            let mut body = one.body(1, &game.poses(), at);
            if !feet {
                [Joint::LeftAnkle, Joint::RightAnkle].map(|joint| body.joints[joint as usize] = None);
            }
            vec![body]
        });
        // Either way there is a whole dance to do, and it can all be done.
        assert_eq!(host.game.standings()[0].1 as usize, host.game.plan().unwrap().slots.len());
        any
    };
    assert!(uses_legs(true));
    assert!(!uses_legs(false));
}

#[test]
fn the_camera_and_its_delay_are_allowed_for() {
    // Exactly on the beat, seen a tenth of a second late, is still on it.
    let mut host = Host::new(Level::Advanced, song(120.0));
    let mut one = dancer(0.5).late(0.0);
    host.round(|game, at| vec![one.body(1, &game.poses(), at)]);
    let arrived = host.game.arrivals()[0].unwrap();
    assert!((-0.2..0.05).contains(&arrived), "got there {arrived} s after the beat");
}

#[test]
fn a_count_leads_to_each_pose_and_every_sound_is_on_a_beat() {
    let mut host = Host::new(Level::Kids, song(112.0));
    host.round(|_, _| Vec::new());
    let plan = host.game.plan().unwrap();
    let beats = &host.music.song.as_ref().unwrap().beats.beats;
    assert_eq!(host.cues.len(), plan.slots.len() * 4, "three, two, one, and the pose");
    assert!(host.cues.iter().all(|(at, _)| beats.iter().any(|beat| (beat - at).abs() < 1e-9)));
    for slot in &plan.slots {
        assert!(host.cues.iter().any(|(at, sfx)| *at == beats[slot.beat] && sfx.wave == Wave::Noise));
    }
}

#[test]
fn whoever_only_walks_past_is_not_a_player() {
    let mut host = Host::new(Level::Kids, song(112.0));
    let mut one = dancer(0.3);
    host.round(|game, at| {
        let mut people = vec![one.body(1, &game.poses(), at)];
        let across = at as f32 * 250.0 - 1500.0;
        if (0.0..W).contains(&across) {
            people.push(body_in_pose(2, across, 400.0, 140.0, AT_REST));
        }
        people
    });
    // One player: the score is theirs, and is kept.
    assert_eq!(host.game.standings().len(), 1);
    assert_eq!(host.game.shell.scores.best(), Some(host.game.standings()[0].0));
}

#[test]
fn an_empty_room_ends_with_nothing() {
    let mut host = Host::new(Level::Normal, song(112.0));
    host.round(|_, _| Vec::new());
    assert!(matches!(host.game.shell.phase, Phase::Over { .. }) && host.game.standings().is_empty());
}

#[test]
fn a_round_waits_for_its_song_and_goes_back_if_it_cannot_be_had() {
    let mut host = Host::new(Level::Normal, song(112.0));
    let song = host.music.song.take();
    host.step(|_| {});
    host.music.job = Job::Loading;
    host.step(|input| input.confirm = true);
    assert!(host.game.in_play() && host.game.plan().is_none());
    (host.music.song, host.music.job) = (song.clone(), Job::None);
    host.step(|_| {});
    assert!(host.game.plan().is_some());

    let mut host = Host::new(Level::Normal, self::song(112.0));
    (host.music.song, host.music.job) = (None, Job::Loading);
    host.step(|input| input.confirm = true);
    host.music.job = Job::Failed("It is gone.".into());
    host.step(|_| {});
    assert!(!host.game.in_play());
}

#[test]
fn a_link_is_pasted_fetched_and_tried_again() {
    let mut host = Host::new(Level::Kids, song(112.0));
    host.step(|input| input.pasted = Some(" https://example.test/a \n".into()));
    assert_eq!(host.asks.last(), Some(&Ask::Fetch("https://example.test/a".into())));
    // While it is fetched the round cannot begin, but it can be called off.
    host.music.job = Job::Fetching(Some(0.4));
    host.step(|input| input.confirm = true);
    assert!(!host.game.in_play());
    host.click("CANCEL");
    assert_eq!(host.asks.last(), Some(&Ask::Cancel));
    host.music.job = Job::Failed("It did not work.".into());
    host.click("TRY AGAIN");
    assert_eq!(host.asks.last(), Some(&Ask::Fetch("https://example.test/a".into())));
}

#[test]
fn a_song_can_be_heard_with_clicks_and_its_beat_put_right() {
    let mut host = Host::new(Level::Kids, song(112.0));
    host.click("HEAR IT");
    assert!(host.music.playing);
    for _ in 0..600 {
        host.step(|_| {});
    }
    // A click on every beat heard so far, higher on the 1, and none twice.
    let beats = host.music.song.as_ref().unwrap().beats.clone();
    let clicked: Vec<f64> = host.cues.iter().map(|cue| cue.0).collect();
    assert!(clicked.len() >= 9 && clicked.windows(2).all(|pair| pair[1] > pair[0]), "{clicked:?}");
    assert!(clicked.iter().all(|at| beats.beats.contains(at)));

    host.click("HALF SPEED");
    assert!((host.music.song.as_ref().unwrap().beats.bpm() - 56.0).abs() < 0.01);
    host.click("MOVE THE 1");
    assert_eq!(host.music.song.as_ref().unwrap().beats.first, 1);
    host.click("LATER");
    assert!((host.music.song.as_ref().unwrap().beats.beats[0] - beats.beats[0] - 0.02).abs() < 1e-9);
}

#[test]
fn tapping_along_hands_the_taps_over_once_there_are_enough() {
    let mut host = Host::new(Level::Kids, song(120.0));
    host.click("TAP ALONG");
    assert!(host.music.playing);
    let mut taps = 0;
    for i in 0..60 * 18 {
        let tap = i % 60 == 30 && taps < 10;
        taps += tap as usize;
        host.step(|input| input.typed = tap.then_some('t'));
        assert!(!host.game.in_play());
    }
    let Some(Ask::Tapped(times)) = host.asks.iter().find(|ask| matches!(ask, Ask::Tapped(_))) else { panic!("{:?}", host.asks) };
    assert_eq!(times.len(), 10);
    assert!(times.windows(2).all(|pair| (pair[1] - pair[0] - 0.5).abs() < 0.01));

    // Space is a tap, and does not start the round.
    let mut host = Host::new(Level::Kids, song(120.0));
    host.click("TAP ALONG");
    host.step(|input| input.confirm = true);
    assert!(!host.game.in_play());
}

#[test]
fn everything_drawn_fits_in_what_the_renderer_takes() {
    let mut host = Host::new(Level::Advanced, song(140.0));
    let mut people: Vec<Dancer> = (0..4).map(|i| dancer(0.15 + 0.23 * i as f32)).collect();
    host.step(|input| input.confirm = true);
    let mut most = 0;
    for _ in 0..120 * 60 {
        let poses = host.game.poses();
        let bodies: Vec<Body> = people.iter_mut().enumerate().map(|(i, one)| one.body(i as u32 + 1, &poses, host.music.at - CAMERA)).collect();
        host.step(|input| input.bodies = bodies.clone());
        if (host.now * 10.0) as u64 % 5 == 0 {
            let mut g = Shapes::new(W, H);
            host.game.render(&mut g, &Input { bodies, music: host.music.clone(), ..Input::default() });
            most = most.max(g.len());
        }
    }
    assert!(most > 2_500 && most < 60_000, "{most} vertices");
}
