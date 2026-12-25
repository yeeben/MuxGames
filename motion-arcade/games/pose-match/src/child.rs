//! Stand-in people who are nothing like exact, for measuring how forgiving
//! the game is: a child who copies each pose badly, and people who are not
//! copying it at all. They are played through the real game, frame by frame,
//! as the camera would see them.

use super::*;
use arcade_sdk::poses::{AT_REST, body_in_pose};

const W: f32 = 1440.0;
const H: f32 = 900.0;
/// Screen frames a second, and how many of them one camera frame lasts.
const FPS: f32 = 60.0;
const SCREEN_PER_CAMERA: usize = 2;
/// Neck to hips, in pixels: a child far enough back for their feet to show.
const SIZE: f32 = 130.0;

/// Roughly a bell curve, about 0 and mostly within `spread` of it.
fn bell(rng: &mut Rng, spread: f32) -> f32 {
    (rng.unit() + rng.unit() + rng.unit() + rng.unit() - 2.0) * 1.73 * spread
}

/// The turn from one direction to another by the shorter way, -180 to 180.
fn turn(from: f32, to: f32) -> f32 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

fn part_way(from: Limbs, to: Limbs, share: f32) -> Limbs {
    std::array::from_fn(|i| from[i] + turn(from[i], to[i]) * share)
}

/// What the camera makes of a body: every joint jittering, a joint far out
/// now and then, wrists lost for up to a fifth of a second at a time and
/// other joints more rarely.
struct Camera {
    /// Camera frames each joint stays lost for.
    lost: [u32; Joint::COUNT],
    swing: [(f32, f32, f32); 8],
    lean: (f32, f32, f32),
}

impl Camera {
    fn new(rng: &mut Rng, sway: f32) -> Self {
        // How far, how fast and from where: limbs drift on their own, and
        // the whole body sways.
        let mut wave = |far: f32| (rng.range(0.3, 1.0) * far, rng.range(0.3, 1.0), rng.range(0.0, 6.28));
        Self { lost: [0; Joint::COUNT], swing: std::array::from_fn(|_| wave(sway)), lean: wave(sway) }
    }

    fn see(&mut self, rng: &mut Rng, limbs: Limbs, x: f32, now: f32) -> Body {
        let wave = |(far, speed, from): (f32, f32, f32)| far * (now * speed * 6.28 + from).sin();
        let limbs = std::array::from_fn(|i| limbs[i] + wave(self.swing[i]) + wave(self.lean));
        let mut body = body_in_pose(1, x, H * 0.4, SIZE, limbs);
        for joint in Joint::ALL {
            let i = joint as usize;
            // How often it is lost, and for how many camera frames at most.
            let (often, long) = match joint {
                Joint::LeftWrist | Joint::RightWrist => (0.03, 6),
                Joint::LeftElbow | Joint::RightElbow | Joint::LeftKnee | Joint::RightKnee => (0.01, 3),
                Joint::LeftAnkle | Joint::RightAnkle => (0.02, 4),
                _ => (0.0, 1),
            };
            if self.lost[i] > 0 {
                self.lost[i] -= 1;
            } else if rng.unit() < often {
                self.lost[i] = 1 + rng.below(long) as u32;
            }
            if self.lost[i] > 0 {
                body.joints[i] = None;
            } else if let Some(at) = &mut body.joints[i] {
                let off = SIZE * if rng.unit() < 0.01 { 0.15 } else { 0.025 };
                *at = (at.0 + bell(rng, off), at.1 + bell(rng, off));
            }
        }
        body
    }
}

/// How badly a child copies.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Copying {
    /// Every limb out by up to 20 degrees or so, and one arm limb by 25 to 35.
    Roughly,
    /// Every limb out by up to 30, and two of the limbs by 35 to 45.
    Badly,
}

