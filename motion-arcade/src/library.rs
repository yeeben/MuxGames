//! The first screen: pick a game. A plain stand-in for the design doc's
//! library, with one card per built-in game.

use crate::blade_rush::art::{self, Kind};
use crate::bubble_pop::{Tint, draw_bubble};
use crate::render::{Shapes, rgb};
use crate::sdk::{DwellButton, Input, Out, draw_pointer};
use crate::ui::{self, AMBER, MUTED, PANEL, PAPER, Scores};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Choice {
    BladeRush,
    BubblePop,
}

pub struct Library {
    cards: [DwellButton; 2],
    bests: [Option<u32>; 2],
    saved: bool,
}

impl Library {
    /// With `saved` false, best scores are not read from disk.
    pub fn new(saved: bool) -> Self {
        let mut library = Self { cards: [DwellButton::new(), DwellButton::new()], bests: [None; 2], saved };
        library.refresh();
        library
    }

    /// Re-reads the best scores, after a game may have set a new one.
    pub fn refresh(&mut self) {
        let best = |name: &str| Scores::load(name, self.saved).best();
        self.bests = [best("blade-rush"), best("bubble-pop-zen").max(best("bubble-pop-color-match"))];
    }

    /// For the test bot: the centre of a game's card.
    pub fn card(&self, choice: Choice) -> (f32, f32) {
        let card = &self.cards[choice as usize];
        (card.x + card.w / 2.0, card.y + card.h / 2.0)
    }

    pub fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) -> Option<Choice> {
        let u = h / 900.0;
        self.cards[0].place(w / 2.0 - 560.0 * u, 250.0 * u, 540.0 * u, 470.0 * u);
        self.cards[1].place(w / 2.0 + 20.0 * u, 250.0 * u, 540.0 * u, 470.0 * u);
        let mut choice = match input.typed {
            Some('1') => Some(Choice::BladeRush),
            Some('2') => Some(Choice::BubblePop),
            _ => None,
        };
        for (card, game) in self.cards.iter_mut().zip([Choice::BladeRush, Choice::BubblePop]) {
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
        g.text_centered(w / 2.0, 70.0 * u, 10.0 * u, "MOTION ARCADE", rgb(PAPER, 1.0));
        let hint = if input.cursors.is_empty() {
            ("NO HAND IN VIEW. RAISE A HAND, OR PRESS 1 OR 2.", AMBER)
        } else {
            ("HOLD YOUR FINGER ON A GAME, OR PRESS 1 OR 2", MUTED)
        };
        g.text_centered(w / 2.0, 172.0 * u, 2.5 * u, hint.0, rgb(hint.1, 1.0));

        let games = [
            ("BLADE RUSH", "SLICE FRUIT WITH FAST FINGERTIPS", "1"),
            ("BUBBLE POP", "POP BUBBLES WITH ANY PART OF A HAND", "2"),
        ];
        for (i, (card, (title, line, key))) in self.cards.iter().zip(games).enumerate() {
            let hot = card.is_hot();
            g.rrect(card.x, card.y, card.w, card.h, 28.0 * u, rgb(if hot { 0x1C2531 } else { PANEL }, 0.92));
            let (cx, top) = (card.x + card.w / 2.0, card.y);
            if i == 0 {
                let row = [(Kind::Apple, -150.0, 0.2), (Kind::Watermelon, 0.0, -0.1), (Kind::Orange, 150.0, 0.15)];
                for (kind, dx, tilt) in row {
                    art::draw(g, kind, cx + dx * u, top + 130.0 * u, kind.radius() * h * 1.05, tilt, false);
                }
            } else {
                for (dx, dy, r, tint) in [(-150.0, 140.0, 52.0, Tint::Blue), (-10.0, 110.0, 66.0, Tint::Pink), (140.0, 150.0, 46.0, Tint::Blue)] {
                    draw_bubble(g, cx + dx * u, top + dy * u, r * u, tint, 0.0);
                }
            }
            g.text_centered(cx, top + 250.0 * u, 7.0 * u, title, rgb(PAPER, 1.0));
            g.text_centered(cx, top + 322.0 * u, 2.0 * u, line, rgb(MUTED, 1.0));
            let best = self.bests[i].map_or("NOT PLAYED YET".to_string(), |best| format!("BEST {best}"));
            g.text_centered(cx, top + 372.0 * u, 3.0 * u, &best, rgb(AMBER, 1.0));
            g.text_centered(cx, top + 424.0 * u, 2.0 * u, &format!("KEY {key}"), rgb(ui::DIM, 1.0));
            card.draw_ring(g);
        }

        ui::tracking_chip(g, input);
        ui::chip(g, true, &format!("ESC = QUIT   M = SOUND ({sound})"), None);
        input.cursors.iter().for_each(|c| draw_pointer(g, c));
    }
}
