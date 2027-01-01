//! The set-up screen, for a grown-up with a mouse and a keyboard: choose a
//! song or paste a link to a new one, hear whether the clicks land on its
//! beat, and put them right if they do not.
//!
//! An iPhone or an iPad cannot run the tool that fetches a song, so there it is
//! a plain start screen for the tune that comes with the game.

use std::sync::Arc;

use arcade_sdk::music::{Ask, BUILT_IN, Job, Song, UNSURE, plain};
use arcade_sdk::ui::{self, AMBER, CARD, CYAN, DIM, GREEN, INK, MUTED, PANEL, PAPER};
use arcade_sdk::{Button, Input, Level, Out, Sfx, Shapes, Wave, device, rgb};

use crate::routine::Routine;
use crate::{AHEAD, stage, tuning};

/// Songs on one page of the list.
const ROWS: usize = 5;
/// Taps that are enough to go by, and that are more than enough.
const LEAST_TAPS: usize = 8;
const MOST_TAPS: usize = 16;
/// No tap for this long means that they have finished, or lost the beat.
const TAPS_OVER: f32 = 2.5;
/// One press of EARLIER or LATER, in seconds.
const NUDGE: f64 = 0.02;
/// Tempos that halving or doubling would leave past these are not offered.
const SLOWEST: f64 = 40.0;
const FASTEST: f64 = 240.0;

pub enum Choice {
    None,
    Start,
    Leave,
}

/// The buttons, in the order they are kept in.
#[derive(Clone, Copy, PartialEq)]
enum Press {
    Start,
    Library,
    Paste,
    Hear,
    Tap,
    Half,
    Double,
    Bars,
    Earlier,
    Later,
    MoveTheOne,
    Again,
    Cancel,
    Retry,
    Older,
    Newer,
}

const PRESSES: [Press; 16] = [
    Press::Start,
    Press::Library,
    Press::Paste,
    Press::Hear,
    Press::Tap,
    Press::Half,
    Press::Double,
    Press::Bars,
    Press::Earlier,
    Press::Later,
    Press::MoveTheOne,
    Press::Again,
    Press::Cancel,
    Press::Retry,
    Press::Older,
    Press::Newer,
];

/// What the right-hand side of the screen shows.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    /// Nothing is loaded yet, and nothing is on its way.
    Empty,
    Busy,
    Failed,
    Song,
    /// Someone is tapping along.
    Tapping,
}

#[derive(Default)]
pub struct Setup {
    buttons: [Button; PRESSES.len()],
    rows: [Button; ROWS],
    strip: Button,
    page: usize,
    /// The song last asked for, and how long ago, so that one that did not
    /// come is asked for again.
    since_asked: f32,
    /// The link last pasted, to try again with, if that is what was asked
    /// for last.
    link: Option<String>,
    /// PASTE was clicked in the last frame.
    pasting: bool,
    /// The song is being played to check its beat, and clicks have been asked
    /// for up to this time in it.
    hearing: bool,
    clicked_to: f64,
    /// When the song was last asked to play, so that its end can be told from
    /// its beginning.
    since_play: f32,
    taps: Option<Vec<f64>>,
    since_tap: f32,
    /// 1 on a tap, fading to 0.
    tapped: f32,
    /// Something of this screen's own to say, in place of the usual advice.
    note: Option<&'static str>,
    /// The dance for the song that is loaded, as START would begin it.
    plan: Option<(Arc<Song>, Level, Option<Routine>)>,
}

impl Setup {
    fn at(&self, press: Press) -> &Button {
        &self.buttons[PRESSES.iter().position(|p| *p == press).unwrap()]
    }

    fn at_mut(&mut self, press: Press) -> &mut Button {
        &mut self.buttons[PRESSES.iter().position(|p| *p == press).unwrap()]
    }

    /// For the test bot: the middle of the button with this label.
    pub fn button(&self, label: &str) -> Option<(f32, f32)> {
        let press = match label {
            "PASTE" => Press::Paste,
            "HEAR IT" => Press::Hear,
            "TAP ALONG" => Press::Tap,
            "HALF SPEED" => Press::Half,
            "MOVE THE 1" => Press::MoveTheOne,
            "LATER" => Press::Later,
            "CANCEL" => Press::Cancel,
            "TRY AGAIN" => Press::Retry,
            _ => return None,
        };
        let button = self.at(press);
        (button.w > 0.0).then_some((button.x + button.w / 2.0, button.y + button.h / 2.0))
    }

