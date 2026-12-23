//! Catch: fruit falls from the top of the screen and you catch it in a basket
//! that follows your palm. Spike balls fall too; keep the basket away from
//! those. There are no lives, so it suits young players.

use arcade_sdk::fruit::{self as art, Kind};
use arcade_sdk::{Shapes, rgb};
use arcade_sdk::{Game, Input, Level, Out, Pointer, Rng, Sfx, Wave, note};
use arcade_sdk::ui::{self, AMBER, Front, MUTED, PAPER, Phase, Popups, Shell};

// Distances are in screen heights, times in seconds.
const ROUND_SECONDS: f32 = 60.0;
/// Half the width of the basket's mouth.
const BASKET_HALF: f32 = 0.1;
const FRUIT_POINTS: u32 = 10;
const COIN_POINTS: u32 = 50;
const SPIKE_COST: u32 = 20;
/// Each catch in a row without a miss is worth one more point, up to this many.
const MOST_STREAK_BONUS: u32 = 10;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What {
    Fruit(Kind),
    /// Catching one costs points and ends the streak.
    Spike,
    /// Rare, fast, and worth five fruit.
    Coin,
}

struct Item {
    what: What,
    x: f32,
    y: f32,
    vy: f32,
    turn: f32,
    spin: f32,
    /// Whose half it falls in: 0, or 1 for player 2 in a two-player round.
    side: usize,
}

/// The numbers that differ between the difficulty levels. Pairs are the
/// value as a round starts and how much it changes by the round's end.
struct Tuning {
    /// Half the basket's width, as a share of the screen's height.
    basket: f32,
    /// How fast things fall, in screen heights a second.
    fall: (f32, f32),
    /// Seconds between one thing and the next.
    gap: (f32, f32),
    /// Spikes: the share of the round before the first, then the chance
    /// that a falling thing is one.
    spikes_from: f32,
    spike_chance: (f32, f32),
}

fn tuning(level: Level) -> Tuning {
    level.pick(
        Tuning { basket: 0.135, fall: (0.19, 0.09), gap: (1.3, -0.35), spikes_from: 0.3, spike_chance: (0.05, 0.05) },
        Tuning { basket: BASKET_HALF, fall: (0.26, 0.22), gap: (0.95, -0.5), spikes_from: 0.08, spike_chance: (0.1, 0.16) },
        Tuning { basket: 0.085, fall: (0.33, 0.3), gap: (0.72, -0.42), spikes_from: 0.04, spike_chance: (0.16, 0.2) },
    )
}

pub struct Catch {
    level: Level,
    shell: Shell,
    rng: Rng,
    items: Vec<Item>,
    popups: Popups,
    /// How brightly each hand's basket rim is lit after a catch, by hand id.
    glows: Vec<(u32, f32)>,
    time_left: f32,
    spawn_in: f32,
    last_x: f32,
    w: f32,
    /// In a two-player round the same things fall on both halves of the
    /// screen and each player catches on their own. Everything below is kept
    /// per player; one player uses the first of each pair.
    two: bool,
    score: [u32; 2],
    caught: [u32; 2],
    missed: [u32; 2],
    spikes: [u32; 2],
    streak: [u32; 2],
    best_streak: [u32; 2],
    flash: f32,
}

impl Catch {
    /// With `saved` false, scores are not read from or written to disk.
    pub fn new(saved: bool, seed: u64) -> Self {
        Self {
            level: Level::Normal,
            shell: Shell::new("catch", saved).for_one_or_two(),
            rng: Rng::new(seed),
            items: Vec::new(),
            popups: Popups::default(),
            glows: Vec::new(),
            time_left: ROUND_SECONDS,
            spawn_in: 0.6,
            last_x: 0.5,
            w: 1440.0,
            two: false,
            score: [0; 2],
            caught: [0; 2],
            missed: [0; 2],
            spikes: [0; 2],
            streak: [0; 2],
            best_streak: [0; 2],
            flash: 0.0,
        }
    }

