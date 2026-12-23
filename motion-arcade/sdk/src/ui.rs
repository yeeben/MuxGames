//! Pieces every game's screens share: colours, saved scores, the tracking
//! chip, the results screen and the menu sounds.

use std::path::PathBuf;

use crate::{Shapes, rgb};
use crate::{DwellButton, Input, Level, Out, Sfx, Wave, note};

pub const CYAN: u32 = 0x3DD9FF;
pub const AMBER: u32 = 0xFFB020;
pub const INK: u32 = 0x04212B;
pub const PAPER: u32 = 0xF5F7FA;
pub const MUTED: u32 = 0xC9D1DC;
pub const DIM: u32 = 0x9AA4B2;
pub const PANEL: u32 = 0x0E1116;
pub const CARD: u32 = 0x1B2028;
pub const GREEN: u32 = 0x4ADE80;
/// Player 1 is blue and player 2 is pink, everywhere.
pub const PLAYER_COLORS: [u32; 2] = [0x4D8DFF, 0xFF6FB5];

/// A game's past scores, best first, kept in text files between runs. Each
/// difficulty level has its own list, so a round on Kids is never measured
/// against one on Advanced. `best`, `top` and `add` work on the list of the
/// level last given to `at`.
pub struct Scores {
    lists: [Vec<u32>; 3],
    paths: Option<[PathBuf; 3]>,
    level: Level,
}

impl Scores {
    /// `name` picks the files, for example "blade-rush". With `saved` false
    /// the scores live in memory only, which the scripted test rounds use.
    pub fn load(name: &str, saved: bool) -> Self {
        // Normal keeps the name the one list had before there were levels.
        let paths = std::env::var_os("HOME").filter(|_| saved).map(|home| {
            Level::ALL.map(|level| {
                let level = level.pick("-kids", "", "-advanced");
                PathBuf::from(&home).join(format!("Library/Application Support/MotionArcade/{name}{level}-scores.txt"))
            })
        });
        let read = |path: &PathBuf| {
            let mut list: Vec<u32> = std::fs::read_to_string(path)
                .map(|text| text.lines().filter_map(|line| line.trim().parse().ok()).collect())
                .unwrap_or_default();
            list.sort_by(|a, b| b.cmp(a));
            list
        };
        let lists = paths.as_ref().map(|paths| [read(&paths[0]), read(&paths[1]), read(&paths[2])]).unwrap_or_default();
        Self { lists, paths, level: Level::Normal }
    }

    /// Turns to one level's list.
    pub fn at(&mut self, level: Level) -> &mut Self {
        self.level = level;
        self
    }

    pub fn level(&self) -> Level {
        self.level
    }

    fn list(&self) -> &Vec<u32> {
        &self.lists[self.level as usize]
    }

    pub fn best(&self) -> Option<u32> {
        self.list().first().copied()
    }

    pub fn top(&self) -> &[u32] {
        &self.list()[..self.list().len().min(5)]
    }

    /// Records a finished round and returns the best score before it.
    pub fn add(&mut self, score: u32) -> u32 {
        let previous_best = self.best().unwrap_or(0);
        let list = &mut self.lists[self.level as usize];
        list.push(score);
        list.sort_by(|a, b| b.cmp(a));
        list.truncate(50);
        if let Some(path) = self.paths.as_ref().map(|paths| &paths[self.level as usize]) {
            let text: String = self.list().iter().map(|s| format!("{s}\n")).collect();
            let saved = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(path, text));
            if let Err(e) = saved {
                eprintln!("Could not save scores to {}: {e}", path.display());
            }
        }
        previous_best
    }
}

/// The colour that stands for a level wherever it is named.
pub fn level_color(level: Level) -> u32 {
    level.pick(GREEN, CYAN, 0xFF6B81)
}

/// A line naming the level, centred at `y`, for a start screen.
pub fn level_line(g: &mut Shapes, y: f32, level: Level) {
    let u = g.unit();
    let text = format!("DIFFICULTY: {}", level.name());
    let px = 2.2 * u;
    let width = Shapes::text_width(px, &text) + 36.0 * u;
    g.rrect(g.w / 2.0 - width / 2.0, y - 10.0 * u, width, 20.0 * u + 7.0 * px, (10.0 * u + 3.5 * px).min(22.0 * u), rgb(level_color(level), 0.14));
    g.text_centered(g.w / 2.0, y, px, &text, rgb(level_color(level), 1.0));
}

/// The left edge of centred content that is 1200 design units wide.
pub fn left_edge(w: f32, h: f32) -> f32 {
    let u = h / 900.0;
    (w / 2.0 - 600.0 * u).max(40.0 * u)
}

