# Notes for Claude agents

This repository is **Motion Arcade**: a Mac app, written in Rust, that runs
games you play by moving your hands in front of the built-in camera. All of the
working code is in [`motion-arcade/`](motion-arcade).

It is a desktop app, not a server. It opens no ports, reads no environment
variables, and needs no accounts, keys, database or config files.

## Set up

```bash
cd motion-arcade && ./setup.sh
```

The script installs nothing. It checks the machine, and when something is
missing it prints what and the command that gets it. Then it builds everything,
runs the unit tests, and plays scripted rounds of every game with stand-in
hands. It exits 0 only if all of that passed. `./setup.sh --check` only checks
the machine.

A first build downloads the Rust libraries from crates.io. Once they are
downloaded, a build from nothing takes under a minute on an Apple Silicon Mac,
and the build folder (`motion-arcade/target`) grows to about 600 MB.

### What the machine needs

| Need | Check it with | Get it with |
| --- | --- | --- |
| A Mac running macOS 14 or newer. It has only been run on macOS 26 | `sw_vers -productVersion` | Software Update |
| Apple Silicon (the only kind it has been run on) | `uname -m` prints `arm64` | |
| Apple's command line tools, for the linker, the macOS SDK and `codesign`. Full Xcode is not needed | `xcrun --show-sdk-path` | `xcode-select --install`, which opens a dialog a person must confirm |
| Rust 1.87 or newer, with `cargo` on the PATH. It is built and tested with 1.87.0 | `cargo --version` | rustup, from https://rustup.rs |
| Network access to crates.io, for the first build only | | |
| A built-in camera and a display, only to run the app itself | | |

Nothing else: no Homebrew packages, no Node or Python, no audio, image or font files.
The exact library versions are fixed by `motion-arcade/Cargo.lock`, so build
with `--locked`.

If a Rust newer than 1.87 fails to build it, install the tested one beside it
and use it for this project only:

```bash
rustup toolchain install 1.87.0
```

```bash
RUSTUP_TOOLCHAIN=1.87.0 ./setup.sh
```

## Commands

Run these from `motion-arcade/`.

| To do this | Run |
| --- | --- |
| Build everything | `cargo build --release --workspace --locked` |
| Run the unit tests | `cargo test --release --workspace --locked` |
| Play scripted rounds with no camera | `target/release/arcade-check runs/check --packages target/games` |
| Pack one game for the line above | `target/release/arcade pack games/blade-rush` |
| Film a game's clip for the README again (needs ffmpeg and img2webp) | `./film.sh whack-a-mole` |
| Play scripted rounds on an iPhone's or iPad's screen | `target/release/arcade-check runs/iphone --only blade-rush,pause --screen iphone` (or `ipad`, `ipad-large`) |
| Build the iPhone and iPad app for the simulator (needs Xcode) | `xcodebuild -project ios/MotionArcade.xcodeproj -scheme MotionArcade -destination 'generic/platform=iOS Simulator' -derivedDataPath target/xcode build` |
| Start the app in a window | `./run.sh --windowed` |
| Start one game and quit after 8 seconds | `./run.sh --windowed --game whack-a-mole --seconds 8` |
| The same on another difficulty, for this run only | `./run.sh --windowed --game whack-a-mole --level kids --seconds 8` |
| List the games the app finds, then quit | `./run.sh --list` |
| Every option and key | `./run.sh --help` |

`run.sh` builds the app, packs every game in `games/` into it, signs it so
macOS can ask for camera access, starts it, and prints its log when it quits.
Each log is also kept in `motion-arcade/runs/`.

## Checking a change without a camera

`arcade-check` is the main tool for this. It plays whole rounds of every game
with stand-in hands, with no window, camera or sound card, and exits non-zero
if anything is wrong: a stand-in hand scores nothing, a round never ends, a
sound is silent or clips, a package that should be refused is loaded.

It writes a picture of each screen (BMP) and a recording of each round (WAV)
into `runs/check/`. To look at a picture, convert it first:

```bash
sips -s format png runs/check/0-library.bmp --out /tmp/0-library.png
```

After changing how a game looks, look at its pictures, and film its clip for the
README at the top of the repository again with `./film.sh GAME`. After changing
a game's rules, update its unit tests (in the game's own `src/lib.rs`) and its
scripted round (in `check/src/hands.rs` for a game played with the hands, in
`check/src/main.rs` for one played with the whole body or the face).

## Running the real app

- It opens a window on the screen of whoever is at the Mac. Without
  `--windowed` it takes the whole screen. Use `--windowed --seconds N` so it
  closes by itself.
- A healthy run ends with a line such as `Camera frames: 181 tracked, 0
  dropped.` About 30 frames are tracked each second.
- Pose Match, Dodge, Jump Rope, Hurdles, Balloon Pump, Hippo Chomp and Red
  Light Green Light track whole bodies as well as hands. A run of any of them also prints a line such
  as `Bodies: seen in 2757 of 2759 camera frames, at most 2 at once.`
- Every run prints a line such as `Hands: read in 180 of 240 camera frames.
  One was placed from its arm in 35.` A hand the camera cannot read (a fist,
  a chop) is placed from its forearm, so games played with hands track
  bodies too. Both numbers are 0 with nobody in view.
- Menus are worked with the mouse and the keyboard only. No hand presses a
  button or pauses a round, so a run with `--game ID` sits on that game's
  start screen until Return is pressed or START is clicked.
