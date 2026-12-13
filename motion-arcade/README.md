# Motion Arcade

A Mac app that runs camera-controlled games. You play by moving your hands in
front of the built-in camera. It has five games:

- **Blade Rush:** sweep a hand through flying fruit to slice it.
- **Bubble Pop:** pop rising bubbles with any part of a hand.
- **Keep-up:** bounce balls off your palms and keep them in the air.
- **Catch:** catch falling fruit in a basket that follows your palm.
- **Goalie:** block shots at goal with both hands.

![The library screen](docs/0-library.png)

## Run it

You need a Mac with Apple Silicon and Rust 1.87 or newer.

```bash
./run.sh
```

The first run asks for camera access. The app runs fullscreen and opens on the
library. `./run.sh --windowed` runs it in a window, and `./run.sh --help` lists
every option.

Stand or sit so the camera can see your hands, about an arm's length or more
from the screen.

To choose anything on screen, hold a fingertip on it for 0.8 seconds. In every
game but Bubble Pop the pointer follows your palm, so there you hold your palm
on it. The keys
below do the same without a hand.

| Key | What it does |
| --- | --- |
| 1 to 5 | Pick a game in the library (1 and 2 pick a mode in Bubble Pop) |
| Return or Space | Presses the main button on screen (start, play again) |
| M | Sound on or off |
| P | Swaps what the pointer follows: palm or index fingertip |
| `-` and `=` | Less or more smoothing of hand movement |
| `[` and `]` | Less or more prediction of hand movement |
| `` ` `` | Shows tracking and sound numbers |
| C | Camera picture on or off |
| Esc | Back to the library; from the library, quit |

Scores are kept in `~/Library/Application Support/MotionArcade/`.

## Blade Rush

Fruit arcs up from the bottom of the screen. Sweep a hand through it to slice
it. Both hands work.

The blade follows the middle of your palm, not a fingertip. The camera holds on
to a palm better when a hand moves fast, at the cost of needing a bigger
movement: a flick of the wrist moves a fingertip a long way and the palm hardly
at all. Press `P` while playing to swap between palm and index fingertip and
compare. The design document describes a fingertip blade.

- A round lasts 60 seconds, and you have 3 lives.
- Each fruit is worth 10 points.
- Slice 3 or more fruit in one swipe for a combo: 10 bonus points per fruit.
- Slicing a spiky ball costs a life. Lose all 3 and the round ends early.
- A hand has to be moving to cut. Resting it on fruit does nothing.

![Blade Rush start screen](docs/1-start.png)
![A three-fruit combo](docs/4-combo.png)
![Round results](docs/6-results.png)

## Bubble Pop

Bubbles drift up the screen. Touch one with any fingertip or your palm to pop
it. The camera picture stays bright in this game, so you see yourself among the
bubbles.

- A round lasts 60 seconds. There are no lives; a bubble you miss floats away.
- Small bubbles are worth 15 points, medium 10 and large 5.
- Pops less than a second apart build a chain, and each pop in a chain is worth
  one point more than the last, up to 10 extra.
- **Zen:** any touch pops any bubble. It is the busy mode: about twice as many
  bubbles as Color match, rising half as fast again.
- **Color match:** a pinch (thumb and index fingertips together) pops blue
  bubbles, and an open palm pops pink ones. The wrong gesture makes a bubble
  shiver and stay. Each hand shows the gesture the game reads from it.

![Bubble Pop, Zen](docs/8-bubble-pop-zen.png)
![Bubble Pop, Color match](docs/9-bubble-pop-color-match.png)

The pictures on this page come from the scripted test rounds described below,
so they show a plain background where the camera picture would be.

## Keep-up

A ball drops in from the top. Get a palm under it and it bounces back up; keep
it off the floor. Both hands work.

- Each bounce is worth 10 points for every ball in the air.
- A second ball joins after 10 bounces and a third after 30.
- A ball that reaches the floor costs one of your 3 lives.
- Everything speeds up gradually, to 1.4 times the starting pace by 80 bounces.

A bounce is not true physics: any touch sends the ball up at a set speed, and
where it lands on your palm steers it left or right. That keeps the game
playable even though the camera sees your hand slightly late.

![Keep-up](docs/12-keep-up.png)

## Catch

Fruit falls from the top and a basket follows your palm. With two hands in
view you get two baskets.

- A round lasts 60 seconds. There are no lives, which suits young players.
- Each fruit is worth 10 points, plus one more for every catch in a row without
  a miss, up to 10 extra.
- A gold coin is rare, falls faster and is worth 50.
- A spike ball in the basket costs 20 points and ends the streak.

![Catch](docs/15-catch.png)

## Goalie

You stand in goal. Balls are kicked from far away, and an amber ring shows where
each one will arrive, closing in as the ball gets nearer. Have a palm on the
ring when the ball gets there.

- A save is worth 10 points, plus one more for every save in a row, up to 10
  extra.
- Shots start slow (1.7 seconds in the air) and get quicker, down to 0.75
  seconds.
- From the 8th shot on, two can come at once, one on each side of the goal.
- Three goals let in ends the round.

A hand that arrives up to a tenth of a second after the ball still saves it.

![Goalie](docs/18-goalie.png)

## Sound

Every sound is synthesised by the app from a short recipe; there are no audio
files. Sounds play on the frame the hit lands and sit left or right according to
where on screen it happened. In Blade Rush each fruit has its own pitch and a
combo plays a rising run of notes. In Bubble Pop each pop in a chain steps up a
five-note scale, so a quick run of pops plays a tune, and a rally in Keep-up
does the same. In Goalie a save's note climbs with your run of saves.

The design document names the `kira` crate for audio. This uses `cpal`, a
smaller library that only opens the sound output, because nothing needs loading
or decoding.

## How it deals with camera delay

The [M0 spike](../m0-latency-spike) measured the built-in camera at 30 frames a
second, and roughly 110 ms between a hand moving and the screen showing it.
That figure is the software's own estimate; it was never confirmed with a
high-speed phone video. The game is built around it rather than waiting for a
better number:

- Each fingertip is smoothed, and its speed is used to draw it where it should
  be by the time the frame reaches the display. This also gives smooth motion at
  120 frames a second from a 30 frames a second camera. `[` and `]` change how
  far ahead it predicts (50% of the delay to start with).
- A fingertip reading that jumps too far in one camera frame is held back until
  the next frame agrees with it. When the index fingertip drops out of a fast
  swipe, a neighbouring fingertip stands in for it, shifted to where the index
  fingertip usually sits.
- The cursor glides to each new position instead of snapping to it. `-` and `=`
  change how long the glide takes (45 ms to start with). More is smoother and
  later; less is quicker and jumpier.
- Fruit flies slowly: over two seconds in the air.
- A swipe cuts everything between two tracked positions, so a fast swipe that the
  camera only catches at both ends still counts.
- The speed needed to cut is lower than the design document's starting figure.

These are first guesses. Press `` ` `` while playing to see the current
settings. `cargo test --release -- --nocapture` runs a simulated noisy hand
through the tracker and prints how jumpy and how late the cursor is. The numbers
to tune are at the top of
[src/blade_rush/mod.rs](src/blade_rush/mod.rs) and
[src/tracker.rs](src/tracker.rs).