/// A child's try at a pose: every limb out by an amount of its own. Arms
/// droop more often than not, legs go only part of the way.
fn attempt(rng: &mut Rng, pose: &Pose, how: Copying) -> Limbs {
    let wanted = pose.limbs();
    let (droop, spread, far, big) = match how {
        Copying::Roughly => ((0.0, 18.0), 6.0, (25.0, 35.0), 1),
        Copying::Badly => ((4.0, 24.0), 8.0, (35.0, 45.0), 2),
    };
    let mut limbs = wanted;
    // Down is 270; an arm straight up droops outwards.
    let down = |i: usize| {
        let by = turn(wanted[i], 270.0);
        if by.abs() > 170.0 { if i < 2 { 1.0 } else { -1.0 } } else { by.signum() }
    };
    for i in 0..4 {
        limbs[i] += down(i) * rng.range(droop.0, droop.1) + bell(rng, spread);
    }
    if pose.legs.is_some() {
        for i in 4..8 {
            let moved = turn(AT_REST[i], wanted[i]);
            let share = if moved.abs() < 15.0 { 1.0 } else if how == Copying::Badly { rng.range(0.5, 0.95) } else { rng.range(0.7, 1.0) };
            limbs[i] = AT_REST[i] + moved * share + bell(rng, spread);
        }
    }
    // The limbs that are well out: arms, or the shin of a bent leg.
    let mut choices = vec![0, 1, 2, 3];
    if pose.legs.is_some_and(|legs| turn(legs[2], legs[3]).abs() > 15.0) {
        choices.push(7);
    }
    for _ in 0..big {
        let i = choices.swap_remove(rng.below(choices.len()));
        // An arm that hangs low in the pose is as likely to be out upwards.
        let droops = if turn(wanted[i], 270.0).abs() < 60.0 { 0.5 } else { 0.75 };
        let way = if rng.unit() < droops { down(i) } else { -down(i) };
        limbs[i] = wanted[i] + way * rng.range(far.0, far.1);
    }
    limbs
}

/// Whether a pose is balanced on one leg.
fn on_one_leg(pose: &Pose) -> bool {
    ["TREE", "ON ONE LEG", "SIDE KICK", "LETTER K", "FLAMINGO", "STORK", "AIRPLANE", "LETTER B"].contains(&pose.name)
}

/// A game with this pose up and nobody but one person in view.
fn game_at(level: Level, pose: usize) -> PoseMatch {
    let mut game = PoseMatch::new(false, 1);
    let still = |confirm| Input { level, confirm, dt: 1.0 / FPS, bodies: vec![body_in_pose(1, W * 0.4, H * 0.4, SIZE, AT_REST)], ..Default::default() };
    game.update(&still(true), W, H, &mut Out::default());
    while game.target().is_none() {
        game.update(&still(false), W, H, &mut Out::default());
    }
    (game.order, game.index) = (vec![pose; ROUND_POSES], 0);
    game
}

/// Plays one pose for up to `seconds` with a person whose limbs and place
/// across the screen at each moment are given by `person`. Returns the
/// seconds at which they matched it, if they did.
fn play(level: Level, pose: usize, seconds: f32, sway: f32, rng: &mut Rng, mut person: impl FnMut(f32, &mut Rng) -> (Limbs, f32)) -> Option<f32> {
    let mut game = game_at(level, pose);
    let mut camera = Camera::new(rng, sway);
    let mut body = Vec::new();
    for frame in 0..(seconds * FPS) as usize {
        let now = frame as f32 / FPS;
        if frame % SCREEN_PER_CAMERA == 0 {
            let (limbs, x) = person(now, rng);
            body = vec![camera.see(rng, limbs, x, now)];
        }
        game.update(&Input { level, dt: 1.0 / FPS, bodies: body.clone(), ..Default::default() }, W, H, &mut Out::default());
        if let Some(at) = game.players.seats[0].data.matched {
            return Some(at);
        }
        if game.index > 0 || !matches!(game.stage, Stage::Posing(_)) {
            break;
        }
    }
    None
}

/// One try at a pose: a second to look at it, a moment to get there, and
/// five seconds of holding it. A balance is held for a second or two, then
/// the foot goes down for a moment. Whether it counted.
fn child_gets(level: Level, pose: usize, how: Copying, rng: &mut Rng) -> bool {
    let limbs = attempt(rng, &POSES[pose], how);
    let (moving, up, down) = (rng.range(0.4, 0.8), rng.range(0.7, 2.0), rng.range(0.6, 1.0));
    play(level, pose, 6.0 + moving, 6.0, rng, |now, _| {
        let mut at = part_way(AT_REST, limbs, ((now - 1.0) / moving).clamp(0.0, 1.0));
        let held = now - 1.0 - moving;
        if on_one_leg(&POSES[pose]) && held > 0.0 && held % (up + down) > up {
            at[4..].copy_from_slice(&AT_REST[4..]);
        }
        (at, W * 0.4)
    })
    .is_some()
}