    /// The song loaded has too few beats for a dance.
    pub fn cannot_dance_to_it(&mut self) {
        self.note = Some("THIS SONG HAS TOO FEW BEATS TO DANCE TO. TRY DOUBLE SPEED, OR ANOTHER SONG.");
    }

    fn side(&self, input: &Input) -> Side {
        match &input.music.job {
            Job::Failed(_) => Side::Failed,
            job if job.is_busy() => Side::Busy,
            _ if self.taps.is_some() => Side::Tapping,
            _ if input.music.song.is_some() => Side::Song,
            _ => Side::Empty,
        }
    }

    /// Puts every button in its place. The ones the screen has no use for now
    /// have no size, so nothing can press them.
    fn place(&mut self, side: Side, pages: usize, w: f32, h: f32) {
        let u = h / 900.0;
        let x0 = ui::left_edge(w, h);
        self.buttons.iter_mut().for_each(|button| button.place(0.0, 0.0, 0.0, 0.0));
        let [start, library] = &mut self.buttons[..2] else { unreachable!() };
        if device::touch() {
            return ui::place_back_and_main(library, start, w / 2.0, 730.0 * u, 360.0 * u, 110.0 * u, h);
        }
        ui::place_back_and_main(library, start, w / 2.0, 742.0 * u, 360.0 * u, 100.0 * u, h);
        self.at_mut(Press::Paste).place(x0 + 24.0 * u, 594.0 * u, 472.0 * u, 74.0 * u);
        for (i, row) in self.rows.iter_mut().enumerate() {
            row.place(x0 + 16.0 * u, (212.0 + 62.0 * i as f32) * u, 488.0 * u, 56.0 * u);
        }
        if pages > 1 {
            self.at_mut(Press::Newer).place(x0 + 400.0 * u, 164.0 * u, 44.0 * u, 38.0 * u);
            self.at_mut(Press::Older).place(x0 + 452.0 * u, 164.0 * u, 44.0 * u, 38.0 * u);
        }
        let x = x0 + 566.0 * u;
        self.strip.place(0.0, 0.0, 0.0, 0.0);
        let mut put = |press: Press, col: f32, of: f32, y: f32, tall: f32| {
            let wide = (612.0 - 14.0 * (of - 1.0)) / of;
            self.at_mut(press).place(x + col * (wide + 14.0) * u, y * u, wide * u, tall * u);
        };
        match side {
            Side::Empty => {}
            Side::Busy => put(Press::Cancel, 1.0, 3.0, 596.0, 70.0),
            Side::Failed => {
                put(Press::Retry, 0.0, 2.0, 596.0, 70.0);
                put(Press::Cancel, 1.0, 2.0, 596.0, 70.0);
            }
            Side::Tapping => {
                put(Press::Tap, 0.0, 1.0, 386.0, 190.0);
                put(Press::Cancel, 1.0, 3.0, 596.0, 70.0);
            }
            Side::Song => {
                put(Press::Hear, 0.0, 2.0, 386.0, 66.0);
                put(Press::Tap, 1.0, 2.0, 386.0, 66.0);
                put(Press::Earlier, 0.0, 3.0, 502.0, 50.0);
                put(Press::Later, 1.0, 3.0, 502.0, 50.0);
                put(Press::MoveTheOne, 2.0, 3.0, 502.0, 50.0);
                put(Press::Half, 0.0, 3.0, 562.0, 50.0);
                put(Press::Double, 1.0, 3.0, 562.0, 50.0);
                put(Press::Bars, 2.0, 3.0, 562.0, 50.0);
                put(Press::Again, 0.0, 3.0, 622.0, 50.0);
                self.strip.place(x, 236.0 * u, 612.0 * u, 60.0 * u);
            }
        }
    }

    fn silence(&mut self, out: &mut Out) {
        if self.hearing {
            out.ask(Ask::Stop);
        }
        (self.hearing, self.taps) = (false, None);
    }

    fn play_from(&mut self, from: f64, song: &Song, out: &mut Out) {
        out.ask(Ask::Play { from, until: song.seconds, fade: 0.0 });
        (self.hearing, self.clicked_to, self.since_play) = (true, from, 0.0);
    }

