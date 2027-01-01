//! Pausing a round.
//!
//! - If a player's hands are out of view for 2 seconds, the round pauses and
//!   says who should step back in. It carries on when they are back.
//! - Esc means "back": out of a round to the pause screen, and out of a
//!   game's menus to the library.
//!
//! Without a keyboard there is a button in the corner that does what Esc does
//! in a round, and a tap while a round waits for its players opens the pause
//! screen.
//!
//! Nothing a hand does pauses a round. The design doc had an open palm held
//! still mean "back", but a hand resting in view at the side of a game did
//! that by accident, so only stepping away and Esc pause.
//!
//! The host runs this around whichever game is loaded, so no game has to
//! handle pausing itself.

use arcade_sdk::{Button, Input, Out, device};
use arcade_sdk::{Shapes, rgb};
use arcade_sdk::ui::{self, AMBER, CYAN, INK, MUTED, PAPER, PLAYER_COLORS};

/// A round pauses when a player's hands have been gone this long.
pub const AWAY_SECONDS: f32 = 2.0;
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

pub struct Pauser {
    /// The game is played with the hands alone. It may still ask for bodies,
    /// to show the players' faces, but only hands keep its round going.
    pub hands_only: bool,
    state: State,
    /// Seconds since each player's hands were last seen.
    away: [f32; 2],
    was_in_play: bool,
    resume: Button,
    library: Button,
    /// On a touch screen, in the corner during a round.
    pause: Button,
}

impl Pauser {
    pub fn new() -> Self {
        Self {
            hands_only: false,
            state: State::Off,
            away: [0.0; 2],
            was_in_play: false,
            resume: Button::new(),
            library: Button::new(),
            pause: Button::new(),
        }
    }

    #[cfg(test)]
    pub fn paused(&self) -> bool {
        self.state != State::Off
    }