## Checking it without a camera

```bash
cargo run --release -- --snapshots /tmp/arcade-shots
```

This plays scripted rounds of every game with stand-in hands, with no window,
camera or sound card. It saves pictures (BMP files) of each screen and a sound
recording (WAV file) of each round, which you can listen to. It fails if a
stand-in hand scores nothing, a round never ends, or a round's sound is silent
or clips.

```bash
cargo test --release
```

This runs the rules and tracking tests: the rules of Bubble Pop, Keep-up, Catch
and Goalie, gestures read from hand shapes, the sound synthesiser, and the
simulated noisy hand.

## What is here

| File | What it does |
| --- | --- |
| `src/main.rs` | The host: window, frame loop, keys, switching between screens |
| `src/capture.rs` | Camera and Apple Vision hand tracking (from the M0 spike) |
| `src/tracker.rs` | Smooths and predicts a fingertip or palm into a cursor; reads gestures |
| `src/render.rs` | Draws the camera picture, flat shapes and text on the GPU |
| `src/audio.rs` | Synthesises and plays sound |
| `src/sdk.rs` | What a game sees: cursors, hands and keys in; shapes and sounds out |
| `src/ui.rs` | Pieces the games share: start and results screens, saved scores, score and timer displays |
| `src/library.rs` | The screen where you pick a game |
| `src/blade_rush/` | Blade Rush's rules and fruit drawings |
| `src/bubble_pop.rs` | Bubble Pop |
| `src/keep_up.rs` | Keep-up |
| `src/catch.rs` | Catch |
| `src/goalie.rs` | Goalie |
| `src/snapshots.rs` | The scripted test rounds |

## Not in this version

- Two-player mode, in any game. Two people can share Keep-up, Catch or Goalie
  with a hand each, but there is one score.
- Popping bubbles with body movement rather than hands (the design document's
  motion grid). Bubbles react to fingertips and palms only.
- Pausing when you step away, and an open palm as "back".
- The framing check before a round.
- Loading games as separate packages. All five games are built into the app, behind
  the same kind of interface the design document describes.
