//! Rounds that everyone in view plays: who is who, and their faces.
//!
//! The host gives each body or face an id, but the id is lost whenever the
//! camera loses the person for a moment, as it can when they jump or turn
//! away. A `Roster` gives each player a seat that outlasts that: a seat whose
//! person has gone is taken up again by whoever appears nearest to where
//! they were. A seat keeps the player's number, colour and score.

use crate::ui::{self, AMBER, DIM, GREEN, PAPER};
use crate::{Body, Joint, Shapes, mix, rgb, shade};

/// The most players in a round.
pub const MOST: usize = 4;
/// Each player's colour, by number.
pub const COLORS: [u32; MOST] = [0x4D8DFF, 0xFF6FB5, 0xB18CFF, 0xFFB020];
/// A seat is taken up again by someone who appears within this share of the
/// screen's width of where its player was last seen, unless the game asks
/// for less with `Roster::reseating_within`.
const SAME_SEAT: f32 = 0.22;

/// A place on the full-screen camera picture: a centre and a radius, in
/// screen pixels. Used for where a player's face is.
pub type Spot = (f32, f32, f32);

/// One player's place in a round, with whatever the game keeps for them.
pub struct Seat<T> {
    /// Their number, from 1.
    pub number: usize,
    /// The host's id for them, while they are in view.
    pub id: Option<u32>,
    /// Where they were last seen.
    pub x: f32,
    pub y: f32,
    /// Seconds since they were last seen.
    pub unseen: f32,
    pub data: T,
}

impl<T> Seat<T> {
    pub fn color(&self) -> u32 {
        COLORS[(self.number - 1) % COLORS.len()]
    }

    /// For example "PLAYER 2".
    pub fn label(&self) -> String {
        format!("PLAYER {}", self.number)
    }

    /// For example "P2".
    pub fn tag(&self) -> String {
        format!("P{}", self.number)
    }

    pub fn in_view(&self) -> bool {
        self.id.is_some()
    }
}

/// The players of a round.
pub struct Roster<T> {
    pub seats: Vec<Seat<T>>,
    same_seat: f32,
}

impl<T> Default for Roster<T> {
    fn default() -> Self {
        Self::reseating_within(SAME_SEAT)
    }
}

impl<T> Roster<T> {
    pub fn new() -> Self {
        Self::default()
    }

    /// A roster whose empty seats are taken up again only by someone who
    /// appears within `share` of the screen's width of where the player was,
    /// for a game whose players stand still. `new` allows 0.22.
    pub fn reseating_within(share: f32) -> Self {
        Self { seats: Vec::new(), same_seat: share }
    }

    pub fn clear(&mut self) {
        self.seats.clear();
    }

    pub fn len(&self) -> usize {
        self.seats.len()
    }

    pub fn is_empty(&self) -> bool {
        self.seats.is_empty()
    }

    /// Matches the people in view to the seats. `people` is each person's
    /// id from the host and where they are. A seat keeps the person with its
    /// id; a seat that has lost its person takes the nearest unseated one
    /// near where they were; and while `joining`, anyone left over gets a
    /// new seat made with `new`, up to `MOST`. Returns, seat by seat, which
    /// of `people` sits there now.
    pub fn seat(&mut self, people: &[(u32, f32, f32)], joining: bool, dt: f32, w: f32, mut new: impl FnMut() -> T) -> Vec<Option<usize>> {
        let mut free: Vec<usize> = (0..people.len()).collect();
        let mut sitting: Vec<Option<usize>> = vec![None; self.seats.len()];
        for (seat, slot) in self.seats.iter().zip(sitting.iter_mut()) {
            if let Some(at) = free.iter().position(|&i| Some(people[i].0) == seat.id) {
                *slot = Some(free.remove(at));
            }
        }
        for (seat, slot) in self.seats.iter().zip(sitting.iter_mut()).filter(|(_, slot)| slot.is_none()) {
            let nearest = free
                .iter()
                .enumerate()
                .map(|(at, &i)| (at, (people[i].1 - seat.x).abs()))
                .filter(|&(_, gap)| gap < self.same_seat * w)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((at, _)) = nearest {
                *slot = Some(free.remove(at));
            }
        }
        for i in free.into_iter().filter(|_| joining) {
            if self.seats.len() >= MOST {
                break;
            }
            let number = self.seats.len() + 1;
            self.seats.push(Seat { number, id: None, x: people[i].1, y: people[i].2, unseen: 0.0, data: new() });
            sitting.push(Some(i));
        }
        for (seat, person) in self.seats.iter_mut().zip(&sitting) {
            match person {
                Some(i) => (seat.id, seat.x, seat.y, seat.unseen) = (Some(people[*i].0), people[*i].1, people[*i].2, 0.0),
                None => (seat.id, seat.unseen) = (None, seat.unseen + dt),
            }
        }
        sitting
    }