/// A small dark pill of text in a bottom corner. `dot` adds a status light.
pub fn chip(g: &mut Shapes, right: bool, text: &str, dot: Option<u32>) {
    let (w, h, u) = (g.w, g.h, g.unit());
    let px = 2.0 * u;
    let pad = 16.0 * u;
    let width = Shapes::text_width(px, text) + pad * 2.0 + if dot.is_some() { 20.0 * u } else { 0.0 };
    let x = if right { w - 48.0 * u - width } else { 48.0 * u };
    let y = h - 36.0 * u - 34.0 * u;
    g.rrect(x, y, width, 34.0 * u, 17.0 * u, rgb(PANEL, 0.82));
    let mut text_x = x + pad;
    if let Some(color) = dot {
        g.circle(x + pad + 5.0 * u, y + 17.0 * u, 5.0 * u, rgb(color, 1.0));
        text_x += 20.0 * u;
    }
    g.text(text_x, y + 17.0 * u - 3.5 * px, px, text, rgb(MUTED, 1.0));
}

/// Bottom left: how many hands are tracked, the frame rate and the camera delay.
pub fn tracking_chip(g: &mut Shapes, input: &Input) {
    let hands = input.cursors.len();
    let text = format!(
        "{hands} {}   {:.0} FPS   {:.0} MS",
        if hands == 1 { "HAND" } else { "HANDS" },
        input.fps,
        input.latency_ms
    );
    chip(g, false, &text, (hands > 0).then_some(GREEN));
}

/// The gap between two buttons side by side, in design units.
pub const BUTTON_GAP: f32 = 24.0;

/// Places the button that goes back a screen and a screen's main button side
/// by side, the pair centred on `cx`: back on the left, where it always is,
/// then the main button, `main_w` wide. Both are `height` tall.
pub fn place_back_and_main(back: &mut DwellButton, main: &mut DwellButton, cx: f32, y: f32, main_w: f32, height: f32, h: f32) {
    let u = h / 900.0;
    let back_w = 300.0 * u;
    let x = cx - (back_w + BUTTON_GAP * u + main_w) / 2.0;
    back.place(x, y, back_w, height);
    main.place(x + back_w + BUTTON_GAP * u, y, main_w, height);
}

/// Draws the back button with an arrow before its label, such as "LIBRARY".
pub fn draw_back(g: &mut Shapes, back: &DwellButton, label: &str) {
    let u = g.unit();
    g.rrect(back.x, back.y, back.w, back.h, 22.0 * u, rgb(0x232A35, 1.0));
    let (x, y, size) = (back.x + 34.0 * u, back.y + back.h / 2.0, 13.0 * u);
    g.line(x + size * 0.5, y - size, x - size * 0.5, y, 4.0 * u, rgb(PAPER, 1.0));
    g.line(x - size * 0.5, y, x + size * 0.5, y + size, 4.0 * u, rgb(PAPER, 1.0));
    let room = back.w - 78.0 * u;
    let px = (4.5 * u).min(room / Shapes::text_width(1.0, label).max(1.0));
    g.text_centered(back.x + 58.0 * u + room / 2.0, y - 3.5 * px, px, label, rgb(PAPER, 1.0));
    back.draw_veil(g, 22.0 * u);
    back.draw_ring(g);
}

/// The choice between one player and two, on a game's start screen: two
/// buttons side by side, the one in force lit. Choosing asks the host for
/// that many players with `Out::players`; the key T swaps between them.
pub struct PlayerChoice {
    buttons: [DwellButton; 2],
}

impl Default for PlayerChoice {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerChoice {
    /// Each button's width and height, and the gap between them, in design units.
    pub const BUTTON: (f32, f32) = (230.0, 62.0);
    pub const GAP: f32 = 12.0;

    pub fn new() -> Self {
        Self { buttons: [DwellButton::new(), DwellButton::new()] }
    }

    /// Call every frame the start screen shows. The pair is centred on
    /// `cx` with its top at `y`, in pixels.
    pub fn update(&mut self, input: &Input, cx: f32, y: f32, h: f32, out: &mut Out) {
        let u = h / 900.0;
        let (bw, bh) = (Self::BUTTON.0 * u, Self::BUTTON.1 * u);
        let swap = input.typed == Some('t');
        for (i, button) in self.buttons.iter_mut().enumerate() {
            let wanted = i as u8 + 1;
            button.place(cx - bw - Self::GAP * u / 2.0 + i as f32 * (bw + Self::GAP * u), y, bw, bh);
            let pressed = button.update(input) || (swap && input.players != wanted);
            if pressed && input.players != wanted && out.players.is_none() {
                out.players = Some(wanted);
                out.sounds.extend(sfx_select());
            }
        }
    }

