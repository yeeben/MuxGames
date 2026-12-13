//! The framing check: the screen between picking a game and playing it. It
//! gets the players into shot and enrols them, as the design doc describes:
//!
//! - Each player raises both hands inside the dashed area.
//! - A checklist says what is wrong: hands missing, too near or too far, or
//!   the room too dark.
//! - When everything is right a 3-second count runs, and then the game starts
//!   knowing how big each player's hands look. Hands that are not a player's
//!   are ringed in grey and ignored.
//!
//! Return skips the check, for when you just want to play with the keyboard.

use crate::players::Players;
use arcade_sdk::{Shapes, rgb};
use arcade_sdk::{DwellButton, HandPose, Input, Out, draw_pointer};
use arcade_sdk::ui::{self, AMBER, CYAN, DIM, GREEN, INK, MUTED, PANEL, PAPER, PLAYER_COLORS};

/// The dashed play area is inset this far from each edge, as a share of the screen.
const MARGIN: f32 = 0.07;
/// A hand, wrist to knuckle, bigger than this share of the screen height is too near.
const TOO_NEAR: f32 = 0.17;
/// And smaller than this is too far away.
const TOO_FAR: f32 = 0.04;
/// The camera picture's average brightness (0 to 1) under which the room is too dark.
const TOO_DARK: f32 = 0.12;
const COUNT_SECONDS: f32 = 3.0;
/// A check may fail for this long without restarting the count.
const GRACE: f32 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Distance {
    Good,
    TooNear,
    TooFar,
}

/// How one player is doing against the checklist.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Check {
    hands: usize,
    inside: bool,
    distance: Distance,
    /// Their hands' average size in pixels, 0 if unknown.
    size: f32,
}

impl Check {
    fn passes(&self) -> bool {
        self.hands == 2 && self.inside && self.distance == Distance::Good
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    Stay,
    /// Start the game with these players.
    Start(Players),
    /// Back to the library.
    Back,
}

pub struct Framing {
    title: String,
    most_players: u8,
    count: u8,
    choose: [DwellButton; 2],
    checks: [Check; 2],
    light_ok: bool,
    /// Counts down once everything passes.
    left: f32,
    failing_for: f32,
    /// Hands that are a player's: (hand, player). Kept for drawing.
    mine: Vec<(HandPose, u8)>,
    ignored: Vec<HandPose>,
}

impl Framing {
    /// `most_players` is how many the game can take: 1 or 2.
    pub fn new(title: &str, most_players: u8) -> Self {
        let none = Check { hands: 0, inside: true, distance: Distance::Good, size: 0.0 };
        Self {
            title: title.to_string(),
            most_players: most_players.clamp(1, 2),
            count: 1,
            choose: [DwellButton::new(), DwellButton::new()],
            checks: [none; 2],
            light_ok: true,
            left: COUNT_SECONDS,
            failing_for: 0.0,
            mine: Vec::new(),
            ignored: Vec::new(),
        }
    }

    /// `input` carries every hand in view, not yet sorted into players.
    /// `brightness` is the camera picture's, 0 to 1, or `None` if unknown.
    /// `back` is the Esc key.
    pub fn update(&mut self, input: &Input, brightness: Option<f32>, back: bool, w: f32, h: f32, out: &mut Out) -> Outcome {
        let u = h / 900.0;
        if back {
            return Outcome::Back;
        }
        if self.most_players == 2 {
            self.choose[0].place(w / 2.0 - 330.0 * u, h - 150.0 * u, 320.0 * u, 90.0 * u);
            self.choose[1].place(w / 2.0 + 10.0 * u, h - 150.0 * u, 320.0 * u, 90.0 * u);
            for (i, button) in self.choose.iter_mut().enumerate() {
                let wanted = i as u8 + 1;
                if (button.update(input) || input.typed == char::from_digit(wanted as u32, 10)) && self.count != wanted {
                    self.count = wanted;
                    self.left = COUNT_SECONDS;
                    out.sounds.extend(ui::sfx_select());
                }
            }
        }

        // Sort the hands into players the same way the game will: by side,
        // and nearest the camera first.
        let players = Players { count: self.count, sizes: [0.0; 2] };
        let (mut cursors, mut hands) = (Vec::new(), input.hands.clone());
        self.ignored = players.assign(&mut cursors, &mut hands, w, h);
        self.mine = hands.into_iter().map(|hand| { let player = hand.player; (hand, player) }).collect();

        let (left, right, top, bottom) = (MARGIN * w, (1.0 - MARGIN) * w, MARGIN * h, (1.0 - MARGIN) * h);
        for player in 0..2 {
            let theirs: Vec<&HandPose> = self.mine.iter().filter(|(_, p)| *p == player as u8).map(|(hand, _)| hand).collect();
            let sizes: Vec<f32> = theirs.iter().map(|hand| hand.size).filter(|&size| size > 0.0).collect();
            let size = if sizes.is_empty() { 0.0 } else { sizes.iter().sum::<f32>() / sizes.len() as f32 };
            self.checks[player] = Check {
                hands: theirs.len(),
                inside: theirs.iter().all(|hand| hand.center.0 > left && hand.center.0 < right && hand.center.1 > top && hand.center.1 < bottom),
                distance: match size / h {
                    share if share > TOO_NEAR => Distance::TooNear,
                    share if share > 0.0 && share < TOO_FAR => Distance::TooFar,
                    _ => Distance::Good,
                },
                size,
            };
        }
        self.light_ok = brightness.is_none_or(|level| level >= TOO_DARK);

        let enrolled = || {
            let mut sizes = [0.0; 2];
            for player in 0..self.count as usize {
                sizes[player] = self.checks[player].size / h;
            }
            Players { count: self.count, sizes }
        };
        // Return starts at once, ready or not.
        if input.confirm {
            out.sounds.extend(ui::sfx_select());
            return Outcome::Start(enrolled());
        }
        let ready = self.light_ok && self.checks[..self.count as usize].iter().all(Check::passes);
        if ready {
            self.failing_for = 0.0;
            let before = self.left.ceil();
            self.left -= input.dt;
            if self.left <= 0.0 {
                out.sounds.extend(ui::sfx_select());
                return Outcome::Start(enrolled());
            }
            if self.left.ceil() < before {
                out.play(ui::sfx_tick());
            }
        } else {
            self.failing_for += input.dt;
            if self.failing_for > GRACE {
                self.left = COUNT_SECONDS;
            }
        }
        Outcome::Stay
    }