    /// `seat` for a game that tracks bodies. Returns, seat by seat, the body
    /// that sits there now. A body with nothing in view to say where it is
    /// gets no seat.
    pub fn seat_bodies<'a>(&mut self, bodies: &'a [Body], joining: bool, dt: f32, w: f32, new: impl FnMut() -> T) -> Vec<Option<&'a Body>> {
        let (seen, people): (Vec<&Body>, Vec<_>) = bodies.iter().filter_map(|body| body.center().map(|(x, y)| (body, (body.id, x, y)))).unzip();
        self.seat(&people, joining, dt, w, new).into_iter().map(|person| person.map(|i| seen[i])).collect()
    }

    /// Numbers the players from the left, as they stand now.
    pub fn number_from_left(&mut self) {
        self.seats.sort_by(|a, b| a.x.total_cmp(&b.x));
        self.seats.iter_mut().enumerate().for_each(|(i, seat)| seat.number = i + 1);
    }
}

/// The line on the start screen of a game that everyone in view plays: how
/// many people the camera sees, and that each of them `gets` something, such
/// as "PLAYS" or "GETS A BALLOON". While it sees nobody, `come` says where
/// to stand.
pub fn people_line(g: &mut Shapes, people: usize, gets: &str, come: &str) {
    let (text, color) = match people {
        0 => (format!("NOBODY IN VIEW YET. {come}"), AMBER),
        1 => (format!("1 PERSON IN VIEW. EVERYONE IN VIEW {gets}, UP TO {MOST}."), GREEN),
        n => (format!("{n} PEOPLE IN VIEW. EVERYONE IN VIEW {gets}, UP TO {MOST}."), GREEN),
    };
    let u = g.unit();
    g.text_centered(g.w / 2.0, 552.0 * u, 2.4 * u, &text, rgb(color, 1.0));
}

/// Where a body's head is in the camera picture, if its shoulders can be
/// seen: round the nose, and a little wider than the head.
pub fn head_of(body: &Body) -> Option<Spot> {
    let (a, b) = (body.joint(Joint::LeftShoulder)?, body.joint(Joint::RightShoulder)?);
    let shoulders = ui::shoulder_width(body)?.max(1.0);
    let (x, y) = body.joint(Joint::Nose).unwrap_or(((a.0 + b.0) / 2.0, a.1.min(b.1) - shoulders * 0.5));
    Some((x, y, shoulders * 0.42))
}

/// A player's picture in a ring of their colour: their face, cut from the
/// camera picture at `from`, or a plain bust when they are out of view or
/// there is no camera picture.
pub fn portrait(g: &mut Shapes, cx: f32, cy: f32, r: f32, color: u32, from: Option<Spot>) {
    let ink = rgb(color, 1.0);
    g.glow(cx, cy + r * 0.14, r * 1.42, r * 1.42, rgb(0x000000, 0.55));
    // The ring: a round frame, brighter at the top.
    g.fade_ellipse(cx, cy, r * 1.13, r * 1.13, 0.0, shade(ink, 0.5), shade(ink, 0.75));
    g.fade_ellipse(cx - r * 0.02, cy - r * 0.04, r * 1.08, r * 1.08, 0.0, ink, mix(ink, [1.0; 4], 0.3));
    g.fade_ellipse(cx, cy, r, r, 0.0, shade(ink, 0.32), shade(ink, 0.07));
    // Someone's head and shoulders, for when there is no picture of them.
    let clay = mix(ink, [1.0; 4], 0.35);
    g.ball(cx, cy + r * 0.56, r * 0.62, r * 0.36, 0.0, shade(clay, 0.8), 0.3);
    g.glow(cx, cy + r * 0.24, r * 0.34, r * 0.16, rgb(0x000000, 0.5));
    g.ball(cx, cy - r * 0.16, r * 0.36, r * 0.42, 0.0, clay, 0.35);
    if let Some(from) = from {
        g.camera_disc(from, cx, cy, r);
    }
}

