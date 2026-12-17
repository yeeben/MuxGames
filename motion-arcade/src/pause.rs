//! Pausing a round, and "back" by hand. The design doc's rules:
//!
//! - If a player's hands are out of view for 2 seconds, the round pauses and
//!   says who should step back in. It carries on when they are back.
//! - An open palm held still for 1 second means "back": out of a round to the
//!   pause screen, and out of a game's menus to the library. Esc does the same.
//!
//! The host runs this around whichever game is loaded, so no game has to
//! handle pausing itself.

use arcade_sdk::{Shapes, rgb};
use arcade_sdk::{DwellButton, Gesture, Input, Out, draw_pointer};
use arcade_sdk::ui::{self, AMBER, CYAN, INK, MUTED, PAPER, PLAYER_COLORS};

/// A round pauses when a player's hands have been gone this long.
pub const AWAY_SECONDS: f32 = 2.0;
/// An open palm must be held still this long to mean "back".
pub const PALM_SECONDS: f32 = 1.0;
/// "Still" is within this share of the screen height of where the hold began.
const PALM_STILL: f32 = 0.05;
/// The count before a paused round carries on.
const RESUME_SECONDS: f32 = 2.0;

/// What the host should do with the game this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Carry on: update the game.
    Run,
    /// Paused: draw the game but do not update it.
    Hold,
    /// Leave the game for the library.
    Leave,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Off,
    /// A player's hands are out of view. `Some(n)` in a two-player round.
    Away(Option<u8>),
    /// The pause screen, opened on purpose.
    Menu,
    /// Counting down to carry on.
    Resuming(f32),
}

/// Notices an open palm held still.
struct PalmHold {
    hand: Option<u32>,
    start: (f32, f32),
    held: f32,
    /// False after it fires, until the palm is taken away.
    armed: bool,
    /// Seconds since an open palm was last seen.
    gone: f32,
    at: (f32, f32),
}

impl PalmHold {
    fn new() -> Self {
        Self { hand: None, start: (0.0, 0.0), held: 0.0, armed: true, gone: 1.0, at: (0.0, 0.0) }
    }

    /// The hold in progress must be let go and begun again.
    fn disarm(&mut self) {
        (self.armed, self.held) = (false, 0.0);
    }

    /// True on the frame a hold completes.
    fn update(&mut self, input: &Input, h: f32) -> bool {
        let open = |hand: &&arcade_sdk::HandPose| hand.gesture == Gesture::OpenPalm;
        let palm = input.hands.iter().filter(open).find(|hand| Some(hand.id) == self.hand).or(input.hands.iter().find(open));
        let Some(palm) = palm else {
            self.gone += input.dt;
            // A gesture can flicker for a frame; a real release takes longer.
            if self.gone > 0.25 {
                (self.armed, self.held, self.hand) = (true, 0.0, None);
            }
            return false;
        };
        self.gone = 0.0;
        self.at = palm.center;
        if !self.armed {
            return false;
        }
        let moved = (palm.center.0 - self.start.0).hypot(palm.center.1 - self.start.1);
        if self.hand != Some(palm.id) || moved > PALM_STILL * h {
            (self.hand, self.start, self.held) = (Some(palm.id), palm.center, 0.0);
        }
        self.held += input.dt;
        if self.held >= PALM_SECONDS {
            self.disarm();
            return true;
        }
        false
    }
}

pub struct Pauser {
    state: State,
    /// Seconds since each player's hands were last seen.
    away: [f32; 2],
    palm: PalmHold,
    was_in_play: bool,
    /// What an open palm would do right now, for the ring's label.
    palm_means: &'static str,
    resume: DwellButton,
    library: DwellButton,
}

impl Pauser {
    pub fn new() -> Self {
        Self {
            state: State::Off,
            away: [0.0; 2],
            palm: PalmHold::new(),
            was_in_play: false,
            palm_means: "",
            resume: DwellButton::new(),
            library: DwellButton::new(),
        }
    }

    #[cfg(test)]
    pub fn paused(&self) -> bool {
        self.state != State::Off
    }