    /// What the checklist says about hands, and whether that line passes.
    fn hands_line(&self) -> (String, bool) {
        for player in 0..self.count as usize {
            let name = if self.count == 2 { format!("PLAYER {}: ", player + 1) } else { String::new() };
            match self.checks[player].hands {
                0 => return (format!("{name}RAISE BOTH HANDS"), false),
                1 => return (format!("{name}RAISE YOUR OTHER HAND TOO"), false),
                _ => {}
            }
        }
        (if self.count == 2 { "ALL FOUR HANDS UP".into() } else { "BOTH HANDS UP".into() }, true)
    }

    fn position_line(&self) -> (String, bool) {
        for player in 0..self.count as usize {
            let check = &self.checks[player];
            let name = if self.count == 2 { format!("PLAYER {}: ", player + 1) } else { String::new() };
            if check.hands == 0 {
                continue;
            }
            if check.distance == Distance::TooNear {
                return (format!("{name}STEP BACK A LITTLE"), false);
            }
            if check.distance == Distance::TooFar {
                return (format!("{name}COME CLOSER"), false);
            }
            if !check.inside {
                return (format!("{name}KEEP YOUR HANDS INSIDE THE DASHED AREA"), false);
            }
        }
        let seen = self.checks[..self.count as usize].iter().any(|check| check.hands > 0);
        (if seen { "GOOD DISTANCE".into() } else { "STAND AN ARM'S LENGTH OR MORE AWAY".into() }, seen)
    }

