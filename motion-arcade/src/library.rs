//! The first screen: pick a game. One card per game package the app found,
//! six to a page. With more than six there are PREVIOUS and NEXT buttons
//! under the cards, and the arrow keys turn the pages too.
//!
//! Above the cards is the difficulty: three buttons, one per level.
//!
//! Everything here is chosen with the mouse or the keyboard, or by touch.
//! Hands in front of the camera do nothing on this screen.
//!
//! A phone's screen is wide and small, so there the title, the levels and the
//! page buttons share one row, and the cards are as large as will fit.

use arcade_sdk::ui::{self, AMBER, DIM, INK, MUTED, PAPER, Scores};
use arcade_sdk::{Button, Grain, Input, Level, Out, Sfx, Shapes, Wave, device, mix, rgb, shade};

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

/// The top and the height of the difficulty buttons, in design units.
const LEVELS_Y: f32 = 124.0;
const LEVELS_H: f32 = 58.0;

/// The same for the row at the top of a phone's screen.
const PHONE_ROW: (f32, f32) = (14.0, 92.0);

/// Cards on one page: two rows of three.
pub const PER_PAGE: usize = 6;

/// What each level means, in a few words, shown beside the buttons.
fn about(level: Level) -> &'static str {
    level.pick("SLOWER, WITH LESS AT ONCE", "THE GAMES AS THEY WERE MADE", "FASTER, WITH MORE AT ONCE")
}

/// The level the library opens on until someone chooses another: most
/// players are children.
pub const STARTS_ON: Level = Level::Kids;

/// The file the chosen level is kept in between runs.
fn level_file() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join("Library/Application Support/MotionArcade/level.txt"))
}

pub struct Library {
    entries: Vec<Entry>,
    /// One button per entry. Only the current page's are placed and live.
    cards: Vec<Button>,
    page: usize,
    previous: Button,
    next: Button,
    /// Turns the sound off and on, where there is no M key to do it.
    sound: Button,
    sound_pressed: bool,
    /// The difficulty every game is played at, and a button for each level.
    level: Level,
    levels: [Button; 3],
    bests: Vec<Option<u32>>,
    saved: bool,
    /// How much smaller than full size the cards are drawn, to fit the rows in.
    scale: f32,
    /// Seconds for which the last problem card picked stays explained.
    explain: (usize, f32),
    /// Something the players have to know before any game is any use.
    pub notice: Option<String>,
}

