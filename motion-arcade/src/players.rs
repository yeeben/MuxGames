//! Which hands belong to which player. The design doc's rule: only enrolled
//! players control a game, and everyone else in the picture is ignored.
//!
//! Players are enrolled at the framing check, which records how big each
//! player's hands look (a stand-in for how far they are from the camera).
//! After that, every frame:
//!
//! - With two players, the left half of the screen is player 1's and the
//!   right half is player 2's.
//! - A hand that looks much smaller than its player's did is someone further
//!   back, and is ignored.
//! - Each player keeps at most two hands: the ones nearest the camera.
//!
//! The design doc also has lanes that drift to follow a player. Here the two
//! lanes are simply the two halves of the screen, because that is also where
//! each player's part of a game is drawn.

use arcade_sdk::{Cursor, HandPose};

/// A hand under this share of its player's enrolled size is someone further back.
const SMALLEST: f32 = 0.55;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Players {
    /// 1 or 2.
    pub count: u8,
    /// How big each player's hands looked at the framing check, in screen
    /// heights. 0 if it was not measured.
    pub sizes: [f32; 2],
}

impl Players {
    /// One player, not measured: what the app uses before any framing check.
    pub fn solo() -> Self {
        Self { count: 1, sizes: [0.0; 2] }
    }

    /// Which player's side of the screen a point is on.
    pub fn side(&self, x: f32, w: f32) -> u8 {
        if self.count == 2 && x >= w / 2.0 { 1 } else { 0 }
    }

    /// Marks each hand and cursor with its player, and removes the ones that
    /// belong to nobody. Returns the hands that were removed.
    pub fn assign(&self, cursors: &mut Vec<Cursor>, hands: &mut Vec<HandPose>, w: f32, h: f32) -> Vec<HandPose> {
        let mut kept: Vec<(u32, u8)> = Vec::new();
        for player in 0..self.count.clamp(1, 2) {
            let enrolled = self.sizes[player as usize] * h;
            let mut mine: Vec<&HandPose> = hands
                .iter()
                .filter(|hand| self.side(hand.center.0, w) == player)
                .filter(|hand| enrolled <= 0.0 || hand.size <= 0.0 || hand.size >= enrolled * SMALLEST)
                .collect();
            // Nearest the camera first. A hand whose size is unknown goes last.
            mine.sort_by(|a, b| b.size.total_cmp(&a.size));
            kept.extend(mine.iter().take(2).map(|hand| (hand.id, player)));
        }
        let player_of = |id: u32| kept.iter().find(|k| k.0 == id).map(|k| k.1);
        let (mut mine, ignored): (Vec<HandPose>, Vec<HandPose>) = hands.drain(..).partition(|hand| player_of(hand.id).is_some());
        mine.iter_mut().for_each(|hand| hand.player = player_of(hand.id).unwrap_or(0));
        *hands = mine;
        cursors.retain_mut(|cursor| match player_of(cursor.id) {
            Some(player) => {
                cursor.player = player;
                true
            }
            None => false,
        });
        ignored
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcade_sdk::Gesture;

    const W: f32 = 1440.0;
    const H: f32 = 900.0;

    fn hand(id: u32, x: f32, size: f32) -> (Cursor, HandPose) {
        let pose = HandPose { id, tips: Vec::new(), center: (x, 450.0), gesture: Gesture::None, size, player: 0 };
        (Cursor { player: 0, id, x, y: 450.0 }, pose)
    }

    fn assign(players: Players, seen: Vec<(Cursor, HandPose)>) -> (Vec<(u32, u8)>, Vec<u32>) {
        let (mut cursors, mut hands): (Vec<Cursor>, Vec<HandPose>) = seen.into_iter().unzip();
        let ignored = players.assign(&mut cursors, &mut hands, W, H);
        assert_eq!(cursors.iter().map(|c| (c.id, c.player)).collect::<Vec<_>>(), hands.iter().map(|h| (h.id, h.player)).collect::<Vec<_>>());
        (hands.iter().map(|h| (h.id, h.player)).collect(), ignored.iter().map(|h| h.id).collect())
    }

    #[test]
    fn one_player_keeps_the_two_hands_nearest_the_camera() {
        let seen = vec![hand(1, 300.0, 40.0), hand(2, 700.0, 90.0), hand(3, 1100.0, 85.0)];
        let (kept, ignored) = assign(Players::solo(), seen);
        assert_eq!(kept, vec![(2, 0), (3, 0)]);
        assert_eq!(ignored, vec![1]);
    }

    #[test]
    fn a_hand_much_smaller_than_the_enrolled_size_is_a_bystander() {
        let players = Players { count: 1, sizes: [0.1, 0.0] };
        // Enrolled at 90 px. Someone at the back of the room shows a 40 px hand.
        let (kept, ignored) = assign(players, vec![hand(1, 300.0, 40.0), hand(2, 700.0, 80.0)]);
        assert_eq!(kept, vec![(2, 0)]);
        assert_eq!(ignored, vec![1]);
    }

    #[test]
    fn two_players_each_get_the_hands_on_their_own_half() {
        let players = Players { count: 2, sizes: [0.1, 0.1] };
        let seen = vec![hand(1, 200.0, 90.0), hand(2, 500.0, 88.0), hand(3, 900.0, 92.0), hand(4, 1300.0, 90.0)];
        let (kept, ignored) = assign(players, seen);
        assert_eq!(kept, vec![(1, 0), (2, 0), (3, 1), (4, 1)]);
        assert!(ignored.is_empty());
    }

    #[test]
    fn a_third_hand_on_one_side_is_ignored() {
        let players = Players { count: 2, sizes: [0.1, 0.1] };
        // Player 2 reaches across; player 1's side now shows three hands.
        let seen = vec![hand(1, 200.0, 90.0), hand(2, 500.0, 88.0), hand(3, 650.0, 70.0), hand(4, 1300.0, 90.0)];
        let (kept, ignored) = assign(players, seen);
        assert_eq!(kept, vec![(1, 0), (2, 0), (4, 1)]);
        assert_eq!(ignored, vec![3]);
    }

    #[test]
    fn a_hand_of_unknown_size_is_still_a_players_hand() {
        let players = Players { count: 1, sizes: [0.1, 0.0] };
        let (kept, ignored) = assign(players, vec![hand(1, 300.0, 0.0)]);
        assert_eq!(kept, vec![(1, 0)]);
        assert!(ignored.is_empty());
    }
}
