//! Telling when a hand strikes downwards: a chop, or a hit on a drum.
//!
//! A stroke is a hand moving down the screen by a set distance within a set
//! time. A hand that has struck has to come back up by half that distance
//! before it can strike again, so one long swing is one stroke. The camera
//! often loses a hand in the middle of a fast swing and finds it again under
//! a new id; a hand seen again close to where one was just lost carries on
//! as the same hand, so the stroke still counts.

use std::collections::VecDeque;

use crate::Cursor;

/// A hand has to come back up by this share of a stroke before it can strike again.
const BACK_UP: f32 = 0.5;
/// A hand lost for less than this is the same hand when it is seen again nearby.
const LOST: f32 = 0.3;

struct Hand {
    id: u32,
    player: u8,
    x: f32,
    /// When each reading was taken, and how far down the screen the hand was.
    heights: VecDeque<(f32, f32)>,
    /// Ready to strike. After a stroke it is not, until the hand has come back up.
    ready: bool,
    /// The lowest the hand has been since its last stroke.
    lowest: f32,
    unseen: f32,
}

/// One downward stroke: whose hand it was, and where the hand was when it counted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub player: u8,
    pub id: u32,
    pub x: f32,
    pub y: f32,
}

/// Watches every hand for downward strokes. Call `update` every frame.
#[derive(Default)]
pub struct Strokes {
    clock: f32,
    hands: Vec<Hand>,
}

impl Strokes {
    pub fn new() -> Self {
        Self::default()
    }

    /// Forgets every hand, for the start of a round.
    pub fn clear(&mut self) {
        self.hands.clear();
    }

    /// Takes in this frame's hands, on a screen `h` high, and returns the
    /// strokes that landed. A stroke is a hand moving down by `travel`
    /// screen heights within `quick` seconds.
    pub fn update(&mut self, cursors: &[Cursor], dt: f32, h: f32, travel: f32, quick: f32) -> Vec<Stroke> {
        self.clock += dt;
        let now = self.clock;
        let mut landed = Vec::new();
        self.hands.iter_mut().for_each(|hand| hand.unseen += dt);
        for c in cursors {
            let known = self.hands.iter().position(|hand| hand.id == c.id).or_else(|| {
                // A hand seen again close to where one was just lost.
                self.hands.iter().position(|hand| hand.unseen > dt * 1.5 && hand.player == c.player && (hand.x - c.x).abs() < 0.15 * h && !cursors.iter().any(|c| c.id == hand.id))
            });
            let i = known.unwrap_or_else(|| {
                self.hands.push(Hand { id: c.id, player: c.player, x: c.x, heights: VecDeque::new(), ready: true, lowest: c.y, unseen: 0.0 });
                self.hands.len() - 1
            });
            let hand = &mut self.hands[i];
            (hand.id, hand.player, hand.x, hand.unseen) = (c.id, c.player, c.x, 0.0);
            hand.heights.push_back((now, c.y));
            while hand.heights.front().is_some_and(|&(at, _)| now - at > quick) {
                hand.heights.pop_front();
            }
            if hand.ready {
                // Down the screen is a bigger y.
                let highest = hand.heights.iter().map(|&(_, y)| y).fold(f32::MAX, f32::min);
                if c.y - highest >= travel * h {
                    (hand.ready, hand.lowest) = (false, c.y);
                    landed.push(Stroke { player: c.player, id: c.id, x: c.x, y: c.y });
                }
            } else {
                hand.lowest = hand.lowest.max(c.y);
                if hand.lowest - c.y >= BACK_UP * travel * h {
                    hand.ready = true;
                    // Only what it does from here on counts towards the next stroke.
                    hand.heights.clear();
                    hand.heights.push_back((now, c.y));
                }
            }
        }
        self.hands.retain(|hand| hand.unseen <= LOST);
        landed
    }