/// People who are not copying the pose.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Idle {
    /// Standing with their arms at their sides.
    Still,
    /// The same with both arms held a little out, 8 to 20 degrees.
    ArmsOut,
    /// Both hands at the waist. Not tried against HANDS ON HIPS, which it is.
    AtTheWaist,
    /// One hand at the head, now and then, the other arm down. Not tried
    /// against SALUTE and LETTER P, which it is.
    Scratching,
    /// Walking to and fro, arms and legs swinging.
    Walking,
    /// Going from pose to pose, none of them the one on screen or like it,
    /// stopping a moment at each.
    Passing,
}

const IDLERS: [Idle; 6] = [Idle::Still, Idle::ArmsOut, Idle::AtTheWaist, Idle::Scratching, Idle::Walking, Idle::Passing];

/// Whether somebody not copying the pose was given it all the same, in the
/// whole time that it was up. `None` if this kind of person is not tried
/// against this pose.
fn idler_gets(level: Level, pose: usize, who: Idle, rng: &mut Rng) -> Option<bool> {
    if [(Idle::AtTheWaist, "HANDS ON HIPS"), (Idle::Scratching, "SALUTE"), (Idle::Scratching, "LETTER P")].contains(&(who, POSES[pose].name)) {
        return None;
    }
    let mut stance = AT_REST;
    for i in 4..8 {
        stance[i] += bell(rng, 4.0);
    }
    for (side, way) in [(0, -1.0), (2, 1.0)] {
        let (upper, fore) = match who {
            Idle::ArmsOut => (rng.range(8.0, 20.0), rng.range(-15.0, 20.0)),
            Idle::AtTheWaist => (rng.range(30.0, 55.0), rng.range(-45.0, -20.0)),
            _ => (rng.range(0.0, 9.0), rng.range(-8.0, 6.0)),
        };
        (stance[side], stance[side + 1]) = (270.0 + way * upper, 270.0 + way * fore);
    }
    let side = rng.below(2) * 2;
    let (elbow, hand, step) = (rng.range(20.0, 80.0), rng.range(110.0, 160.0), rng.range(0.7, 1.2));
    // The stops of somebody passing through: poses well away from this one,
    // and standing at rest between them.
    let used = if POSES[pose].legs.is_some() { 8 } else { 4 };
    let away = |other: &Pose| (0..used).map(|i| turn(POSES[pose].limbs()[i], other.limbs()[i]).abs()).sum::<f32>() / used as f32;
    let stops: Vec<Limbs> = POSES.iter().filter(|other| away(other) > 50.0).map(Pose::limbs).chain([AT_REST; 8]).collect();
    let (mut from, mut to, mut started, mut moving, mut stop) = (stance, stance, 0.0, 0.1, 0.5);
    let seconds = tuning(level).seconds;
    let matched = play(level, pose, seconds, if who == Idle::Still { 2.5 } else { 4.0 }, rng, |now, rng| {
        let mut at = stance;
        let mut x = W * 0.4;
        match who {
            Idle::Scratching if now % 3.0 > 1.0 => {
                let way = if side == 0 { 1.0 } else { -1.0 };
                let middle = if side == 0 { 180.0 } else { 0.0 };
                at[side] = middle - way * elbow;
                at[side + 1] = middle - way * hand + 8.0 * (now * 18.0).sin();
            }
            Idle::Walking => {
                let swing = (now * step * 6.28).sin();
                x = W * (0.4 + 0.15 * (now * 0.8).sin());
                for (i, far) in [(0, 14.0), (1, 24.0), (2, 14.0), (3, 24.0), (4, 16.0), (6, 16.0)] {
                    at[i] += far * if i == 0 || i == 1 || i == 6 { swing } else { -swing };
                }
                at[5] += 35.0 * swing.max(0.0);
                at[7] += 35.0 * (-swing).max(0.0);
            }
            Idle::Passing => {
                if now >= started + moving + stop {
                    (from, to, started) = (to, stops[rng.below(stops.len())], now);
                    (moving, stop) = (rng.range(0.35, 0.9), rng.range(0.2, 1.0));
                }
                at = part_way(from, to, ((now - started) / moving).min(1.0));
            }
            _ => {}
        }
        (at, x)
    });
    Some(matched.is_some())
}

