# Motion Arcade

A Mac app that runs camera-controlled games. You play by moving your hands in
front of the built-in camera. This first version has one game, **Blade Rush**.

![Start screen](docs/1-start.png)

## Run it

You need a Mac with Apple Silicon and Rust 1.87 or newer.

```bash
./run.sh
```

The first run asks for camera access. The game runs fullscreen; press **Esc** to
quit. `./run.sh --windowed` runs it in a window, and `./run.sh --help` lists
every option.

Stand or sit so the camera can see your hands, about an arm's length or more
from the screen.

## Blade Rush

Fruit arcs up from the bottom of the screen. Swipe through it with an index
finger to slice it. Both hands work.

- A round lasts 60 seconds, and you have 3 lives.
- Each fruit is worth 10 points.
- Slice 3 or more fruit in one swipe for a combo: 10 bonus points per fruit.
- Slicing a spiky ball costs a life. Lose all 3 and the round ends early.
- A fingertip has to be moving to cut. Resting a finger on fruit does nothing.

To start a round, hold a fingertip on the START button for 0.8 seconds, or press
Return.

![A three-fruit combo](docs/4-combo.png)
![Round results](docs/6-results.png)

These pictures come from the scripted test round described below, so they show a
plain background where the dimmed camera picture would be.

### Keys

| Key | What it does |
| --- | --- |
| Return or Space | Presses the button on screen (start, play again) |
| `-` and `=` | Less or more smoothing of hand movement |
| `[` and `]` | Less or more prediction of hand movement |
| `` ` `` | Shows tracking numbers |
| C | Camera picture on or off |
| Esc | Quit |

Scores are kept in
`~/Library/Application Support/MotionArcade/blade-rush-scores.txt`.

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
cargo run --release -- --snapshots /tmp/blade-rush-shots
```

This plays a whole round with a scripted hand, with no window and no camera, and
saves pictures (BMP files) of the start screen, play, a combo and the results.
It fails if the scripted hand never slices anything or the round never ends.

## What is here

| File | What it does |
| --- | --- |
| `src/main.rs` | The host: window, frame loop, keys |
| `src/capture.rs` | Camera and Apple Vision hand tracking (from the M0 spike) |
| `src/tracker.rs` | Smooths and predicts fingertips into cursors |
| `src/render.rs` | Draws the camera picture, flat shapes and text on the GPU |
| `src/sdk.rs` | What a game sees: cursors in, shapes out |
| `src/blade_rush/` | The game's rules and fruit drawings |
| `src/snapshots.rs` | The scripted test round |

## Not in this version

- Sound.
- The launcher and the second game, Bubble Pop.
- Two-player mode, and pausing when you step away.
- Loading games as separate packages. Blade Rush is built into the app, behind
  the same kind of interface the design document describes.