    /// Whether the hand with this id could strike now. One that has just
    /// struck cannot until it has come back up.
    pub fn ready(&self, id: u32) -> bool {
        self.hands.iter().find(|hand| hand.id == id).is_none_or(|hand| hand.ready)
    }
}

/// A stand-in hand that strikes up and down, for tests and the scripted checks.
pub struct Striker {
    pub x: f32,
    /// Strokes a second, and how far each one travels, in screen heights.
    pub rate: f32,
    pub travel: f32,
}

impl Striker {
    pub fn new(x: f32, rate: f32, travel: f32) -> Self {
        Self { x, rate, travel }
    }

    /// The hand `seconds` into its striking, on a screen `h` high: it comes
    /// down fast and goes back up more slowly.
    pub fn hand(&self, id: u32, player: u8, seconds: f32, h: f32) -> Cursor {
        let into = (seconds * self.rate).max(0.0).fract();
        let down = if into < 0.3 { into / 0.3 } else { 1.0 - (into - 0.3) / 0.7 };
        Cursor { player, id, x: self.x, y: (0.5 + self.travel * (down - 0.5)) * h }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: f32 = 900.0;
    const DT: f32 = 1.0 / 60.0;

    /// Strokes counted from one stand-in hand in `seconds`.
    fn count(striker: &Striker, seconds: f32, travel: f32, quick: f32) -> usize {
        let mut strokes = Strokes::new();
        (0..(seconds / DT) as usize).map(|frame| strokes.update(&[striker.hand(1, 0, frame as f32 * DT, H)], DT, H, travel, quick).len()).sum()
    }

    #[test]
    fn each_swing_down_is_one_stroke() {
        for rate in [1.0, 3.0, 5.0] {
            let landed = count(&Striker::new(700.0, rate, 0.2), 10.0, 0.1, 0.35);
            assert!(landed.abs_diff((10.0 * rate) as usize) <= 1, "{landed} strokes at {rate} a second");
        }
    }

    #[test]
    fn a_still_hand_a_slow_one_and_a_trembling_one_do_not_strike() {
        assert_eq!(count(&Striker::new(700.0, 0.0, 0.2), 10.0, 0.1, 0.35), 0);
        assert_eq!(count(&Striker::new(700.0, 0.2, 0.2), 10.0, 0.1, 0.35), 0);
        assert_eq!(count(&Striker::new(700.0, 4.0, 0.05), 10.0, 0.1, 0.35), 0);
    }

    #[test]
    fn a_stroke_says_whose_hand_it_was_and_where() {
        let mut strokes = Strokes::new();
        let striker = Striker::new(1100.0, 2.0, 0.2);
        let landed: Vec<Stroke> = (0..60).flat_map(|frame| strokes.update(&[striker.hand(7, 1, frame as f32 * DT, H)], DT, H, 0.1, 0.35)).collect();
        assert_eq!(landed.len(), 2);
        assert_eq!((landed[0].player, landed[0].id, landed[0].x), (1, 7, 1100.0));
        // It counted on the way down, and the hand cannot strike again yet.
        assert!(landed[0].y > 0.5 * H - 0.1 * H && landed[0].y <= 0.6 * H);
    }

    #[test]
    fn a_hand_that_has_struck_is_not_ready_until_it_has_come_back_up() {
        let mut strokes = Strokes::new();
        let at = |y: f32| [Cursor { player: 0, id: 1, x: 700.0, y }];
        strokes.update(&at(300.0), DT, H, 0.1, 0.35);
        assert!(strokes.ready(1));
        assert_eq!(strokes.update(&at(420.0), DT, H, 0.1, 0.35).len(), 1);
        assert!(!strokes.ready(1));
        // Up by less than half a stroke: still not ready.
        strokes.update(&at(390.0), DT, H, 0.1, 0.35);
        assert!(!strokes.ready(1));
        strokes.update(&at(370.0), DT, H, 0.1, 0.35);
        assert!(strokes.ready(1));
    }
}
