//! Pieces every game's screens share: colours, saved scores, the tracking
//! chip, the results screen and the menu sounds.

use std::path::PathBuf;

use crate::render::{Shapes, rgb};
use crate::sdk::{DwellButton, Input, Sfx, Wave, note};

pub const CYAN: u32 = 0x3DD9FF;
pub const AMBER: u32 = 0xFFB020;
pub const INK: u32 = 0x04212B;
pub const PAPER: u32 = 0xF5F7FA;
pub const MUTED: u32 = 0xC9D1DC;
pub const DIM: u32 = 0x9AA4B2;
pub const PANEL: u32 = 0x0E1116;
pub const CARD: u32 = 0x1B2028;
pub const GREEN: u32 = 0x4ADE80;

/// A game's past scores, best first, kept in a text file between runs.
pub struct Scores {
    list: Vec<u32>,
    path: Option<PathBuf>,
}

impl Scores {
    /// `name` picks the file, for example "blade-rush". With `saved` false the
    /// scores live in memory only, which the scripted test rounds use.
    pub fn load(name: &str, saved: bool) -> Self {
        let path = std::env::var_os("HOME").filter(|_| saved).map(|home| {
            PathBuf::from(home).join(format!("Library/Application Support/MotionArcade/{name}-scores.txt"))
        });
        let mut list: Vec<u32> = path
            .as_ref()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .map(|text| text.lines().filter_map(|line| line.trim().parse().ok()).collect())
            .unwrap_or_default();
        list.sort_by(|a, b| b.cmp(a));
        Self { list, path }
    }

    pub fn best(&self) -> Option<u32> {
        self.list.first().copied()
    }

    pub fn top(&self) -> &[u32] {
        &self.list[..self.list.len().min(5)]
    }

    /// Records a finished round and returns the best score before it.
    pub fn add(&mut self, score: u32) -> u32 {
        let previous_best = self.best().unwrap_or(0);
        self.list.push(score);
        self.list.sort_by(|a, b| b.cmp(a));
        self.list.truncate(50);
        if let Some(path) = &self.path {
            let text: String = self.list.iter().map(|s| format!("{s}\n")).collect();
            let saved = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(path, text));
            if let Err(e) = saved {
                eprintln!("Could not save scores to {}: {e}", path.display());
            }
        }
        previous_best
    }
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

/// Where the two buttons on a results screen go: play again, and library.
pub fn place_results_buttons(again: &mut DwellButton, library: &mut DwellButton, w: f32, h: f32) {
    let u = h / 900.0;
    let x0 = left_edge(w, h);
    again.place(x0, 620.0 * u, 380.0 * u, 110.0 * u);
    library.place(x0 + 404.0 * u, 620.0 * u, 300.0 * u, 110.0 * u);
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