    pub fn render(&self, g: &mut Shapes, input: &Input) {
        let (w, h, u) = (g.w, g.h, g.unit());
        g.rect(0.0, 0.0, w, h, rgb(0x080A0E, 0.25));

        // The dashed play area, and the line between two players.
        let (left, right, top, bottom) = (MARGIN * w, (1.0 - MARGIN) * w, MARGIN * h, (1.0 - MARGIN) * h);
        let dash = rgb(PAPER, 0.7);
        let (long, gap, thick) = (26.0 * u, 18.0 * u, 4.0 * u);
        let mut x = left;
        while x < right {
            let length = long.min(right - x);
            g.rect(x, top - thick / 2.0, length, thick, dash);
            g.rect(x, bottom - thick / 2.0, length, thick, dash);
            x += long + gap;
        }
        let mut y = top;
        while y < bottom {
            let length = long.min(bottom - y);
            g.rect(left - thick / 2.0, y, thick, length, dash);
            g.rect(right - thick / 2.0, y, thick, length, dash);
            if self.count == 2 {
                g.rect(w / 2.0 - thick / 2.0, y, thick, length, rgb(PAPER, 0.4));
            }
            y += long + gap;
        }
        if self.count == 2 {
            for player in 0..2 {
                let cx = w * (0.25 + 0.5 * player as f32);
                g.text_centered(cx, top + 236.0 * u, 3.5 * u, &format!("PLAYER {}", player + 1), rgb(PLAYER_COLORS[player], 1.0));
            }
        }

        // Every hand in view: the players' ringed in colour, the rest in grey.
        for (hand, player) in &self.mine {
            let color = if self.count == 2 { PLAYER_COLORS[*player as usize % 2] } else { GREEN };
            let r = hand.size.max(48.0 * u);
            g.arc(hand.center.0, hand.center.1, r, 6.0 * u, 1.0, rgb(color, 1.0));
            g.circle(hand.center.0, hand.center.1, 8.0 * u, rgb(color, 1.0));
        }
        for hand in &self.ignored {
            let r = hand.size.max(36.0 * u);
            g.arc(hand.center.0, hand.center.1, r, 4.0 * u, 1.0, rgb(DIM, 0.9));
            g.text_centered(hand.center.0, hand.center.1 + r + 8.0 * u, 2.0 * u, "IGNORED", rgb(DIM, 1.0));
        }

        // Heading and checklist, across the top, clear of where hands are raised.
        let panel_w = (right - left - 60.0 * u).min(1100.0 * u);
        let px = w / 2.0 - panel_w / 2.0;
        g.rrect(px, top + 18.0 * u, panel_w, 196.0 * u, 22.0 * u, rgb(PANEL, 0.86));
        g.text(px + 30.0 * u, top + 36.0 * u, 2.2 * u, "FRAMING CHECK", rgb(CYAN, 1.0));
        g.text_right(px + panel_w - 30.0 * u, top + 36.0 * u, 2.2 * u, &self.title, rgb(MUTED, 1.0));
        let light = if self.light_ok { ("ENOUGH LIGHT".to_string(), true) } else { ("TOO DARK: TURN ON A LIGHT".to_string(), false) };
        for (row, (label, (line, ok))) in [("HANDS", self.hands_line()), ("POSITION", self.position_line()), ("LIGHT", light)].into_iter().enumerate() {
            let y = top + (74.0 + 44.0 * row as f32) * u;
            g.circle(px + 44.0 * u, y + 10.0 * u, 10.0 * u, rgb(if ok { GREEN } else { AMBER }, 1.0));
            g.text(px + 74.0 * u, y, 2.8 * u, label, rgb(MUTED, 1.0));
            g.text(px + 250.0 * u, y, 2.8 * u, &line, rgb(if ok { PAPER } else { AMBER }, 1.0));
        }

        // The count, once everything passes.
        if self.left < COUNT_SECONDS {
            g.circle(w / 2.0, h * 0.62, 120.0 * u, rgb(PANEL, 0.8));
            g.arc(w / 2.0, h * 0.62, 108.0 * u, 12.0 * u, 1.0 - self.left / COUNT_SECONDS, rgb(GREEN, 1.0));
            g.text_centered(w / 2.0, h * 0.62 - 70.0 * u, 20.0 * u, &format!("{}", self.left.ceil().max(1.0) as u32), rgb(PAPER, 1.0));
        } else {
            g.text_centered(w / 2.0, bottom - 190.0 * u, 2.6 * u, "THE GAME STARTS WHEN ALL THREE ARE GREEN", rgb(PAPER, 0.9));
        }

        if self.most_players == 2 {
            for (i, button) in self.choose.iter().enumerate() {
                let label = if i == 0 { "1 PLAYER" } else { "2 PLAYERS" };
                if self.count == i as u8 + 1 {
                    button.draw(g, label, CYAN, INK);
                } else {
                    button.draw_quiet(g, label);
                }
            }
        }
        let keys = if self.most_players == 2 { "1 OR 2 = PLAYERS   RETURN = START NOW   ESC = LIBRARY" } else { "RETURN = START NOW   ESC = LIBRARY" };
        g.text_centered(w / 2.0, h - 44.0 * u, 2.2 * u, keys, rgb(MUTED, 1.0));
        input.cursors.iter().for_each(|c| draw_pointer(g, c));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcade_sdk::Gesture;

    const W: f32 = 1440.0;
    const H: f32 = 900.0;
    const DT: f32 = 1.0 / 120.0;

    fn hand(id: u32, x: f32, size: f32) -> HandPose {
        HandPose { id, tips: Vec::new(), center: (x, 420.0), gesture: Gesture::OpenPalm, size, player: 0 }
    }

    fn frame(hands: Vec<HandPose>) -> Input {
        Input { dt: DT, hands, ..Default::default() }
    }

    /// Feeds the same hands for `seconds`; returns the first outcome that is not `Stay`.
    fn run(framing: &mut Framing, hands: &[HandPose], brightness: f32, seconds: f32) -> Outcome {
        for _ in 0..(seconds / DT).round() as usize {
            let outcome = framing.update(&frame(hands.to_vec()), Some(brightness), false, W, H, &mut Out::default());
            if outcome != Outcome::Stay {
                return outcome;
            }
        }
        Outcome::Stay
    }

    #[test]
    fn both_hands_up_for_three_seconds_starts_the_game_and_records_hand_size() {
        let mut framing = Framing::new("TEST", 1);
        let hands = [hand(1, 500.0, 90.0), hand(2, 900.0, 90.0)];
        assert_eq!(run(&mut framing, &hands, 0.4, 2.9), Outcome::Stay);
        assert_eq!(run(&mut framing, &hands, 0.4, 0.2), Outcome::Start(Players { count: 1, sizes: [0.1, 0.0] }));
    }

    #[test]
    fn one_hand_is_not_enough() {
        let mut framing = Framing::new("TEST", 1);
        assert_eq!(run(&mut framing, &[hand(1, 500.0, 90.0)], 0.4, 6.0), Outcome::Stay);
        assert_eq!(framing.hands_line(), ("RAISE YOUR OTHER HAND TOO".to_string(), false));
    }

    #[test]
    fn too_near_too_far_outside_and_too_dark_each_hold_the_count() {
        let good = [hand(1, 500.0, 90.0), hand(2, 900.0, 90.0)];
        let mut framing = Framing::new("TEST", 1);
        assert_eq!(run(&mut framing, &[hand(1, 500.0, 200.0), hand(2, 900.0, 200.0)], 0.4, 6.0), Outcome::Stay);
        assert_eq!(framing.position_line().0, "STEP BACK A LITTLE");
        assert_eq!(run(&mut framing, &[hand(1, 500.0, 20.0), hand(2, 900.0, 20.0)], 0.4, 6.0), Outcome::Stay);
        assert_eq!(framing.position_line().0, "COME CLOSER");
        assert_eq!(run(&mut framing, &[hand(1, 30.0, 90.0), hand(2, 900.0, 90.0)], 0.4, 6.0), Outcome::Stay);
        assert_eq!(framing.position_line().0, "KEEP YOUR HANDS INSIDE THE DASHED AREA");
        assert_eq!(run(&mut framing, &good, 0.05, 6.0), Outcome::Stay);
        assert!(!framing.light_ok);
        assert!(matches!(run(&mut framing, &good, 0.4, 3.2), Outcome::Start(_)));
    }

    #[test]
    fn dropping_a_hand_restarts_the_count_but_a_flicker_does_not() {
        let mut framing = Framing::new("TEST", 1);
        let hands = [hand(1, 500.0, 90.0), hand(2, 900.0, 90.0)];
        run(&mut framing, &hands, 0.4, 2.0);
        // One hand lost for a fifth of a second: the count holds.
        run(&mut framing, &hands[..1], 0.4, 0.2);
        assert!(framing.left < 1.1);
        // Lost for a full second: it starts again.
        run(&mut framing, &hands[..1], 0.4, 1.0);
        assert_eq!(framing.left, COUNT_SECONDS);
    }

    #[test]
    fn two_players_need_two_hands_each_on_their_own_side() {
        let mut framing = Framing::new("TEST", 2);
        let mut pick_two = frame(Vec::new());
        pick_two.typed = Some('2');
        framing.update(&pick_two, Some(0.4), false, W, H, &mut Out::default());
        assert_eq!(framing.count, 2);
        // Player 2 has only one hand up.
        let three = [hand(1, 250.0, 90.0), hand(2, 550.0, 90.0), hand(3, 1000.0, 72.0)];
        assert_eq!(run(&mut framing, &three, 0.4, 6.0), Outcome::Stay);
        assert_eq!(framing.hands_line().0, "PLAYER 2: RAISE YOUR OTHER HAND TOO");
        let four = [three[0].clone(), three[1].clone(), three[2].clone(), hand(4, 1200.0, 72.0)];
        assert_eq!(run(&mut framing, &four, 0.4, 3.2), Outcome::Start(Players { count: 2, sizes: [0.1, 0.08] }));
    }

    #[test]
    fn a_bystander_is_ignored_and_does_not_stop_the_count() {
        let mut framing = Framing::new("TEST", 1);
        // Two near hands and a small third one at the back of the room.
        let hands = [hand(1, 500.0, 90.0), hand(2, 900.0, 90.0), hand(3, 1250.0, 38.0)];
        assert!(matches!(run(&mut framing, &hands, 0.4, 3.2), Outcome::Start(_)));
        assert_eq!(framing.ignored.iter().map(|hand| hand.id).collect::<Vec<_>>(), vec![3]);
    }

    #[test]
    fn return_starts_at_once_and_esc_goes_back() {
        let mut framing = Framing::new("TEST", 1);
        let mut confirm = frame(Vec::new());
        confirm.confirm = true;
        assert_eq!(framing.update(&confirm, None, false, W, H, &mut Out::default()), Outcome::Start(Players::solo()));
        assert_eq!(framing.update(&frame(Vec::new()), None, true, W, H, &mut Out::default()), Outcome::Back);
    }
}