impl Library {
    /// With `saved` false, best scores and the chosen level are not read
    /// from disk, and the level is not written there.
    pub fn new(entries: Vec<Entry>, saved: bool) -> Self {
        let level = level_file()
            .filter(|_| saved)
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|text| Level::named(&text))
            .unwrap_or(STARTS_ON);
        let mut library = Self {
            entries: Vec::new(),
            cards: Vec::new(),
            page: 0,
            previous: Button::new(),
            next: Button::new(),
            sound: Button::new(),
            sound_pressed: false,
            level,
            levels: [Button::new(), Button::new(), Button::new()],
            bests: Vec::new(),
            saved,
            scale: 1.0,
            explain: (0, 0.0),
            notice: None,
        };
        library.set_entries(entries);
        library
    }

    /// Replaces the games on show, after packages were added, removed or rebuilt.
    pub fn set_entries(&mut self, entries: Vec<Entry>) {
        self.entries = entries;
        self.cards = (0..self.entries.len()).map(|_| Button::new()).collect();
        // Stay on the same page if it is still there.
        self.page = self.page.min(self.pages() - 1);
        self.explain.1 = 0.0;
        self.refresh();
    }

    /// Re-reads the best scores at the chosen level, after a game may have
    /// set a new one or the level changed.
    pub fn refresh(&mut self) {
        let best = |name: &String| Scores::load(name, self.saved).at(self.level).best();
        self.bests = self.entries.iter().map(|entry| entry.scores.iter().filter_map(best).max()).collect();
    }

    /// The difficulty chosen, which every game is played at.
    pub fn level(&self) -> Level {
        self.level
    }

    /// Chooses a difficulty for this run only: it is not kept for the next.
    pub fn set_level(&mut self, level: Level) {
        self.level = level;
        self.refresh();
    }

    fn choose_level(&mut self, level: Level, out: &mut Out) {
        if level == self.level {
            return;
        }
        self.set_level(level);
        out.sounds.extend(ui::sfx_select());
        if let Some(path) = level_file().filter(|_| self.saved) {
            let kept = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&path, format!("{}\n", level.name())));
            if let Err(e) = kept {
                eprintln!("Could not save the difficulty to {}: {e}", path.display());
            }
        }
    }

    /// For the test bot: the centre of a level's button.
    pub fn level_button(&self, level: Level) -> (f32, f32) {
        let b = &self.levels[level as usize];
        (b.x + b.w / 2.0, b.y + b.h / 2.0)
    }

    pub fn pages(&self) -> usize {
        self.entries.len().div_ceil(PER_PAGE).max(1)
    }

    pub fn page(&self) -> usize {
        self.page
    }

    /// The entries on the page showing, as a range of indexes.
    fn on_page(&self) -> std::ops::Range<usize> {
        let first = self.page * PER_PAGE;
        first..(first + PER_PAGE).min(self.entries.len())
    }

    fn turn(&mut self, by: isize, out: &mut Out) {
        let pages = self.pages() as isize;
        self.page = (self.page as isize + by).rem_euclid(pages) as usize;
        out.play(Sfx::new(Wave::Triangle, 520.0, 700.0, 0.08, 0.18));
    }

    /// For the test bot: turns to the page with entry `index` on it and
    /// returns the number key that picks it there.
    pub fn turn_to(&mut self, index: usize) -> char {
        self.page = index / PER_PAGE;
        char::from_digit((index % PER_PAGE) as u32 + 1, 10).unwrap_or('1')
    }

    /// For the test bot: the centre of a game's card, on the page showing.
    pub fn card(&self, index: usize) -> (f32, f32) {
        let card = &self.cards[index];
        (card.x + card.w / 2.0, card.y + card.h / 2.0)
    }

    /// For the test bot: the centre of the NEXT button, if there is more than one page.
    pub fn next_button(&self) -> Option<(f32, f32)> {
        (self.pages() > 1).then(|| (self.next.x + self.next.w / 2.0, self.next.y + self.next.h / 2.0))
    }

    /// Returns the entry picked this frame, if it can be played.
    pub fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) -> Option<usize> {
        let u = h / 900.0;
        let paged = self.pages() > 1;
        let phone = device::get().phone;
        let edge = (28.0 * u).max(device::side() + 8.0 * u);
        let gap = 20.0 * u;
        // Rows of three cards. With more than one page they are a little
        // smaller, to make room for the page buttons under them. A phone has
        // those in the row at the top.
        self.scale = if phone {
            ((w - 2.0 * edge - 2.0 * gap) / (1200.0 * u)).min(1.25)
        } else if paged {
            244.0 / 270.0
        } else {
            1.0
        };
        let (card_w, card_h) = (400.0 * u * self.scale, 270.0 * u * self.scale);
        let top = if phone { 122.0 * u } else { 200.0 * u };
        let (left, right) = (w / 2.0 - 1.5 * card_w - gap, w / 2.0 + 1.5 * card_w + gap);

        // The difficulty, in a row between the title and the cards, or on a
        // phone beside the title.
        let (level_w, level_gap) = (if phone { 190.0 * u } else { 250.0 * u }, 14.0 * u);
        let levels_x = if phone { left + 426.0 * u } else { w / 2.0 - 1.5 * level_w - level_gap };
        let (levels_y, levels_h) = if phone { PHONE_ROW } else { (LEVELS_Y, LEVELS_H) };
        for (i, button) in self.levels.iter_mut().enumerate() {
            button.place(levels_x + i as f32 * (level_w + level_gap), levels_y * u, level_w, levels_h * u);
        }
        self.sound_pressed = false;
        if device::touch() {
            if phone {
                self.sound.place(right - 454.0 * u, levels_y * u, 120.0 * u, levels_h * u);
            } else {
                self.sound.place(w - edge - 200.0 * u, h - 86.0 * u, 200.0 * u, 58.0 * u);
            }
            self.sound_pressed = self.sound.update(input);
        }
        let mut chosen = (input.typed == Some('d')).then(|| self.level.next());
        for level in Level::ALL {
            if self.levels[level as usize].update(input) {
                chosen = Some(level);
            }
        }
        if let Some(level) = chosen {
            self.choose_level(level, out);
        }

        // Each row of cards is centred.
        let shown = self.on_page();
        let count = shown.len();
        // The cards on the other pages too, so that a page is in order on the
        // frame that it is turned to.
        let all = self.cards.len();
        for index in 0..all {
            let (row, column) = (index % PER_PAGE / 3, index % 3);
            let in_row = (all - (index - column)).min(3);
            let row_w = in_row as f32 * card_w + (in_row - 1) as f32 * gap;
            self.cards[index].place(w / 2.0 - row_w / 2.0 + column as f32 * (card_w + gap), top + row as f32 * (card_h + gap), card_w, card_h);
        }
        let (button_w, button_y) = (360.0 * u, top + 2.0 * card_h + gap + 20.0 * u);
        if phone {
            self.previous.place(right - 310.0 * u, levels_y * u, 100.0 * u, levels_h * u);
            self.next.place(right - 100.0 * u, levels_y * u, 100.0 * u, levels_h * u);
        } else {
            // Out to the sides, as far as the screen goes.
            let out = (620.0 * u).min(w / 2.0 - edge);
            self.previous.place(w / 2.0 - out, button_y, button_w, 66.0 * u);
            self.next.place(w / 2.0 + out - button_w, button_y, button_w, 66.0 * u);
        }

        self.explain.1 = (self.explain.1 - input.dt).max(0.0);
        if paged {
            let back = self.previous.update(input) || input.typed == Some('<');
            let forward = self.next.update(input) || input.typed == Some('>');
            if back || forward {
                self.turn(if forward { 1 } else { -1 }, out);
                return None;
            }
        }
        let mut picked = input
            .typed
            .and_then(|key| key.to_digit(10))
            .map(|n| (n as usize).wrapping_sub(1))
            .filter(|&i| i < count)
            .map(|i| shown.start + i);
        for index in shown {
            if self.cards[index].update(input) {
                picked = picked.or(Some(index));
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

    /// The sound button was pressed in the last update.
    pub fn sound_pressed(&self) -> bool {
        self.sound_pressed
    }

    pub fn render(&self, g: &mut Shapes, input: &Input, sound: &str) {
        let (w, h, u) = (g.w, g.h, g.unit());
        let phone = device::get().phone;
        self.draw_room(g);
        let (title_x, title_y, title_px) = if phone {
            let px = 400.0 * u / Shapes::title_width(1.0, "MOTION ARCADE");
            (w / 2.0 - 1.5 * 400.0 * u * self.scale - 20.0 * u + 200.0 * u, (PHONE_ROW.0 + PHONE_ROW.1 / 2.0) * u - 3.5 * px, px)
        } else {
            (w / 2.0, 28.0 * u, 7.6 * u)
        };
        g.title(title_x, title_y, title_px, "MOTION ARCADE", rgb(ui::TITLE[0], 1.0), rgb(ui::TITLE[1], 1.0), rgb(ui::TITLE[2], 1.0));
        let keys = match self.on_page().len() {
            0 => String::new(),
            1 => "PRESS 1".into(),
            n => format!("PRESS 1 TO {n}"),
        };
        let hint = if self.cards.is_empty() {
            ("NO GAMES FOUND. BUILD AND INSTALL ONE WITH THE ARCADE TOOL, THEN IT WILL SHOW UP HERE.".to_string(), AMBER)
        } else {
            (if device::touch() { "TAP A GAME TO PLAY IT".to_string() } else { format!("CLICK A GAME, OR {keys}") }, MUTED)
        };
        // On a phone it goes under the cards, unless there is more to say there.
        if !phone {
            g.text_centered(w / 2.0, 94.0 * u, 2.5 * u, &hint.0, rgb(hint.1, 1.0));
        } else if self.notice.is_none() {
            g.text_centered(w / 2.0, h - 62.0 * u, 2.5 * u, &hint.0, rgb(hint.1, 1.0));
        }

        // The difficulty: the chosen level filled in its colour, the others
        // dark, with what the chosen one means to the right.
        let first = &self.levels[0];
        let middle = first.y + first.h / 2.0;
        if device::touch() {
            if !phone {
                g.text_right(first.x - 22.0 * u, middle - 8.0 * u, 2.4 * u, "DIFFICULTY", rgb(PAPER, 1.0));
            }
        } else {
            g.text_right(first.x - 22.0 * u, middle - 16.0 * u, 2.4 * u, "DIFFICULTY", rgb(PAPER, 1.0));
            g.text_right(first.x - 22.0 * u, middle + 6.0 * u, 1.8 * u, "KEY D", rgb(DIM, 1.0));
        }
        for level in Level::ALL {
            let b = &self.levels[level as usize];
            let on = level == self.level;
            let color = ui::level_color(level);
            ui::candy(g, b.x, b.y, b.w, b.h, 18.0 * u, rgb(if on { color } else { arcade_sdk::QUIET }, 1.0));
            b.draw_glow(g, 18.0 * u);
            let px = 3.4 * u;
            g.text_centered(b.x + b.w / 2.0, middle - 3.5 * px, px, level.name(), rgb(if on { INK } else { PAPER }, 1.0));
        }
        let last = &self.levels[2];
        for (n, line) in wrap(about(self.level), 14).iter().enumerate().filter(|_| !phone) {
            g.text(last.x + last.w + 22.0 * u, middle - 18.0 * u + n as f32 * 20.0 * u, 1.8 * u, line, rgb(ui::level_color(self.level), 1.0));
        }

        // One unit inside a card, which may be drawn smaller than full size.
        let cu = u * self.scale;
        for i in self.on_page() {
            let (card, entry) = (&self.cards[i], &self.entries[i]);
            let hot = card.is_hot();
            let broken = entry.problem.is_some();
            draw_box(g, card, cu, if broken { 0x3A3F4A } else { BACKS[i % BACKS.len()] }, hot && !broken);
            let (cx, top) = (card.x + card.w / 2.0, card.y);
            match &entry.cover {
                Some(cover) => cover(g, cx, top + 82.0 * cu, cu),
                // No picture to show for a game whose code cannot be run.
                None => {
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
                    let tagline = entry.tagline.to_uppercase();
                    let px = (1.8 * device::larger() * cu).min((card.w - 44.0 * cu) / Shapes::text_width(1.0, &tagline).max(1.0));
                    g.text_centered(cx, top + 202.0 * cu, px, &tagline, rgb(MUTED, 1.0));
                    let best = self.bests[i].map_or("NOT PLAYED YET".to_string(), |best| format!("BEST {best}"));
                    g.text(card.x + 24.0 * cu, foot_y, foot, &best, rgb(AMBER, 1.0));
                    if entry.players.1 >= 2 {
                        // In the top corner, on a dark tab in case the picture reaches it.
                        let label = format!("{}-{} PLAYERS", entry.players.0, entry.players.1);
                        let wide = Shapes::text_width(1.7 * cu, &label) + 18.0 * cu;
                        g.rrect(card.x + card.w - 17.0 * cu - wide, top + 16.0 * cu, wide, 24.0 * cu, 8.0 * cu, rgb(0x0B0E16, 0.62));
                        g.text_right(card.x + card.w - 26.0 * cu, top + 22.0 * cu, 1.7 * cu, &label, rgb(PAPER, 0.8));
                    }
                }
            }
            if !device::touch() {
                g.text_right(card.x + card.w - 24.0 * cu, foot_y, foot, &format!("KEY {}", i % PER_PAGE + 1), rgb(DIM, 1.0));
            }
        }
        if self.pages() > 1 && phone {
            let (pb, nb) = (&self.previous, &self.next);
            for (b, way) in [(pb, -1.0), (nb, 1.0)] {
                b.draw_quiet(g, " ");
                let (x, y, size) = (b.x + b.w / 2.0, b.y + b.h / 2.0, 18.0 * u);
                g.line(x - way * size * 0.5, y - size, x + way * size * 0.5, y, 6.0 * u, rgb(PAPER, 1.0));
                g.line(x + way * size * 0.5, y, x - way * size * 0.5, y + size, 6.0 * u, rgb(PAPER, 1.0));
            }
            let (x, y) = ((pb.x + pb.w + nb.x) / 2.0, pb.y + pb.h / 2.0);
            g.text_centered(x, y - 20.0 * u, 2.0 * u, "PAGE", rgb(MUTED, 1.0));
            g.text_centered(x, y + 2.0 * u, 2.8 * u, &format!("{} OF {}", self.page + 1, self.pages()), rgb(PAPER, 1.0));
        } else if self.pages() > 1 {
            self.previous.draw_quiet(g, "PREVIOUS");
            self.next.draw_quiet(g, "NEXT");
            // Chevrons on the outer side of each button.
            let (pb, nb) = (&self.previous, &self.next);
            let size = 14.0 * u;
            for (x, y, way) in [(pb.x + 34.0 * u, pb.y + pb.h / 2.0, -1.0), (nb.x + nb.w - 34.0 * u, nb.y + nb.h / 2.0, 1.0)] {
                g.line(x - way * size * 0.5, y - size, x + way * size * 0.5, y, 4.0 * u, rgb(PAPER, 1.0));
                g.line(x + way * size * 0.5, y, x - way * size * 0.5, y + size, 4.0 * u, rgb(PAPER, 1.0));
            }
            // One dot per page, the page showing filled in.
            let y = pb.y + pb.h / 2.0;
            let pages = self.pages();
            for page in 0..pages {
                let x = w / 2.0 + (page as f32 - (pages - 1) as f32 / 2.0) * 34.0 * u;
                let color = if page == self.page { rgb(PAPER, 1.0) } else { rgb(DIM, 0.5) };
                g.ball(x, y - 12.0 * u, 7.5 * u, 7.5 * u, 0.0, color, 0.7);
            }
            let keys = if device::touch() { "" } else { "   ARROW KEYS TURN" };
            let label = format!("PAGE {} OF {pages}{keys}", self.page + 1);
            g.text_centered(w / 2.0, y + 8.0 * u, 1.8 * u, &label, rgb(DIM, 1.0));
        }
        // Why the problem card last picked cannot be played, in full.
        if self.explain.1 > 0.0 {
            if let Some((headline, detail)) = self.entries.get(self.explain.0).and_then(|entry| entry.problem.as_ref()) {
                let title = self.entries[self.explain.0].title.to_uppercase();
                let lines = wrap(&format!("{title}: {headline}. {}", detail.to_uppercase()), 92);
                let tall = (28.0 + 26.0 * lines.len() as f32) * u;
                ui::panel(g, w / 2.0 - 620.0 * u, 836.0 * u - tall, 1240.0 * u, tall, 16.0 * u, 1.0);
                ui::panel(g, w / 2.0 - 620.0 * u, 836.0 * u - tall, 1240.0 * u, tall, 16.0 * u, 1.0);
                for (n, line) in lines.iter().enumerate() {
                    g.text_centered(w / 2.0, 850.0 * u - tall + 26.0 * n as f32 * u, 2.0 * u, line, rgb(AMBER, 1.0));
                }
            }
        }

        if let Some(notice) = &self.notice {
            let lines = wrap(notice, 44);
            let (px, step) = (2.2 * u, 25.0 * u);
            let widest = lines.iter().map(|line| Shapes::text_width(px, line)).fold(0.0, f32::max) + 48.0 * u;
            let tall = lines.len() as f32 * step + 22.0 * u;
            let y = h - 18.0 * u - tall;
            ui::panel(g, w / 2.0 - widest / 2.0, y, widest, tall, 16.0 * u, 1.0);
            ui::panel(g, w / 2.0 - widest / 2.0, y, widest, tall, 16.0 * u, 1.0);
            for (n, line) in lines.iter().enumerate() {
                g.text_centered(w / 2.0, y + 16.0 * u + n as f32 * step, px, line, rgb(AMBER, 1.0));
            }
        }

        ui::tracking_chip(g, input);
        if !device::touch() {
            return ui::chip(g, true, &format!("ESC = QUIT   M = SOUND ({sound})"), None);
        }
        let b = &self.sound;
        if phone {
            b.draw_quiet(g, " ");
            g.text_centered(b.x + b.w / 2.0, b.y + b.h / 2.0 - 20.0 * u, 2.0 * u, "SOUND", rgb(MUTED, 1.0));
            g.text_centered(b.x + b.w / 2.0, b.y + b.h / 2.0 + 2.0 * u, 2.8 * u, sound, rgb(PAPER, 1.0));
        } else {
            ui::candy(g, b.x, b.y, b.w, b.h, 18.0 * u, rgb(arcade_sdk::QUIET, 1.0));
            g.text_centered(b.x + b.w / 2.0, b.y + b.h / 2.0 - 3.5 * 2.8 * u, 2.8 * u, &format!("SOUND {sound}"), rgb(PAPER, 1.0));
        }
    }
}

/// The colours at the back of the boxes, by place on the page.
const BACKS: [u32; PER_PAGE] = [0x2A7F8C, 0x7A4A94, 0x3B62B0, 0xB5563A, 0x3C8052, 0xAA7F2A];
const WALNUT: [u32; 2] = [0x7B4A26, 0x3B2010];
/// Wood with its grain along the board.
const WOOD: Grain = Grain { soft: 0.12, fine: 0.06, streak: 0.62, pebble: 0.0 };

/// A board lying level, lit from above: `y` is its top edge.
fn draw_board(g: &mut Shapes, x: f32, y: f32, wide: f32, tall: f32, tone: f32) {
    let u = g.unit();
    let turn = std::f32::consts::FRAC_PI_2;
    g.rough_rect(x + wide / 2.0, y + tall / 2.0, tall / 2.0, wide / 2.0, turn, shade(rgb(WALNUT[0], 1.0), tone), shade(rgb(WALNUT[1], 1.0), tone), WOOD, 460.0 * u);
    g.fade_rect(x, y, wide, tall, rgb(0xFFE2B0, 0.16), rgb(0x000000, 0.4));
    g.rect(x, y, wide, 1.6 * u, rgb(0xFFE2B0, 0.4));
}

/// The box a game's picture stands in: a walnut frame round a coloured back,
/// with a lamp over it.
fn draw_box(g: &mut Shapes, card: &Button, cu: f32, back: u32, hot: bool) {
    let (x, y, w, h) = (card.x, card.y, card.w, card.h);
    let frame = 11.0 * cu;
    let bright = if hot { 1.35 } else { 1.0 };
    g.soft_rrect(x - 2.0 * cu, y + 10.0 * cu, w + 4.0 * cu, h, 14.0 * cu, 20.0 * cu, rgb(0x000000, 0.6));
    if hot {
        g.soft_rrect(x, y, w, h, 14.0 * cu, 26.0 * cu, rgb(0xFFC46B, 0.55));
    }
    // The frame, with its grain running round.
    g.fade_rrect(x, y, w, h, 12.0 * cu, shade(rgb(0x9A6236, 1.0), bright), shade(rgb(0x4A2A15, 1.0), bright));
    let (one, two) = (shade(rgb(WALNUT[0], 0.8), 1.3 * bright), shade(rgb(WALNUT[1], 0.8), bright));
    let (long, tall) = (w / 2.0 - 6.0 * cu, h / 2.0 - 6.0 * cu);
    let turn = std::f32::consts::FRAC_PI_2;
    for side in [-1.0, 1.0] {
        g.rough_rect(x + w / 2.0, y + h / 2.0 + side * (h / 2.0 - frame / 2.0), frame / 2.0 - 1.5 * cu, long, turn, one, two, WOOD, 420.0 * cu);
        g.rough_rect(x + w / 2.0 + side * (w / 2.0 - frame / 2.0), y + h / 2.0, frame / 2.0 - 1.5 * cu, tall, 0.0, one, two, WOOD, 420.0 * cu);
    }
    g.outline(x, y, w, h, 12.0 * cu, 1.6 * cu, rgb(0xFFE2B0, 0.35));
    // Inside: the coloured back, darker towards the foot, where the words go.
    let (ix, iy, iw, ih) = (x + frame, y + frame, w - 2.0 * frame, h - 2.0 * frame);
    let color = shade(rgb(back, 1.0), if hot { 1.2 } else { 0.95 });
    let floor = 146.0 * cu - frame;
    g.fade_rrect(ix, iy, iw, ih, 5.0 * cu, color, shade(color, 0.2));
    // The lamp's light on the back, and the shadow of the frame's top edge.
    g.shine(x + w / 2.0, iy + 52.0 * cu, 190.0 * cu, 92.0 * cu, mix(rgb(0xFFE9BF, 0.3), rgb(back, 0.3), 0.35));
    g.fade_rrect(ix, iy, iw, 26.0 * cu, 5.0 * cu, rgb(0x000000, 0.5), rgb(0x000000, 0.0));
    let (dark, clear) = (rgb(0x000000, 0.4), rgb(0x000000, 0.0));
    g.quad([(ix, iy), (ix + 18.0 * cu, iy), (ix, iy + ih), (ix + 18.0 * cu, iy + ih)], [dark, clear, dark, clear]);
    g.quad([(ix + iw - 18.0 * cu, iy), (ix + iw, iy), (ix + iw - 18.0 * cu, iy + ih), (ix + iw, iy + ih)], [clear, dark, clear, dark]);
    g.fade_rrect(ix, iy + floor, iw, ih - floor, 5.0 * cu, rgb(0x0B0E16, 0.72), rgb(0x0B0E16, 0.86));
    g.rect(ix, iy + floor, iw, 1.4 * cu, rgb(0xFFE2B0, 0.22));
}

impl Library {
    /// The wall behind the boxes and the shelves they stand on, in lamplight.
    fn draw_room(&self, g: &mut Shapes) {
        let (w, h, u) = (g.w, g.h, g.unit());
        let plaster = Grain { soft: 0.5, fine: 0.14, streak: 0.0, pebble: 0.0 };
        g.rough_rect(w / 2.0, h / 2.0, w / 2.0, h / 2.0, 0.0, rgb(0x1D3A4C, 1.0), rgb(0x142B3B, 1.0), plaster, 620.0 * u);
        g.fade_rect(0.0, 0.0, w, h, rgb(0x05070D, 0.25), rgb(0x05070D, 0.72));
        g.shine(w * 0.5, 60.0 * u, 0.6 * w, 330.0 * u, rgb(0xFFB765, 0.22));
        for column in [-1.0, 0.0, 1.0] {
            g.shine(w / 2.0 + column * 400.0 * u, 300.0 * u, 300.0 * u, 260.0 * u, rgb(0xFFB765, 0.1));
        }
        let shown = self.on_page();
        for index in shown.clone().step_by(3) {
            let y = self.cards[index].y + self.cards[index].h - 2.0 * u;
            let half = if device::get().phone { 1.5 * self.cards[index].w + 50.0 * u } else { 650.0 * u };
            g.fade_rect(w / 2.0 - half + 10.0 * u, y + 15.0 * u, 2.0 * half - 20.0 * u, 34.0 * u, rgb(0x000000, 0.5), rgb(0x000000, 0.0));
            draw_board(g, w / 2.0 - half, y, 2.0 * half, 16.0 * u, 1.1);
        }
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
    fn six_games_fit_one_page_at_full_size() {
        let mut library = Library::new((0..6).map(|i| entry(&format!("Game {i}"), false)).collect(), false);
        library.update(&Input::default(), 1440.0, 900.0, &mut Out::default());
        assert_eq!((library.pages(), library.scale), (1, 1.0));
        assert!(library.next_button().is_none());
        // A page key does nothing with only one page.
        library.update(&press('>'), 1440.0, 900.0, &mut Out::default());
        assert_eq!(library.page(), 0);
    }

    #[test]
    fn more_than_six_games_go_onto_further_pages() {
        let mut library = Library::new((0..8).map(|i| entry(&format!("Game {i}"), false)).collect(), false);
        library.update(&Input::default(), 1440.0, 900.0, &mut Out::default());
        assert_eq!(library.pages(), 2);
        for card in &library.cards[..6] {
            assert!(card.x >= 0.0 && card.x + card.w <= 1440.0 && card.y >= 170.0 && card.y + card.h <= 720.0);
        }
        // The page buttons sit under the cards, clear of them and of the chips at the bottom.
        let (_, next_y) = library.next_button().unwrap();
        assert!(next_y > library.cards[3].y + library.cards[3].h && next_y < 820.0);
        // Number keys pick from the page showing.
        assert_eq!(library.update(&press('2'), 1440.0, 900.0, &mut Out::default()), Some(1));
        assert_eq!(library.update(&press('>'), 1440.0, 900.0, &mut Out::default()), None);
        assert_eq!(library.page(), 1);
        assert_eq!(library.update(&press('2'), 1440.0, 900.0, &mut Out::default()), Some(7));
        assert_eq!(library.update(&press('3'), 1440.0, 900.0, &mut Out::default()), None);
        // The last page's two cards are centred.
        let (a, b) = (&library.cards[6], &library.cards[7]);
        assert!(((a.x + b.x + b.w) / 2.0 - 720.0).abs() < 0.5);
        // Pages wrap around both ways.
        library.update(&press('>'), 1440.0, 900.0, &mut Out::default());
        assert_eq!(library.page(), 0);
        library.update(&press('<'), 1440.0, 900.0, &mut Out::default());
        assert_eq!(library.page(), 1);
    }

    #[test]
    fn a_hand_held_on_a_card_or_a_button_chooses_nothing() {
        let mut library = Library::new((0..7).map(|i| entry(&format!("Game {i}"), false)).collect(), false);
        let (w, h) = (1440.0, 900.0);
        library.update(&Input::default(), w, h, &mut Out::default());
        for (x, y) in [library.next_button().unwrap(), library.card(0), library.level_button(Level::Advanced)] {
            let hand = Input { cursors: vec![arcade_sdk::Cursor { player: 0, id: 1, x, y }], ..Default::default() };
            for _ in 0..1200 {
                assert_eq!(library.update(&hand, w, h, &mut Out::default()), None);
            }
        }
        assert_eq!((library.page(), library.level()), (0, Level::Kids));
    }

    #[test]
    fn a_mouse_click_chooses_at_once() {
        let mut library = Library::new((0..7).map(|i| entry(&format!("Game {i}"), false)).collect(), false);
        let (w, h) = (1440.0, 900.0);
        library.update(&Input::default(), w, h, &mut Out::default());
        let click = |at: (f32, f32)| Input { click: Some(at), ..Default::default() };
        // On NEXT, then on the only card of the second page, then on nothing.
        let next = library.next_button().unwrap();
        assert_eq!(library.update(&click(next), w, h, &mut Out::default()), None);
        assert_eq!(library.page(), 1);
        library.update(&Input::default(), w, h, &mut Out::default());
        let card = library.card(6);
        assert_eq!(library.update(&click(card), w, h, &mut Out::default()), Some(6));
        assert_eq!(library.update(&click((5.0, 5.0)), w, h, &mut Out::default()), None);
    }

    #[test]
    fn long_text_wraps_at_spaces() {
        assert_eq!(wrap("one two three four", 9), ["one two", "three", "four"]);
    }


    #[test]
    fn a_level_is_chosen_by_a_click_or_the_d_key() {
        let mut library = Library::new(vec![entry("One", false)], false);
        assert_eq!(library.level(), Level::Kids, "it opens on Kids");
        library.update(&Input::default(), 1440.0, 900.0, &mut Out::default());

        // A click chooses at once, and says so with a sound.
        let mut out = Out::default();
        let click = Input { now: 10.0, click: Some(library.level_button(Level::Advanced)), ..Default::default() };
        assert_eq!(library.update(&click, 1440.0, 900.0, &mut out), None);
        assert_eq!(library.level(), Level::Advanced);
        assert!(!out.sounds.is_empty());
        // Choosing the level already chosen does nothing.
        let mut out = Out::default();
        library.update(&Input { now: 10.1, click: Some(library.level_button(Level::Advanced)), ..Default::default() }, 1440.0, 900.0, &mut out);
        assert!(out.sounds.is_empty());

        // D goes round: advanced, kids, normal.
        library.update(&Input { now: 10.2, typed: Some('d'), ..Default::default() }, 1440.0, 900.0, &mut Out::default());
        assert_eq!(library.level(), Level::Kids);
        library.update(&Input { now: 10.3, typed: Some('d'), ..Default::default() }, 1440.0, 900.0, &mut Out::default());
        assert_eq!(library.level(), Level::Normal);
    }

    #[test]
    fn the_level_buttons_sit_between_the_hint_and_the_cards() {
        for games in [3, 8] {
            let mut library = Library::new((0..games).map(|i| entry(&format!("Game {i}"), false)).collect(), false);
            library.update(&Input::default(), 1440.0, 900.0, &mut Out::default());
            let bottom = library.levels.iter().map(|b| b.y + b.h).fold(0.0, f32::max);
            let first_card = library.cards[0].y;
            assert!(bottom + 10.0 < first_card, "{games} games: buttons end at {bottom}, cards start at {first_card}");
            // Side by side, not touching.
            assert!(library.levels[0].x + library.levels[0].w < library.levels[1].x);
            assert!(library.levels[1].x + library.levels[1].w < library.levels[2].x);
        }
    }
}