    pub fn draw(&self, g: &mut Shapes, input: &Input) {
        let u = g.unit();
        for (i, button) in self.buttons.iter().enumerate() {
            let chosen = input.players == i as u8 + 1;
            let radius = button.h / 2.0;
            g.rrect(button.x, button.y, button.w, button.h, radius, rgb(if chosen { CYAN } else { 0x232A35 }, 1.0));
            let label = if i == 0 { "1 PLAYER" } else { "2 PLAYERS" };
            let px = 3.2 * u;
            g.text_centered(button.x + button.w / 2.0, button.y + button.h / 2.0 - 3.5 * px, px, label, rgb(if chosen { INK } else { PAPER }, 1.0));
            button.draw_veil(g, radius);
            button.draw_ring(g);
        }
    }

    /// For the test bots: the middle of the button for `players` players.
    pub fn button(&self, players: u8) -> (f32, f32) {
        let b = &self.buttons[(players.clamp(1, 2) - 1) as usize];
        (b.x + b.w / 2.0, b.y + b.h / 2.0)
    }
}

/// Where the two buttons on a results screen go, under the results: the
/// one that goes back, then play again.
pub fn place_results_buttons(again: &mut DwellButton, back: &mut DwellButton, w: f32, h: f32) {
    let u = h / 900.0;
    let x0 = left_edge(w, h);
    back.place(x0, 620.0 * u, 300.0 * u, 110.0 * u);
    again.place(x0 + (300.0 + BUTTON_GAP) * u, 620.0 * u, 380.0 * u, 110.0 * u);
}

pub struct Results<'a> {
    /// For example "BLADE RUSH   ROUND OVER".
    pub heading: &'a str,
    pub score: u32,
    pub previous_best: u32,
    /// Three boxes: label, value, colour of the value.
    pub stats: [(&'a str, String, u32); 3],
    /// The best rounds, this one included, best first.
    pub top: &'a [u32],
    /// The level the round was played at, which is the list `top` is from.
    pub level: Level,
}

/// The screen that closes a round: the score against your best, three stats
/// and the top five rounds. The caller draws its buttons on top.
pub fn draw_results(g: &mut Shapes, r: &Results) {
    let (w, h, u) = (g.w, g.h, g.unit());
    g.rect(0.0, 0.0, w, h, rgb(0x080A0E, 0.6));
    let x0 = left_edge(w, h);

    g.text(x0, 90.0 * u, 2.5 * u, r.heading, rgb(0x9BEBFF, 1.0));
    g.text(x0, 130.0 * u, 22.0 * u, &r.score.to_string(), rgb(PAPER, 1.0));

    let new_best = r.score > r.previous_best && r.score > 0;
    let (badge, fill, ink) = if new_best && r.previous_best > 0 {
        (format!("NEW BEST   +{} OVER {}", r.score - r.previous_best, r.previous_best), GREEN, 0x86EFAC)
    } else if new_best {
        ("NEW BEST".to_string(), GREEN, 0x86EFAC)
    } else {
        (format!("BEST {}", r.previous_best), 0xFFFFFF, MUTED)
    };
    let badge_w = Shapes::text_width(3.0 * u, &badge) + 40.0 * u;
    g.rrect(x0, 310.0 * u, badge_w, 48.0 * u, 24.0 * u, rgb(fill, 0.16));
    g.text(x0 + 20.0 * u, 310.0 * u + 24.0 * u - 10.5 * u, 3.0 * u, &badge, rgb(ink, 1.0));

    for (i, (label, value, color)) in r.stats.iter().enumerate() {
        let x = x0 + i as f32 * 236.0 * u;
        g.rrect(x, 400.0 * u, 220.0 * u, 124.0 * u, 20.0 * u, rgb(CARD, 0.92));
        g.text(x + 22.0 * u, 422.0 * u, 2.0 * u, label, rgb(MUTED, 1.0));
        g.text(x + 22.0 * u, 456.0 * u, 6.0 * u, value, rgb(*color, 1.0));
    }

    // Top five. This round's row is highlighted if it made the list.
    let panel_w = 440.0 * u;
    let px0 = (x0 + 760.0 * u).min(w - panel_w - 40.0 * u);
    g.rrect(px0, 90.0 * u, panel_w, 434.0 * u, 24.0 * u, rgb(PANEL, 0.88));
    g.text(px0 + 28.0 * u, 118.0 * u, 3.0 * u, "TOP 5 ROUNDS", rgb(PAPER, 1.0));
    g.text_right(px0 + panel_w - 28.0 * u, 121.5 * u, 2.0 * u, r.level.name(), rgb(level_color(r.level), 1.0));
    let this_row = r.top.iter().position(|&s| s == r.score);
    for (i, score) in r.top.iter().enumerate() {
        let y = 170.0 * u + i as f32 * 66.0 * u;
        let mine = this_row == Some(i);
        if mine {
            g.rrect(px0 + 16.0 * u, y, panel_w - 32.0 * u, 56.0 * u, 14.0 * u, rgb(CYAN, 1.0));
        }
        let text_y = y + 28.0 * u - 10.5 * u;
        g.text(px0 + 34.0 * u, text_y, 3.0 * u, &format!("{}", i + 1), rgb(if mine { INK } else { DIM }, 1.0));
        if mine {
            g.text(px0 + 80.0 * u, text_y + 3.5 * u, 2.0 * u, "THIS ROUND", rgb(INK, 1.0));
        }
        g.text_right(px0 + panel_w - 34.0 * u, text_y, 3.0 * u, &score.to_string(), rgb(if mine { INK } else { PAPER }, 1.0));
    }

    g.text(x0, 760.0 * u, 2.0 * u, "HOLD ON A BUTTON TO PRESS IT   RETURN = PLAY AGAIN   ESC = LIBRARY", rgb(DIM, 1.0));
}

/// A button was selected.
pub fn sfx_select() -> [Sfx; 2] {
    [
        Sfx::new(Wave::Triangle, note(3.0), note(3.0), 0.09, 0.35),
        Sfx::new(Wave::Triangle, note(10.0), note(10.0), 0.14, 0.35).after(0.07),
    ]
}

/// A round ended. `new_best` gets a brighter, rising phrase.
pub fn sfx_round_over(new_best: bool) -> Vec<Sfx> {
    let steps: &[f32] = if new_best { &[3.0, 7.0, 10.0, 15.0, 19.0] } else { &[10.0, 7.0, 3.0] };
    let gap = if new_best { 0.09 } else { 0.14 };
    steps
        .iter()
        .enumerate()
        .map(|(i, &step)| Sfx::new(Wave::Triangle, note(step), note(step), 0.3, 0.4).after(0.15 + i as f32 * gap))
        .collect()
}

/// One second passing near the end of a round.
pub fn sfx_tick() -> Sfx {
    Sfx::new(Wave::Sine, 880.0, 880.0, 0.06, 0.28)
}

/// Where a game is in its round.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Ready,
    Playing,
    Over { previous_best: u32 },
}

/// The words on a game's start screen.
pub struct Front<'a> {
    pub title: &'a str,
    pub tagline: &'a str,
    pub rules: &'a str,
}