/// One player's score at the top of a round, for player `row` (from 0) of
/// `of`: their picture, tag and score, and their lives if the game has them
/// (left, out of). The first half of the players have theirs at the top
/// left and the rest at the top right, so that they cover as little of the
/// camera picture as they can. A player who is out, or out of view, is
/// drawn faded: pass `alpha` under 1.
#[allow(clippy::too_many_arguments)]
pub fn score_row(g: &mut Shapes, row: usize, of: usize, tag: &str, color: u32, score: u32, face: Option<Spot>, lives: Option<(u32, u32)>, alpha: f32) {
    let u = g.unit();
    let on_left = of.div_ceil(2).max(1);
    let y = 24.0 * u + (if row < on_left { row } else { row - on_left }) as f32 * 78.0 * u;
    let width = if lives.is_some() { 392.0 } else { 270.0 };
    // Everything below is placed from the row's left edge.
    let edge = ui::edge(g, 28.0) - 28.0 * u;
    let x = if row < on_left { edge } else { g.w - edge - (56.0 + width) * u };
    ui::panel(g, x + 28.0 * u, y, width * u, 68.0 * u, 18.0 * u, 0.88);
    portrait(g, x + 66.0 * u, y + 34.0 * u, 25.0 * u, if alpha < 1.0 { DIM } else { color }, face);
    g.text(x + 104.0 * u, y + 25.0 * u, 2.4 * u, tag, rgb(color, alpha));
    let score = score.to_string();
    ui::figures(g, x + 280.0 * u - Shapes::title_width(4.9 * u, &score), y + 16.0 * u, 4.9 * u, &score, mix(rgb(PAPER, alpha), rgb(0xFFE9B8, alpha), alpha));
    if let Some((left, of)) = lives {
        // Three hearts at full size; more are drawn smaller, to fit.
        let (step, size) = if of <= 3 { (34.0, 13.0) } else { (23.0, 10.0) };
        for life in 0..of {
            let heart = if life < left { rgb(0xFF4D6D, alpha) } else { rgb(0x4A4F58, 1.0) };
            crate::fruit::heart(g, x + (306.0 + life as f32 * step) * u, y + 36.0 * u, size * u, heart);
        }
    }
}