    fn begin(&mut self, players: u8) {
        self.items.clear();
        self.popups.clear();
        self.two = players == 2;
        (self.time_left, self.spawn_in, self.flash) = (ROUND_SECONDS, 0.6, 0.0);
        (self.score, self.caught, self.missed) = ([0; 2], [0; 2], [0; 2]);
        (self.spikes, self.streak, self.best_streak) = ([0; 2], [0; 2], [0; 2]);
    }

    /// For the test bot: each falling thing as (x, y, what it is).
    pub fn targets(&self) -> Vec<(f32, f32, What)> {
        self.items.iter().map(|i| (i.x, i.y, i.what)).collect()
    }

    /// Both players' scores in a two-player round.
    pub fn versus(&self) -> [u32; 2] {
        self.score
    }

    /// For the test bot: the centre of the button that starts a round, if one is showing.
    pub fn button(&self) -> Option<(f32, f32)> {
        self.shell.button()
    }

    /// For the test bot: the middle of the start screen's button for `players` players.
    pub fn players_button(&self, players: u8) -> Option<(f32, f32)> {
        self.shell.players_button(players)
    }

    /// For the test bot: (fruit and coins caught, fruit missed, spikes caught, best streak, score).
    pub fn progress(&self) -> (u32, u32, u32, u32, u32) {
        (self.caught[0], self.missed[0], self.spikes[0], self.best_streak[0], self.score[0])
    }

    fn drop_one(&mut self, what: What, x: f32, speed: f32, h: f32) {
        let fast = if what == What::Coin { 1.35 } else { 1.0 };
        let item = Item {
            what,
            x,
            y: -0.08 * h,
            vy: speed * fast * self.rng.range(0.9, 1.15) * h,
            turn: self.rng.range(0.0, 6.0),
            spin: self.rng.range(-2.5, 2.5),
            side: 0,
        };
        if self.two {
            // The same thing, mirrored, on player 2's half.
            self.items.push(Item { x: self.w - item.x, spin: -item.spin, side: 1, ..item });
        }
        self.items.push(item);
    }

    fn spawn(&mut self, progress: f32, w: f32, h: f32) {
        // Not directly above the last one, and never more than half a screen
        // from it, so a hand can get there.
        let mut x = self.rng.range(0.08, 0.92);
        if (x - self.last_x).abs() < 0.1 {
            x = if self.last_x < 0.5 { self.last_x + 0.2 } else { self.last_x - 0.2 };
        }
        x = x.clamp(self.last_x - 0.45, self.last_x + 0.45);
        self.last_x = x;

        let roll = self.rng.unit();
        // No spikes in the first few seconds; then more as the round goes on.
        let t = tuning(self.level);
        let spike_chance = if progress < t.spikes_from { 0.0 } else { t.spike_chance.0 + t.spike_chance.1 * progress };
        let what = if roll < spike_chance {
            What::Spike
        } else if roll < spike_chance + 0.06 {
            What::Coin
        } else {
            What::Fruit(Kind::FRUIT[self.rng.below(Kind::FRUIT.len())])
        };
        // With two players it falls in the left half; `drop_one` mirrors it.
        let span = if self.two { w / 2.0 } else { w };
        self.drop_one(what, x * span, t.fall.0 + t.fall.1 * progress, h);
    }

    fn glow(&self, id: u32) -> f32 {
        self.glows.iter().find(|g| g.0 == id).map_or(0.0, |g| g.1)
    }
}

impl Game for Catch {
    fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        self.w = w;
        self.level = input.level;
        if self.shell.menus(input, w, h, out) {
            self.begin(input.players);
        }
        self.popups.update(input.dt, h);
        self.flash = (self.flash - input.dt * 2.5).max(0.0);
        self.glows.iter_mut().for_each(|g| g.1 -= input.dt * 4.0);
        self.glows.retain(|g| g.1 > 0.0);
        if !self.shell.playing() {
            return;
        }
        let dt = input.dt.min(0.05);
        let u = h / 900.0;

        let seconds_before = self.time_left.ceil();
        self.time_left -= dt;
        if self.time_left <= 0.0 {
            self.items.clear();
            if self.two {
                self.shell.finish_versus(out);
            } else {
                self.shell.finish(self.score[0], out);
            }
            return;
        }
        if self.time_left.ceil() < seconds_before && self.time_left < 5.0 {
            out.play(ui::sfx_tick());
        }
        let progress = 1.0 - self.time_left / ROUND_SECONDS;

