//! Which hands belong to which player.
//!
//! Nobody chooses how many are playing. On the start and results screens of
//! a game that two can play, the host counts the faces in view (`Headcount`):
//! two or more make it a two-player round. It then sorts the hands every
//! frame:
//!
//! - With two players, the left half of the screen is player 1's and the
//!   right half is player 2's.
//! - Each player keeps at most two hands: the ones nearest the camera.
//!   Anyone else's are ignored.
//!
//! The design doc enrols players at a framing check and has lanes that drift
//! to follow each one. Here there is no framing check, and the two lanes are
//! simply the two halves of the screen, because that is also where each
//! player's part of a game is drawn.

use arcade_sdk::{Cursor, HandPose};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Players {
    /// 1 or 2.
    pub count: u8,
}

impl Players {
    /// One player: how every game starts.
    pub fn solo() -> Self {
        Self { count: 1 }
    }

    /// Which player's side of the screen a point is on.
    pub fn side(&self, x: f32, w: f32) -> u8 {
        if self.count == 2 && x >= w / 2.0 { 1 } else { 0 }
    }

    /// Marks each hand and cursor with its player, and removes the ones that
    /// belong to nobody. Returns the hands that were removed.
    pub fn assign(&self, cursors: &mut Vec<Cursor>, hands: &mut Vec<HandPose>, w: f32) -> Vec<HandPose> {
        let mut kept: Vec<(u32, u8)> = Vec::new();
        for player in 0..self.count.clamp(1, 2) {
            let mut mine: Vec<&HandPose> = hands.iter().filter(|hand| self.side(hand.center.0, w) == player).collect();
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

/// Counts the players for a game that two can play, from the faces in view
/// while its start or results screen is up. Two or more faces make two
/// players. The count has to hold for a moment before it is believed, and
/// for longer to go back down, so a face the camera loses for a second does
/// not end a pair's game. Key T swaps the count by hand, and that then
/// stands until the game is left.
#[derive(Clone, Copy, Debug)]
pub struct Headcount {
    count: u8,
    /// How long the faces in view have said something else.
    differing: f32,
    forced: Option<u8>,
}

impl Default for Headcount {
    fn default() -> Self {
        Self::new()
    }
}

impl Headcount {
    /// How long a second face must stay in view, and how long it must be
    /// gone, before the count changes.
    pub const JOIN_SECONDS: f32 = 0.5;
    pub const LEAVE_SECONDS: f32 = 2.0;

    pub fn new() -> Self {
        Self { count: 1, differing: 0.0, forced: None }
    }

    /// Takes in one frame's count of faces, and returns the players.
    pub fn update(&mut self, faces: usize, dt: f32) -> u8 {
        let seen = if faces >= 2 { 2 } else { 1 };
        if seen == self.count {
            self.differing = 0.0;
        } else {
            self.differing += dt;
            if self.differing >= if seen > self.count { Self::JOIN_SECONDS } else { Self::LEAVE_SECONDS } {
                (self.count, self.differing) = (seen, 0.0);
            }
        }
        self.players()
    }

    pub fn players(&self) -> u8 {
        self.forced.unwrap_or(self.count)
    }

    /// Key T: the other number of players, whatever is in view.
    pub fn swap(&mut self) {
        self.forced = Some(3 - self.players());
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn two_faces_in_view_make_two_players_once_they_have_stayed_a_moment() {
        use super::Headcount;
        let dt = 1.0 / 60.0;
        let mut count = Headcount::new();
        let run = |count: &mut Headcount, faces: usize, seconds: f32| (0..(seconds / dt).round() as usize).map(|_| count.update(faces, dt)).last().unwrap();
        assert_eq!(run(&mut count, 1, 1.0), 1);
        assert_eq!(run(&mut count, 0, 1.0), 1, "nobody in view is still one player");
        // A second face flickering in is not believed; one that stays is.
        assert_eq!(run(&mut count, 2, Headcount::JOIN_SECONDS - 0.1), 1);
        assert_eq!(run(&mut count, 1, 0.1), 1);
        assert_eq!(run(&mut count, 2, Headcount::JOIN_SECONDS + 0.1), 2);
        assert_eq!(run(&mut count, 4, 1.0), 2, "a crowd is still left against right");
        // A face lost for a second does not end the pair's game. Gone for good, it does.
        assert_eq!(run(&mut count, 1, 1.0), 2);
        assert_eq!(run(&mut count, 2, 0.1), 2);
        assert_eq!(run(&mut count, 1, Headcount::LEAVE_SECONDS + 0.1), 1);
        // Key T swaps it by hand, and then the faces no longer decide.
        count.swap();
        assert_eq!(count.players(), 2);
        assert_eq!(run(&mut count, 1, 5.0), 2);
        count.swap();
        assert_eq!(run(&mut count, 3, 5.0), 1);
    }

    use super::*;
    use arcade_sdk::Gesture;

    const W: f32 = 1440.0;

    fn hand(id: u32, x: f32, size: f32) -> (Cursor, HandPose) {
        let pose = HandPose { id, tips: Vec::new(), center: (x, 450.0), gesture: Gesture::None, size, player: 0 };
        (Cursor { player: 0, id, x, y: 450.0 }, pose)
    }

    fn assign(players: Players, seen: Vec<(Cursor, HandPose)>) -> (Vec<(u32, u8)>, Vec<u32>) {
        let (mut cursors, mut hands): (Vec<Cursor>, Vec<HandPose>) = seen.into_iter().unzip();
        let ignored = players.assign(&mut cursors, &mut hands, W);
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
    fn two_players_each_get_the_hands_on_their_own_half() {
        let players = Players { count: 2 };
        let seen = vec![hand(1, 200.0, 90.0), hand(2, 500.0, 88.0), hand(3, 900.0, 92.0), hand(4, 1300.0, 90.0)];
        let (kept, ignored) = assign(players, seen);
        assert_eq!(kept, vec![(1, 0), (2, 0), (3, 1), (4, 1)]);
        assert!(ignored.is_empty());
    }

    #[test]
    fn a_third_hand_on_one_side_is_ignored() {
        let players = Players { count: 2 };
        // Player 2 reaches across; player 1's side now shows three hands.
        let seen = vec![hand(1, 200.0, 90.0), hand(2, 500.0, 88.0), hand(3, 650.0, 70.0), hand(4, 1300.0, 90.0)];
        let (kept, ignored) = assign(players, seen);
        assert_eq!(kept, vec![(1, 0), (2, 0), (4, 1)]);
        assert_eq!(ignored, vec![3]);
    }

    #[test]
    fn a_hand_of_unknown_size_is_still_a_players_hand() {
        let (kept, ignored) = assign(Players::solo(), vec![hand(1, 300.0, 0.0)]);
        assert_eq!(kept, vec![(1, 0)]);
        assert!(ignored.is_empty());
    }
}