/// The start screen, results screen and saved scores that wrap a round. A
/// game owns one, plays its round while `playing()`, and calls `finish` with
/// the score when the round ends.
pub struct Shell {
    pub phase: Phase,
    pub scores: Scores,
    start: DwellButton,
    again: DwellButton,
    library: DwellButton,
    /// The choice of one player or two, for a game that two can play.
    choice: Option<PlayerChoice>,
}

impl Shell {
    /// `name` picks the scores file. With `saved` false, scores stay in memory.
    pub fn new(name: &str, saved: bool) -> Self {
        Self {
            phase: Phase::Ready,
            scores: Scores::load(name, saved),
            start: DwellButton::new(),
            again: DwellButton::new(),
            library: DwellButton::new(),
            choice: None,
        }
    }

    /// For a game that two can play, left half against right half: its
    /// start screen then offers the choice of one player or two.
    pub fn for_one_or_two(mut self) -> Self {
        self.choice = Some(PlayerChoice::new());
        self
    }

    /// For the test bots: the middle of the start screen's button for
    /// `players` players, in a game that two can play.
    pub fn players_button(&self, players: u8) -> Option<(f32, f32)> {
        self.choice.as_ref().filter(|_| self.phase == Phase::Ready).map(|choice| choice.button(players))
    }

    pub fn playing(&self) -> bool {
        self.phase == Phase::Playing
    }

    /// Runs the start and results screens' buttons. Returns true on the frame
    /// a round should begin; the phase is then already `Playing`.
    pub fn menus(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) -> bool {
        let u = h / 900.0;
        self.scores.at(input.level);
        let go = match self.phase {
            Phase::Playing => return false,
            Phase::Ready => {
                place_back_and_main(&mut self.library, &mut self.start, w / 2.0, 730.0 * u, 360.0 * u, 110.0 * u, h);
                if let Some(choice) = self.choice.as_mut() {
                    choice.update(input, w / 2.0, 540.0 * u, h, out);
                }
                self.start.update(input)
            }
            Phase::Over { .. } => {
                place_results_buttons(&mut self.again, &mut self.library, w, h);
                self.again.update(input)
            }
        };
        if go || input.confirm {
            self.phase = Phase::Playing;
            out.sounds.extend(sfx_select());
            return true;
        }
        if self.library.update(input) {
            out.leave = true;
            out.sounds.extend(sfx_select());
        }
        false
    }

    /// Ends the round: records the score and shows the results.
    pub fn finish(&mut self, score: u32, out: &mut Out) {
        let previous_best = self.scores.add(score);
        out.sounds.extend(sfx_round_over(score > previous_best && score > 0));
        self.phase = Phase::Over { previous_best };
    }