        self.spawn_in -= dt;
        if self.spawn_in <= 0.0 {
            self.spawn(progress, w, h);
            let gap = tuning(self.level).gap;
            self.spawn_in = gap.0 + gap.1 * progress + self.rng.range(0.0, 0.2);
        }

        let mut items = std::mem::take(&mut self.items);
        let two = self.two;
        let basket_half = tuning(self.level).basket;
        items.retain_mut(|item| {
            let side = item.side;
            item.y += item.vy * dt;
            item.turn += item.spin * dt;
            // In the basket: over its mouth and just below its rim. The rim
            // is at the palm.
            // With two players, only a basket of the player whose half it is in.
            let basket = input.cursors.iter().filter(|c| !two || c.player as usize == side).find(|c| {
                (item.x - c.x).abs() < basket_half * h && item.y > c.y - 0.03 * h && item.y < c.y + 0.07 * h
            });
            if let Some(basket) = basket {
                let (x, y) = (basket.x, basket.y - 70.0 * u);
                match item.what {
                    What::Spike => {
                        self.score[side] = self.score[side].saturating_sub(SPIKE_COST);
                        self.spikes[side] += 1;
                        self.streak[side] = 0;
                        self.flash = 1.0;
                        self.popups.add(x, y, format!("-{SPIKE_COST}"), 0xFF6B81);
                        out.play_at(Sfx::new(Wave::Square, 150.0, 70.0, 0.3, 0.2), item.x, w);
                        out.play_at(Sfx::new(Wave::Noise, 400.0, 150.0, 0.25, 0.3), item.x, w);
                    }
                    What::Fruit(_) | What::Coin => {
                        let bonus = self.streak[side].min(MOST_STREAK_BONUS);
                        let points = bonus + if item.what == What::Coin { COIN_POINTS } else { FRUIT_POINTS };
                        self.score[side] += points;
                        self.caught[side] += 1;
                        self.streak[side] += 1;
                        self.best_streak[side] = self.best_streak[side].max(self.streak[side]);
                        self.popups.add(x, y, format!("+{points}"), if item.what == What::Coin { AMBER } else { PAPER });
                        self.glows.retain(|g| g.0 != basket.id);
                        self.glows.push((basket.id, 1.0));
                        if let What::Fruit(kind) = item.what {
                            // A soft drop into the basket, pitched by the fruit.
                            let pitch = kind.pitch() - 12.0;
                            out.play_at(Sfx::new(Wave::Sine, note(pitch + 7.0), note(pitch), 0.12, 0.34), item.x, w);
                            out.play_at(Sfx::new(Wave::Noise, 500.0, 250.0, 0.05, 0.16), item.x, w);
                        } else {
                            for (i, step) in [12.0, 16.0, 19.0, 24.0].into_iter().enumerate() {
                                let ring = Sfx::new(Wave::Triangle, note(step), note(step), 0.14, 0.2).after(0.06 * i as f32);
                                out.play_at(ring, item.x, w);
                            }
                        }
                    }
                }
                return false;
            }
            if item.y > h + 0.1 * h {
                if matches!(item.what, What::Fruit(_)) {
                    self.missed[side] += 1;
                    self.streak[side] = 0;
                }
                return false;
            }
            true
        });
        self.items = items;
    }

    fn render(&self, g: &mut Shapes, input: &Input) {
        let (w, h, u) = (g.w, g.h, g.unit());
        match self.shell.phase {
            Phase::Ready => {
                let front = Front {
                    title: "CATCH",
                    tagline: "CATCH THE FRUIT IN YOUR BASKET. LEAVE THE SPIKES.",
                    rules: "60 SECONDS   NO LIVES   A GOLD COIN IS WORTH FIVE FRUIT",
                };
                self.shell.draw_ready(g, input, &front);
                for (kind, dx, dy, tilt) in [(Kind::Apple, -250.0, 110.0, 0.3), (Kind::Lemon, -120.0, 170.0, -0.2), (Kind::Pear, 250.0, 120.0, 0.2)] {
                    art::draw(g, kind, w / 2.0 + dx * u, dy * u, kind.radius() * h * 0.8, tilt, false);
                }
                draw_coin(g, w / 2.0 + 130.0 * u, 100.0 * u, 30.0 * u, 0.4);
                art::draw(g, Kind::Orange, w / 2.0, 96.0 * u, Kind::Orange.radius() * h * 0.8, 0.0, false);
                draw_basket(g, w / 2.0, 150.0 * u, 78.0 * u, 0.0);
            }
            Phase::Playing => {
                for item in &self.items {
                    match item.what {
                        What::Fruit(kind) => art::draw(g, kind, item.x, item.y, kind.radius() * h * 0.85, item.turn, false),
                        What::Spike => art::draw(g, Kind::Hazard, item.x, item.y, Kind::Hazard.radius() * h * 0.85, item.turn, false),
                        What::Coin => draw_coin(g, item.x, item.y, 0.042 * h, item.turn),
                    }
                }
                // Baskets go on top, so fruit drops in behind the rim.
                for c in &input.cursors {
                    draw_basket(g, c.x, c.y, tuning(self.level).basket * h, self.glow(c.id));
                }
                ui::hurt_flash(g, self.flash);
                self.popups.draw(g);
                if self.two {
                    ui::divider(g);
                    ui::versus_scores(g, self.score, None);
                } else {
                    self.shell.draw_score(g, self.score[0]);
                }
                ui::timer_bar(g, self.time_left, ROUND_SECONDS);
                if self.streak[0] >= 3 && !self.two {
                    g.text_centered(w / 2.0, 126.0 * u, 4.0 * u, &format!("STREAK {}", self.streak[0]), rgb(AMBER, 1.0));
                } else if input.cursors.is_empty() {
                    g.text_centered(w / 2.0, 130.0 * u, 3.0 * u, "RAISE A HAND", rgb(AMBER, 1.0));
                } else if self.caught == [0; 2] {
                    g.text_centered(w / 2.0, 130.0 * u, 3.0 * u, "THE BASKET FOLLOWS YOUR PALM", rgb(MUTED, 1.0));
                }
                ui::tracking_chip(g, input);
                ui::chip(g, true, "ESC = PAUSE", None);
            }
            Phase::Over { .. } => {
                if self.two {
                    let rows = [
                        ("CAUGHT", self.caught.map(|n| n.to_string())),
                        ("BEST STREAK", self.best_streak.map(|n| n.to_string())),
                        ("SPIKES", self.spikes.map(|n| n.to_string())),
                    ];
                    self.shell.draw_versus(g, input, "CATCH   TWO PLAYERS   ROUND OVER", self.score, &rows);
                    return;
                }
                let (caught, spikes) = (self.caught[0], self.spikes[0]);
                let dropped = caught + self.missed[0];
                let share = if dropped > 0 { caught * 100 / dropped } else { 0 };
                let stats = [
                    ("CAUGHT", format!("{caught} ({share}%)"), PAPER),
                    ("BEST STREAK", self.best_streak[0].to_string(), AMBER),
                    ("SPIKES CAUGHT", spikes.to_string(), if spikes > 0 { 0xFF6B81 } else { PAPER }),
                ];
                self.shell.draw_over(g, input, "CATCH   ROUND OVER", self.score[0], stats);
            }
        }
    }

    fn camera_brightness(&self) -> f32 {
        if self.shell.playing() { 0.6 } else { 0.2 }
    }

    fn pointer(&self) -> Pointer {
        Pointer::Palm
    }

    fn in_play(&self) -> bool {
        self.shell.playing()
    }

    fn open_palm_pauses(&self) -> bool {
        // This game is played with open palms, so they cannot also mean "pause".
        false
    }
}