    /// Call once a frame while a game is loaded, before updating it.
    /// `in_play` and `palm_pauses` are the game's own answers; `back` is the Esc key.
    pub fn update(&mut self, input: &Input, in_play: bool, palm_pauses: bool, back: bool, w: f32, h: f32, out: &mut Out) -> Step {
        let u = h / 900.0;
        if in_play != self.was_in_play {
            // A palm resting on START must not go on to pause the round it started.
            self.palm.disarm();
            self.was_in_play = in_play;
            self.away = [0.0; 2];
        }
        let palm_allowed = !in_play || palm_pauses || self.state == State::Menu;
        let palm = if palm_allowed { self.palm.update(input, h) } else { false };
        if !palm_allowed {
            self.palm.disarm();
        }
        self.palm_means = if in_play && self.state == State::Off { "PAUSE" } else { "BACK" };

        let players = input.players.clamp(1, 2) as usize;
        // In a game played with the whole body, anyone in view counts.
        let here = |player: usize| {
            input.cursors.iter().any(|c| c.player as usize == player)
                || input.hands.iter().any(|hand| hand.player as usize == player)
                || (player == 0 && !input.bodies.is_empty())
        };
        let everyone_here = (0..players).all(here);

        match self.state {
            State::Off => {
                if !in_play {
                    return if palm || back { Step::Leave } else { Step::Run };
                }
                for player in 0..players {
                    self.away[player] = if here(player) { 0.0 } else { self.away[player] + input.dt };
                }
                if let Some(missing) = (0..players).find(|&p| self.away[p] >= AWAY_SECONDS) {
                    self.state = State::Away((players == 2).then_some(missing as u8));
                    out.play(ui::sfx_tick());
                    return Step::Hold;
                }
                if palm || back {
                    self.state = State::Menu;
                    out.sounds.extend(ui::sfx_select());
                    return Step::Hold;
                }
                Step::Run
            }
            State::Away(_) => {
                if back {
                    self.state = State::Menu;
                } else if everyone_here {
                    self.state = State::Resuming(RESUME_SECONDS);
                } else if players == 2 {
                    // Say who is still missing.
                    self.state = State::Away((0..players).find(|&p| !here(p)).map(|p| p as u8));
                }
                Step::Hold
            }
            State::Menu => {
                self.resume.place(w / 2.0 - 190.0 * u, 470.0 * u, 380.0 * u, 110.0 * u);
                ui::place_back(&mut self.library, h);
                if self.library.update(input) || back || palm {
                    self.reset();
                    out.sounds.extend(ui::sfx_select());
                    return Step::Leave;
                }
                if self.resume.update(input) || input.confirm {
                    self.state = State::Resuming(RESUME_SECONDS);
                    out.sounds.extend(ui::sfx_select());
                }
                Step::Hold
            }
            State::Resuming(left) => {
                if back {
                    self.state = State::Menu;
                    return Step::Hold;
                }
                let before = left.ceil();
                let left = left - input.dt;
                if left <= 0.0 {
                    self.state = State::Off;
                    self.away = [0.0; 2];
                    self.palm.disarm();
                    return Step::Run;
                }
                if left.ceil() < before {
                    out.play(ui::sfx_tick());
                }
                self.state = State::Resuming(left);
                Step::Hold
            }
        }
    }

    /// Back to not paused, for when the game is left or changed.
    pub fn reset(&mut self) {
        self.state = State::Off;
        self.away = [0.0; 2];
        self.was_in_play = false;
        self.palm.disarm();
    }