    /// For the test bots: the centre of the button that starts a round, while
    /// a start or results screen is showing.
    pub fn button(&self) -> Option<(f32, f32)> {
        let b = match self.phase {
            Phase::Ready => &self.start,
            Phase::Over { .. } => &self.again,
            Phase::Playing => return None,
        };
        Some((b.x + b.w / 2.0, b.y + b.h / 2.0))
    }

    /// The start screen. The game draws its own picture above the title
    /// afterwards, around 150 design units from the top.
    pub fn draw_ready(&self, g: &mut Shapes, input: &Input, front: &Front) {
        let (w, h, u) = (g.w, g.h, g.unit());
        g.rect(0.0, 0.0, w, h, rgb(0x080A0E, 0.45));
        let title_px = (16.0f32).min(1300.0 / (front.title.len() as f32 * 6.0)) * u;
        g.text_centered(w / 2.0, 250.0 * u, title_px, front.title, rgb(PAPER, 1.0));
        g.text_centered(w / 2.0, 396.0 * u, 3.5 * u, front.tagline, rgb(PAPER, 1.0));
        g.text_centered(w / 2.0, 446.0 * u, 2.5 * u, front.rules, rgb(MUTED, 1.0));
        if input.players == 2 {
            g.text_centered(w / 2.0, 500.0 * u, 3.0 * u, "2 PLAYERS: LEFT HALF AGAINST RIGHT HALF", rgb(PAPER, 1.0));
        } else if let Some(best) = self.scores.best() {
            g.text_centered(w / 2.0, 500.0 * u, 3.0 * u, &format!("BEST {best}"), rgb(AMBER, 1.0));
        }
        level_line(g, 628.0 * u, input.level);
        if let Some(choice) = &self.choice {
            choice.draw(g, input);
        }
        self.start.draw(g, "START", CYAN, INK);
        let hint = if input.cursors.is_empty() {
            ("NO HAND IN VIEW. RAISE A HAND, OR PRESS RETURN.", AMBER)
        } else {
            ("HOLD YOUR HAND ON START, OR PRESS RETURN", MUTED)
        };
        g.text_centered(w / 2.0, 690.0 * u, 2.2 * u, hint.0, rgb(hint.1, 1.0));
        draw_back(g, &self.library, "LIBRARY");
        input.cursors.iter().for_each(|c| crate::draw_pointer(g, c));
    }

    /// The results screen, if the round is over.
    pub fn draw_over(&self, g: &mut Shapes, input: &Input, heading: &str, score: u32, stats: [(&str, String, u32); 3]) {
        let Phase::Over { previous_best } = self.phase else { return };
        draw_results(g, &Results { heading, score, previous_best, stats, top: self.scores.top(), level: self.scores.level() });
        self.again.draw(g, "PLAY AGAIN", CYAN, INK);
        draw_back(g, &self.library, "LIBRARY");
        input.cursors.iter().for_each(|c| crate::draw_pointer(g, c));
    }

    /// The score, top left, on a dark panel with the best score under it.
    pub fn draw_score(&self, g: &mut Shapes, score: u32) {
        let u = g.unit();
        let text = score.to_string();
        let width = Shapes::text_width(10.0 * u, &text).max(150.0 * u);
        g.rrect(28.0 * u, 24.0 * u, width + 40.0 * u, 134.0 * u, 20.0 * u, rgb(PANEL, 0.72));
        g.text(48.0 * u, 40.0 * u, 10.0 * u, &text, rgb(PAPER, 1.0));
        let best = self.scores.best().map_or("NO BEST YET".to_string(), |best| format!("BEST {best}"));
        g.text(48.0 * u, 126.0 * u, 2.5 * u, &best, rgb(MUTED, 1.0));
    }
}

/// The round's time left as a bar and a clock, top centre.
pub fn timer_bar(g: &mut Shapes, time_left: f32, total: f32) {
    let (w, u) = (g.w, g.unit());
    let (bar_w, bar_h) = (500.0 * u, 14.0 * u);
    let bar_x = w / 2.0 - bar_w / 2.0;
    g.rrect(bar_x - 20.0 * u, 34.0 * u, bar_w + 40.0 * u, 78.0 * u, 20.0 * u, rgb(PANEL, 0.6));
    g.rrect(bar_x, 52.0 * u, bar_w, bar_h, bar_h / 2.0, rgb(0xFFFFFF, 0.1));
    let color = if time_left < 10.0 { 0xFF6B81 } else { CYAN };
    let left = (time_left / total).clamp(0.0, 1.0);
    g.rrect(bar_x, 52.0 * u, (bar_w * left).max(bar_h), bar_h, bar_h / 2.0, rgb(color, 1.0));
    let seconds = time_left.ceil().max(0.0) as u32;
    g.text_centered(w / 2.0, 80.0 * u, 3.0 * u, &format!("{}:{:02}", seconds / 60, seconds % 60), rgb(PAPER, 1.0));
}