/// A woven basket whose rim is centred on (`x`, `y`). `half` is half the
/// width of its mouth; `glow` lights the rim after a catch.
pub fn draw_basket(g: &mut Shapes, x: f32, y: f32, half: f32, glow: f32) {
    let depth = half * 1.05;
    let (straw, dark) = (rgb(0xB5732E, 1.0), rgb(0x8A5320, 1.0));
    // Narrower towards the bottom.
    g.rrect(x - half * 0.92, y, half * 1.84, depth * 0.6, half * 0.1, straw);
    g.rrect(x - half * 0.78, y + depth * 0.3, half * 1.56, depth * 0.7, half * 0.32, straw);
    for row in 1..4 {
        let inset = half * (0.8 - 0.03 * row as f32);
        g.rect(x - inset, y + depth * (0.06 + 0.23 * row as f32), inset * 2.0, depth * 0.05, dark);
    }
    for column in -2..=2 {
        g.rect(x + half * 0.3 * column as f32 - half * 0.025, y + depth * 0.1, half * 0.05, depth * 0.8, dark);
    }
    let rim = half * 0.22;
    g.rrect(x - half, y - rim / 2.0, half * 2.0, rim, rim / 2.0, rgb(0xE0A458, 1.0));
    if glow > 0.0 {
        g.rrect(x - half, y - rim / 2.0, half * 2.0, rim, rim / 2.0, rgb(0xFFFFFF, 0.7 * glow));
    }
}

