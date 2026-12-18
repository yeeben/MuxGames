# Motion Arcade

A Mac app that runs camera-controlled games. You play by moving your hands in
front of the built-in camera, alone or two at a time, or with your whole
body in Pose Match and Dodge, up to four at a time. It comes with eight games:

- **Blade Rush:** sweep a hand through flying fruit to slice it, with or
  without spike balls to dodge.
- **Bubble Pop:** pop rising bubbles with any part of a hand.
- **Volleyball:** keep balls in the air with your palms, against the clock.
- **Catch:** catch falling fruit in a basket that follows your palm.
- **Goalie:** block shots at goal with both hands.
- **Whack-a-Mole:** hit moles with a mallet, again and again, as they pop up
  from the bottom of the screen.
- **Pose Match:** copy the pose on screen with your arms before anyone else
  does.
- **Dodge:** step aside from falling rocks and duck under flying bars.

![The library screen](docs/0-library.png)

The library shows six games to a page. With more than six, PREVIOUS and NEXT
buttons under the cards turn the pages: hold a fingertip on one, click it, or
press the left and right arrow keys.

![The library's second page](docs/54-library-page-2.png)

## Difficulty

Above the cards are three buttons: KIDS, NORMAL and ADVANCED. Hold a fingertip
on one for 1.5 seconds, click it, or press D to go to the next. The choice
applies to every game, is shown on each game's start screen, and is kept for
the next time the app runs. `./run.sh --level kids` sets it for one run only.

![The library with KIDS chosen](docs/61-library-kids.png)

It is three buttons and not a slider on purpose. A hand in the air cannot hold
a slider's knob steady or let go of it at a chosen spot, and nothing in the
games needs more than a few steps. Resting on one of three big buttons is the
same move as choosing a game. The buttons sit above the cards, where a hand
reaching for a game does not pass.

Normal is each game as its section below describes it. Kids slows things
down, puts less on screen at once, makes what you hit or catch with bigger,
and gives more lives. Advanced does the opposite. Scoring is the same at
every level, so each level keeps its own best score and top five: a round on
Kids is never measured against one on Advanced.

| Game | Kids | Normal | Advanced |
| --- | --- | --- | --- |
| Blade Rush | 1 to 4 fruit a throw; a burst of 5 to 7 every 8th throw; fruit hangs in the air about a quarter longer; a slower hand still cuts; 5 lives, and few spike balls, none in the first 15 seconds | 3 to 10 a throw; a burst of 10 to 15 every 6th; 3 lives; spike balls from 6 seconds in | 4 to 12 a throw; a burst of 12 to 16 every 4th; fruit falls sooner; more spike balls, from 4 seconds in |
| Bubble Pop | Bigger, slower bubbles; at most 18 on screen (9 in Color match) | At most 30 (16 in Color match) | Smaller, faster bubbles; at most 40 (22 in Color match) |
| Volleyball | A bigger palm; everything about a fifth slower; a second ball only after 25 touches, never a third | A second ball after 10 touches, a third after 30 | A smaller palm; faster from the first serve; more balls after 5 and 15 touches |
| Catch | A basket a third wider; things fall slower and further apart; few spike balls, none in the first 18 seconds | Spike balls from 5 seconds in | A narrower basket; things fall faster and closer together; more spike balls |
| Goalie | 5 goals and you are out; a shot takes 2.3 seconds at first and never less than 1.4; never two at once; a palm reaches further | 3 goals; 1.7 seconds down to 0.75; two at once after 8 shots | 3 goals; 1.45 seconds down to 0.6; two at once after 4 shots; a palm reaches less far |
| Whack-a-Mole | A mole stays up 3.8 seconds at first and 2.8 at the end; one at a time for the first 21 seconds, then two; a palm reaches further | 2.8 seconds down to 1.7; up to three at once | 2.1 seconds down to 1.2; two at once from the start and three from 18 seconds in; a palm reaches less far |
| Pose Match | 20 seconds a pose; each limb within 35 degrees; held for 0.3 seconds; one leg pose a round | 15 seconds; 30 degrees; 0.4 seconds; three leg poses | 10 seconds; 22 degrees; 0.6 seconds; five leg poses |
| Dodge | 5 lives; a rock is warned of for 1.2 seconds and a bar for 1.5; a rock every 3.4 seconds at first; no bar in the first 20 seconds | 3 lives; warnings of 0.8 and 1.0 seconds; a rock every 2.4 seconds at first; bars from 8 seconds in | 3 lives; warnings of 0.6 and 0.8 seconds; a rock every 1.8 seconds at first; bars from 5 seconds in |

![Blade Rush on Kids, halfway through a round: five lives and little in the air](docs/64-blade-rush-kids.png)

Each game keeps these numbers in one place, a `tuning` function near the top
of its `src/lib.rs` (`pace` in Bubble Pop).

Each game is a separate package that the app loads when it starts. You can
write another and install it without rebuilding the app: see
[Games are packages](#games-are-packages).

## Set it up

You need:

- a Mac with Apple Silicon and a built-in camera, running macOS 14 or newer
  (it has only been run on macOS 26);
- Apple's command line tools (`xcode-select --install`); full Xcode is not
  needed;
- Rust 1.87 or newer, from [rustup](https://rustup.rs). It is built and tested
  with 1.87.0.

Nothing else has to be installed, and there is nothing to configure.

```bash
./setup.sh
```

This checks the machine and says what is missing, if anything. Then it builds
the app, the games and the tools, runs the unit tests, and plays scripted
rounds of every game with stand-in hands. It needs no camera. The first build
downloads the Rust libraries and takes a minute or two.

Agents setting this up will find the same steps, the commands and the things
that go wrong in [CLAUDE.md](../CLAUDE.md).

## Run it

```bash
./run.sh
```

The first run asks for camera access. The app runs fullscreen and opens on the
library. `./run.sh --windowed` runs it in a window, and `./run.sh --help` lists
every option. The script builds the app and the games, and puts the games
inside the app as packages.

Stand or sit so the camera can see your hands, about an arm's length or more
from the screen.

To choose anything on screen, hold a fingertip on it for 0.8 seconds, or for
1.5 seconds in the library. In every game but Bubble Pop the pointer follows
your palm, so there you hold your palm on it.

A mouse click on any button presses it at once, on every screen. When the app
fills the screen, the mouse pointer shows while the mouse is in use and hides
3 seconds after it last moved.

Buttons are made hard to press by accident, because hands are often already
in view when a screen appears: still raised from the framing check, or busy in
a round when the results come up.

- A button cannot be pressed for the first 0.8 seconds it is on screen, and
  is drawn dimmed until it can.
- Nor can it be pressed until no hand has been on it, or just beside it, for
  0.3 seconds. A hand resting on a button as it appears has to move away and
  come back, and the button says so. This goes by where hands are, not which
  hands they are, so a hand the camera loses for a moment gets no second
  chance.
- The library is the exception: its cards and page buttons do not ask a hand
  to move away and come back. They take the longer 1.5-second hold instead.
  So a hand left resting on NEXT turns a page every 2.3 seconds: the new
  button's 0.8-second delay, then its hold.
- The button that goes back a screen (LIBRARY, or MODES on the results of
  Blade Rush and Bubble Pop) is always just left of the screen's main
  button: before START or the mode buttons, before PLAY AGAIN, and before
  RESUME in the middle of the pause screen. A corner of the screen is hard
  to reach with a hand.
- A game's START button, or its mode buttons, sit low on the start screen,
  under where hands are held for the framing check.

![A start screen: LIBRARY just left of START, both low down](docs/14-catch-start.png)

The keys below do the same without a hand, and neither they nor the mouse are
delayed.

| Key | What it does |
| --- | --- |
| 1 to 6 | Pick a game on the library page showing (1 and 2 pick the number of players at the framing check, and a mode in Bubble Pop and Blade Rush) |
| Left and Right arrows | Turn the library's pages |
| D | In the library, the next difficulty: kids, normal, advanced |
| Return or Space | Presses the main button on screen (start, play again, resume); skips the framing check |
| M | Sound on or off |
| P | Swaps what the pointer follows: palm or index fingertip |
| `-` and `=` | Less or more smoothing of hand movement |
| `[` and `]` | Less or more prediction of hand movement |
| `` ` `` | Shows tracking and sound numbers |
| C | Camera picture on or off |
| Esc | Back one step: pauses a round, leaves a game or the framing check; from the library, quits |

Scores are kept in `~/Library/Application Support/MotionArcade/`, a file for
each game and mode at each difficulty, with the chosen difficulty in
`level.txt` beside them.

## Before a round: the framing check

Picking a game opens a check that the camera can see you. Raise both hands
inside the dashed area. A checklist says what is missing: hands in view, the
right distance from the camera, enough light. When everything is ticked a
3-second count starts the game. Return skips the check.

If the game takes two players, choose 1 or 2 here, by holding a hand on the
button or pressing the key. With 2, player 1 stands on the left and player 2
on the right, and each raises both hands in their own half.

The check also notes how big each player's hands look to the camera. During
the game, hands that look much smaller are taken to be someone standing
further back and are ignored, and each player keeps their two nearest hands.
The camera follows up to six hands so that bystanders cannot crowd the
players out.

![The framing check counting down for two players, with a bystander ignored](docs/21-framing-counting.png)

## Pausing and going back

- **Step away and the round pauses.** When a player's hands have been out of
  view for 2 seconds the round stops, and says who it is waiting for. It counts
  back in from 2 seconds when the hands return.
- **An open palm means "back".** Hold an open palm still for 1 second. On a
  game's start or results screen it goes back to the library. During a round it
  pauses, except in the games you play with open palms (Volleyball, Catch, Goalie,
  Whack-a-Mole and Bubble Pop's Color match), where it would go off by accident. A ring fills
  while you hold, so you can see it coming.
- **Esc does the same** from the keyboard. On the pause screen, hold a hand on
  RESUME or LIBRARY, or press Return to resume or Esc to leave.

![The pause screen](docs/23-paused-menu.png)

## Two players

Every built-in game but Pose Match and Dodge has a two-player round, and those
two take up to four (see [Pose Match](#pose-match) and [Dodge](#dodge)). Each player has half of the screen
and their own score, and whatever the game throws at one half it throws at the
other as a mirror image, so both get the same round. The results screen names
the winner. Two-player scores are not added to the top-five lists.

- **Blade Rush:** each slices on their own half. There are no lives; in
  Classic a spike ball costs 30 points instead, and Just fruit has none. Each
  blade's trail is its player's colour.
- **Bubble Pop:** player 1 pops blue bubbles on the left, player 2 pink ones on
  the right.
- **Volleyball:** a net down the middle. Each has their own balls, and the
  round runs its 60 seconds.
- **Catch:** the same fruit, coins and spikes fall on both halves.
- **Goalie:** each guards half of the goal and has 3 lives.
- **Whack-a-Mole:** the same moles pop up on both halves, up to two at a time.

A hand only counts on its own player's half.

![Blade Rush with two players](docs/25-blade-rush-2p.png)
![Two-player results](docs/26-blade-rush-2p-results.png)
![Volleyball with two players](docs/31-volleyball-2p.png)
![Goalie with two players](docs/37-goalie-2p.png)
![Whack-a-Mole with two players](docs/46-whack-a-mole-2p.png)

## Blade Rush

Fruit arcs up from the bottom of the screen. Sweep a hand through it to slice
it. Both hands work.

There are eleven kinds of fruit: apple, orange, pear, lemon, watermelon,
banana, strawberry, peach, kiwi, plum and pineapple. Each sounds a little
different when cut, smaller fruit higher. Fruit goes up 3 to 5 at a time at
first, up to 10 by the end, and every sixth time a burst of 10 to 15 goes up
one after another. Catch drops the same eleven.

Nothing is drawn over your hand: you see it in the camera picture, and a
glowing trail follows it as it moves. In a two-player round the trail is the
player's colour.

The blade follows the middle of your palm, not a fingertip. The camera holds on
to a palm better when a hand moves fast, at the cost of needing a bigger
movement: a flick of the wrist moves a fingertip a long way and the palm hardly
at all. Press `P` while playing to swap between palm and index fingertip and
compare. The design document describes a fingertip blade.

There are two modes. Hold a hand on one on the start screen, or press `1` or
`2`. Return starts the one you played last.

- **Classic:** spike balls fly among the fruit. Slicing one costs one of your
  3 lives; lose all 3 and the round ends early.
- **Just fruit:** no spike balls and no lives. The round always runs its full
  60 seconds.

In both:

- A round lasts 60 seconds.
- Each fruit is worth 10 points.
- Slice 3 or more fruit in one swipe for a combo: 10 bonus points per fruit.
- A hand has to be moving to cut. Resting it on fruit does nothing.

Each mode keeps its own top five. On the results, MODES goes back to the start
screen to pick the other one.

![Blade Rush start screen](docs/1-start.png)
![Just fruit](docs/41-blade-rush-just-fruit.png)
![A swipe and its trail](docs/2-first-slice.png)
![A three-fruit combo](docs/4-combo.png)
![Every fruit, whole and cut, and the spike ball](docs/60-fruit.png)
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
- **Any movement pops bubbles** in Zen and in two-player rounds, not only
  tracked hands: wave an arm through a cluster and they all go. The app splits
  the camera picture into a 64 by 36 grid and measures how much each cell is
  changing; a bubble pops when the cells under it are changing enough. Color
  match leaves this out, because movement has no gesture. Press `` ` `` to see
  the grid.

![Bubble Pop, Zen](docs/8-bubble-pop-zen.png)
![Bubble Pop, Color match](docs/9-bubble-pop-color-match.png)

The pictures on this page come from the scripted test rounds described below,
so they show a plain background where the camera picture would be.

## Volleyball

A ball drops in from the top. Get a palm under it and it bounces back up; keep
it off the floor. Both hands work.

- A round lasts 60 seconds. There are no lives.
- The first touch of a ball is worth 10 points, the second touch of the same
  ball in a row 20, the third 30, and so on up to 100 a touch. A count beside
  the ball shows how many touches it has had.
- A ball that reaches the floor starts its count again and is served back in
  from the top after a moment. Your score so far is kept.
- A second ball joins after 10 touches and a third after 30. Each ball keeps
  its own count.
- Everything speeds up gradually, to 1.25 times the starting pace by 80 touches.
- The fall is slow: a ball is in the air for about 2 seconds between touches.

A touch is not true physics: any touch sends the ball up at a set speed, and
where it lands on your palm steers it left or right. That keeps the game
playable even though the camera sees your hand slightly late.

This game was called Keep-up, with 3 lives and no clock. Its old scores are
not carried over.

![Volleyball](docs/12-volleyball.png)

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

## Whack-a-Mole

Moles pop up from the earth along the bottom of the screen, anywhere across
it and to different heights. A mallet follows the middle of your palm. Bring
it onto a mole's face to hit it. Both hands work.

- A mole can be hit as many times as you can manage before it ducks. To hit
  it again, lift the mallet clear of it and bring it back; a mallet resting on
  a mole only counts once.
- The first hit on a mole is worth 10 points and each one after it 2 more than
  the last, up to 20. A count beside the mole shows how many it has taken.
- A golden mole turns up rarely, ducks sooner, and every hit on it is worth
  three times as much.
- A round lasts 60 seconds. There are no lives.
- Moles stay up for 2.8 seconds at the start and 1.7 by the end. They come one
  at a time for the first 9 seconds, then two at once, and three in the last
  24 seconds.
- A mole does not come up under a hand that is waiting low on the screen, so
  you have to move to it.

![Whack-a-Mole](docs/43-whack-a-mole.png)

## Pose Match

A stick figure appears in a pose, and everyone in front of the camera races
to copy it. Stand back far enough for the camera to see your head, both
elbows and both hands, and further still, so it sees your feet, for the poses
that use your legs. The app tracks every body it can see, and everyone in view
plays, up to four.
There is no framing check: the round starts with whoever is in view when the
3-second count runs out, numbered from the left, and someone who walks in
later joins.

- There are 19 poses. 13 use only the arms: Arms up, the letters Y, T, L and
  O, Muscles, Robot, Disco both ways, One out one up, Hands on head, Hands on
  hips and Penguin. 6 use the legs too: the letter X, Star, Tree, On one leg,
  Side lunge and Side kick.
- A round is 8 poses, none twice. If the camera saw everyone's feet for most
  of the 3-second count, 3 of them use the legs; if not, all 8 are arm poses.
  The count says which it will be, and a leg pose is marked LEGS TOO. Each
  pose waits up to 15 seconds. It ends sooner once everyone in view has it.
- Copy the figure like a mirror: its arm and leg on the screen's left are your
  own left arm and leg, as they look in the camera picture.
- A pose counts when both upper arms and both forearms point within 30
  degrees of the figure's, and for a leg pose both thighs and both shins too,
  held for 0.4 seconds. In an arm pose the legs do not matter. A ring fills round your head
  while you hold it, so a pose swept through on the way to another does not
  count.
- The sooner you get it, the more it is worth: 100 points the moment it
  appears, falling steadily to 10 as its 15 seconds run out. The card under
  the figure counts the points down ("WORTH 82").
- With more than one player, the first to get each pose earns 20 points more.
- When you have it your skeleton turns green, a tick appears by your number
  and over your score, and the points float up from your head with a chime.
  Until then a bar by your score shows how close you are.
- Someone out of view for a second is not waited for.
- With one player the results show poses matched and the fastest and average
  times, and the score joins the top five. With more, the results rank
  everyone, and the scores are not kept.
- An open palm does not pause it, since poses are struck with open hands. Esc
  does, and so does everyone leaving the camera's view.

![Pose Match](docs/49-pose-match.png)
![Pose Match with three players](docs/52-pose-match-group.png)
![Pose Match results](docs/53-pose-match-group-results.png)

## Dodge

Rocks fall and bars fly, and you get out of their way with your whole body.
As in Pose Match, the app tracks every body it can see, everyone in view
during the 3-second count plays, up to four, numbered from the left, and there
is no framing check. Stand back far enough for the camera to see your head,
shoulders and hips.

- **Rocks** are aimed at each player in turn: one falls where you are
  standing, give or take a quarter of your shoulder width. A red column and a
  warning sign show where for 0.8 seconds before it drops. Step aside.
- **Bars** fly across the whole screen at one player's head height, a
  different player's each time, from alternate sides. A red band at that
  height and DUCK! show for 1 second first. Duck, and so does anyone else
  that tall. They start 8 seconds in.
- Only your head and your body from the shoulders to the hips can be hit, not
  your arms, and both are shaded in so you can see them. Obstacles are sized
  to the player they are aimed at, so it plays the same near the camera or
  far from it.
- A hit costs one of 3 lives, and for 1.2 seconds after it you cannot be hit
  again. With no lives left you are out.
- Every obstacle you get out of the way of scores 10 points, 2 more for each
  dodge before it in a row, up to 30. A hit starts the run again.
- A round lasts 60 seconds, or until everyone is out. Each player's rocks
  come every 2.4 seconds or so at first and every 1.2 by the end, and fall
  faster; bars come every 6 seconds at first and every 3 by the end.
- Bars aim at the height of your head when standing, so a bar that comes
  while you are still crouched from the last one can be got under too.
- With one player the results show obstacles dodged, the best run and hits,
  and the score joins the top five. With more, the results rank everyone.
- An open palm does not pause it; Esc does, and so does everyone leaving the
  camera's view.

![Dodge](docs/56-dodge.png)
![Dodge with three players](docs/58-dodge-group.png)
![Dodge results](docs/59-dodge-group-results.png)

## Sound

Every sound is synthesised by the app from a short recipe; there are no audio
files. Sounds play on the frame the hit lands and sit left or right according to
where on screen it happened. In Blade Rush each fruit has its own pitch and a
combo plays a rising run of notes. In Bubble Pop each pop in a chain steps up a
five-note scale, so a quick run of pops plays a tune, and a rally on one ball
in Volleyball does the same. In Goalie a save's note climbs with your run of saves, in
Whack-a-Mole each hit on the same mole is a little higher than the last, and in
Pose Match each new pose sounds a chord and getting it a rising run. In Dodge
each warning beeps twice, bars whoosh, and each dodge in a run is a note
higher.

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
[games/blade-rush/src/lib.rs](games/blade-rush/src/lib.rs) and
[src/tracker.rs](src/tracker.rs).

## Games are packages

The app has no games built into it. Each game is a package: a folder ending in
`.mgame` that holds the game as a library and a short description of it.

```text
blade-rush.mgame/
    manifest.toml    its name, how many can play, what it needs
    game.dylib       the game, built against the SDK in sdk/
    assets/          anything else it ships (optional)
```

```toml
id = "blade-rush"
name = "Blade Rush"
version = "1.0.0"
sdk = "0.1.0"
tagline = "Sweep a hand through fruit"
players = { min = 1, max = 2 }
scores = ["blade-rush"]

[tracking]
hands = true
motion_grid = false
body = false

[display]
camera_layer = "dim"
```

`body = true` asks the app to track whole bodies as well as hands, which costs
a little more of each camera frame. The game then gets every body in view in
`Input::bodies`: 14 joints each (nose, neck, shoulders, elbows, wrists, hips,
knees and ankles) in screen pixels, mirrored like the camera picture, with an
id that stays the same while that person stays in view. A game can also ask
for bodies from its code, with `Game::wants_bodies`. A body game skips the
framing check, and counts anyone in view as present when deciding whether to
pause.

The app looks for packages in three places, in this order:

1. inside itself, in `Contents/Resources/games`, where `run.sh` puts the eight
   built-in games;
2. `~/Library/Application Support/MotionArcade/games`, where you install your
   own;
3. any folder given with `--games DIR`.

A package found later replaces an earlier one with the same id. The app looks
again about once a second, so a game installed while it is running shows up in
the library by itself. `./run.sh --list` says what it found.

A package's code runs with everything the app is allowed to do, the camera
included. Only install games you trust.

### Rebuild needed

The app and a game pass data straight to each other, which only works when both
were built from the same SDK by the same compiler. Each game library carries a
fingerprint: the SDK's version, the compiler's version and a hash of the SDK's
source. The app reads it before running anything else in the library. If it
differs from the app's own, the game's card says REBUILD NEEDED, picking it
explains why, and it cannot be started. Rebuild the game with `arcade install`
to fix it.

![A library with packages that cannot be played](docs/40-library-rebuild-needed.png)

### Making a game

The `arcade` tool makes, builds and installs games. `run.sh` builds it at
`target/release/arcade`.

```bash
target/release/arcade new dot-tap
```

```bash
target/release/arcade dev dot-tap
```

The first command makes `games/dot-tap`: a small working game (touch each dot
as it appears) with its manifest. The second builds it, installs its package
where the app looks, then rebuilds and reinstalls whenever you save a change.
If the app is running the game, it swaps to the new build where it stands. A
game that implements `save_state` and `restore_state`, as the template does,
carries on mid-round with its score.

A game finds the difficulty chosen in the library in `input.level`.
`level.pick(kids, normal, advanced)` returns one of three values by it, and a
game built on `ui::Shell` gets a best score and top five for each level
without doing anything.

| Command | What it does |
| --- | --- |
| `arcade new NAME` | Starts a new game from the template in `games/NAME`, or in `--dir DIR` |
| `arcade pack GAME` | Builds a game and writes its package to `target/games`, or to `--to DIR` |
| `arcade install GAME` | Builds a game and puts its package in `~/Library/Application Support/MotionArcade/games`, or in `--to DIR` |
| `arcade dev GAME` | Installs, then rebuilds and reinstalls on every change |

`GAME` is the game's folder, or the name of one in `games/`. To remove an
installed game, delete its `.mgame` folder.

A game is one type that implements the SDK's `Game` trait, a function that
draws the picture for its library card, and one line that exports both:

```rust
arcade_sdk::export_game!(dot_tap, DotTap, cover);
```

[sdk/src/lib.rs](sdk/src/lib.rs) is the whole interface: what a game is given
each frame (pointers, hands, the motion grid, the number of players) and what
it can ask for (shapes, text, sounds). `sdk/src/ui.rs` has the start and
results screens, saved scores and the two-player displays the built-in games
share.

## Checking it without a camera

```bash
cargo run --release -p arcade-check -- runs/check --packages target/games
```

This plays scripted rounds of every game with stand-in hands (and, for Pose
Match, stand-in bodies), with no window,
camera or sound card: one-player rounds, two-player rounds, the framing check
and the pause screens. It saves pictures (BMP files) of each screen and a sound
recording (WAV file) of each round, which you can listen to. It fails if a
stand-in hand scores nothing, a round never ends, a round's sound is silent or
clips, the framing check enrols the wrong players, the quicker of two scripted
players does not win, or a spike ball ever appears in Blade Rush's Just fruit
mode.

It then plays every one-player round again on Kids and on Advanced with the
same stand-ins, without saving pictures or sound. The stand-ins were written
for Normal, so there each only has to score and its round has to end. The
lines it prints show how the levels compare: the stand-in hand in Blade Rush
cuts about 70 fruit on Kids, 260 on Normal and 350 on Advanced.

With `--packages` it also loads every package in that folder the way the app
does and plays a little of each through its library, turning to the second
page and picking a game there. Then it checks that
packages the app must not run are turned away: one made for another SDK, one
holding another game's library, one whose library is not a library, and one
with an unreadable manifest. Pack the games first with
`target/release/arcade pack blade-rush`, and so on.

```bash
cargo test --release --workspace
```

This runs the unit tests: each game's rules for one and two players, the pause
and framing rules, telling players from bystanders, the motion grid, the
manifest reader, the library screen, gestures read from hand shapes, the sound
synthesiser, and the simulated noisy hand.

## What is here

| Folder or file | What it does |
| --- | --- |
| `src/` | The app (the host). It has no games in it |
| `src/app.rs` | Window, frame loop, keys, switching between screens, hot reload |
| `src/packages.rs` | Finds game packages, checks their fingerprints, loads them |
| `src/library.rs` | The screen where you pick a game |
| `src/framing.rs` | The framing check before a round |
| `src/pause.rs` | Pausing when players step away; open palm and Esc as "back" |
| `src/players.rs` | Which hands belong to which player, and which to ignore |
| `src/motion.rs` | The motion grid |
| `src/bodies.rs` | Gives each body in view an id that stays the same from frame to frame |
| `src/capture.rs` | Camera and Apple Vision hand and body tracking (hands from the M0 spike) |
| `src/tracker.rs` | Smooths and predicts a fingertip or palm into a cursor; reads gestures |
| `src/render.rs` | Draws the camera picture and a game's shapes on the GPU |
| `src/audio.rs` | Synthesises and plays sound |
| `sdk/` | `arcade-sdk`, what a game is built against: input, shapes, sounds, the shared screens, the fruit drawings, the manifest reader and the export line |
| `games/` | The eight built-in games, one crate each, with their manifests |
| `cli/` | The `arcade` tool and the template for a new game |
| `check/` | `arcade-check`, the scripted test rounds |
| `setup.sh` | Checks the machine, builds everything and runs every check |
| `run.sh` | Builds the app with its games inside, and starts it |

## Not tried with real hands

Everything on this page was checked by unit tests, by scripted rounds with
stand-in hands, and by running the real app with nobody in front of the camera
(it starts every game from its package and drops no frames). None of it has
been played by a person yet. In particular:

- The 0.8 seconds before a new button can be pressed, the 0.3 seconds it must
  be clear of hands, the margin round it, and the library's 1.5-second hold
  are set by reasoning. They may feel slow, or still let a drifting hand
  through.
- Mouse clicks were checked by scripted clicks on the buttons, not with a
  real mouse in the app's window.
- Every number that Kids and Advanced change is set by reasoning, and no
  child has played Kids. The stand-in hands show that each level can be
  played and that Kids has less going on than Normal, not that it feels
  right for a five-year-old or that Advanced is fair.
- On Kids, Pose Match accepts limbs up to 35 degrees out. Standing at rest
  is 40 degrees from the nearest pose, so a camera that reads an arm a
  little wrong could match HANDS ON HIPS for someone just standing there.
  At 35 degrees the letters X and Y, and STAR and LETTER T, also count as
  each other, since each pair differs only in how far apart the feet are.
- The difficulty buttons are near the top of the screen, at about a sixth
  of the way down. A small child standing far back may not reach them; the
  D key and the mouse do the same.
- The framing check's limits for "too near", "too far" and "too dark" are
  guesses.
- So is how much movement pops a bubble, and how much smaller a bystander's
  hand must look to be ignored.
- An open palm held still for a second on a game's start screen goes back to
  the library. The palm-pointer games invite an open hand, so this may go off
  by accident.
- Nobody has listened to the sounds.
- Volleyball's slow fall and points, and Whack-a-Mole's timings (how long a mole stays up,
  how close the mallet must be, how far it must lift before it can hit the
  same mole again) are set by reasoning, not by play.
- Pose Match has only been played by stand-in bodies. Nobody knows yet whether
  Vision finds elbows and wrists reliably with several people in view, whether
  30 degrees is too strict or too loose, whether 0.4 seconds of holding is
  right, or whether a pose such as Hands on head reads well when the hands
  hide behind the head. Its skeletons follow the body tracking with no
  smoothing. The leg poses are the least sure: a laptop camera has to be a
  long way off to see a person's feet, the angles of a thigh lifted towards
  the camera are hard to read in a flat picture, and Tree and On one leg ask
  you to balance for 0.4 seconds.
- Dodge has only been played by stand-in bodies too. Its warning times, fall
  and flight speeds, and how far you must step or duck are set by reasoning.
  The camera sees about 30 pictures a second, a little behind, so a quick
  rock may seem to hit a player who felt they had moved.

## Where it differs from the design document

- The motion grid is worked out on the CPU from the camera picture, not in a
  GPU pass.
- A game's library card picture is drawn by the game's own code. There is no
  `cover.png`.
- The manifest is read by a small reader of its own that understands only the
  parts of TOML shown above.
- The fingerprint includes a hash of the SDK's source as well as its version
  and the compiler's, so any change to the SDK means rebuilding the games.
  `run.sh` does that for the built-in ones.
- A game's code decides how bright the camera picture is behind it from moment
  to moment. Of the manifest's `camera_layer` values only `"off"` changes
  anything. `hands` is read and not used: every game gets hand tracking.
- At most two players are enrolled.
- When a game is hot-reloaded, the old build stays in memory until the app
  quits.
- A crash inside a game ends the app.
- `arcade` has no command to list or remove installed games.