/// Lives as hearts, top right. Lost ones are greyed out.
pub fn hearts(g: &mut Shapes, lives: u32, of: u32) {
    let (w, u) = (g.w, g.unit());
    g.rrect(w - 70.0 * u - (of - 1) as f32 * 58.0 * u - 36.0 * u, 26.0 * u, of as f32 * 58.0 * u + 14.0 * u, 74.0 * u, 20.0 * u, rgb(PANEL, 0.6));
    for i in 0..of {
        let x = w - 70.0 * u - (of - 1 - i) as f32 * 58.0 * u;
        let color = if i < lives { rgb(0xFF4D6D, 1.0) } else { rgb(0x4A4F58, 1.0) };
        crate::fruit::heart(g, x, 62.0 * u, 26.0 * u, color);
    }
}

/// The distance between a body's shoulders, if both can be seen: a measure
/// of how big the person looks, so how near they stand.
pub fn shoulder_width(body: &crate::Body) -> Option<f32> {
    let (a, b) = (body.joint(crate::Joint::LeftShoulder)?, body.joint(crate::Joint::RightShoulder)?);
    Some((a.0 - b.0).hypot(a.1 - b.1))
}

/// A body's skeleton: lines between the joints that can be seen, dots on
/// the elbows and wrists, and a ring for the head.
pub fn draw_body(g: &mut Shapes, body: &crate::Body, color: u32, alpha: f32) {
    use crate::Joint::*;
    const BONES: [(crate::Joint, crate::Joint); 13] = [
        (Neck, LeftShoulder),
        (Neck, RightShoulder),
        (LeftShoulder, LeftElbow),
        (LeftElbow, LeftWrist),
        (RightShoulder, RightElbow),
        (RightElbow, RightWrist),
        (LeftShoulder, LeftHip),
        (RightShoulder, RightHip),
        (LeftHip, RightHip),
        (LeftHip, LeftKnee),
        (LeftKnee, LeftAnkle),
        (RightHip, RightKnee),
        (RightKnee, RightAnkle),
    ];
    let u = g.unit();
    for (a, b) in BONES {
        if let (Some(a), Some(b)) = (body.joint(a), body.joint(b)) {
            g.line(a.0, a.1, b.0, b.1, 8.0 * u, rgb(color, 0.85 * alpha));
        }
    }
    for joint in [LeftElbow, RightElbow, LeftWrist, RightWrist] {
        if let Some(p) = body.joint(joint) {
            g.circle(p.0, p.1, 9.0 * u, rgb(PAPER, 0.9 * alpha));
        }
    }
    if let Some(nose) = body.joint(Nose) {
        let r = shoulder_width(body).map_or(40.0 * u, |w| w * 0.3);
        g.arc(nose.0, nose.1, r, 6.0 * u, 1.0, rgb(color, 0.85 * alpha));
    }
}

/// Short messages that rise and fade where something happened, like "+10".
#[derive(Default)]
pub struct Popups {
    list: Vec<(f32, f32, String, u32, f32)>,
}

impl Popups {
    pub fn add(&mut self, x: f32, y: f32, text: impl Into<String>, color: u32) {
        self.list.push((x, y, text.into(), color, 0.0));
    }

    pub fn clear(&mut self) {
        self.list.clear();
    }

    pub fn update(&mut self, dt: f32, h: f32) {
        for popup in &mut self.list {
            popup.4 += dt;
            popup.1 -= 55.0 * h / 900.0 * dt;
        }
        self.list.retain(|popup| popup.4 < 0.9);
    }

    pub fn draw(&self, g: &mut Shapes) {
        let u = g.unit();
        for (x, y, text, color, age) in &self.list {
            let alpha = (0.9 - age).clamp(0.0, 0.3) / 0.3;
            let px = 4.0 * u;
            let width = Shapes::text_width(px, text) + 20.0 * u;
            g.rrect(x - width / 2.0, y - 8.0 * u, width, 7.0 * px + 16.0 * u, 10.0 * u, rgb(PANEL, 0.7 * alpha));
            g.text_centered(*x, *y, px, text, rgb(*color, alpha));
        }
    }
}

/// A red flash over the whole screen, for losing a life. `amount` fades from 1.
pub fn hurt_flash(g: &mut Shapes, amount: f32) {
    if amount > 0.0 {
        g.rect(0.0, 0.0, g.w, g.h, rgb(0xFF3B3B, 0.14 * amount));
    }
}

/// A dashed line down the middle of the screen, between two players' sides.
pub fn divider(g: &mut Shapes) {
    let (w, h, u) = (g.w, g.h, g.unit());
    let mut y = 180.0 * u;
    while y < h - 90.0 * u {
        g.rect(w / 2.0 - 2.0 * u, y, 4.0 * u, 22.0 * u, rgb(PAPER, 0.35));
        y += 40.0 * u;
    }
}