    /// Call once a frame while a game is loaded, before updating it.
    /// `in_play` is the game's own answer; `back` is the Esc key.
    pub fn update(&mut self, input: &Input, in_play: bool, back: bool, w: f32, h: f32, out: &mut Out) -> Step {
        let u = h / 900.0;
        if in_play != self.was_in_play {
            self.was_in_play = in_play;
            self.away = [0.0; 2];
        }

        let back = back || device::touch() && self.tapped_back(input, in_play, w, h);
        let players = input.players.clamp(1, 2) as usize;
        // In a game played with the whole body or the face, anyone in view counts.
        let here = |player: usize| {
            input.cursors.iter().any(|c| c.player as usize == player)
                || input.hands.iter().any(|hand| hand.player as usize == player)
                || (player == 0 && !self.hands_only && !(input.bodies.is_empty() && input.faces.is_empty()))
        };
        let everyone_here = (0..players).all(here);

        match self.state {
            State::Off => {
                if !in_play {
                    return if back { Step::Leave } else { Step::Run };
                }
                for player in 0..players {
                    self.away[player] = if here(player) { 0.0 } else { self.away[player] + input.dt };
                }
                if let Some(missing) = (0..players).find(|&p| self.away[p] >= AWAY_SECONDS) {
                    self.state = State::Away((players == 2).then_some(missing as u8));
                    out.play(ui::sfx_tick());
                    return Step::Hold;
                }
                if back {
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
                ui::place_back_and_main(&mut self.library, &mut self.resume, w / 2.0, 470.0 * u, 380.0 * u, 110.0 * u, h);
                if self.library.update(input) || back {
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

    /// For the test bot: the centre of the button that pauses a round.
    pub fn pause_button(&self) -> (f32, f32) {
        (self.pause.x + self.pause.w / 2.0, self.pause.y + self.pause.h / 2.0)
    }

    /// A tap that means what Esc does on a Mac.
    fn tapped_back(&mut self, input: &Input, in_play: bool, w: f32, h: f32) -> bool {
        let (u, device) = (h / 900.0, device::get());
        let size = device.tap.max(68.0 * u);
        let right = (28.0 * u).max(device.side + 8.0 * u);
        self.pause.place(w - right - size, h - 20.0 * u - size, size, size);
        match self.state {
            State::Off | State::Resuming(_) => self.pause.update(input) && in_play,
            State::Away(_) => input.click.is_some(),
            State::Menu => false,
        }
    }

    /// Pauses a round that is being played, when something else has come in
    /// front of the app.
    pub fn hold(&mut self) {
        if self.was_in_play {
            self.state = State::Menu;
        }
    }

    /// Back to not paused, for when the game is left or changed.
    pub fn reset(&mut self) {
        self.state = State::Off;
        self.away = [0.0; 2];
        self.was_in_play = false;
    }

    /// Draw over the game.
    pub fn render(&self, g: &mut Shapes) {
        let (w, h, u) = (g.w, g.h, g.unit());
        match self.state {
            State::Off if self.was_in_play && device::touch() => self.draw_pause(g),
            State::Off => {}
            State::Away(who) => {
                ui::veil(g, 1.0);
                paused(g);
                let (line, color) = match who {
                    Some(player) => (format!("PLAYER {}, STEP BACK INTO YOUR SIDE", player + 1), PLAYER_COLORS[player as usize % 2]),
                    None => ("STEP BACK INTO VIEW".to_string(), AMBER),
                };
                ui::words(g, 400.0 * u, 4.0 * u, &line, rgb(color, 1.0));
                ui::words(g, 470.0 * u, 2.5 * u, "THE ROUND CARRIES ON WHEN YOUR HANDS ARE BACK", rgb(MUTED, 1.0));
                let more = if device::touch() { "TAP FOR MORE CHOICES" } else { "ESC = MORE CHOICES" };
                ui::words(g, 520.0 * u, 2.2 * u, more, rgb(ui::DIM, 1.0));
            }
            State::Menu => {
                ui::veil(g, 1.0);
                ui::panel(g, w / 2.0 - 440.0 * u, 196.0 * u, 880.0 * u, 480.0 * u, 34.0 * u, 0.9);
                paused(g);
                self.resume.draw(g, "RESUME", CYAN, INK);
                ui::draw_back(g, &self.library, "LIBRARY");
                ui::keys_centered(g, w / 2.0, 620.0 * u, 2.2 * u, "CLICK A BUTTON   RETURN = RESUME   ESC = LIBRARY", rgb(MUTED, 1.0));
            }
            State::Resuming(left) => {
                g.rect(0.0, 0.0, w, h, rgb(0x080A0E, 0.4));
                g.text_centered(w / 2.0, 280.0 * u, 6.0 * u, "GET READY", rgb(PAPER, 1.0));
                let count = left.ceil().max(1.0) as u32;
                // Each number swells as it comes and settles.
                let fresh = 1.0 - (count as f32 - left).clamp(0.0, 1.0);
                let px = (24.0 + 5.0 * fresh * fresh * fresh) * u;
                g.shine(w / 2.0, 454.0 * u, 260.0 * u, 260.0 * u, rgb(CYAN, 0.25));
                g.title(w / 2.0, 454.0 * u - 3.5 * px, px, &count.to_string(), rgb(0xFFFFFF, 1.0), rgb(CYAN, 1.0), rgb(0x0B2338, 1.0));
            }
        }
    }
}

impl Pauser {
    /// Two bars on a dark round button, seen through where the camera picture
    /// or a game is behind it.
    fn draw_pause(&self, g: &mut Shapes) {
        let b = &self.pause;
        let (cx, cy, r) = (b.x + b.w / 2.0, b.y + b.h / 2.0, b.w * 0.36);
        g.circle(cx, cy, r, rgb(0x0B0E16, 0.62));
        g.arc(cx, cy, r, r * 0.06, 1.0, rgb(PAPER, 0.4));
        for side in [-1.0, 1.0] {
            let (wide, tall) = (r * 0.24, r * 0.84);
            g.rrect(cx + side * r * 0.26 - wide / 2.0, cy - tall / 2.0, wide, tall, wide * 0.35, rgb(PAPER, 0.95));
        }
    }
}

/// The word over the pause screens.
fn paused(g: &mut Shapes) {
    let (w, u) = (g.w, g.unit());
    g.title(w / 2.0, 250.0 * u, 12.0 * u, "PAUSED", rgb(ui::TITLE[0], 1.0), rgb(ui::TITLE[1], 1.0), rgb(ui::TITLE[2], 1.0));
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcade_sdk::{Cursor, Gesture, HandPose};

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
    fn run(pauser: &mut Pauser, input: &Input, in_play: bool, seconds: f32) -> Vec<Step> {
        let mut steps: Vec<Step> = Vec::new();
        for _ in 0..(seconds / DT).round() as usize {
            let step = pauser.update(input, in_play, false, W, H, &mut Out::default());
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
        assert_eq!(run(&mut pauser, &nobody, true, 1.9), vec![Step::Run]);
        assert_eq!(run(&mut pauser, &nobody, true, 0.3), vec![Step::Run, Step::Hold]);
        assert_eq!(pauser.state, State::Away(None));
        // Still away a minute later.
        assert_eq!(run(&mut pauser, &nobody, true, 60.0), vec![Step::Hold]);
        // A hand comes back: a short count, then play.
        let back = frame(vec![hand(0, 700.0, Gesture::None)], 1);
        assert_eq!(run(&mut pauser, &back, true, RESUME_SECONDS + 0.2), vec![Step::Hold, Step::Run]);
        assert!(!pauser.paused());
    }

    #[test]
    fn a_body_in_view_keeps_a_round_going_except_in_a_game_played_with_the_hands_alone() {
        let mut pauser = Pauser::new();
        let mut body_only = frame(Vec::new(), 1);
        body_only.bodies = vec![arcade_sdk::jump::stand_in(1, 700.0, 300.0, 150.0, 0.0)];
        assert_eq!(run(&mut pauser, &body_only, true, 5.0), vec![Step::Run]);
        pauser.hands_only = true;
        assert_eq!(run(&mut pauser, &body_only, true, 5.0), vec![Step::Run, Step::Hold]);
    }

    #[test]
    fn hands_out_of_view_on_a_menu_do_not_pause() {
        let mut pauser = Pauser::new();
        assert_eq!(run(&mut pauser, &frame(Vec::new(), 1), false, 10.0), vec![Step::Run]);
    }

    #[test]
    fn in_a_two_player_round_the_missing_player_is_named() {
        let mut pauser = Pauser::new();
        let only_one = frame(vec![hand(0, 300.0, Gesture::None)], 2);
        run(&mut pauser, &only_one, true, 2.2);
        assert_eq!(pauser.state, State::Away(Some(1)));
        let both = frame(vec![hand(0, 300.0, Gesture::None), hand(1, 1100.0, Gesture::None)], 2);
        run(&mut pauser, &both, true, 0.1);
        assert!(matches!(pauser.state, State::Resuming(_)));
    }

    #[test]
    fn nothing_a_hand_does_pauses_a_round_or_leaves_a_menu() {
        let palm = frame(vec![hand(0, 700.0, Gesture::OpenPalm)], 1);
        // An open palm held still through a round, and then on a menu.
        let mut pauser = Pauser::new();
        assert_eq!(run(&mut pauser, &palm, true, 10.0), vec![Step::Run]);
        assert_eq!(run(&mut pauser, &palm, false, 10.0), vec![Step::Run]);
        // On the pause screen a hand resting on a button presses neither.
        let mut pauser = Pauser::new();
        assert_eq!(pauser.update(&palm, true, true, W, H, &mut Out::default()), Step::Hold);
        run(&mut pauser, &palm, true, 0.1);
        let (x, y) = (pauser.library.x + 10.0, pauser.library.y + 10.0);
        let mut on_library = frame(vec![hand(0, x, Gesture::OpenPalm)], 1);
        on_library.cursors[0].y = y;
        assert_eq!(run(&mut pauser, &on_library, true, 10.0), vec![Step::Hold]);
        assert_eq!(pauser.state, State::Menu);
    }

    #[test]
    fn on_the_pause_screen_a_click_resumes_or_leaves() {
        let playing = frame(vec![hand(0, 700.0, Gesture::None)], 1);
        let click = |pauser: &Pauser, library: bool| {
            let b = if library { &pauser.library } else { &pauser.resume };
            let mut input = frame(vec![hand(0, 700.0, Gesture::None)], 1);
            input.click = Some((b.x + b.w / 2.0, b.y + b.h / 2.0));
            input
        };
        let mut pauser = Pauser::new();
        assert_eq!(pauser.update(&playing, true, true, W, H, &mut Out::default()), Step::Hold);
        run(&mut pauser, &playing, true, 0.1);
        let input = click(&pauser, false);
        assert_eq!(pauser.update(&input, true, false, W, H, &mut Out::default()), Step::Hold);
        assert!(matches!(pauser.state, State::Resuming(_)));
        let mut pauser = Pauser::new();
        assert_eq!(pauser.update(&playing, true, true, W, H, &mut Out::default()), Step::Hold);
        run(&mut pauser, &playing, true, 0.1);
        let input = click(&pauser, true);
        assert_eq!(pauser.update(&input, true, false, W, H, &mut Out::default()), Step::Leave);
    }

    #[test]
    fn esc_pauses_a_round_then_leaves_and_return_resumes() {
        let mut pauser = Pauser::new();
        let playing = frame(vec![hand(0, 700.0, Gesture::None)], 1);
        assert_eq!(pauser.update(&playing, true, true, W, H, &mut Out::default()), Step::Hold);
        let mut confirm = frame(vec![hand(0, 700.0, Gesture::None)], 1);
        confirm.confirm = true;
        assert_eq!(pauser.update(&confirm, true, false, W, H, &mut Out::default()), Step::Hold);
        assert!(matches!(pauser.state, State::Resuming(_)));
        assert_eq!(pauser.update(&playing, true, true, W, H, &mut Out::default()), Step::Hold);
        assert_eq!(pauser.update(&playing, true, true, W, H, &mut Out::default()), Step::Leave);
    }
}
