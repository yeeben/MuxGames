//! The first screen: pick a game. One card per game package the app found.

use arcade_sdk::ui::{self, AMBER, DIM, MUTED, PANEL, PAPER, Scores};
use arcade_sdk::{DwellButton, Input, Out, Sfx, Shapes, Wave, draw_pointer, rgb};

/// Draws a card's picture centred on (`cx`, `cy`), where one unit is `unit` pixels.
pub type Cover = Box<dyn Fn(&mut Shapes, f32, f32, f32)>;

/// One game on the library screen.
pub struct Entry {
    pub title: String,
    pub tagline: String,
    /// The score lists it saves, for the best score on its card.
    pub scores: Vec<String>,
    /// Fewest and most players.
    pub players: (u8, u8),
    pub cover: Option<Cover>,
    /// Why it cannot be played: a headline for the card, such as "REBUILD
    /// NEEDED", and the detail for the foot of the screen.
    pub problem: Option<(String, String)>,
}

/// As many cards as fit: three rows of three.
const MOST_CARDS: usize = 9;

pub struct Library {
    entries: Vec<Entry>,
    cards: Vec<DwellButton>,
    bests: Vec<Option<u32>>,
    saved: bool,
    /// How much smaller than full size the cards are drawn, to fit the rows in.
    scale: f32,
    /// Seconds for which the last problem card picked stays explained.
    explain: (usize, f32),
}

impl Library {
    /// With `saved` false, best scores are not read from disk.
    pub fn new(entries: Vec<Entry>, saved: bool) -> Self {
        let mut library = Self { entries: Vec::new(), cards: Vec::new(), bests: Vec::new(), saved, scale: 1.0, explain: (0, 0.0) };
        library.set_entries(entries);
        library
    }

    /// Replaces the games on show, after packages were added, removed or rebuilt.
    pub fn set_entries(&mut self, entries: Vec<Entry>) {
        self.entries = entries;
        self.cards = (0..self.entries.len().min(MOST_CARDS)).map(|_| DwellButton::new()).collect();
        self.explain.1 = 0.0;
        self.refresh();
    }

    /// Re-reads the best scores, after a game may have set a new one.
    pub fn refresh(&mut self) {
        self.bests = self.entries.iter().map(|entry| entry.scores.iter().filter_map(|name| Scores::load(name, self.saved).best()).max()).collect();
    }

    /// For the test bot: the centre of a game's card.
    pub fn card(&self, index: usize) -> (f32, f32) {
        let card = &self.cards[index];
        (card.x + card.w / 2.0, card.y + card.h / 2.0)
    }