/// Both scores in a two-player round: player 1's top left, player 2's top
/// right, each in that player's colour. `lives` adds hearts under each: how
/// many each player has left, and out of how many.
pub fn versus_scores(g: &mut Shapes, scores: [u32; 2], lives: Option<([u32; 2], u32)>) {
    let (w, u) = (g.w, g.unit());
    for player in 0..2 {
        let text = scores[player].to_string();
        // With hearts to fit in, the score is a little smaller.
        let (size, tall) = if lives.is_some() { (8.0, 146.0) } else { (10.0, 134.0) };
        let width = Shapes::text_width(size * u, &text).max(210.0 * u) + 40.0 * u;
        let x = if player == 0 { 28.0 * u } else { w - 28.0 * u - width };
        g.rrect(x, 24.0 * u, width, tall * u, 20.0 * u, rgb(PANEL, 0.72));
        g.rect(x, 44.0 * u, 8.0 * u, (tall - 40.0) * u, rgb(PLAYER_COLORS[player], 1.0));
        g.text(x + 24.0 * u, 36.0 * u, 2.5 * u, &format!("PLAYER {}", player + 1), rgb(PLAYER_COLORS[player], 1.0));
        g.text(x + 24.0 * u, 64.0 * u, size * u, &text, rgb(PAPER, 1.0));
        if let Some((left, of)) = lives {
            for i in 0..of {
                let color = if i < left[player] { rgb(0xFF4D6D, 1.0) } else { rgb(0x4A4F58, 1.0) };
                crate::fruit::heart(g, x + 38.0 * u + i as f32 * 36.0 * u, 146.0 * u, 17.0 * u, color);
            }
        }
    }
}

/// The screen that closes a two-player round: who won, both scores, and a
/// few rows comparing the players. The caller draws its buttons on top.
pub fn draw_versus(g: &mut Shapes, heading: &str, scores: [u32; 2], rows: &[(&str, [String; 2])]) {
    let (w, h, u) = (g.w, g.h, g.unit());
    g.rect(0.0, 0.0, w, h, rgb(0x080A0E, 0.6));
    g.text_centered(w / 2.0, 56.0 * u, 3.0 * u, heading, rgb(0x8BE9FF, 1.0));
    let (line, color) = match scores[0].cmp(&scores[1]) {
        std::cmp::Ordering::Greater => ("PLAYER 1 WINS", PLAYER_COLORS[0]),
        std::cmp::Ordering::Less => ("PLAYER 2 WINS", PLAYER_COLORS[1]),
        std::cmp::Ordering::Equal => ("A DRAW", PAPER),
    };
    g.text_centered(w / 2.0, 110.0 * u, 12.0 * u, line, rgb(color, 1.0));
    for player in 0..2 {
        let x = w / 2.0 + (player as f32 - 0.5) * 620.0 * u;
        g.rrect(x - 270.0 * u, 232.0 * u, 540.0 * u, 200.0 * u + rows.len() as f32 * 50.0 * u, 26.0 * u, rgb(CARD, 1.0));
        g.text_centered(x, 252.0 * u, 3.0 * u, &format!("PLAYER {}", player + 1), rgb(PLAYER_COLORS[player], 1.0));
        g.text_centered(x, 296.0 * u, 14.0 * u, &scores[player].to_string(), rgb(PAPER, 1.0));
        for (i, (label, values)) in rows.iter().enumerate() {
            let y = (424.0 + 50.0 * i as f32) * u;
            g.text(x - 230.0 * u, y + 4.0 * u, 2.5 * u, label, rgb(MUTED, 1.0));
            g.text_right(x + 230.0 * u, y, 3.5 * u, &values[player], rgb(PAPER, 1.0));
        }
    }
    g.text(left_edge(w, h), 760.0 * u, 2.0 * u, "HOLD ON A BUTTON TO PRESS IT   RETURN = PLAY AGAIN   ESC = LIBRARY", rgb(DIM, 1.0));
}

/// One player's line on the results of a round with several players.
pub struct Standing {
    /// For example "PLAYER 3".
    pub label: String,
    pub color: u32,
    pub score: u32,
    /// A few words under the label, such as "6 POSES, FASTEST 1.4 S".
    pub detail: String,
    /// Their picture beside their number, for a game that shows players'
    /// faces: `Some(None)` draws a plain face, `Some(Some(spot))` cuts their
    /// own from the camera picture, and `None` leaves the picture out.
    pub portrait: Option<Option<crate::party::Spot>>,
}