/// A gold coin, spinning about its upright axis as `turn` grows.
fn draw_coin(g: &mut Shapes, x: f32, y: f32, r: f32, turn: f32) {
    let squash = turn.cos().abs().max(0.22);
    g.ellipse(x, y, r * squash, r, 0.0, rgb(0xD99A00, 1.0));
    g.ellipse(x, y, r * 0.8 * squash, r * 0.8, 0.0, rgb(0xFFD23F, 1.0));
    g.ellipse(x - r * 0.25 * squash, y - r * 0.2, r * 0.12 * squash, r * 0.34, 0.0, rgb(0xFFF6D6, 0.9));
}

arcade_sdk::export_game!(catch, Catch, cover);

/// The picture on this game's library card.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    let size = |kind: Kind| kind.radius() * 900.0 * u * 0.6;
    art::draw(g, Kind::Lemon, cx - 96.0 * u, cy - 14.0 * u, size(Kind::Lemon), -0.2, false);
    art::draw(g, Kind::Apple, cx, cy - 34.0 * u, size(Kind::Apple), 0.2, false);
    art::draw(g, Kind::Pear, cx + 100.0 * u, cy - 4.0 * u, size(Kind::Pear), 0.2, false);
    draw_basket(g, cx, cy, 56.0 * u, 0.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcade_sdk::Cursor;

    const W: f32 = 1440.0;
    const H: f32 = 900.0;
    const DT: f32 = 1.0 / 120.0;

    fn frame(cursors: Vec<Cursor>, confirm: bool) -> Input {
        Input { now: 0.0, dt: DT, cursors, hands: Vec::new(), confirm, typed: None, fps: 120.0, latency_ms: 85.0, ..Default::default() }
    }

    /// A round that has started and has nothing falling yet.
    fn started() -> Catch {
        let mut game = Catch::new(false, 11);
        game.update(&frame(Vec::new(), true), W, H, &mut Out::default());
        game.items.clear();
        game.spawn_in = 1000.0;
        game
    }

    fn run(game: &mut Catch, seconds: f32, basket: Option<(f32, f32)>) {
        for _ in 0..(seconds / DT) as usize {
            let cursors = basket.map(|(x, y)| Cursor { player: 0, id: 1, x, y }).into_iter().collect();
            game.update(&frame(cursors, false), W, H, &mut Out::default());
        }
    }

    #[test]
    fn fruit_that_falls_into_the_basket_scores_and_builds_a_streak() {
        let mut game = started();
        for _ in 0..3 {
            game.drop_one(What::Fruit(Kind::Apple), 600.0, 0.5, H);
            run(&mut game, 2.5, Some((600.0, 650.0)));
        }
        let (caught, missed, spikes, best_streak, score) = game.progress();
        assert_eq!((caught, missed, spikes, best_streak), (3, 0, 0, 3));
        // 10, then 11, then 12.
        assert_eq!(score, 33);
    }

    #[test]
    fn fruit_beside_the_basket_is_missed_and_ends_the_streak() {
        let mut game = started();
        game.drop_one(What::Fruit(Kind::Pear), 600.0, 0.5, H);
        run(&mut game, 2.5, Some((600.0, 650.0)));
        game.drop_one(What::Fruit(Kind::Pear), 900.0, 0.5, H);
        run(&mut game, 3.0, Some((600.0, 650.0)));
        let (caught, missed, ..) = game.progress();
        assert_eq!((caught, missed, game.streak[0]), (1, 1, 0));
    }

    #[test]
    fn a_spike_costs_points_but_never_takes_the_score_below_zero() {
        let mut game = started();
        game.drop_one(What::Spike, 600.0, 0.5, H);
        run(&mut game, 2.5, Some((600.0, 650.0)));
        assert_eq!(game.progress(), (0, 0, 1, 0, 0));
        game.drop_one(What::Coin, 600.0, 0.5, H);
        game.drop_one(What::Spike, 600.0, 0.3, H);
        run(&mut game, 4.5, Some((600.0, 650.0)));
        let (caught, _, spikes, _, score) = game.progress();
        assert_eq!((caught, spikes, score), (1, 2, COIN_POINTS - SPIKE_COST));
    }

    #[test]
    fn the_round_ends_after_sixty_seconds() {
        let mut game = started();
        run(&mut game, 59.0, None);
        assert!(game.shell.playing());
        run(&mut game, 1.5, None);
        assert!(matches!(game.shell.phase, Phase::Over { .. }));
    }

    #[test]
    fn with_two_players_each_catches_only_on_their_own_half_and_scores_apart() {
        let mut game = Catch::new(false, 3);
        let mut start = frame(Vec::new(), true);
        start.players = 2;
        game.update(&start, W, H, &mut Out::default());
        game.spawn_in = 100.0;
        game.drop_one(What::Fruit(Kind::Apple), 300.0, 0.3, H);
        // The same apple falls on both halves.
        assert_eq!(game.items.len(), 2);
        assert!((game.items[0].x + game.items[1].x - W).abs() < 0.01);
        // Player 1 has a basket under each apple; only their own counts.
        for _ in 0..(5.0 / DT) as usize {
            let cursors = vec![Cursor { player: 0, id: 1, x: 300.0, y: H * 0.6 }, Cursor { player: 0, id: 2, x: W - 300.0, y: H * 0.6 }];
            let mut input = frame(cursors, false);
            input.players = 2;
            game.update(&input, W, H, &mut Out::default());
        }
        assert_eq!((game.caught, game.missed), ([1, 0], [0, 1]));
        assert!(game.score[0] > 0 && game.score[1] == 0);
    }


    /// The fruit that fall in a whole round with no hand in view, at a level.
    fn fell(level: Level) -> u32 {
        let mut game = Catch::new(false, 5);
        let at = |confirm| Input { level, confirm, dt: DT, ..Default::default() };
        game.update(&at(true), W, H, &mut Out::default());
        for _ in 0..(61.0 / DT) as usize {
            game.update(&at(false), W, H, &mut Out::default());
        }
        assert!(!game.shell.playing());
        game.progress().1
    }

    #[test]
    fn kids_has_less_falling_into_a_wider_basket_and_advanced_the_opposite() {
        let (kids, normal, advanced) = (fell(Level::Kids), fell(Level::Normal), fell(Level::Advanced));
        assert!(kids < normal && normal < advanced, "{kids} {normal} {advanced}");
        assert!(kids > 30, "a Kids round still has plenty to catch: {kids}");

        // A fruit this far to the side of the palm is caught on Kids only.
        let beside = (BASKET_HALF + 0.02) * H;
        for (level, caught) in [(Level::Kids, 1), (Level::Normal, 0), (Level::Advanced, 0)] {
            let mut game = Catch::new(false, 5);
            game.update(&Input { level, confirm: true, dt: DT, ..Default::default() }, W, H, &mut Out::default());
            game.spawn_in = 1000.0;
            game.drop_one(What::Fruit(Kind::Apple), 600.0 + beside, 0.5, H);
            let palm = Cursor { player: 0, id: 1, x: 600.0, y: 650.0 };
            for _ in 0..(2.5 / DT) as usize {
                game.update(&Input { level, dt: DT, cursors: vec![palm], ..Default::default() }, W, H, &mut Out::default());
            }
            assert_eq!(game.progress().0, caught, "{level:?}");
        }
    }
}