    /// Returns the entry picked this frame, if it can be played.
    pub fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) -> Option<usize> {
        let u = h / 900.0;
        // Rows of three, each row centred, shrunk if it takes three rows.
        let rows = self.cards.len().div_ceil(3).max(1);
        let gap = 20.0 * u;
        let card_h = (270.0 * u).min((650.0 * u - gap * (rows - 1) as f32) / rows as f32);
        self.scale = card_h / (270.0 * u);
        let card_w = 400.0 * u * self.scale;
        let count = self.cards.len();
        for (i, card) in self.cards.iter_mut().enumerate() {
            let (row, column) = (i / 3, i % 3);
            let in_row = (count - row * 3).min(3);
            let row_w = in_row as f32 * card_w + (in_row - 1) as f32 * gap;
            card.place(w / 2.0 - row_w / 2.0 + column as f32 * (card_w + gap), 190.0 * u + row as f32 * (card_h + gap), card_w, card_h);
        }

        self.explain.1 = (self.explain.1 - input.dt).max(0.0);
        let mut picked = input.typed.and_then(|key| key.to_digit(10)).map(|n| (n as usize).wrapping_sub(1)).filter(|&i| i < count);
        for (i, card) in self.cards.iter_mut().enumerate() {
            if card.update(input) {
                picked = picked.or(Some(i));
            }
        }
        let picked = picked?;
        if self.entries[picked].problem.is_some() {
            self.explain = (picked, 8.0);
            out.play(Sfx::new(Wave::Triangle, 210.0, 150.0, 0.14, 0.25));
            return None;
        }
        out.sounds.extend(ui::sfx_select());
        Some(picked)
    }

    pub fn render(&self, g: &mut Shapes, input: &Input, sound: &str) {
        let (w, h, u) = (g.w, g.h, g.unit());
        g.rect(0.0, 0.0, w, h, rgb(0x080A0E, 0.45));
        g.text_centered(w / 2.0, 44.0 * u, 9.0 * u, "MOTION ARCADE", rgb(PAPER, 1.0));
        let keys = match self.cards.len() {
            0 => String::new(),
            1 => "PRESS 1".into(),
            n => format!("PRESS 1 TO {n}"),
        };
        let hint = if self.cards.is_empty() {
            ("NO GAMES FOUND. BUILD AND INSTALL ONE WITH THE ARCADE TOOL, THEN IT WILL SHOW UP HERE.".to_string(), AMBER)
        } else if input.cursors.is_empty() {
            (format!("NO HAND IN VIEW. RAISE A HAND, OR {keys}."), AMBER)
        } else {
            (format!("HOLD YOUR FINGER ON A GAME, OR {keys}"), MUTED)
        };
        g.text_centered(w / 2.0, 138.0 * u, 2.5 * u, &hint.0, rgb(hint.1, 1.0));

        // One unit inside a card, which may be drawn smaller than full size.
        let cu = u * self.scale;
        for (i, (card, entry)) in self.cards.iter().zip(&self.entries).enumerate() {
            let hot = card.is_hot();
            let broken = entry.problem.is_some();
            g.rrect(card.x, card.y, card.w, card.h, 26.0 * cu, rgb(if hot && !broken { 0x1C2531 } else { PANEL }, 0.92));
            let (cx, top) = (card.x + card.w / 2.0, card.y);
            match &entry.cover {
                Some(cover) => cover(g, cx, top + 82.0 * cu, cu),
                // No picture to show for a game whose code cannot be run.
                None => {
                    g.rrect(cx - 150.0 * cu, top + 30.0 * cu, 300.0 * cu, 104.0 * cu, 18.0 * cu, rgb(0xFFFFFF, 0.04));
                    g.text_centered(cx, top + 64.0 * cu, 5.0 * cu, "!", rgb(AMBER, 0.8));
                }
            }
            let title = entry.title.to_uppercase();
            let size = (5.0 * cu).min(360.0 * cu / Shapes::text_width(1.0, &title).max(1.0));
            g.text_centered(cx, top + 152.0 * cu, size, &title, rgb(if broken { MUTED } else { PAPER }, 1.0));
            let (foot_y, foot) = (top + 234.0 * cu, 2.0 * cu);
            match &entry.problem {
                Some((headline, _)) => {
                    g.text_centered(cx, top + 200.0 * cu, 2.4 * cu, headline, rgb(AMBER, 1.0));
                    g.text(card.x + 24.0 * cu, foot_y, foot, "CANNOT BE PLAYED", rgb(DIM, 1.0));
                }
                None => {
                    g.text_centered(cx, top + 202.0 * cu, 1.8 * cu, &entry.tagline.to_uppercase(), rgb(MUTED, 1.0));
                    let best = self.bests[i].map_or("NOT PLAYED YET".to_string(), |best| format!("BEST {best}"));
                    g.text(card.x + 24.0 * cu, foot_y, foot, &best, rgb(AMBER, 1.0));
                    if entry.players.1 >= 2 {
                        // In the top corner, clear of the picture.
                        g.text_right(card.x + card.w - 22.0 * cu, top + 16.0 * cu, 1.8 * cu, "1-2 PLAYERS", rgb(DIM, 1.0));
                    }
                }
            }
            g.text_right(card.x + card.w - 24.0 * cu, foot_y, foot, &format!("KEY {}", i + 1), rgb(DIM, 1.0));
            if !broken {
                card.draw_ring(g);
            }
        }
        if self.entries.len() > MOST_CARDS {
            let more = self.entries.len() - MOST_CARDS;
            g.text_centered(w / 2.0, 850.0 * u, 2.0 * u, &format!("AND {more} MORE THAT DO NOT FIT ON THIS SCREEN"), rgb(DIM, 1.0));
        }
        // Why the problem card last picked cannot be played, in full.
        if self.explain.1 > 0.0 {
            if let Some((headline, detail)) = self.entries.get(self.explain.0).and_then(|entry| entry.problem.as_ref()) {
                let title = self.entries[self.explain.0].title.to_uppercase();
                let lines = wrap(&format!("{title}: {headline}. {}", detail.to_uppercase()), 92);
                let tall = (28.0 + 26.0 * lines.len() as f32) * u;
                g.rrect(w / 2.0 - 620.0 * u, 836.0 * u - tall, 1240.0 * u, tall, 16.0 * u, rgb(0x0E1116, 1.0));
                for (n, line) in lines.iter().enumerate() {
                    g.text_centered(w / 2.0, 850.0 * u - tall + 26.0 * n as f32 * u, 2.0 * u, line, rgb(AMBER, 1.0));
                }
            }
        }

        ui::tracking_chip(g, input);
        ui::chip(g, true, &format!("ESC = QUIT   M = SOUND ({sound})"), None);
        input.cursors.iter().for_each(|c| draw_pointer(g, c));
    }
}