/// The screen that closes a round with any number of players: who won, and
/// everyone's score, best first. The caller draws its buttons on top.
pub fn draw_standings(g: &mut Shapes, heading: &str, standings: &[Standing]) {
    let (w, h, u) = (g.w, g.h, g.unit());
    g.rect(0.0, 0.0, w, h, rgb(0x080A0E, 0.6));
    let x0 = left_edge(w, h);
    g.text(x0, 60.0 * u, 2.5 * u, heading, rgb(0x9BEBFF, 1.0));
    let mut order: Vec<&Standing> = standings.iter().collect();
    order.sort_by(|a, b| b.score.cmp(&a.score));
    let (line, color) = match order.as_slice() {
        [] => ("NOBODY PLAYED".to_string(), PAPER),
        [first, second, ..] if first.score == second.score => ("A DRAW AT THE TOP".to_string(), PAPER),
        [first, ..] => (format!("{} WINS", first.label), first.color),
    };
    let size = (12.0 * u).min((w - 2.0 * x0) / Shapes::text_width(1.0, &line).max(1.0));
    g.text(x0, 96.0 * u, size, &line, rgb(color, 1.0));
    let row_w = (w - 2.0 * x0).min(1100.0 * u);
    // Up to four rows fit above the buttons; past that each row is thinner.
    let row_h = (92.0 * u).min(380.0 * u / order.len().max(1) as f32);
    for (rank, standing) in order.iter().enumerate() {
        let y = 216.0 * u + rank as f32 * row_h;
        let inner = row_h - 12.0 * u;
        g.rrect(x0, y, row_w, inner, 18.0 * u, rgb(CARD, 0.95));
        g.rect(x0, y + 12.0 * u, 8.0 * u, inner - 24.0 * u, rgb(standing.color, 1.0));
        let middle = y + inner / 2.0;
        g.text(x0 + 30.0 * u, middle - 14.0 * u, 4.0 * u, &format!("{}", rank + 1), rgb(DIM, 1.0));
        let mut text_x = x0 + 90.0 * u;
        if let Some(face) = standing.portrait {
            let r = (inner / 2.0 - 8.0 * u).min(30.0 * u);
            crate::party::portrait(g, text_x + r, middle, r, standing.color, face);
            text_x += 2.0 * r + 22.0 * u;
        }
        g.text(text_x, middle - 24.0 * u, 3.0 * u, &standing.label, rgb(standing.color, 1.0));
        g.text(text_x, middle + 8.0 * u, 2.0 * u, &standing.detail, rgb(MUTED, 1.0));
        g.text_right(x0 + row_w - 30.0 * u, middle - 24.0 * u, 7.0 * u, &standing.score.to_string(), rgb(PAPER, 1.0));
    }
    g.text(x0, 760.0 * u, 2.0 * u, "HOLD ON A BUTTON TO PRESS IT   RETURN = PLAY AGAIN   ESC = LIBRARY", rgb(DIM, 1.0));
}

impl Shell {
    /// The results of a round with several players, if the round is over.
    /// End such a round with `finish_versus`: its scores are not kept.
    pub fn draw_standings(&self, g: &mut Shapes, input: &Input, heading: &str, standings: &[Standing]) {
        if !matches!(self.phase, Phase::Over { .. }) {
            return;
        }
        draw_standings(g, heading, standings);
        self.again.draw(g, "PLAY AGAIN", CYAN, INK);
        draw_back(g, &self.library, "LIBRARY");
        input.cursors.iter().for_each(|c| crate::draw_pointer(g, c));
    }
}

impl Shell {
    /// Ends a two-player round. Its scores are not kept: the top-five list
    /// is for one player.
    pub fn finish_versus(&mut self, out: &mut Out) {
        out.sounds.extend(sfx_round_over(true));
        self.phase = Phase::Over { previous_best: 0 };
    }

    /// The results of a two-player round, if the round is over.
    pub fn draw_versus(&self, g: &mut Shapes, input: &Input, heading: &str, scores: [u32; 2], rows: &[(&str, [String; 2])]) {
        if !matches!(self.phase, Phase::Over { .. }) {
            return;
        }
        draw_versus(g, heading, scores, rows);
        self.again.draw(g, "PLAY AGAIN", CYAN, INK);
        draw_back(g, &self.library, "LIBRARY");
        input.cursors.iter().for_each(|c| crate::draw_pointer(g, c));
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_level_keeps_its_own_scores() {
        let mut scores = Scores::load("test", false);
        assert_eq!(scores.level(), Level::Normal);
        assert_eq!(scores.at(Level::Kids).add(50), 0);
        assert_eq!(scores.at(Level::Normal).best(), None);
        assert_eq!(scores.add(20), 0);
        assert_eq!(scores.add(30), 20);
        assert_eq!(scores.at(Level::Kids).top(), [50]);
        assert_eq!(scores.at(Level::Normal).top(), [30, 20]);
        assert!(scores.at(Level::Advanced).top().is_empty());
    }
}
