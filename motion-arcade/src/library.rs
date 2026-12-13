//! The first screen: pick a game. A plain stand-in for the design doc's
//! library, with one card per built-in game.

use crate::blade_rush::art::{self, Kind};
use crate::bubble_pop::{Tint, draw_bubble};
use crate::render::{Shapes, rgb};
use crate::sdk::{DwellButton, Input, Out, draw_pointer};
use crate::ui::{self, AMBER, MUTED, PANEL, PAPER, Scores};
use crate::{catch, goalie, keep_up};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Choice {
    BladeRush,
    BubblePop,
    KeepUp,
    Catch,
    Goalie,
}

impl Choice {
    /// In the order of their cards and number keys.
    pub const ALL: [Choice; 5] = [Choice::BladeRush, Choice::BubblePop, Choice::KeepUp, Choice::Catch, Choice::Goalie];

    /// How many people can play it at once.
    pub fn most_players(self) -> u8 {
        2
    }

    pub fn title(self) -> &'static str {
        match self {
            Choice::BladeRush => "BLADE RUSH",
            Choice::BubblePop => "BUBBLE POP",
            Choice::KeepUp => "KEEP-UP",
            Choice::Catch => "CATCH",
            Choice::Goalie => "GOALIE",
        }
    }

    fn line(self) -> &'static str {
        match self {
            Choice::BladeRush => "SWEEP A HAND THROUGH FRUIT",
            Choice::BubblePop => "POP BUBBLES WITH YOUR HANDS",
            Choice::KeepUp => "BOUNCE BALLS OFF YOUR PALMS",
            Choice::Catch => "CATCH FRUIT IN A BASKET",
            Choice::Goalie => "BLOCK SHOTS WITH BOTH HANDS",
        }
    }

    /// The names its scores are saved under.
    fn score_files(self) -> &'static [&'static str] {
        match self {
            Choice::BladeRush => &["blade-rush"],
            Choice::BubblePop => &["bubble-pop-zen", "bubble-pop-color-match"],
            Choice::KeepUp => &["keep-up"],
            Choice::Catch => &["catch"],
            Choice::Goalie => &["goalie"],
        }
    }
}

pub struct Library {
    cards: [DwellButton; 5],
    bests: [Option<u32>; 5],
    saved: bool,
}

impl Library {
    /// With `saved` false, best scores are not read from disk.
    pub fn new(saved: bool) -> Self {
        let mut library = Self { cards: std::array::from_fn(|_| DwellButton::new()), bests: [None; 5], saved };
        library.refresh();
        library
    }

    /// Re-reads the best scores, after a game may have set a new one.
    pub fn refresh(&mut self) {
        for (best, game) in self.bests.iter_mut().zip(Choice::ALL) {
            *best = game.score_files().iter().filter_map(|name| Scores::load(name, self.saved).best()).max();
        }
    }

    /// For the test bot: the centre of a game's card.
    pub fn card(&self, choice: Choice) -> (f32, f32) {
        let card = &self.cards[choice as usize];
        (card.x + card.w / 2.0, card.y + card.h / 2.0)
    }