/// Of `tries` tries at each pose, the share that counted, pose by pose.
fn shares(tries: usize, one: impl Fn(usize, &mut Rng) -> Option<bool> + Sync) -> Vec<Option<f32>> {
    let share = &|pose: usize| {
        let mut rng = Rng::new(0x5EED + 7919 * pose as u64);
        let got: Vec<bool> = (0..tries).filter_map(|_| one(pose, &mut rng)).collect();
        (!got.is_empty()).then(|| got.iter().filter(|&&got| got).count() as f32 / got.len() as f32)
    };
    std::thread::scope(|threads| {
        let running: Vec<_> = (0..POSES.len()).map(|pose| threads.spawn(move || share(pose))).collect();
        running.into_iter().map(|thread| thread.join().unwrap()).collect()
    })
}

fn mean(shares: &[Option<f32>]) -> f32 {
    let known: Vec<f32> = shares.iter().flatten().copied().collect();
    known.iter().sum::<f32>() / known.len() as f32
}

#[test]
fn a_child_gets_nearly_every_pose_on_kids_and_most_on_normal() {
    let got = |level, how| shares(60, |pose, rng| Some(child_gets(level, pose, how, rng)));
    for (level, how, least) in [
        (Level::Kids, Copying::Roughly, 0.97),
        (Level::Normal, Copying::Roughly, 0.97),
        (Level::Advanced, Copying::Roughly, 0.95),
        (Level::Kids, Copying::Badly, 0.93),
        (Level::Normal, Copying::Badly, 0.87),
    ] {
        let got = got(level, how);
        assert!(mean(&got) > least, "{how:?} on {level:?}: {got:?}");
        // No pose is left out: even the hardest is there more often than not.
        assert!(got.iter().flatten().all(|&share| share > 0.45), "{how:?} on {level:?}: {got:?}");
    }
    // Advanced is still the hard one.
    assert!(mean(&got(Level::Advanced, Copying::Badly)) < 0.25);
}

#[test]
fn hardly_anyone_is_given_a_pose_they_are_not_copying() {
    for (who, level) in IDLERS.into_iter().flat_map(|who| Level::ALL.map(|level| (who, level))) {
        let given = shares(25, |pose, rng| idler_gets(level, pose, who, rng));
        let most = if who == Idle::Still { 0.0 } else { 0.015 };
        assert!(mean(&given) <= most, "{who:?} on {level:?}: {given:?}");
    }
}

/// The measurements themselves, in full:
/// `cargo test --release -p pose-match -- --ignored --nocapture`
#[test]
#[ignore = "prints how forgiving the game is, over many tries; it takes a while"]
fn print_how_forgiving_the_game_is() {
    let percent = |share: f32| format!("{:5.1}", share * 100.0);
    println!("Poses a stand-in child gets, in percent of 400 tries each: {:?}", Level::ALL);
    let got: Vec<Vec<Option<f32>>> = [Copying::Roughly, Copying::Badly]
        .into_iter()
        .flat_map(|how| Level::ALL.map(|level| shares(400, |pose, rng| Some(child_gets(level, pose, how, rng)))))
        .collect();
    println!("{:18}|      roughly      |       badly", "");
    for (i, pose) in POSES.iter().enumerate() {
        let line: Vec<String> = got.iter().map(|g| percent(g[i].unwrap())).collect();
        println!("{:18}| {} | {}", pose.name, line[..3].join(" "), line[3..].join(" "));
    }
    let line: Vec<String> = got.iter().map(|g| percent(mean(g))).collect();
    println!("{:18}| {} | {}", "ALL", line[..3].join(" "), line[3..].join(" "));

    println!("Poses given to somebody not copying them, in percent of 100 whole poses each");
    for who in IDLERS {
        for level in Level::ALL {
            let given = shares(100, |pose, rng| idler_gets(level, pose, who, rng));
            let worst: Vec<String> = POSES.iter().zip(&given).filter(|(_, g)| g.is_some_and(|g| g > 0.0)).map(|(p, g)| format!("{} {:.0}", p.name, g.unwrap() * 100.0)).collect();
            println!("{:12} {:9} {}   {}", format!("{who:?}"), format!("{level:?}"), percent(mean(&given)), worst.join(", "));
        }
    }
}