    /// Draw over the game.
    pub fn render(&self, g: &mut Shapes, input: &Input) {
        let (w, h, u) = (g.w, g.h, g.unit());
        match self.state {
            State::Off => {}
            State::Away(who) => {
                g.rect(0.0, 0.0, w, h, rgb(0x080A0E, 0.72));
                g.text_centered(w / 2.0, 250.0 * u, 12.0 * u, "PAUSED", rgb(PAPER, 1.0));
                let (line, color) = match who {
                    Some(player) => (format!("PLAYER {}, STEP BACK INTO YOUR SIDE", player + 1), PLAYER_COLORS[player as usize % 2]),
                    None => ("STEP BACK INTO VIEW".to_string(), AMBER),
                };
                g.text_centered(w / 2.0, 400.0 * u, 4.0 * u, &line, rgb(color, 1.0));
                g.text_centered(w / 2.0, 470.0 * u, 2.5 * u, "THE ROUND CARRIES ON WHEN YOUR HANDS ARE BACK", rgb(MUTED, 1.0));
                g.text_centered(w / 2.0, 520.0 * u, 2.2 * u, "ESC = MORE CHOICES", rgb(ui::DIM, 1.0));
            }
            State::Menu => {
                g.rect(0.0, 0.0, w, h, rgb(0x080A0E, 0.72));
                g.text_centered(w / 2.0, 250.0 * u, 12.0 * u, "PAUSED", rgb(PAPER, 1.0));
                // The game's score sits in the corner the back button takes.
                g.rrect(-40.0 * u, -40.0 * u, 420.0 * u, 230.0 * u, 40.0 * u, rgb(0x0B0E13, 0.96));
                self.resume.draw(g, "RESUME", CYAN, INK);
                ui::draw_back(g, &self.library, "LIBRARY");
                g.text_centered(w / 2.0, 620.0 * u, 2.2 * u, "HOLD ON A BUTTON TO PRESS IT   RETURN = RESUME   ESC = LIBRARY", rgb(MUTED, 1.0));
                input.cursors.iter().for_each(|c| draw_pointer(g, c));
            }
            State::Resuming(left) => {
                g.rect(0.0, 0.0, w, h, rgb(0x080A0E, 0.4));
                g.text_centered(w / 2.0, 280.0 * u, 6.0 * u, "GET READY", rgb(PAPER, 1.0));
                g.text_centered(w / 2.0, 370.0 * u, 26.0 * u, &format!("{}", left.ceil().max(1.0) as u32), rgb(CYAN, 1.0));
            }
        }
        // A ring fills round an open palm as it is held.
        if self.palm.armed && self.palm.gone == 0.0 && self.palm.held > 0.2 {
            let (x, y) = self.palm.at;
            g.circle(x, y, 56.0 * u, rgb(0x080A0E, 0.5));
            g.arc(x, y, 48.0 * u, 8.0 * u, 1.0, rgb(0xFFFFFF, 0.3));
            g.arc(x, y, 48.0 * u, 8.0 * u, self.palm.held / PALM_SECONDS, rgb(AMBER, 1.0));
            g.text_centered(x, y - 7.0 * u, 2.0 * u, self.palm_means, rgb(PAPER, 1.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcade_sdk::{Cursor, HandPose};

    const W: f32 = 1440.0;
    const H: f32 = 900.0;
    const DT: f32 = 1.0 / 120.0;

    fn hand(player: u8, x: f32, gesture: Gesture) -> (Cursor, HandPose) {
        let id = 10 + player as u32;
        let pose = HandPose { id, tips: Vec::new(), center: (x, 450.0), gesture, size: 80.0, player };
        (Cursor { player, id, x, y: 450.0 }, pose)
    }

    fn frame(seen: Vec<(Cursor, HandPose)>, players: u8) -> Input {
        let (cursors, hands) = seen.into_iter().unzip();
        Input { dt: DT, cursors, hands, players, ..Default::default() }
    }

    /// Feeds the same frame for `seconds` and returns each distinct step, in order.
    fn run(pauser: &mut Pauser, input: &Input, in_play: bool, palm_pauses: bool, seconds: f32) -> Vec<Step> {
        let mut steps: Vec<Step> = Vec::new();
        for _ in 0..(seconds / DT).round() as usize {
            let step = pauser.update(input, in_play, palm_pauses, false, W, H, &mut Out::default());
            if steps.last() != Some(&step) {
                steps.push(step);
            }
        }
        steps
    }

    #[test]
    fn a_round_pauses_after_two_seconds_with_no_hands_and_resumes_when_they_return() {
        let mut pauser = Pauser::new();
        let nobody = frame(Vec::new(), 1);
        assert_eq!(run(&mut pauser, &nobody, true, true, 1.9), vec![Step::Run]);
        assert_eq!(run(&mut pauser, &nobody, true, true, 0.3), vec![Step::Run, Step::Hold]);
        assert_eq!(pauser.state, State::Away(None));
        // Still away a minute later.
        assert_eq!(run(&mut pauser, &nobody, true, true, 60.0), vec![Step::Hold]);
        // A hand comes back: a short count, then play.
        let back = frame(vec![hand(0, 700.0, Gesture::None)], 1);
        assert_eq!(run(&mut pauser, &back, true, true, RESUME_SECONDS + 0.2), vec![Step::Hold, Step::Run]);
        assert!(!pauser.paused());
    }

    #[test]
    fn hands_out_of_view_on_a_menu_do_not_pause() {
        let mut pauser = Pauser::new();
        assert_eq!(run(&mut pauser, &frame(Vec::new(), 1), false, true, 10.0), vec![Step::Run]);
    }

    #[test]
    fn in_a_two_player_round_the_missing_player_is_named() {
        let mut pauser = Pauser::new();
        let only_one = frame(vec![hand(0, 300.0, Gesture::None)], 2);
        run(&mut pauser, &only_one, true, true, 2.2);
        assert_eq!(pauser.state, State::Away(Some(1)));
        let both = frame(vec![hand(0, 300.0, Gesture::None), hand(1, 1100.0, Gesture::None)], 2);
        run(&mut pauser, &both, true, true, 0.1);
        assert!(matches!(pauser.state, State::Resuming(_)));
    }

    #[test]
    fn an_open_palm_held_still_pauses_a_round_and_a_second_hold_leaves() {
        let mut pauser = Pauser::new();
        let palm = frame(vec![hand(0, 700.0, Gesture::OpenPalm)], 1);
        // The round is under way, with the hand doing something else.
        run(&mut pauser, &frame(vec![hand(0, 700.0, Gesture::None)], 1), true, true, 0.4);
        assert_eq!(run(&mut pauser, &palm, true, true, 0.9), vec![Step::Run]);
        assert_eq!(run(&mut pauser, &palm, true, true, 0.2), vec![Step::Run, Step::Hold]);
        assert_eq!(pauser.state, State::Menu);
        // Holding on does nothing more: the palm has to be let go first.
        assert_eq!(run(&mut pauser, &palm, true, true, 3.0), vec![Step::Hold]);
        run(&mut pauser, &frame(vec![hand(0, 700.0, Gesture::None)], 1), true, true, 0.4);
        assert!(run(&mut pauser, &palm, true, true, 1.1).contains(&Step::Leave));
    }

    #[test]
    fn a_moving_open_palm_does_not_pause() {
        let mut pauser = Pauser::new();
        run(&mut pauser, &frame(vec![hand(0, 300.0, Gesture::None)], 1), true, true, 0.4);
        for step in 0..600 {
            let x = 300.0 + step as f32 * 1.5;
            let input = frame(vec![hand(0, x, Gesture::OpenPalm)], 1);
            assert_eq!(pauser.update(&input, true, true, false, W, H, &mut Out::default()), Step::Run);
        }
    }

    #[test]
    fn a_game_played_with_open_palms_is_not_paused_by_one() {
        let mut pauser = Pauser::new();
        let palm = frame(vec![hand(0, 700.0, Gesture::OpenPalm)], 1);
        assert_eq!(run(&mut pauser, &palm, true, false, 5.0), vec![Step::Run]);
    }

    #[test]
    fn on_a_games_menu_an_open_palm_goes_back_to_the_library() {
        let mut pauser = Pauser::new();
        let palm = frame(vec![hand(0, 700.0, Gesture::OpenPalm)], 1);
        assert!(run(&mut pauser, &palm, false, false, 1.1).contains(&Step::Leave));
    }

    #[test]
    fn a_palm_that_pressed_start_does_not_pause_the_round_it_started() {
        let mut pauser = Pauser::new();
        let palm = frame(vec![hand(0, 700.0, Gesture::OpenPalm)], 1);
        // 0.8 seconds on START, then the round begins with the palm still there.
        assert_eq!(run(&mut pauser, &palm, false, true, 0.8), vec![Step::Run]);
        assert_eq!(run(&mut pauser, &palm, true, true, 5.0), vec![Step::Run]);
    }

    #[test]
    fn esc_pauses_a_round_then_leaves_and_return_resumes() {
        let mut pauser = Pauser::new();
        let playing = frame(vec![hand(0, 700.0, Gesture::None)], 1);
        assert_eq!(pauser.update(&playing, true, true, true, W, H, &mut Out::default()), Step::Hold);
        let mut confirm = frame(vec![hand(0, 700.0, Gesture::None)], 1);
        confirm.confirm = true;
        assert_eq!(pauser.update(&confirm, true, true, false, W, H, &mut Out::default()), Step::Hold);
        assert!(matches!(pauser.state, State::Resuming(_)));
        assert_eq!(pauser.update(&playing, true, true, true, W, H, &mut Out::default()), Step::Hold);
        assert_eq!(pauser.update(&playing, true, true, true, W, H, &mut Out::default()), Step::Leave);
    }
}