    pub fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) -> Choice {
        let music = &input.music;
        let side = self.side(input);
        let pages = music.songs.len().div_ceil(ROWS).max(1);
        self.page = self.page.min(pages - 1);
        self.place(side, pages, w, h);
        self.tapped = (self.tapped - input.dt * 4.0).max(0.0);
        self.since_asked += input.dt;
        self.since_play += input.dt;

        // There is always a song: to begin with, the one that needs nothing.
        if side == Side::Empty && !music.songs.is_empty() && self.since_asked > 0.5 {
            out.ask(Ask::Choose(BUILT_IN.into()));
            self.since_asked = 0.0;
        }
        if self.hearing && !music.playing && self.since_play > 0.5 {
            (self.hearing, self.taps) = (false, None);
        }
        if let Some(song) = &music.song {
            let known = self.plan.as_ref().is_some_and(|(of, level, _)| Arc::ptr_eq(of, song) && *level == input.level);
            if !known {
                self.plan = Some((song.clone(), input.level, Routine::new(song, input.level, &tuning(input.level))));
            }
        }

        // A link can be pasted at any time, by Cmd+V or with the button.
        if let Some(text) = &input.pasted {
            self.silence(out);
            self.note = None;
            self.link = Some(text.trim().to_string());
            out.ask(Ask::Fetch(text.trim().to_string()));
        } else if self.pasting {
            self.note = Some("THERE IS NO LINK TO PASTE. COPY ONE IN YOUR BROWSER FIRST.");
        }
        self.pasting = false;

        let clicked: Vec<Press> = PRESSES.iter().copied().zip(&mut self.buttons).filter_map(|(press, button)| button.update(input).then_some(press)).collect();
        let row = self.rows.iter_mut().position(|row| row.update(input));
        let strip = self.strip.update(input);
        if let Some(line) = row.and_then(|row| music.songs.get(self.page * ROWS + row)) {
            self.silence(out);
            self.note = None;
            if music.song.as_ref().is_none_or(|song| song.id != line.id) || side != Side::Song {
                out.ask(Ask::Choose(line.id.clone()));
                self.link = None;
            }
            out.play(tick());
        }

        if side == Side::Tapping {
            self.tap(input, clicked.contains(&Press::Tap), out);
        }
        let song = music.song.as_ref().filter(|_| side == Side::Song);
        if let Some(song) = song {
            if strip {
                let share = (input.click.map_or(0.0, |at| at.0) - self.strip.x) / self.strip.w.max(1.0);
                self.play_from(share.clamp(0.0, 0.98) as f64 * song.seconds, song, out);
            }
            self.click_along(input, song, out);
        }
        let mut choice = Choice::None;
        for press in clicked {
            if press != Press::Tap || side == Side::Song {
                choice = self.press(press, side, input, out);
            }
        }
        // Return starts the round. While someone taps along, Space is a tap.
        if input.confirm && side != Side::Tapping {
            choice = self.start(side, &music.job, out);
        }
        choice
    }

    fn start(&mut self, side: Side, job: &Job, out: &mut Out) -> Choice {
        // A song on its way from the disk is here in a moment, and the round
        // waits for it. One being fetched is not.
        if side == Side::Tapping || side == Side::Busy && *job != Job::Loading {
            return Choice::None;
        }
        self.silence(out);
        if side == Side::Failed {
            out.ask(Ask::Cancel);
        }
        self.note = None;
        Choice::Start
    }

    fn press(&mut self, press: Press, side: Side, input: &Input, out: &mut Out) -> Choice {
        if !matches!(press, Press::Start | Press::Library) {
            out.play(tick());
        }
        self.note = None;
        match press {
            Press::Start => return self.start(side, &input.music.job, out),
            Press::Library => return Choice::Leave,
            Press::Paste => (out.paste, self.pasting) = (true, true),
            Press::Newer => self.page = self.page.saturating_sub(1),
            Press::Older => self.page += 1,
            Press::Cancel => {
                self.silence(out);
                if side != Side::Tapping {
                    out.ask(Ask::Cancel);
                }
            }
            Press::Retry => {
                if let Some(link) = &self.link {
                    out.ask(Ask::Fetch(link.clone()));
                }
            }
            _ => {}
        }
        let Some(song) = input.music.song.as_ref().filter(|_| side == Side::Song) else { return Choice::None };
        let beats = &song.beats;
        let better = match press {
            Press::Hear if self.hearing => {
                self.silence(out);
                None
            }
            Press::Hear => {
                self.play_from(self.dance_starts(), song, out);
                None
            }
            Press::Tap => {
                self.play_from(self.dance_starts(), song, out);
                (self.taps, self.since_tap) = (Some(Vec::new()), 0.0);
                None
            }
            Press::Again => {
                self.silence(out);
                self.link = None;
                out.ask(Ask::Listen);
                None
            }
            Press::Half => (beats.bpm() / 2.0 >= SLOWEST).then(|| beats.halved()),
            Press::Double => (beats.bpm() * 2.0 <= FASTEST).then(|| beats.doubled()),
            Press::Bars => Some(beats.with_bars_of(if beats.per_bar == 3 { 4 } else { 3 })),
            Press::Earlier => Some(beats.nudged(-NUDGE)),
            Press::Later => Some(beats.nudged(NUDGE)),
            Press::MoveTheOne => Some(beats.with_the_one_moved()),
            _ => None,
        };
        if let Some(better) = better {
            out.ask(Ask::Correct(better));
            // Let them hear the difference at once.
            if !self.hearing {
                self.play_from(self.dance_starts(), song, out);
            }
        }
        Choice::None
    }

    /// Where in the song the music starts in a round.
    fn dance_starts(&self) -> f64 {
        self.plan.as_ref().and_then(|(_, _, plan)| plan.as_ref()).map_or(0.0, |plan| plan.from)
    }

    /// Asks for a click on each beat just ahead, higher on the 1.
    fn click_along(&mut self, input: &Input, song: &Song, out: &mut Out) {
        if !self.hearing || !input.music.playing {
            return;
        }
        let to = input.music.at + AHEAD;
        let from = self.clicked_to.max(input.music.at);
        for (i, &beat) in song.beats.beats.iter().enumerate().filter(|(_, beat)| **beat > from && **beat <= to) {
            let pitch = if song.beats.is_downbeat(i as i64) { 1600.0 } else { 1050.0 };
            out.cue(beat, Sfx::new(Wave::Square, pitch, pitch, 0.035, 0.3));
        }
        self.clicked_to = self.clicked_to.max(to);
    }

    /// Takes in the taps of somebody tapping along: a click on the big
    /// button, T or Space.
    fn tap(&mut self, input: &Input, clicked: bool, out: &mut Out) {
        let Some(taps) = &mut self.taps else { return };
        if input.music.playing && (clicked || input.confirm || input.typed == Some('t')) {
            taps.push(input.music.at);
            (self.since_tap, self.tapped) = (0.0, 1.0);
        }
        self.since_tap += input.dt;
        let stopped = self.since_tap > TAPS_OVER;
        if taps.len() >= MOST_TAPS || taps.len() >= LEAST_TAPS && stopped {
            out.ask(Ask::Tapped(std::mem::take(taps)));
            self.link = None;
            // The music plays on, now with clicks where the beat was found.
            (self.taps, self.clicked_to) = (None, input.music.at);
        } else if stopped && !taps.is_empty() {
            // Too few to go by: they lost the beat, and can begin again.
            taps.clear();
        }
    }
}