    pub fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) -> Option<Choice> {
        let u = h / 900.0;
        // Three cards in the top row, two centred under them.
        let (card_w, card_h, gap) = (400.0 * u, 270.0 * u, 20.0 * u);
        for (i, card) in self.cards.iter_mut().enumerate() {
            let (row, column, in_row) = if i < 3 { (0, i, 3) } else { (1, i - 3, 2) };
            let row_w = in_row as f32 * card_w + (in_row - 1) as f32 * gap;
            let x = w / 2.0 - row_w / 2.0 + column as f32 * (card_w + gap);
            card.place(x, (200.0 + 290.0 * row as f32) * u, card_w, card_h);
        }
        let mut choice = input.typed.and_then(|key| key.to_digit(10)).and_then(|n| Choice::ALL.get((n as usize).wrapping_sub(1)).copied());
        for (card, game) in self.cards.iter_mut().zip(Choice::ALL) {
            if card.update(input) {
                choice = choice.or(Some(game));
            }
        }
        if choice.is_some() {
            out.sounds.extend(ui::sfx_select());
        }
        choice
    }

    pub fn render(&self, g: &mut Shapes, input: &Input, sound: &str) {
        let (w, h, u) = (g.w, g.h, g.unit());
        g.rect(0.0, 0.0, w, h, rgb(0x080A0E, 0.45));
        g.text_centered(w / 2.0, 44.0 * u, 9.0 * u, "MOTION ARCADE", rgb(PAPER, 1.0));
        let hint = if input.cursors.is_empty() {
            ("NO HAND IN VIEW. RAISE A HAND, OR PRESS 1 TO 5.", AMBER)
        } else {
            ("HOLD YOUR FINGER ON A GAME, OR PRESS 1 TO 5", MUTED)
        };
        g.text_centered(w / 2.0, 138.0 * u, 2.5 * u, hint.0, rgb(hint.1, 1.0));

        for (i, (card, game)) in self.cards.iter().zip(Choice::ALL).enumerate() {
            let hot = card.is_hot();
            g.rrect(card.x, card.y, card.w, card.h, 26.0 * u, rgb(if hot { 0x1C2531 } else { PANEL }, 0.92));
            let (cx, top) = (card.x + card.w / 2.0, card.y);
            let art_y = top + 82.0 * u;
            match game {
                Choice::BladeRush => {
                    for (kind, dx, tilt) in [(Kind::Apple, -110.0, 0.2), (Kind::Watermelon, 0.0, -0.1), (Kind::Orange, 110.0, 0.15)] {
                        art::draw(g, kind, cx + dx * u, art_y, kind.radius() * h * 0.72, tilt, false);
                    }
                }
                Choice::BubblePop => {
                    for (dx, dy, r, tint) in [(-110.0, 8.0, 40.0, Tint::Blue), (-4.0, -6.0, 50.0, Tint::Pink), (104.0, 12.0, 36.0, Tint::Blue)] {
                        draw_bubble(g, cx + dx * u, art_y + dy * u, r * u, tint, 0.0);
                    }
                }
                Choice::KeepUp => {
                    for (n, (dx, dy)) in [(-100.0, 10.0), (0.0, -8.0), (100.0, 14.0)].into_iter().enumerate() {
                        keep_up::draw_ball(g, cx + dx * u, art_y + dy * u, 40.0 * u, 0.4 * n as f32, n);
                    }
                }
                Choice::Catch => {
                    art::draw(g, Kind::Lemon, cx - 96.0 * u, art_y - 14.0 * u, Kind::Lemon.radius() * h * 0.6, -0.2, false);
                    art::draw(g, Kind::Apple, cx, art_y - 34.0 * u, Kind::Apple.radius() * h * 0.6, 0.2, false);
                    art::draw(g, Kind::Pear, cx + 100.0 * u, art_y - 4.0 * u, Kind::Pear.radius() * h * 0.6, 0.2, false);
                    catch::draw_basket(g, cx, art_y, 56.0 * u, 0.0);
                }
                Choice::Goalie => {
                    goalie::draw_glove(g, cx - 110.0 * u, art_y + 10.0 * u, 38.0 * u, 0.0);
                    goalie::draw_soccer_ball(g, cx, art_y, 44.0 * u, 0.3, 1.0);
                    goalie::draw_glove(g, cx + 110.0 * u, art_y + 10.0 * u, 38.0 * u, 0.0);
                }
            }
            g.text_centered(cx, top + 152.0 * u, 5.0 * u, game.title(), rgb(PAPER, 1.0));
            g.text_centered(cx, top + 202.0 * u, 1.8 * u, game.line(), rgb(MUTED, 1.0));
            let best = self.bests[i].map_or("NOT PLAYED YET".to_string(), |best| format!("BEST {best}"));
            g.text(card.x + 24.0 * u, top + 234.0 * u, 2.0 * u, &best, rgb(AMBER, 1.0));
            g.text_right(card.x + card.w - 24.0 * u, top + 234.0 * u, 2.0 * u, &format!("KEY {}", i + 1), rgb(ui::DIM, 1.0));
            card.draw_ring(g);
        }

        ui::tracking_chip(g, input);
        ui::chip(g, true, &format!("ESC = QUIT   M = SOUND ({sound})"), None);
        input.cursors.iter().for_each(|c| draw_pointer(g, c));
    }
}