/// A player's tag over their head in the camera picture, such as "P2", with
/// a ring round the head in their colour.
pub fn head_tag(g: &mut Shapes, head: Spot, text: &str, color: u32, alpha: f32) {
    let u = g.unit();
    let (x, y, r) = head;
    g.arc(x, y + 1.5 * u, r, 9.0 * u, 1.0, rgb(0x000000, 0.35 * alpha));
    g.arc(x, y, r, 5.0 * u, 1.0, rgb(color, 0.95 * alpha));
    let px = 2.8 * u;
    let width = Shapes::text_width(px, text) + 18.0 * u;
    let top = y - r - 40.0 * u;
    ui::panel(g, x - width / 2.0, top - 7.0 * u, width, 7.0 * px + 14.0 * u, 12.0 * u, 0.75 * alpha);
    g.text_centered(x, top, px, text, rgb(color, alpha));
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f32 = 1600.0;

    fn numbers(roster: &Roster<u32>) -> Vec<(usize, Option<u32>)> {
        roster.seats.iter().map(|s| (s.number, s.id)).collect()
    }

    #[test]
    fn everyone_in_view_gets_a_seat_while_joining_up_to_four() {
        let mut roster: Roster<u32> = Roster::new();
        let people: Vec<(u32, f32, f32)> = (0..6).map(|i| (i + 1, 100.0 + 250.0 * i as f32, 300.0)).collect();
        let sitting = roster.seat(&people[..2], true, 0.01, W, || 0);
        assert_eq!(sitting, [Some(0), Some(1)]);
        roster.seat(&people, true, 0.01, W, || 0);
        assert_eq!(roster.len(), MOST);
        // Nobody joins once joining is over.
        let mut late: Roster<u32> = Roster::new();
        late.seat(&people[..1], true, 0.01, W, || 0);
        late.seat(&people[..3], false, 0.01, W, || 0);
        assert_eq!(late.len(), 1);
    }

    #[test]
    fn a_seat_outlasts_a_lost_id() {
        let mut roster: Roster<u32> = Roster::new();
        roster.seat(&[(1, 400.0, 300.0), (2, 1200.0, 300.0)], true, 0.01, W, || 0);
        roster.seats[1].data = 70;
        // Player 2 is lost for half a second, then seen again as someone new.
        for _ in 0..50 {
            roster.seat(&[(1, 400.0, 300.0)], false, 0.01, W, || 0);
        }
        assert_eq!(numbers(&roster), [(1, Some(1)), (2, None)]);
        assert!(roster.seats[1].unseen > 0.4 && !roster.seats[1].in_view());
        let sitting = roster.seat(&[(9, 1150.0, 320.0), (1, 420.0, 300.0)], false, 0.01, W, || 0);
        assert_eq!(sitting, [Some(1), Some(0)]);
        assert_eq!(numbers(&roster), [(1, Some(1)), (2, Some(9))]);
        assert_eq!((roster.seats[1].data, roster.seats[1].unseen), (70, 0.0));
        // Someone appearing far from the empty seat does not take it.
        let mut roster: Roster<u32> = Roster::new();
        roster.seat(&[(1, 300.0, 300.0)], true, 0.01, W, || 0);
        roster.seat(&[], false, 0.01, W, || 0);
        assert_eq!(roster.seat(&[(2, 1300.0, 300.0)], false, 0.01, W, || 0), [None]);
    }

    #[test]
    fn a_roster_can_be_stricter_about_who_takes_an_empty_seat() {
        // The same person, found again a sixth of the screen to the right.
        let found = |mut roster: Roster<u32>| {
            roster.seat(&[(1, 400.0, 300.0)], true, 0.01, W, || 0);
            roster.seat(&[], false, 0.01, W, || 0);
            roster.seat(&[(2, 400.0 + W / 6.0, 300.0)], false, 0.01, W, || 0)
        };
        assert_eq!(found(Roster::new()), [Some(0)]);
        assert_eq!(found(Roster::reseating_within(0.12)), [None]);
    }

    #[test]
    fn bodies_are_seated_by_their_middles() {
        let mut roster: Roster<u32> = Roster::new();
        // The first has no joint in view, so nothing says where it is.
        let nowhere = Body { id: 5, joints: [None; Joint::COUNT] };
        let bodies = [nowhere, crate::jump::stand_in(7, 1200.0, 400.0, 150.0, 0.0), crate::jump::stand_in(8, 300.0, 400.0, 150.0, 0.0)];
        let ids = |seated: Vec<Option<&Body>>| seated.iter().map(|body| body.map(|b| b.id)).collect::<Vec<_>>();
        assert_eq!(ids(roster.seat_bodies(&bodies, true, 0.01, W, || 0)), [Some(7), Some(8)]);
        assert_eq!((roster.seats[0].x, roster.seats[0].y), bodies[1].center().unwrap());
        assert_eq!(ids(roster.seat_bodies(&bodies[2..], false, 0.01, W, || 0)), [None, Some(8)]);
    }

    #[test]
    fn players_are_numbered_from_the_left() {
        let mut roster: Roster<u32> = Roster::new();
        roster.seat(&[(1, 1200.0, 300.0), (2, 200.0, 300.0), (3, 700.0, 300.0)], true, 0.01, W, || 0);
        roster.number_from_left();
        let order: Vec<_> = roster.seats.iter().map(|s| (s.number, s.x)).collect();
        assert_eq!(order, [(1, 200.0), (2, 700.0), (3, 1200.0)]);
        assert_eq!((roster.seats[1].label(), roster.seats[1].tag()), ("PLAYER 2".to_string(), "P2".to_string()));
    }

    #[test]
    fn a_head_is_found_from_the_shoulders_and_the_nose() {
        let body = crate::jump::stand_in(1, 700.0, 400.0, 150.0, 0.0);
        let (x, y, r) = head_of(&body).unwrap();
        assert_eq!((x, y), body.joint(Joint::Nose).unwrap());
        assert!((r - 0.42 * 120.0).abs() < 0.5);
        // With the nose hidden it is guessed from the shoulders.
        let mut hidden = body.clone();
        hidden.joints[Joint::Nose as usize] = None;
        let guess = head_of(&hidden).unwrap();
        assert!((guess.0 - 700.0).abs() < 1.0 && guess.1 < 400.0);
    }
}