fn tick() -> Sfx {
    Sfx::new(Wave::Triangle, 700.0, 900.0, 0.05, 0.2)
}

/// "3:07".
pub fn clock(seconds: f64) -> String {
    let seconds = seconds.round().max(0.0) as u32;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// Breaks text into lines of at most `most` characters, between words.
fn wrapped(text: &str, most: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.len() + 1 + word.len() <= most => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

/// A button too small for `Button::draw`'s label. One that would do nothing
/// is drawn faint.
fn small(g: &mut Shapes, button: &Button, label: &str, fill: u32, ink: u32, works: bool) {
    let u = g.unit();
    let alpha = if works { 1.0 } else { 0.35 };
    g.rrect(button.x, button.y, button.w, button.h, 14.0 * u, rgb(fill, alpha));
    let px = (3.0 * u).min((button.w - 24.0 * u) / Shapes::text_width(1.0, label));
    g.text_centered(button.x + button.w / 2.0, button.y + button.h / 2.0 - 3.5 * px, px, label, rgb(ink, alpha));
    if works {
        button.draw_glow(g, 14.0 * u);
    }
}

const QUIET: u32 = 0x2C3442;

impl Setup {
    /// The start screen where no song can be added.
    fn draw_front(&self, g: &mut Shapes, input: &Input, best: Option<u32>) {
        let (w, h, u) = (g.w, g.h, g.unit());
        stage::draw_empty(g, 0.0, input.now);
        g.rect(0.0, 0.0, w, h, rgb(0x0C0818, 0.6));
        stage::draw_trio(g, w / 2.0, 196.0 * u, 150.0 * u, 26.0 * u, input.now);
        ui::game_name(g, "DANCE ROUTINE");
        ui::words(g, 396.0 * u, 3.5 * u, "BE IN EACH POSE WHEN IT LANDS ON THE BEAT.", rgb(PAPER, 1.0));
        let (rules, color) = match (&self.plan, self.note, &input.music.job) {
            (.., Job::Failed(why)) => (plain(why, 80), AMBER),
            (_, Some(note), _) => (note.to_string(), AMBER),
            (Some((_, _, Some(plan))), ..) => (summary(plan, input), MUTED),
            _ => ("ONE MOMENT".to_string(), MUTED),
        };
        ui::words(g, 446.0 * u, 2.5 * u, &rules, rgb(color, 1.0));
        if let Some(best) = best {
            g.text_centered(w / 2.0, 500.0 * u, 3.0 * u, &format!("BEST {best}"), rgb(AMBER, 1.0));
        }
        let (people, color) = people(input);
        ui::words(g, 556.0 * u, 2.4 * u, &people, rgb(color, 1.0));
        ui::level_line(g, 628.0 * u, input.level);
        ui::draw_back(g, self.at(Press::Library), "LIBRARY");
        self.at(Press::Start).draw(g, "START", CYAN, INK);
        ui::tracking_chip(g, input);
    }

    pub fn draw(&self, g: &mut Shapes, input: &Input, best: Option<u32>) {
        if device::touch() {
            return self.draw_front(g, input, best);
        }
        let (w, h, u) = (g.w, g.h, g.unit());
        let x0 = ui::left_edge(w, h);
        stage::draw_empty(g, 0.0, input.now);
        g.rect(0.0, 0.0, w, h, rgb(0x0C0818, 0.6));
        stage::draw_trio(g, x0 + 780.0 * u, 156.0 * u, 88.0 * u, 26.0 * u, input.now);
        g.text(x0, 52.0 * u, 8.0 * u, "DANCE ROUTINE", rgb(PAPER, 1.0));
        g.text(x0, 122.0 * u, 2.4 * u, "BE IN EACH POSE WHEN IT LANDS ON THE BEAT", rgb(MUTED, 1.0));
        let right = x0 + 1200.0 * u;
        g.text_right(right, 56.0 * u, 2.4 * u, &format!("DIFFICULTY: {}", input.level.name()), rgb(ui::level_color(input.level), 1.0));
        let (people, color) = people(input);
        g.text_right(right, 88.0 * u, 2.4 * u, &people, rgb(color, 1.0));
        if let Some(best) = best {
            g.text_right(right, 120.0 * u, 2.4 * u, &format!("BEST {best}"), rgb(AMBER, 1.0));
        }

        self.draw_songs(g, input, x0);
        let (x, side) = (x0 + 566.0 * u, self.side(input));
        g.rrect(x - 22.0 * u, 154.0 * u, 656.0 * u, 536.0 * u, 24.0 * u, rgb(PANEL, 0.88));
        match (side, &input.music.job, &input.music.song) {
            (Side::Busy, job, _) => self.draw_busy(g, job, x, input.now),
            (Side::Failed, Job::Failed(why), _) => self.draw_failed(g, why, x),
            (Side::Song | Side::Tapping, _, Some(song)) => self.draw_song(g, input, song, x, side == Side::Tapping),
            _ => g.text(x, 172.0 * u, 3.4 * u, "ONE MOMENT", rgb(MUTED, 1.0)),
        }

        let ready = side != Side::Tapping && (side != Side::Busy || input.music.job == Job::Loading);
        let line = match (&self.plan, self.note) {
            (_, Some(note)) => (note.to_string(), AMBER),
            (Some((_, _, Some(plan))), _) if ready => (summary(plan, input), MUTED),
            (Some((_, _, None)), _) if ready => ("THIS SONG HAS TOO FEW BEATS TO DANCE TO".to_string(), AMBER),
            _ => (String::new(), MUTED),
        };
        g.text_centered(w / 2.0, 708.0 * u, 2.3 * u, &line.0, rgb(line.1, 1.0));
        ui::draw_back(g, self.at(Press::Library), "LIBRARY");
        if ready {
            self.at(Press::Start).draw(g, "START", CYAN, INK);
        } else {
            self.at(Press::Start).draw(g, "START", 0x1E2A33, DIM);
        }
        g.text_centered(w / 2.0, 858.0 * u, 2.0 * u, "RETURN = START   ESC = LIBRARY", rgb(DIM, 1.0));
    }

    fn draw_songs(&self, g: &mut Shapes, input: &Input, x0: f32) {
        let u = g.unit();
        let songs = &input.music.songs;
        g.rrect(x0, 154.0 * u, 520.0 * u, 536.0 * u, 24.0 * u, rgb(PANEL, 0.88));
        g.text(x0 + 24.0 * u, 174.0 * u, 3.0 * u, "SONGS", rgb(PAPER, 1.0));
        let pages = songs.len().div_ceil(ROWS).max(1);
        if pages > 1 {
            g.text_right(x0 + 388.0 * u, 177.0 * u, 2.2 * u, &format!("{} OF {pages}", self.page + 1), rgb(DIM, 1.0));
            for (press, way, works) in [(Press::Newer, -1.0, self.page > 0), (Press::Older, 1.0, self.page + 1 < pages)] {
                let button = self.at(press);
                small(g, button, " ", QUIET, PAPER, works);
                let (x, y, s) = (button.x + button.w / 2.0, button.y + button.h / 2.0, 8.0 * u);
                let ink = rgb(PAPER, if works { 1.0 } else { 0.35 });
                g.line(x - way * s * 0.5, y - s, x + way * s * 0.5, y, 3.0 * u, ink);
                g.line(x + way * s * 0.5, y, x - way * s * 0.5, y + s, 3.0 * u, ink);
            }
        }
        let chosen = input.music.song.as_ref().map(|song| song.id.as_str());
        for (row, line) in self.rows.iter().zip(songs.iter().skip(self.page * ROWS)) {
            let on = chosen == Some(&line.id);
            g.rrect(row.x, row.y, row.w, row.h, 14.0 * u, rgb(if on { 0x17495A } else { CARD }, 1.0));
            if on {
                g.rrect(row.x + 8.0 * u, row.y + 14.0 * u, 6.0 * u, row.h - 28.0 * u, 3.0 * u, rgb(CYAN, 1.0));
            }
            g.text(row.x + 26.0 * u, row.y + 11.0 * u, 2.4 * u, &plain(&line.title, 31), rgb(PAPER, 1.0));
            let detail = format!("{}   {:.0} BEATS A MINUTE", clock(line.seconds), line.bpm);
            g.text(row.x + 26.0 * u, row.y + 36.0 * u, 1.8 * u, &detail, rgb(if on { 0x9BD8EA } else { DIM }, 1.0));
            row.draw_glow(g, 14.0 * u);
        }
        g.text(x0 + 24.0 * u, 536.0 * u, 2.0 * u, "TO ADD A SONG, COPY THE LINK TO A", rgb(MUTED, 1.0));
        g.text(x0 + 24.0 * u, 560.0 * u, 2.0 * u, "YOUTUBE VIDEO, THEN PRESS CMD+V OR", rgb(MUTED, 1.0));
        small(g, self.at(Press::Paste), "PASTE THE LINK", 0x4A2A78, PAPER, true);
    }

    fn draw_busy(&self, g: &mut Shapes, job: &Job, x: f32, now: f64) {
        let u = g.unit();
        let steps = [("FETCHING THE SOUND", 0), ("GETTING IT READY", 1), ("LISTENING FOR THE BEAT", 2)];
        let adding = self.link.is_some();
        let (heading, at, share) = match job {
            Job::Fetching(share) => ("ADDING A SONG", 0, *share),
            Job::Decoding => ("ADDING A SONG", 1, None),
            Job::Listening if adding => ("ADDING A SONG", 2, None),
            Job::Listening => ("FINDING THE BEAT", 3, None),
            _ => ("LOADING THE SONG", 3, None),
        };
        g.text(x, 176.0 * u, 3.4 * u, heading, rgb(PAPER, 1.0));
        if at < 3 {
            for (label, i) in steps {
                let y = (248.0 + 52.0 * i as f32) * u;
                let color = if i < at { GREEN } else if i == at { CYAN } else { 0x4A5363 };
                g.circle(x + 14.0 * u, y + 10.0 * u, 12.0 * u, rgb(color, 1.0));
                g.text(x + 44.0 * u, y, 2.8 * u, label, rgb(if i <= at { PAPER } else { DIM }, 1.0));
                if let Some(share) = share.filter(|_| i == at) {
                    g.text_right(x + 612.0 * u, y, 2.8 * u, &format!("{:.0}%", share * 100.0), rgb(CYAN, 1.0));
                }
            }
        }
        // How far it is, or a light running along while that is not known.
        let (y, tall, wide) = (430.0 * u, 22.0 * u, 612.0 * u);
        g.rrect(x, y, wide, tall, tall / 2.0, rgb(0xFFFFFF, 0.1));
        match share {
            Some(share) => g.rrect(x, y, (wide * share.clamp(0.0, 1.0)).max(tall), tall, tall / 2.0, rgb(CYAN, 1.0)),
            None => {
                let run = 0.5 - 0.5 * (now * 1.8).cos() as f32;
                g.rrect(x + run * wide * 0.75, y, wide * 0.25, tall, tall / 2.0, rgb(CYAN, 1.0));
            }
        }
        if at < 3 {
            g.text(x, 480.0 * u, 2.0 * u, "THIS TAKES A MINUTE OR SO, ONCE FOR EACH SONG.", rgb(MUTED, 1.0));
        }
        small(g, self.at(Press::Cancel), "CANCEL", QUIET, PAPER, true);
    }

    fn draw_failed(&self, g: &mut Shapes, why: &str, x: f32) {
        let u = g.unit();
        g.text(x, 176.0 * u, 3.4 * u, "THAT DID NOT WORK", rgb(AMBER, 1.0));
        for (i, line) in wrapped(&plain(why, 500), 40).iter().take(10).enumerate() {
            g.text(x, (232.0 + 32.0 * i as f32) * u, 2.5 * u, line, rgb(PAPER, 1.0));
        }
        small(g, self.at(Press::Retry), "TRY AGAIN", CYAN, INK, self.link.is_some());
        small(g, self.at(Press::Cancel), "OK", QUIET, PAPER, true);
    }

    fn draw_song(&self, g: &mut Shapes, input: &Input, song: &Song, x: f32, tapping: bool) {
        let u = g.unit();
        let beats = &song.beats;
        g.text(x, 176.0 * u, 3.4 * u, &plain(&song.title, 30), rgb(PAPER, 1.0));
        let detail = format!("{}   {:.0} BEATS A MINUTE   {} IN A BAR", clock(song.seconds), beats.bpm(), beats.per_bar);
        g.text(x, 210.0 * u, 2.0 * u, &detail, rgb(MUTED, 1.0));
        self.draw_strip(g, input, song, x);

        // The beat, as a light for each place in the bar. While someone taps
        // they stay dark, so as not to mislead them.
        let playing = self.hearing && input.music.playing;
        let at = beats.beat_at(input.music.at + stage::SCREEN_DELAY);
        let since = (at - at.floor()) as f32;
        for i in 0..beats.per_bar {
            let here = playing && !tapping && (at.floor() as i64 - beats.first as i64).rem_euclid(beats.per_bar as i64) == i as i64;
            let lit = if here { 1.0 - 0.75 * since } else { 0.0 };
            let (cx, color) = (x + (26.0 + 62.0 * i as f32) * u, if i == 0 { AMBER } else { CYAN });
            g.circle(cx, 338.0 * u, 22.0 * u, rgb(0x2A3140, 1.0));
            g.circle(cx, 338.0 * u, (15.0 + 9.0 * lit) * u, rgb(color, 0.15 + 0.85 * lit));
            g.text_centered(cx + 1.0 * u, 331.0 * u, 2.0 * u, &(i + 1).to_string(), rgb(if lit > 0.4 { INK } else { MUTED }, 1.0));
        }
        let beside = x + (24.0 + 62.0 * beats.per_bar as f32) * u;
        let (say, color) = match (tapping, playing, beats.sure < UNSURE) {
            (true, ..) => ("BEGIN ON THE 1, WHERE A BAR STARTS, AND TAP EVERY BEAT.", PAPER),
            (_, _, true) => ("THE BEAT WAS HARD TO FIND. IF THE CLICKS ARE OFF, TAP ALONG.", AMBER),
            (_, true, _) => ("DO THE CLICKS FALL ON THE BEAT, THE HIGH ONE ON THE 1?", PAPER),
            _ => ("HEAR IT WITH A CLICK ON EACH BEAT, TO CHECK THEY FIT.", MUTED),
        };
        let across = ((x + 612.0 * u - beside) / (12.0 * u)) as usize;
        for (i, line) in wrapped(say, across).iter().enumerate() {
            g.text(beside, (309.0 + 22.0 * i as f32) * u, 2.0 * u, line, rgb(color, 1.0));
        }

        if tapping {
            let pad = self.at(Press::Tap);
            let done = self.taps.as_ref().map_or(0, Vec::len);
            g.rrect(pad.x, pad.y, pad.w, pad.h, 24.0 * u, rgb(0x4A2A78, 1.0));
            g.rrect(pad.x, pad.y, pad.w, pad.h, 24.0 * u, rgb(0xFFFFFF, 0.35 * self.tapped));
            g.text_centered(pad.x + pad.w / 2.0, pad.y + 48.0 * u, 4.2 * u, "TAP HERE ON EACH BEAT", rgb(PAPER, 1.0));
            g.text_centered(pad.x + pad.w / 2.0, pad.y + 96.0 * u, 2.4 * u, "OR PRESS SPACE OR T", rgb(MUTED, 1.0));
            for i in 0..MOST_TAPS {
                let cx = pad.x + pad.w / 2.0 + (i as f32 - (MOST_TAPS - 1) as f32 / 2.0) * 30.0 * u;
                g.circle(cx, pad.y + 150.0 * u, 9.0 * u, if i < done { rgb(AMBER, 1.0) } else { rgb(0x000000, 0.35) });
            }
            small(g, self.at(Press::Cancel), "STOP", QUIET, PAPER, true);
            return;
        }
        let hear = if self.hearing { "STOP" } else { "HEAR IT" };
        small(g, self.at(Press::Hear), hear, if self.hearing { QUIET } else { 0x1F6E86 }, PAPER, true);
        small(g, self.at(Press::Tap), "TAP ALONG", if beats.sure < UNSURE { AMBER } else { QUIET }, if beats.sure < UNSURE { INK } else { PAPER }, true);
        g.text(x, 474.0 * u, 2.0 * u, "IF THE CLICKS ARE OFF, PUT THEM RIGHT:", rgb(MUTED, 1.0));
        let other = if beats.per_bar == 3 { "4 IN A BAR" } else { "3 IN A BAR" };
        let bpm = beats.bpm();
        for (press, label, works) in [
            (Press::Earlier, "EARLIER", true),
            (Press::Later, "LATER", true),
            (Press::MoveTheOne, "MOVE THE 1", true),
            (Press::Half, "HALF SPEED", bpm / 2.0 >= SLOWEST),
            (Press::Double, "DOUBLE SPEED", bpm * 2.0 <= FASTEST),
            (Press::Bars, other, true),
            (Press::Again, "LISTEN AGAIN", true),
        ] {
            small(g, self.at(press), label, QUIET, PAPER, works);
        }
        g.text(self.at(Press::Again).x + 214.0 * u, 640.0 * u, 2.0 * u, "FORGETS THESE CHANGES", rgb(DIM, 1.0));
    }

    /// The whole song, as tall as it is loud, with the part that a round uses
    /// lit up. A click plays it from there.
    fn draw_strip(&self, g: &mut Shapes, input: &Input, song: &Song, x: f32) {
        let u = g.unit();
        let (y, wide, tall) = (236.0 * u, 612.0 * u, 60.0 * u);
        let used = self.plan.as_ref().and_then(|(_, _, plan)| plan.as_ref()).map_or((0.0, 0.0), |plan| (plan.from, plan.until));
        const BARS: usize = 102;
        for i in 0..BARS {
            let time = (i as f64 + 0.5) / BARS as f64 * song.seconds;
            let beat = song.beats.beat_at(time).round().max(0.0) as usize;
            let loud = song.beats.loud_at(beat.min(song.beats.beats.len().saturating_sub(1))).clamp(0.06, 1.0);
            let color = if time >= used.0 && time <= used.1 { rgb(CYAN, 0.85) } else { rgb(0xFFFFFF, 0.2) };
            let step = wide / BARS as f32;
            g.rect(x + i as f32 * step, y + tall / 2.0 - loud * tall / 2.0, step * 0.62, loud * tall, color);
        }
        if self.hearing {
            let at = x + (input.music.at / song.seconds.max(1.0)) as f32 * wide;
            g.rect(at - 1.5 * u, y - 5.0 * u, 3.0 * u, tall + 10.0 * u, rgb(AMBER, 1.0));
        }
    }
}

/// How many the camera sees, in words, and the colour to say it in.
fn people(input: &Input) -> (String, u32) {
    match input.bodies.len() {
        0 => ("NOBODY IN VIEW YET".to_string(), AMBER),
        1 => ("1 PERSON IN VIEW".to_string(), GREEN),
        n => (format!("{n} PEOPLE IN VIEW, UP TO 4 DANCE"), GREEN),
    }
}

/// What START would begin, in a line.
fn summary(plan: &Routine, input: &Input) -> String {
    let Some(song) = &input.music.song else { return String::new() };
    let time = |slot: usize| song.beats.beats[plan.slots[slot].beat];
    let last = plan.slots.len() - 1;
    let gap = (time(last) - time(0)) / last.max(1) as f64;
    format!("A DANCE OF {} POSES IN {}, ONE EVERY {gap:.1} SECONDS", plan.slots.len(), clock(plan.until - plan.from))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_is_broken_between_words() {
        assert_eq!(wrapped("ONE TWO THREE FOUR", 9), ["ONE TWO", "THREE", "FOUR"]);
        assert_eq!(wrapped("UNBREAKABLE", 4), ["UNBREAKABLE"], "a word is never cut");
        assert!(wrapped("", 9).is_empty());
        assert_eq!((clock(187.2), clock(59.6)), ("3:07".to_string(), "1:00".to_string()));
    }
}