- Open Wide tracks faces. A run of it also prints a line such as `Faces: seen
  in 240 of 241 camera frames, at most 1 at once. A mouth was open in 35 of
  them; the widest reading was 0.41.`
- The eight hand games count the faces in view on their start and results
  screens, to choose between one player and two. A run of one of them prints
  a `Faces:` line too.
- With nobody in front of the camera the games still start and run, which is
  enough to show that the app, the packages and the renderer work.
- It does not start on a machine without a built-in camera. It prints
  `Camera: No built-in camera found.` and exits. Use `arcade-check` there.

## What needs a person

- **Camera access.** The first run makes macOS ask whether Motion Arcade may
  use the camera. A person has to answer; do not click it for them. If it was
  refused, it is changed in System Settings > Privacy & Security > Camera.
- **Installing Apple's command line tools**, which also ends in a dialog.
- **Playing.** No scripted round can say whether a game feels right. Timings
  and distances that were set by reasoning and not by play are listed in
  `motion-arcade/README.md` under "Not tried with real hands".

## When something goes wrong

| What you see | What it means |
| --- | --- |
| `Camera frames: 0 tracked` | The camera delivered nothing. Usually camera access has not been allowed, or another app has the camera. It has also happened once or twice on the first run after a rebuild for no known reason: run it again |
| `Camera: Nobody answered the camera access prompt within 2 minutes.` | macOS asked whether the app may use the camera, which it can do again after a rebuild, and nobody answered. A person has to; then run it again |
| `Camera: Camera access is denied for this app.` | A person has to allow it in System Settings > Privacy & Security > Camera |
| A game's card says it needs rebuilding | Its package was built against a different version of `sdk/`. `./run.sh` repacks the built-in games; for another game run `target/release/arcade install GAME` |
| `The app did not shut down normally.` | It crashed. Look for `motion-arcade` in `~/Library/Logs/DiagnosticReports` |
| `cargo` stops with "the lock file needs to be updated" | A `Cargo.toml` changed. Run the same command once without `--locked`, and commit the new `Cargo.lock` |

## How it is put together

- `motion-arcade/src/` is the app (the host): camera, hand tracking, drawing,
  sound, the library screen and pausing. It has no games in
  it.
- `motion-arcade/sdk/` is `arcade-sdk`, the only thing a game is built against.
- `motion-arcade/games/<id>/` is one game each: a `manifest.toml` and a crate.
  The app loads them as packages (`.mgame` folders) when it starts.
- `motion-arcade/cli/` is the `arcade` tool: `new`, `pack`, `install`, `dev`.
- `motion-arcade/check/` is `arcade-check`.
- `motion-arcade/ios/` is the iPhone and iPad app: an Xcode project around the
  same host, with every game linked in. The README's "On an iPhone or iPad"
  says how to build, sign and try it.

`motion-arcade/README.md` explains each of these, every game's rules, and how
to make a new game.

Things that are easy to get wrong:

- **Any change under `sdk/src/` makes every package stale.** A package records
  a fingerprint of the SDK it was built against, and the app refuses one that
  does not match. Rebuild and repack all the games after touching the SDK;
  `./run.sh` and `./setup.sh` both do.
- **A new built-in game** is started with `target/release/arcade new NAME`.
  It also needs a line in `check/Cargo.toml`, an entry in `built_in_entries()`
  in `check/src/main.rs`, a scripted round that `run()` and `levels()` there
  call, and a section in the README. For iPhone and iPad it needs a line in
  `ios/Cargo.toml` and one in `ios/src/lib.rs`; a unit test there fails
  until it has them.
- **Screens are not all the Mac's shape.** An iPad's is narrower and an
  iPhone's is wider, with its ends covered. Keep things off the edges with
  `ui::edge`, and look at a changed screen with `--screen` too.
- **Signing details for iOS go in `ios/Local.xcconfig`**, which git ignores.
  Never put a team or a bundle id of somebody's in the project file.
- **Hand tracking is in `src/tracker.rs`.** It has no camera in its tests:
  they feed it made-up camera frames. Whether a real fist or chop is
  followed can only be seen by a person playing; the `Hands:` line in the
  log says how often a hand was read and how often it was placed.
- **Scores are files** in `~/Library/Application Support/MotionArcade/`. Tests
  and `arcade-check` never write there.
- **There are three difficulty levels** (Kids, Normal, Advanced), chosen in
  the library and handed to every game as `input.level`. The library opens
  on Kids unless another level was saved. A game keeps every
  number that differs between them in its `tuning` function, where Normal
  uses the game's constants. After changing one, update the table under
  "Difficulty" in the README. `arcade-check` plays Normal, then every
  one-player round again on the other two.

## House rules

- `Design Document` at the top of the repository is the specification. Read it,
  but do not change it. Where the app differs from it, the README says so.
- `motion-arcade/looks/` holds mockups of how each game could look, for the
  owner to choose from. It is a workspace of its own, which building the app
  does not build. `looks/make.sh` draws them again.
- `m0-latency-spike/` is a finished experiment and `mockups/` are the first
  screen designs. Neither is part of the app; leave them as they are.
- Keep everything inside this repository: code, pictures and notes.
- The repository is public. Put no names, email addresses, home folder paths,
  keys or tokens in it.
- Work on a branch and push it. Merge into `main` when the owner says to.
- Keep `motion-arcade/README.md` true: when a rule or a number in a game
  changes, change the sentence that states it.