/// Breaks text into lines of at most `width` characters, at spaces.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(title: &str, problem: bool) -> Entry {
        Entry {
            title: title.into(),
            tagline: String::new(),
            scores: Vec::new(),
            players: (1, 1),
            cover: None,
            problem: problem.then(|| ("REBUILD NEEDED".to_string(), "built with another compiler".to_string())),
        }
    }

    fn press(key: char) -> Input {
        Input { typed: Some(key), ..Default::default() }
    }

    #[test]
    fn a_number_key_picks_that_card_and_keys_past_the_last_card_do_nothing() {
        let mut library = Library::new(vec![entry("One", false), entry("Two", false)], false);
        let mut out = Out::default();
        assert_eq!(library.update(&press('2'), 1440.0, 900.0, &mut out), Some(1));
        assert!(!out.sounds.is_empty());
        assert_eq!(library.update(&press('3'), 1440.0, 900.0, &mut Out::default()), None);
        assert_eq!(library.update(&press('0'), 1440.0, 900.0, &mut Out::default()), None);
        assert_eq!(library.update(&Input::default(), 1440.0, 900.0, &mut Out::default()), None);
    }

    #[test]
    fn a_game_that_needs_rebuilding_cannot_be_started() {
        let mut library = Library::new(vec![entry("Old", true), entry("New", false)], false);
        assert_eq!(library.update(&press('1'), 1440.0, 900.0, &mut Out::default()), None);
        // Picking it explains why, for a while.
        assert!(library.explain == (0, 8.0));
        assert_eq!(library.update(&press('2'), 1440.0, 900.0, &mut Out::default()), Some(1));
    }

    #[test]
    fn cards_shrink_to_fit_three_rows_and_stay_on_screen() {
        let mut library = Library::new((0..8).map(|i| entry(&format!("Game {i}"), false)).collect(), false);
        library.update(&Input::default(), 1440.0, 900.0, &mut Out::default());
        assert!(library.scale < 1.0);
        for card in &library.cards {
            assert!(card.x >= 0.0 && card.x + card.w <= 1440.0 && card.y >= 180.0 && card.y + card.h <= 850.0);
        }
        // The last row has two cards, centred.
        let (a, b) = (&library.cards[6], &library.cards[7]);
        assert!(((a.x + b.x + b.w) / 2.0 - 720.0).abs() < 0.5);
    }

    #[test]
    fn long_text_wraps_at_spaces() {
        assert_eq!(wrap("one two three four", 9), ["one two", "three", "four"]);
    }
}
