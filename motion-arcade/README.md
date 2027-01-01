# Motion Arcade

A Mac app that runs camera-controlled games. You play by moving your hands in
front of the built-in camera, alone or two at a time, or with your whole body
or your face, up to four at a time. It comes with seventeen games:

- **Blade Rush:** sweep a hand through flying fruit to slice it, with or
  without spike balls to dodge.
- **Bubble Pop:** pop rising bubbles with any part of a hand.
- **Volleyball:** keep balls in the air with your palms, against the clock.
- **Catch:** catch falling fruit in a pan of jam that follows your palm.
- **Goalie:** block penguins' shots at goal with both hands.
- **Whack-a-Mole:** hit moles with a mallet, again and again, as they pop up
  out of a golf green.
- **Pose Match:** copy the pose of a marble statue before anyone else does.
- **Dodge:** step aside from falling stone heads and duck under swinging logs,
  in a temple full of traps.
- **Open Wide:** catch falling food in your mouth at a neon diner, and keep it
  shut for anything gross. Each player's own face is beside their score.
- **Jump Rope:** jump every time the vine that two giraffes are turning sweeps
  the floor.
- **Hurdles:** jump on the spot to send your runner, in an animal suit with
  your face in the hood, over the barn gates coming down a farm track.
- **Chop Chop:** chop carrots for three hungry rabbits, as many slices as you
  can in 30 seconds.
- **Drum Roll:** pound two thunder drums on top of the clouds, as many beats
  as you can before the time runs out.
- **Balloon Pump:** run on the spot to pump up your hot-air balloon. The first
  one full wins.
- **Hippo Chomp:** your arms are a hippo's jaws. Snap them shut on the fruit
  floating past, and eat more than anyone else.
- **Red Light Green Light:** shake on green, and the harder you shake the
  faster you score. Freeze on red, or lose a heart: the traffic light is
  watching.
- **Dance Routine:** strike each pose as a toy dancer on a giant record brings
  it round, on the beat of a song, up to four at a time. Paste a YouTube link to dance to its music, or use the tune that comes
  with the game.

It is set up for children. The library opens on the Kids difficulty, and
nobody has to say how many are playing: the app counts who is in view. Hands
and bodies only play the games. Picking a game, starting a round and pausing
are done with the mouse or the keyboard, by whoever is at the Mac.

![The library screen](docs/0-library.png)

The library shows six games to a page. With more than six, PREVIOUS and NEXT
buttons under the cards turn the pages: click one, or press the left and
right arrow keys.

![The library's second page](docs/54-library-page-2.png)
![The library's third page](docs/129-library-page-3.png)

## Difficulty

Above the cards are three buttons: KIDS, NORMAL and ADVANCED. Click one, or
press D to go to the next. The choice
applies to every game, is shown on each game's start screen, and is kept for
the next time the app runs. Until one has been chosen the library opens on
KIDS. `./run.sh --level normal` sets it for one run only.

![The library with NORMAL chosen](docs/61-library-normal.png)

Normal is each game as its section below describes it. Kids slows things
down, puts less on screen at once, makes what you hit or catch with bigger,
and gives more lives. Advanced does the opposite. Goalie on Kids has no lives
at all: it is a timed round, and the score is the number of shots blocked.
Red Light Green Light on Kids has hearts but puts nobody out, and takes less
shaking to score the same.
Otherwise scoring is the same at every level. Each level keeps its own best
score and top five, so a round on Kids is never measured against one on
Advanced.

| Game | Kids | Normal | Advanced |
| --- | --- | --- | --- |
| Blade Rush | 1 to 4 fruit a throw; a burst of 5 to 7 every 8th throw; fruit hangs in the air about a quarter longer; a slower hand still cuts; 5 lives, and few spike balls, none in the first 15 seconds | 3 to 10 a throw; a burst of 10 to 15 every 6th; 3 lives; spike balls from 6 seconds in | 4 to 12 a throw; a burst of 12 to 16 every 4th; fruit falls sooner; more spike balls, from 4 seconds in |
| Bubble Pop | Bigger, slower bubbles; at most 18 on screen (9 in Color match) | At most 30 (16 in Color match) | Smaller, faster bubbles; at most 40 (22 in Color match) |
| Volleyball | A bigger palm; everything about a fifth slower; a second ball only after 25 touches, never a third | A second ball after 10 touches, a third after 30 | A smaller palm; faster from the first serve; more balls after 5 and 15 touches |
| Catch | A pan a third wider; things fall slower and further apart; few spike balls, none in the first 18 seconds | Spike balls from 5 seconds in | A narrower pan; things fall faster and closer together; more spike balls |
| Goalie | No lives: a round is 60 seconds and the score is the number of shots blocked; a shot takes 2.3 seconds at first and never less than 1.4; never two at once; a palm reaches further | 3 goals; 1.7 seconds down to 0.75; two at once after 8 shots | 3 goals; 1.45 seconds down to 0.6; two at once after 4 shots; a palm reaches less far |
| Whack-a-Mole | A mole stays up 3.8 seconds at first and 2.8 at the end; one at a time for the first 21 seconds, then two; a palm reaches further | 2.8 seconds down to 1.7; up to three at once | 2.1 seconds down to 1.2; two at once from the start and three from 18 seconds in; a palm reaches less far |
| Pose Match | 20 seconds a pose; arms within 36 degrees of the figure's on average and none more than 60 out, legs within 45 and 90; held for 0.2 seconds; one leg pose a round | 15 seconds; arms within 32 and 55, legs within 38 and 75; 0.25 seconds; three leg poses | 10 seconds; arms within 23 and 38, legs within 28 and 55; 0.4 seconds; five leg poses |
| Dodge | 5 lives; a stone head is warned of for 1.2 seconds and a log for 1.5; a head every 3.4 seconds at first; no log in the first 20 seconds | 3 lives; warnings of 0.8 and 1.0 seconds; a head every 2.4 seconds at first; logs from 8 seconds in | 3 lives; warnings of 0.6 and 0.8 seconds; a head every 1.8 seconds at first; logs from 5 seconds in |
| Open Wide | Any mouth eats, open or shut; food within 0.62 of a face radius of the mouth counts; a fall takes 4.4 seconds at first and 3.6 at the end; something falls for each player every 1.9 seconds, then every 1.4; 1 thing in 10 is gross, then 3 in 20; things fall within 1.6 face radii of the mouth | The mouth must be open by 0.18 of its width; within 0.45; 3.4 seconds down to 2.4; every 1.4 seconds, then 0.85; 1 in 5 gross, then 3 in 10; within 3 face radii | Open by 0.24; within 0.38; 2.6 seconds down to 1.8; every 1.05 seconds, then 0.6; 3 in 10 gross, then 2 in 5; within 4.5 face radii |
| Jump Rope | 5 lives; up to 60 seconds; the first turn takes 2 seconds and each is 0.8% quicker, down to 1.1; a rise of 0.15 shoulder widths is a jump; in the air within 0.25 seconds of the rope counts | 3 lives; up to 90 seconds; 1.5 seconds, 1.5% quicker each turn, down to 0.6; 0.22 shoulder widths; within 0.15 seconds | 3 lives; up to 90 seconds; 1.2 seconds, 2.5% quicker each turn, down to 0.45; 0.3 shoulder widths; within 0.1 seconds |
| Hurdles | 12 hurdles; one takes 3 seconds over the last three quarters of the track at first and 2.4 at the end; 3 seconds apart, then 2.2, give or take a tenth; a rise of 0.15 shoulder widths is a jump; in the air within 0.25 seconds counts | 20 hurdles; 2.2 seconds down to 1.5; 2.3 seconds apart, then 1.2, give or take a quarter; 0.22 shoulder widths; within 0.15 seconds | 28 hurdles; 1.6 seconds down to 1; 1.7 seconds apart, then 0.8, give or take three tenths, and never under 0.75; 0.3 shoulder widths; within 0.1 seconds |
| Chop Chop | A chop is a hand moving down 0.07 of the screen's height within 0.5 seconds; 6 slices to a carrot | 0.10 of the height within 0.35 seconds; 8 slices | 0.14 of the height within 0.3 seconds; 10 slices |
| Drum Roll | A round is 20 seconds; a hit is a hand moving down 0.06 of the screen's height within 0.5 seconds | 30 seconds; 0.09 of the height within 0.35 seconds | 30 seconds; 0.12 of the height within 0.3 seconds |
| Balloon Pump | 30 steps fill a balloon; up to 45 seconds; a bounce of 0.04 shoulder widths is a step when the knees are out of view | 50 steps; up to 60 seconds; 0.05 shoulder widths | 80 steps; up to 75 seconds; 0.07 shoulder widths |
| Hippo Chomp | A round is 45 seconds; hands 1.2 shoulder widths apart to open and 0.9 to chomp; a bite reaches 1.1 shoulder widths; a fruit every 1.1 seconds, floating at 0.16 of the screen's height a second | 60 seconds; 1.5 and 0.7; 0.85; every 0.8 seconds at 0.24 | 60 seconds; 1.8 and 0.6; 0.65; every 0.6 seconds at 0.34 |
| Red Light Green Light | 5 hearts, and nobody goes out: once they are gone a slip costs 50 points; green for 3.5 to 7 seconds at first and 2.5 to 6 by the end; amber for 1.5 seconds, then 1.2; 1.4 seconds to stop, then watched for 1.5 to 2 seconds, later 1.5 to 3; 0.3 seconds of moving faster than 1.3 shoulder widths a second is a slip; shaking at 3 shoulder widths a second fills the meter | 3 hearts, then out; green for 3.5 to 7 seconds, then 1.8 to 6; amber for 0.9, then 0.5; 0.9 seconds to stop, then watched for 1.5 to 2.5, later 2 to 4; 0.25 seconds faster than 1; 4 fills the meter | 3 hearts, then out; green for 2.5 to 6 seconds, then 1.2 to 5; amber for 0.5, shorter each time, and none in the last 24 seconds; 0.65 seconds to stop, then watched for 2 to 3.5, later 2.5 to 5; 0.22 seconds faster than 0.7; 5 fills the meter |
| Dance Routine | Up to 90 seconds of the song; at least 3 seconds from pose to pose; 2 new poses at a time, of the plainest, and no pose close to standing still; in time within 0.22 seconds, and counts from 0.35 early to 0.85 late; poses judged as in Pose Match and held for 0.22 seconds | Up to 105 seconds; at least 1.8 seconds; 4 new poses at a time; within 0.14, from 0.28 early to 0.6 late; held for 0.2 seconds | Up to 120 seconds; at least 1.2 seconds; 4 at a time, balances among them; within 0.08, from 0.2 early to 0.4 late; held for 0.15 seconds |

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

Nothing else has to be installed, and there is nothing to configure. One
thing in one game is an exception: adding your own songs to Dance Routine
needs yt-dlp and ffmpeg. See [Adding a song](#adding-a-song).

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

Menus are worked with the mouse or the keyboard, not by hand. Click a game's
card, a difficulty, START or any other button, and it is pressed at once. A
button lightens while the mouse pointer is over it. When the app fills the
screen, the pointer shows while the mouse is in use and hides 3 seconds after
it last moved.

Hands only play. An earlier version pressed a button when a hand was held on
it, but in these games hands are in view all the time and kept pressing
things by accident, so a hand on a button now does nothing.

The button that goes back a screen (LIBRARY, or MODES on the results of Blade
Rush and Bubble Pop) is always just left of the screen's main button: before
START or the mode buttons, before PLAY AGAIN, and before RESUME in the middle
of the pause screen.

![A start screen: LIBRARY just left of START](docs/14-catch-start.png)

The keys below do the same as the buttons.

| Key | What it does |
| --- | --- |
| 1 to 6 | Pick a game on the library page showing (1 and 2 pick a mode in Bubble Pop and Blade Rush) |
| Left and Right arrows | Turn the library's pages |
| D | In the library, the next difficulty: kids, normal, advanced |
| Return or Space | Presses the main button on screen (start, play again, resume) |
| T | On a hand game's start screen, swaps between one player and two, whatever the camera counted |
| M | Sound on or off |
| Cmd+V | On Dance Routine's start screen, adds the song at the YouTube link you copied |
| P | Swaps what the pointer follows: palm or index fingertip |
| `-` and `=` | Less or more smoothing of hand movement |
| `[` and `]` | Less or more prediction of hand movement |
| `` ` `` | Shows tracking and sound numbers |
| C | Camera picture on or off |
| Esc | Back one step: pauses a round, leaves a game; from the library, quits |

Scores are kept in `~/Library/Application Support/MotionArcade/`, a file for
each game and mode at each difficulty, with the chosen difficulty in
`level.txt` beside them. The songs added to Dance Routine are in the `songs`
folder there.

## On an iPhone or iPad

The same games run as an iPhone and iPad app, built from the same code. It is
one app for both, held sideways, for iOS 17 or newer.

![The library on an iPhone](docs/ios-iphone.png)
![Hurdles on an iPad](docs/ios-ipad.png)

It has been started on one real iPhone, and on an iPad only in Apple's
simulator, which has no camera. No round played on a real device is on record
yet. See
[Hardly tried on a real iPhone or iPad](#hardly-tried-on-a-real-iphone-or-ipad).

Besides what the Mac app needs, building it takes full Xcode (it was built with
27.3) and Rust's support for iOS:

```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
```

To try it in the simulator, open the project, pick a simulated iPhone or iPad
at the top of Xcode's window, and press Run:

```bash
open ios/MotionArcade.xcodeproj
```

A finger on the screen stands in for a player there: a hand, a body and a face
follow it, and stay where it left them.

To put it on a real iPhone or iPad, Apple wants to know who signs it. Add your
Apple Account in Xcode's settings, then make a file named
`ios/Local.xcconfig`, which git leaves out, with these two lines:

```
DEVELOPMENT_TEAM = the ten letters and digits of your team
PRODUCT_BUNDLE_IDENTIFIER = a name nobody else has used, such as com.example.motionarcade
```

Then plug the device in, pick it at the top of Xcode's window and press Run.
The device asks for Developer Mode to be turned on, and the app asks for camera
access.

Stand the device up sideways, where the front camera sees you from an arm's
length away or more, or all of you for the games played with the whole body.

What is different from the Mac app:

- Everything is tapped. In the library, swipe or tap the arrows to turn the
  page, and tap SOUND to turn the sound off.
- A round has a pause button in the bottom right corner. While a round waits
  for its players to come back, a tap anywhere opens the pause screen.
- Leaving the app pauses the round.
- A tap on the small panel in the bottom left corner shows the tracking and
  sound numbers.
- Dance Routine plays the app's own tune only. Adding a song needs yt-dlp and
  ffmpeg, which cannot run there.
- The games are built into the app, as iOS does not let an app load code it
  was not built with. So `arcade install` and hot reload are for the Mac only.
- On an iPhone the library has larger cards and its buttons in one row, and
  everything keeps clear of the camera at the end of the screen.

## Starting a round

Picking a game opens its start screen at once. There is no check of where you
are standing first. A start screen says in its bottom corner how many hands
the camera can see, and the body games say how many people. Click START or
press Return to begin the round.

Nobody chooses how many play. The eight hand games (Blade Rush, Bubble Pop,
Volleyball, Catch, Goalie, Whack-a-Mole, Chop Chop and Drum Roll) can be played by one or
by two, and the app decides by counting the faces in view while a start or
results screen is up. One face, or none, makes a one-player round. Two or more
make a two-player round, with player 1 on the left half of the screen and
player 2 on the right. The start screen says which it will be.

A second face has to stay in view for half a second before it counts, and be
gone for 2 seconds before it stops counting, so a face the camera loses for a
moment does not end a pair's game. The count does not change during a round.
Press T to swap by hand; that then stands until you go back to the library.

A hand does not have to be open, or even readable, to count: see
[Fists, chops and assumed hands](#fists-chops-and-assumed-hands).

Each player keeps the two hands on their half that are nearest the camera, and
any others are ignored. The camera follows up to six hands so that people
behind cannot crowd the players out.

In the body and face games (Pose Match, Dodge, Open Wide, Jump Rope, Hurdles,
Balloon Pump, Hippo Chomp, Red Light Green Light and Dance Routine) everyone
in view plays, up to four.

![A start screen with two people in view](docs/21-players-two.png)

## Pausing and going back

- **Step away and the round pauses.** When a player's hands have been out of
  view for 2 seconds the round stops, and says who it is waiting for. It counts
  back in from 2 seconds when the hands return.
- **Esc pauses a round.** On the pause screen, click RESUME or LIBRARY, or
  press Return to resume or Esc to leave. On a game's start or results screen
  Esc goes back to the library.
- **Nothing a hand does pauses a round.** An open hand held still used to
  mean "back". A hand resting in view at the side of a game, as in Open Wide,
  set that off by accident, so it was taken out of every game.

![The pause screen](docs/23-paused-menu.png)

## Two players

The eight hand games each have a two-player round, played when two people are
in view on the start screen (see [Starting a round](#starting-a-round)).
The body and face games take up to four instead (see [Pose Match](#pose-match),
[Dodge](#dodge), [Open Wide](#open-wide), [Jump Rope](#jump-rope),
[Hurdles](#hurdles), [Balloon Pump](#balloon-pump),
[Hippo Chomp](#hippo-chomp),
[Red Light Green Light](#red-light-green-light) and
[Dance Routine](#dance-routine)). In a two-player round each player has half of the screen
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
- **Goalie:** each guards half of the goal and has 3 lives. On Kids there
  are no lives: the round runs 60 seconds and whoever blocks the most wins.
- **Chop Chop:** each has a board and a carrot on their own half, and the
  most slices in 30 seconds wins.
- **Drum Roll:** each has two drums and a gong on their own half, and the
  most beats wins.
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
banana, strawberry, peach, kiwi, plum and pineapple. Each is whole until it is
cut, and then shows its inside. Each sounds a little different when cut,
smaller fruit higher. Fruit goes up 3 to 5 at a time at
first, up to 10 by the end, and every sixth time a burst of 10 to 15 goes up
one after another. Catch drops the same eleven.

You stand behind the counter of a fruit stall in a night market. Nothing is
drawn over your hand: you see it in the camera picture, and a glowing trail
follows it as it moves. In a two-player round the trail is the
player's colour.

The blade follows the middle of your palm, not a fingertip. The camera holds on
to a palm better when a hand moves fast, at the cost of needing a bigger
movement: a flick of the wrist moves a fingertip a long way and the palm hardly
at all. Press `P` while playing to swap between palm and index fingertip and
compare. The design document describes a fingertip blade.

There are two modes. Click one on the start screen, or press `1` or `2`. Return starts the one you played last.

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

Bubbles drift up the screen out of an overfull bath. Touch one with any
fingertip or your palm to pop it. The camera picture stays bright in this
game, so you see yourself among the bubbles, up to your chest in foam. The
foam and the ducks cover about the bottom quarter of the screen, and a bubble
behind them can be popped too.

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

A ball drops in from the top, over a beach. Get a palm under it and it bounces
back up; keep it off the sand, where its shadow shows how near it is. Both
hands work.

- A round lasts 60 seconds. There are no lives.
- The first touch of a ball is worth 10 points, the second touch of the same
  ball in a row 20, the third 30, and so on up to 100 a touch. A count beside
  the ball shows how many touches it has had.
- A ball that reaches the sand starts its count again and is served back in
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

Fruit falls off the shelf of a jam kitchen, and a copper pan of jam follows
your palm. Its rim is as wide as the space that catches. With two hands in
view you get two pans.

- A round lasts 60 seconds. There are no lives, which suits young players.
- Each fruit is worth 10 points, plus one more for every catch in a row without
  a miss, up to 10 extra.
- A gold coin is rare, falls faster and is worth 50.
- A spike ball in the pan costs 20 points and ends the streak.

![Catch](docs/15-catch.png)

## Goalie

You stand in goal on a frozen lake, in a pair of knitted mittens. A penguin
kicks balls from far away, and an amber ring shows where each one will arrive,
closing in as the ball gets nearer. Have a palm on the ring when the ball gets
there. The lake covers the camera picture, so you see yourself in a small
mirror: at the top right, or at the bottom with two players.

- A save is worth 10 points, plus one more for every save in a row, up to 10
  extra.
- Shots start slow (1.7 seconds in the air) and get quicker, down to 0.75
  seconds.
- From the 8th shot on, two can come at once, one on each side of the goal.
- Three goals let in ends the round.
- On Kids it is different. There are no lives, a goal let in costs nothing,
  and the round lasts 60 seconds with the clock at the top of the screen.
  Each shot blocked is one point, so the score is how many you blocked. About
  26 shots come in that time.

A hand that arrives up to a tenth of a second after the ball still saves it.

![Goalie](docs/18-goalie.png)
![Goalie on Kids: a clock, and no lives](docs/62-goalie-kids.png)

## Whack-a-Mole

Moles in golfing jumpers pop up out of a green along the bottom of the screen,
anywhere across it and to different heights. A mallet follows the middle of your palm. Bring
it onto a mole's face to hit it. Both hands work.

- A mole can be hit as many times as you can manage before it ducks. To hit
  it again, lift the mallet clear of it and bring it back; a mallet resting on
  a mole only counts once.
- The first hit on a mole is worth 10 points and each one after it 2 more than
  the last, up to 20. A count beside the mole shows how many it has taken.
- A golden mole turns up rarely, ducks sooner, and every hit on it is worth
  three times as much.
- Hit a mole within 0.9 seconds of it starting to come up and the screen says
  "Mole in one!". It scores no more for it.
- A round lasts 60 seconds. There are no lives.
- Moles stay up for 2.8 seconds at the start and 1.7 by the end. They come one
  at a time for the first 9 seconds, then two at once, and three in the last
  24 seconds.
- A mole does not come up under a hand that is waiting low on the screen, so
  you have to move to it.

![Whack-a-Mole](docs/43-whack-a-mole.png)

## Pose Match

A gallery at night: a marble statue strikes a pose, and everyone in front of
the camera, who are the painting beside it, races to copy it. Stand back far enough for the camera to see your head, both
elbows and both hands, and further still, so it sees your feet, for the poses
that use your legs. The app tracks every body it can see, and everyone in view
plays, up to four.
The round starts with whoever is in view when the 3-second count runs out,
numbered from the left, and someone who walks in later joins.

- There are 53 poses, among them every letter of the alphabet. 31 use only
  the arms: 18 of the letters, Arms up, Muscles, Robot, Disco both ways, One
  out one up, Hands on head, Hands on hips, Penguin, Wave hello, Salute,
  Teapot and Jazz hands. 22 use the legs too: the letters A, B, E, H, K, Q, R
  and X, Star, Tree, On one leg, Flamingo, Side lunge, Side kick, Superhero,
  Superstar, Crown, Stork, Airplane, Ballerina, Charleston and This way.
- The letters are made with the whole body, and the statue shows how. All of
  them read the right way round on the screen. Some that need a word: M is
  elbows out and up with your fingertips on your shoulders. C is one arm
  curled over your head and the other held out low on the same side, and G is
  the same with the lower hand brought back to your waist. P is a hand on top
  of your head and the other arm hanging. B and R are a P with one leg added:
  the foot against the other knee, or a step out to the side.
- Seven poses are balanced on one leg: Tree (a foot against the other knee),
  Stork (the same, one arm out and a hand on the hip), On one leg (arms up, a
  knee lifted to the side), Flamingo (arms out, a knee lifted to the side),
  Airplane (arms out and tipped, a leg out to the side) and the letters K and
  B.
- A round is 8 poses, none twice, and none that you would have already by
  staying in the one before: V does not follow Y, say. If the camera saw everyone's feet for most
  of the 3-second count, 3 of them use the legs; if not, all 8 are arm poses.
  The count says which it will be, and a leg pose is marked LEGS TOO. Each
  pose waits up to 15 seconds. It ends sooner once everyone in view has it.
- Copy the statue like a mirror: its arm and leg on the screen's left are your
  own left arm and leg, as they look in the camera picture.
- You do not have to be exact. A pose is judged as a whole: your arms count
  when they point within 32 degrees of the statue's on average, the upper
  arms counting for more than the forearms, and no upper arm or forearm is
  more than 55 degrees out. So one droopy arm does not spoil a pose anyone
  would recognise. In a leg pose the thighs and shins are judged the same
  way, but more kindly: within 38 degrees on average and none more than 75
  out. In an arm pose the legs do not matter.
- Standing still never counts. Your arms must be nearer the pose than they
  are to hanging at your sides, and each arm must have gone at least a
  quarter of the way. An arm that the pose leaves hanging may hang. That
  matters for Hands on hips and Penguin, which are only about 40 degrees from
  standing at rest. In a leg pose your legs must
  have gone nearly half way.
- In the poses on one leg and in Side kick, a foot clearly off the ground is
  enough, however the knee is bent: lifted forwards is as good as out to the
  side.
- An elbow, wrist, knee or ankle the camera loses counts neither for you nor
  against you, as long as about two thirds of your arms can be seen, and of
  your legs in a leg pose. On Kids both wrists may be lost. If too little is
  seen for half a second, a line under the frame asks you to stand back.
- Stop in the pose for 0.25 seconds. A ring fills round your head while you
  do. It fills only while you hold about still, so a pose swept through on
  the way to another does not count, and if the pose slips for a moment the
  ring drains slowly instead of starting again.
- The sooner you get it, the more it is worth: 100 points the moment it
  appears, falling steadily to 10 as its 15 seconds run out. The plate on
  the frame counts the points down ("WORTH 82").
- The game says how good it was: GOOD, GREAT for 5 points more, or PERFECT
  for 10 more. PERFECT is about 13 degrees out on average with no limb much
  further, and GREAT about 22.
- With more than one player, the first to get each pose earns 20 points more.
- When you have it your skeleton turns green, a tick appears by your number
  and over your score, and the word and the points float up from your head
  with a chime. Until then, with more than one player, a bar by your score
  shows how near you are to having it.
- Someone out of view for a second is not waited for.
- With one player the results show poses matched and the fastest and average
  times, and the score joins the top five. With more, the results rank
  everyone, and the scores are not kept.
- Esc pauses it, and so does everyone leaving the camera's view.

![Pose Match](docs/49-pose-match.png)
![Pose Match with three players](docs/52-pose-match-group.png)
![Pose Match results](docs/53-pose-match-group-results.png)

## Dodge

You are in a temple full of traps. Stone heads fall and logs swing, and you
get out of their way with your whole body.
As in Pose Match, the app tracks every body it can see, and everyone in view
during the 3-second count plays, up to four, numbered from the left. Stand
back far enough for the camera to see your head, shoulders and hips.

- **Stone heads** are aimed at each player in turn: one falls where you are
  standing, give or take a quarter of your shoulder width. A red column of
  dust, a warning sign and a ring on the ground show where for 0.8 seconds
  before it drops. Step aside.
- **Logs** swing across the whole screen at one player's head height, a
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
- A round lasts 60 seconds, or until everyone is out. Each player's heads
  come every 2.4 seconds or so at first and every 1.2 by the end, and fall
  faster; logs come every 6 seconds at first and every 3 by the end.
- Logs aim at the height of your head when standing, so a log that comes
  while you are still crouched from the last one can be got under too.
- With one player the results show obstacles dodged, the best run and hits,
  and the score joins the top five. With more, the results rank everyone.
- Esc pauses it, and so does everyone leaving the camera's view.

![Dodge](docs/56-dodge.png)
![Dodge with three players](docs/58-dodge-group.png)
![Dodge results](docs/59-dodge-group-results.png)

## Open Wide

Food falls from the sky, and you catch it in your mouth. The app finds every
face the camera can see and reads where its mouth is and how far open, and
everyone whose face is in view during the 3-second count plays, up to four,
numbered from the left. Come near enough for the camera to see your mouth
clearly.

- **Your face is your player.** Each player's score is at the top of the
  screen beside a round picture of their own face, cut live from the camera
  picture, and the results show the same faces. Nothing of a face is saved.
  When a face is out of view, a drawn one in the player's colour takes its
  place.
- **Food** is a burger, fries, a donut or a cookie half the time, and one of
  the eleven fruit the other half. It is eaten when
  it comes within 0.45 of a face radius (half the height of your face) of the
  middle of your mouth while your mouth is open. Open means the gap between
  your lips is at least 0.18 of your mouth's width; it counts as shut again
  under 0.7 of that. A ring round your mouth, in your colour, glows
  while it will eat.
- Each piece of food scores 10 points, and 2 more for each one eaten before
  it in a row, up to 20. From the third, it says how many that is.
- **Gross things** fall among the food: a smelly sock, a fish bone and a bug,
  each in a green haze with stink lines rising from it. Eat one and you lose
  20 points (never below 0) and your run starts again. Shut your mouth, or
  get out from under it.
- Things fall for each player in turn, within 3 face radii either side of
  their mouth, so everyone has to move. One falls for each player every 1.4
  seconds at first and every 0.85 by the end, and takes 3.4 seconds to fall
  the height of the screen at first and 2.4 by the end. One in five is gross
  at first, and three in ten by the end.
- A thing is eaten by the nearest open mouth it reaches, so you can lean over
  and take a neighbour's.
- A round lasts 45 seconds. With one player the results show how much was
  eaten, the best run and the gross things eaten, and the score joins the top
  five. With more, the results rank everyone.
- Someone the camera loses for a moment keeps their score when it finds them
  again near where they were. Nobody new joins once the count is over.
- Esc pauses it, and so does everyone leaving the camera's view.

![Open Wide](docs/66-open-wide.png)
![Open Wide with three players](docs/69-open-wide-group.png)
![Open Wide results](docs/70-open-wide-group-results.png)

The pictures above come from the scripted check, which has no camera: the
plain faces stand in for real ones, and the smiling faces by the scores are
what is drawn where the app would show each player's own face.

## Jump Rope

Two giraffes turn a long vine over everyone in view, and it sweeps along the
floor once a turn. Be in the air as it passes. The app tracks every body it can see, and
everyone in view during the 3-second count plays, up to four, numbered from
the left. Stand back far enough for the camera to see your head and
shoulders; it does not need to see your feet.

- **A jump is read from your shoulders.** You are in the air when they have
  risen at least 0.22 of your shoulder width above where they have mostly
  been over the last 2.5 seconds, and down again when they are back under
  half of that. Measuring in shoulder widths makes it the same jump near the
  camera or far from it.
- Under each player, on the floor, is a ball in their colour that rises as
  they do. Get your ball over the rope.
- If you were in the air within 0.15 seconds of the rope passing, that is a
  jump, and jumps are the score. If not, you trip: it costs one of 3 lives,
  and the next pass does not count for you, to let you find the rhythm again.
  With no lives left you are out, and the others play on.
- The first turn takes 1.5 seconds. Each one after is 1.5% quicker, down to
  0.6 seconds, which is 100 turns a minute. The speed is shown under the
  clock.
- The rope ticks as it goes over the top and swishes as it reaches the floor.
- A round ends when everyone is out, or after 90 seconds.
- With one player the results show jumps, the best run and trips, and the
  score joins the top five. With more, the results rank everyone, with a
  picture of each player's face cut from the camera.
- Esc pauses it, and so does everyone leaving the camera's view.

![Jump Rope](docs/72-jump-rope.png)
![Jump Rope with three players](docs/75-jump-rope-group.png)

The grey figures in these pictures stand in for the camera picture of the
players.

## Hurdles

Everyone in view gets a lane with a runner in it, and jumps on the spot to
send the runner over each hurdle. It is a race on a farm, late on a summer
afternoon: the first player runs as a cow, the second as a pig, the third as a
sheep and the fourth as a hen, and the face in the hood of each suit is the
player's own, cut live from the camera picture. The hurdles are barn gates.
The whole camera picture hangs in a small wooden frame in the top right corner,
with everyone's number on it. As in Jump Rope, the app tracks every body
it can see, everyone in view during the 3-second count plays, up to four, and
a jump is read from the shoulders in the same way.

- You look down the track from behind the runners. It runs away to the
  horizon, with a lane for each player side by side, the first player's on
  the left. The hurdles come down it towards you, small in the distance and
  growing, with the next two or three in view.
- The runners run by themselves and stay level, so nobody gets ahead: the
  race is won on points.
- A round is 20 hurdles, the same in every lane. The first reaches the
  runners 2.5 seconds in. They come 2.3 seconds apart at first and 1.2 by the
  end, each gap up to a quarter shorter or longer, and never less than 0.75
  seconds. A hurdle comes into view about 7 seconds before it reaches the
  runners at first and about 5 by the end. It covers the last three quarters
  of the track on screen in 2.2 seconds at first and 1.5 by the end.
- If you were in the air within 0.15 seconds of a hurdle reaching your
  runner, the runner clears it. That scores 10 points, and 2 more for each
  hurdle cleared before it in a row, up to 20.
- If not, the runner knocks the gate over and stumbles. It scores nothing, and your
  run starts again.
- Clearing all 20 earns 50 more, so a clean run is 420 points.
- Someone out of view for a second when a hurdle passes is not judged on it.
- With one player the results show hurdles cleared, the best run and whether
  the run was clean, and the score joins the top five. With more, the results
  rank everyone, each with their face.
- Esc pauses it, and so does everyone leaving the camera's view.

![Hurdles](docs/78-hurdles.png)
![Hurdles with three players](docs/81-hurdles-group.png)
![Hurdles results](docs/82-hurdles-group-results.png)

## Chop Chop

Three rabbits in bibs are waiting for their dinner. A carrot lies on a
chopping board and you chop it with your hands. Every quick downward chop of a
hand cuts one slice off the end, and the cleaver on screen comes down with it.
The chalkboard behind the rabbits says how the carrots are going, and you can
see yourself in a small picture at the top.

- A chop is a hand moving down by a tenth of the screen's height within 0.35
  seconds. Going further or harder makes no difference, and it does not
  matter where on the screen the hand is.
- A hand has to come back up by half that distance before it can chop again.
  Both hands count, so two hands taking turns chop twice as fast as one.
- A carrot is 8 slices. When it is all slices the next one is already there.
- A round is 30 seconds, after a count of 3, and the score is the number of
  slices. The results also show whole carrots, the most slices in any one
  second, and slices a second.
- The camera often loses a hand in the middle of a fast chop. A hand seen
  again within 0.3 seconds, close to where one was lost, carries on as the
  same hand, so the chop still counts.
- With two players each has a board on their own half, and the most slices
  wins.
- Esc pauses it, and so does stepping away.

![Chop Chop](docs/84-chop-chop.png)
![Chop Chop with two players](docs/87-chop-chop-2p.png)

## Drum Roll

Two thunder drums stand on top of the clouds with a gong behind them, and you
pound them with your hands. Every quick downward hit of a hand is a beat, and
each hand holds a beater on screen. The moon behind them, in a nightcap, was
trying to sleep. It has your face, cut live from the camera picture, whenever
the camera can see your head.

- A hit is a hand moving down by 0.09 of the screen's height within 0.35
  seconds. A hand has to come back up by half that distance before it can hit
  again, as in Chop Chop, and the two games read a hit with the same code.
- A hand on the left half of your side plays the left drum, which is low, and
  a hand on the right plays the right drum, which is high. Either scores the
  same. Both hands count, so two hands taking turns play twice as fast.
- The gong crashes every 25 beats, and one beat in three brings lightning.
- A row of lights over the drums shows how many beats you played in the last
  second, up to 12.
- A round is 30 seconds, after a count of 3, and the score is the number of
  beats. The results also show the most beats in any one second, beats a
  second, and how many were on each drum.
- With two players each has a kit and a moon on their own half, and the most
  beats wins.
- It asks the app for bodies only to find the faces for the moons. Stepping
  away still pauses it when your hands are out of view, as in the other hand
  games.
- Esc pauses it, and so does stepping away.

![Drum Roll](docs/96-drum-roll.png)
![Drum Roll with two players](docs/99-drum-roll-2p.png)

## Balloon Pump

At the edge of a canyon, everyone in view has a foot pump and a hot-air
balloon with their own face on it. Run on the spot: every step is one push of
the pump, and the balloon grows a little. The first to fill their balloon wins,
and takes off. You can see yourselves in a small picture at the top right.

- The app tracks every body it can see. Everyone in view during the 3-second
  count plays, up to four, numbered from the left. Nobody pumps during the
  count.
- A step is read in two ways. When the camera can see your knees, a step is
  counted each time the other knee becomes the higher one. When it cannot,
  each bounce of the shoulders, up and back down by 0.05 shoulder widths, is
  a step. The bounce is ignored for 3 seconds after a step read from the
  knees, so no step is counted twice. Steps less than a tenth of a second
  apart are not counted.
- 50 steps fill a balloon. The race ends 1.6 seconds after the first balloon
  is full. If none is full after 60 seconds, it ends there and the fullest
  balloon wins.
- With one player the score is your pace in steps a minute: the steps you
  took over the time it took to fill the balloon, or over the whole 60
  seconds if you did not fill it. It joins the top five.
- With more, the results rank everyone, each with their face: a full balloon
  first, then by steps.
- Esc pauses it, and so does everyone leaving the camera's view.

![Balloon Pump](docs/90-balloon-pump.png)
![Balloon Pump with three players](docs/93-balloon-pump-group.png)
![Balloon Pump results](docs/94-balloon-pump-group-results.png)

## Hippo Chomp

At the watering hole, your arms are a hippo's jaws. Fruit floats across the
screen: get your open jaws round a piece and snap them shut to eat it.
Everyone in view plays, up to four, each with a hippo in a bathing cap of
their own colour, and whoever eats the most wins.

- Hold your hands apart, one high and one low, like a mouth held open. The
  hippo's top jaw sits on your higher hand and its bottom jaw on your lower
  one. A ring between them shows what a bite would take in. It turns green
  once your hands are far enough apart for the next bite to count: 1.5 times
  the width of your shoulders.
- Bring your hands together, to within 0.7 shoulder widths, and the hippo
  chomps. Every fruit inside the ring is eaten, a point each. A chomp on
  nothing costs nothing.
- You have to open wide again before the next chomp, so clapping fast with
  your hands close together does nothing.
- Everything is measured in your own shoulder widths, so it is the same for
  a child standing far back as for an adult up close. A bite reaches 0.85
  shoulder widths from the middle of the mouth.
- With one player a fruit sets off from one side every 0.8 seconds, and with
  more players more often. It floats across level, at 0.24 of the screen's
  height a second, at about the height of one player's arms: each player's
  in turn. It passes everyone on its way, so anyone can take it.
- A round is 60 seconds, after a count of 3. Nobody new joins once the count
  is over, and someone the camera loses for a moment keeps their score.
- Hands that meet can hide each other from the camera. If it loses a wrist
  while your hands are closing fast and are already less than a shoulder
  width apart, that counts as a chomp too.
- With one player the score is the fruit eaten, and it joins the top five.
  With more, the results rank everyone, each with their face.
- Esc pauses it, and so does everyone leaving the camera's view.

![Hippo Chomp](docs/102-hippo-chomp.png)
![Hippo Chomp with three players](docs/105-hippo-chomp-group.png)

## Red Light Green Light

The playground game, on a rainy crossing. The traffic light is an officer in a
cap and white gloves, whose eyes are in whichever lamp is lit: a thumb up on
green, a finger up on amber, a palm out on red. While it is green, shake, dance
and wave: the harder you move, the faster you score. When it turns red, freeze.
Anyone seen moving loses a heart. Everyone in view plays, up to four. The edges
of the screen glow in the light's colour too, so nobody has to look at the
officer to know what it is.

- **Green.** A meter under each player's head shows how hard they are
  shaking, with the points a second it is paying. A full meter pays 40 a
  second, half a meter half that, and standing there nothing. It fills when
  the body moves at 4 of its own shoulder widths a second, taking the average
  of its six fastest joints. So legs out of view cost nothing, and shaking
  all over beats waving one hand.
- **Amber** comes before every red light, for 0.9 seconds at first and 0.5 by
  the end. Shaking still pays, if you dare.
- **Red.** You have 0.9 seconds to stop: a white ring round your head runs
  out as they do. Then you are watched, for 1.5 to 2.5 seconds at first and 2
  to 4 by the end. Hold still and you frost over. Move, and it buzzes, says
  who it was, and takes one heart. A red light never takes more than one from
  the same player.
- Each light lasts a different time, picked at random, so there is no
  counting them. Green lasts 3.5 to 7 seconds at first and 1.8 to 6 by the
  end. A round is 60 seconds, after a count of 3, and always ends on green.
- Lose your third heart and you are out, but keep your points. The round ends
  early if everyone is out. On Kids there are 5 hearts and nobody goes out:
  after the fifth, each slip costs 50 points instead.
- Every heart you still have at the end pays 50 points. Without that, on
  Kids, taking no notice of the lights would score best.
- **Out of view on red:** it costs no heart, since nobody saw you move. But
  if you were gone for more than half a second of the time you should have
  been watched, the next green light pays you nothing until you have been
  back for as long as you were gone. Come back while it is still red and you
  get the usual time to stop before you are watched again. So does everyone
  after a pause.
- With one player the score joins the top five. With more, the results rank
  everyone by points, each with their face.
- Esc pauses it, and so does everyone leaving the camera's view.

![Shaking on green](docs/108-red-light-green.png)
![Frozen on red](docs/110-red-light-red.png)
![Red Light Green Light with three players](docs/114-red-light-group.png)
![A player caught moving](docs/115-red-light-group-caught.png)

### Telling moving from standing still

The camera never says that a body is still. Its joints tremble by a pixel or
two on someone standing like a statue, they drop out and come back, and now
and then one is read in the wrong place.
[games/red-light/src/movement.rs](games/red-light/src/movement.rs) allows for
that:

- Only a new camera frame is a reading, though the game runs up to four times
  as fast as the camera.
- A joint's place is the middle one of three readings in a row, so a single
  misread frame is never seen.
- Its speed is how far it is from where it was 0.15 seconds before, less 0.05
  shoulder widths for the tremble.
- A joint out of view for more than 0.12 seconds, or one that leaps further
  than an arm can move, starts afresh. Coming back is not a movement.
- Four joints or more, all faster than 1 shoulder width a second, are someone
  moving, and 0.25 seconds of that costs a heart. One leap looks like
  movement for 0.15 seconds, which is too short. Fewer joints, as in a wave
  of one arm, have to go half as fast again and keep it up for twice as long.
- Shoulders look narrow on someone who turns, which would make every tremble
  look large. So the width that everything is measured in goes by the length
  of the back as well, shrinks slowly, and stays as it is during a red light.
- The camera and the measuring run about 0.3 seconds late. That is added to
  the time to stop, so the 0.9 seconds are the player's own.

## Dance Routine

A dance to a song of your choosing, on a record player as big as a stage. Toy
dancers, each in a pose to come, ride the record round, one hop on every beat,
and reach the ring of light at the front on a downbeat. Be in the pose when it
lands. Everyone in view dances, up to four, and is up on the big screen.

The song is the sound of any YouTube video you paste a link to. Without one,
there is a tune that the app makes itself, which needs nothing installed.

![A dancer, two beats before the next pose lands](docs/123-dance.png)

### Adding a song

Adding songs needs two programs that do not come with Motion Arcade. Install
them once, with [Homebrew](https://brew.sh):

```bash
brew install yt-dlp ffmpeg
```

Then, on the game's start screen, which is for a grown-up with a mouse and a
keyboard:

1. In a browser, copy the link to a YouTube video.
2. Press Cmd+V, or click PASTE THE LINK. The screen shows how far it has got:
   fetching the sound, getting it ready, listening for the beat. CANCEL gives
   up. If something goes wrong it says what, and what to do.
3. Click HEAR IT. The song plays with a click on every beat and a higher one
   on the first of each bar, and lights flash with them. A click on the
   picture of the song plays it from there. The blue part is what a round
   uses.
4. If the clicks do not fit, put them right. What you change is kept with the
   song.
   - TAP ALONG is the surest: tap Space, T or the big button on every beat,
     beginning on the first beat of a bar. Eight taps are enough and 16 are
     the most it takes.
   - HALF SPEED and DOUBLE SPEED, when it clicks twice as fast or half as
     fast as you would tap your foot.
   - MOVE THE 1, when the high click is on the wrong beat of the bar.
   - EARLIER and LATER move every click by 0.02 seconds.
   - 3 IN A BAR, for a waltz.
   - LISTEN AGAIN forgets all that and has the app find the beat afresh.
5. Press Return, or click START.

![The start screen with a song whose beat was hard to find](docs/120-dance-setup-song.png)

A song is fetched once. After that it is in the list, newest first, and plays
without a network. A video must be between 30 seconds and 10 minutes long.

**This is for your own use, on your own Mac.** YouTube's terms do not allow
downloading a video, or its sound, where YouTube offers no download button.
Whether to do it is up to you. Nothing is fetched until you paste a link, and
no song comes with the app.

Songs are kept in `~/Library/Application Support/MotionArcade/songs/`, a
folder for each, named by the video's id. `sound.wav` in it is the sound,
about 11 MB a minute, and `song.txt` its title and its beats. To remove a
song, delete its folder.

If YouTube refuses to give a song that plays in a browser, yt-dlp has most
likely fallen behind a change at YouTube: `brew upgrade yt-dlp` is the cure.

Titles are shown in capitals, in most alphabets: accented letters, Greek,
Cyrillic, Japanese, Chinese and Korean are all there. Emoji are left out, and
so are scripts such as Arabic and Thai, whose letters join up or stack.

### The round

- **The dance** is made of phrases of four poses, as long as phrases of the
  song. A few new poses are shown, danced AGAIN!, a few more are shown, and
  then they come ALL TOGETHER! It ends with a BIG FINISH! The same song on
  the same difficulty always gets the same dance, so it can be learnt.
- **The poses** are Pose Match's, all but Superhero. On Advanced any letter of
  the alphabet can come up, on Normal any but B, which is a balance, and on
  Kids the plainest: F, I, L, T, U, V, W, X and Y.
- **Pose to pose** is a whole number of bars: 1, 2 or 4, the fewest that
  leave 1.8 seconds. So a fast song is not a harder one. A round is up to 105
  seconds of the song, from where it gets going, to the last pose. Then the
  music fades out over 3 more.
- There are at least 6 seconds of music before the first pose, for everyone
  to find a place. Players are numbered from the left as it lands. Anyone who
  comes into view during the first four poses joins in.
- **The count.** The next dancer is the brightest one, and its pose is named
  along the front, as soon as the last pose is over. Through the last bar the
  ring of light fills, and 3, 2, 1 are shown and ticked on the beats before it
  lands. A clap sounds on the beat. A pose is in sight for the 8 beats before
  its own, and its dancer is the same colour every time it comes round.
- **In time** is within 0.14 seconds of the beat. A pose also counts, for
  less, if you get to it up to 0.6 seconds late, or were in it until 0.28
  seconds before. A green ring round your head says that you have it.
- **How close** a pose must be is as in [Pose Match](#pose-match), and it
  must be held for 0.2 seconds, or somebody waving their arms about would be
  given poses as they went through them.
- **Points.** Every pose in time and exact makes 5000, whatever the song. Any
  pose that counts gets at least 35% of what it is worth, how close it is
  adds up to 35% and its timing up to 30%. Each pose in a row makes the next
  worth 5% more, up to ten. The word for it is NICE, GROOVY or, for one both
  close and in time, DAZZLING.
- **A miss costs nothing** but the streak, and nobody goes out. Standing
  still scores nothing.
- **Legs.** The first poses use the arms only. Poses that use the legs come
  later, and only while the camera has everyone's feet in view; otherwise an
  arm pose takes their place.
- With one player the score joins the top five, and the results say how long
  before or after the beat you got to the poses. With more, the results rank
  everyone. Somebody who only walked past is not counted.
- Esc pauses the round and the music, and so does everyone leaving the
  camera's view. Both carry on from the same place.

![A pose hit in time](docs/124-dance-hit.png)
![Four dancers: one in time, one late, one sloppy and one who stands still](docs/126-dance-group.png)

### How it stays in time

- The app plays the song through its own mixer, and the game goes by the
  sample that is being heard, not by a clock. The sound card says how long a
  sample takes to come out, and that is allowed for.
- The clicks, the count and the claps start on the very sample of their beat.
  In the scripted rounds they are at most 0.1 milliseconds from it.
- What the camera shows happened a moment ago. A pose is judged against where
  the song was then, using the delay the app measures (see
  [How it deals with camera delay](#how-it-deals-with-camera-delay)), up to
  0.25 seconds.
- The time a screen takes to show a picture is taken to be 0.025 seconds, a
  guess. Bluetooth speakers and headphones may add a delay that they do not
  tell the Mac about. EARLIER and LATER make up for either.

### Finding the beat

[src/music/beats.rs](src/music/beats.rs) listens for sounds that begin,
low, middle and high, and looks for the steady pulse and the bar that explain
most of them. A song of three minutes takes about a second.

It is not always right. It was tried on songs made up by a program, in seven
styles, where the true beats are known:

| Songs of 75 seconds it was not tuned on | Right |
| --- | --- |
| Tempo, or half or double of it | 77 of 77 |
| Tempo itself | 58 of 77 |
| Beats (within 0.07 seconds) and the first of the bar | 56 of 77 |
| The same, leaving out syncopated funk | 55 of 66 |

- Beats it finds are within 0.01 seconds.
- Half or double speed is the usual mistake, and it does not know when it has
  made it. The dance still fits the music; press HALF SPEED or DOUBLE SPEED
  if the clicks feel wrong.
- Funk that avoids the beat fools it: 1 of 11 were right. A long quiet
  opening can too. It gives a warning when it is unsure, but gave none for
  half of the songs whose beats it had altogether wrong. Tapping along put
  right all five of those it was tried on.
- Real songs have singing, mistakes and changes of speed that these do not.
  On three real recordings it found a steady, likely tempo, but nobody has
  checked those beats by ear.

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
higher. In Open Wide food crunches and something gross gets a low groan, and
in Jump Rope and Hurdles each jump in a run is a note higher than the last.
In Chop Chop each chop knocks on the board and a finished carrot rings, and in
Balloon Pump each step puffs, on a note that climbs as the balloon fills. In
Drum Roll the left drum thuds, the right one cracks, and the gong crashes
every 25 beats. In Hippo Chomp the jaws clack shut, and each fruit eaten
plays a rising note. Red Light Green Light plays a dance tune on green, louder
the harder anyone shakes. On red it stops with a screech of brakes and leaves
only a heartbeat, and a buzzer sounds from the side of whoever moved. Dance
Routine counts each pose in with three ticks and claps as it lands.

The one exception is a song that you add to Dance Routine. That game's own
tune, a little over two minutes of drums, bass, chords and melody, is
synthesised too, from a score in [src/music/tune.rs](src/music/tune.rs). Songs
and sounds go through the same mixer: sounds are fitted into the room that the
song leaves, so the two together never clip, and M silences both.

The design document names the `kira` crate for audio. This uses `cpal`, a
smaller library that only opens the sound output. Songs are turned into plain
samples by ffmpeg before the app reads them, so nothing needs decoding.

## Fists, chops and assumed hands

The camera reads an open hand facing it well. It reads a fist badly, and a
hand seen edge-on, as in a chop, often not at all. Children seldom hold an
open palm up to a screen, and the games want to know where a hand is, not
what shape it is in. So a hand's place is taken from whatever says most
surely where it is:

1. Its palm and fingertips, when the camera reads them.
2. Its knuckles or its wrist, which stay in view when the fingers fold into
   a fist. The cursor stays on the palm: where the palm sits from the wrist
   was learned while both were in view.
3. Its forearm, when the camera reads nothing of the hand itself. A game
   played with hands has every body in view tracked as well. A wrist with no
   hand read near it gets an assumed hand: a fifth of the forearm's length
   past the wrist, along the line from the elbow, or at the wrist when the
   elbow is out of view.

A hand keeps the same cursor as it passes from one to another, so a chop that
blurs out halfway down is one stroke, not a hand lost and another found.
While the camera reads a hand, the app learns where its palm sits from the
end of the arm, and uses that when the hand has to be assumed, so the cursor
does not jump as the reading comes and goes.

- An arm gets one hand. A hand read within reach of a wrist (0.6 forearm
  lengths, or half the width of the shoulders) is that arm's hand, and no
  second one is assumed there.
- A hand that has only ever been assumed appears once its arm has been in
  view for 3 camera frames, a tenth of a second, so an arm misread for one
  frame does not flash a hand on screen.
- An assumed hand has a place and no fingers. It makes no gesture, so it
  pops nothing in Bubble Pop's Color match, and in Bubble Pop it pops with
  its middle only. Its size, which says how near the camera it is, is a
  guess from the forearm and the shoulders.
- Open Wide is not played with hands, says so in its manifest, and gets none
  of this.

The app's closing log says how often each happened: `Hands: read in 180 of
240 camera frames. One was placed from its arm in 35.` Press `` ` `` in a
game to see the same counts as they grow.

Hippo Chomp, Pose Match and the other body games read wrists straight from
body tracking, and always have.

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
face = false

[display]
camera_layer = "dim"
```

`hands = false` says the game is not played with hands. Hands are tracked all
the same, but the app does not track bodies to place the hands it cannot
read (see [Fists, chops and assumed hands](#fists-chops-and-assumed-hands)).

`body = true` asks the app to track whole bodies as well as hands and pass
them on. The game then gets every body in view in `Input::bodies`: 14 joints each (nose, neck, shoulders, elbows, wrists, hips,
knees and ankles) in screen pixels, mirrored like the camera picture, with an
id that stays the same while that person stays in view. A game can also ask
for bodies from its code, with `Game::wants_bodies`.

`face = true` asks for faces in the same way (`Game::wants_faces` from code).
The game gets every face in view in `Input::faces`: where its middle and its
mouth are in screen pixels, its radius (half the height of the face), how
wide the mouth is, and how far open, as the gap between the lips divided by
the mouth's width: near 0 when shut, 0.3 and up when wide open.

For a game that tracks bodies or faces, anyone in view counts as present when
the app decides whether to pause.

The app looks for packages in three places, in this order:

1. inside itself, in `Contents/Resources/games`, where `run.sh` puts the
   seventeen built-in games;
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

A few more pieces the built-in games use:

- Besides flat shapes, `Shapes` draws light and material: `glow` and `shine`
  for soft shadow and light, `ball` and `rod` for lit solids, `surface` for
  wood, dirt and grass, also on ground seen at an angle, and `title` for big
  letters. `ui` has the pieces the app's own screens are made of: `panel`,
  `candy` (a glossy slab), `meter`, `figures`, `veil` and `game_name`.
- `arcade_sdk::art` is for anything richer. A sheet of pictures is a shader
  that describes solid shapes and what they are made of. The app turns it into
  a texture once, and from then on `g.sprite(&SHEET, cell, ..)` draws a picture
  from it for the cost of one rectangle. `games/hurdles/src/farm.wgsl` is an
  example. A sheet made with `Art::scene` can also look at its shapes through
  a camera, with lamps, shadows and reflections: that is how the scene behind
  a game is made, as in `games/catch/src/kitchen.wgsl`. Two pictures that
  overlap on a sheet do not compile. `arcade-check` fails if a sheet has a mistake in it and says on
  which line; in the app the pictures are left out and the log says so.
  macOS can also give up on part of a sheet when the graphics chip is too busy,
  which shows as a pink square and which wgpu does not report. So the app counts
  the texels it draws, and makes a sheet that comes out short again, up to three
  times. The log says when it does.
- `arcade_sdk::effects` has what several games draw over a scene: `backdrop`,
  which puts the scene there, `ribbon`, `splash` and `sparks`. `ui::callout`
  and `ui::points` are the raised lettering, `ui::score_panel` the score, and
  `ui::mirror` shows the players themselves when a scene covers the camera
  picture. `ui::Inset` is the whole camera picture, small, for a scene with a
  frame or a screen to put it in: it also says where a body, a head or any
  other place in the camera picture is in the small one.
- A game that two can play says so in its manifest, with
  `players = { min = 1, max = 2 }`. The app then counts the faces in view on
  its start and results screens and hands the number of players in
  `input.players`. `Shell::new(..).for_one_or_two()` shows that number on the
  start screen; a game with its own start screen calls `ui::players_line`.
- `g.camera_disc((x, y, r), cx, cy, r2)` draws a round piece of the camera
  picture somewhere else on screen: the piece centred on (`x`, `y`), shown
  centred on (`cx`, `cy`). It is how a player's face gets beside their score.
  With no camera picture nothing is drawn, so draw a stand-in first.
- `arcade_sdk::party` keeps a seat for each of up to four people (bodies or
  faces), numbered from the left, that outlasts the tracker losing someone
  for a moment, and draws their pictures, tags and score rows.
  `Roster::seat_bodies` seats the bodies in view, and `people_line` tells the
  start screen how many people the camera sees.
- `ui::count_down` runs the count of three before a round, ticks included.
- `arcade_sdk::poses` has the 53 whole-body poses, `judge`, which says how
  close a body is to one and whether it matches at a difficulty level,
  `follows`, which says whether one can be asked for straight after another,
  and `between`, for moving from one to another. `arcade_sdk::figure::Figure` is a
  jointed figure that shows any of them: a marble statue, or a vinyl toy in
  the colours you give it.
- `arcade_sdk::jump::Jumper` reads jumps from a body's shoulders, and
  `arcade_sdk::steps::Stepper` counts steps run on the spot, from the knees
  or the bounce of the shoulders.
- `arcade_sdk::strokes::Strokes` reads quick downward strokes of a hand, for
  a chop or a hit on a drum. It carries on with a hand the camera lost for a
  moment in the middle of a swing.
- `arcade_sdk::music` has the songs the app can play. A game asks for one with
  `out.ask(..)`: to fetch, load, play or stop it, or to use other beats for
  it. It reads the list, the beats and the place being heard in
  `input.music`. `out.cue(at, sfx)` starts a sound on the very sample at which
  the song reaches a time, and `input.pasted` is what was pasted. The app
  holds the music while a round is paused and stops it when the game is left.
- `arcade_sdk::Button` is a menu button for a game with menus of its own.
  Place it, call `update` every frame, and it returns true on the frame it is
  clicked. `ui::Shell` already has START, PLAY AGAIN and LIBRARY. Give a
  button a key as well; no button is pressed by hand.

## The look

There are no picture files and no font file in the app. Everything is drawn by
code, lit from the upper left:

- Text is the system's rounded font. When the app starts it draws each letter
  once into a texture that keeps how far every point is from the letter's
  edge, so letters stay sharp at any size and can have outlines and shadows.
- Fruit, wood, animals and scenery are sheets of pictures: solid shapes
  described in a shader, which the graphics chip turns into a texture the first
  time they are needed. For a game's whole scene that takes up to 2 seconds,
  while its start screen is showing. It is done a piece at a time on a thread
  of its own. Until it is done those pictures are missing, and the screen is
  drawn less often: one or two dozen frames take longer than a sixtieth of a
  second, up to about 40 milliseconds.
- The library is a cabinet of shadow boxes on shelves, with each game's own
  picture inside its box.

Every game has a theme of its own:

| Game | Where it is |
| --- | --- |
| Blade Rush | A fruit stall at a night market |
| Bubble Pop | An overfull bath |
| Volleyball | A beach, with a crab for a referee |
| Catch | A jam kitchen |
| Goalie | A frozen lake, against penguins |
| Whack-a-Mole | A golf green |
| Pose Match | A sculpture gallery after hours |
| Dodge | A temple full of traps |
| Open Wide | A neon diner |
| Jump Rope | The savanna, with giraffes on the rope |
| Hurdles | A farm at sunset |
| Chop Chop | A restaurant for rabbits |
| Drum Roll | On top of the clouds, at night |
| Balloon Pump | The edge of a canyon |
| Hippo Chomp | A watering hole |
| Red Light Green Light | A city crossing in the rain |
| Dance Routine | A stage the size of a record player |

The mockups they were built from are in [looks/](looks): open
[looks/index.html](looks/index.html) for each beside how its game looked
before, with two more for Hurdles that were not built. They are drawn by the
app's own renderer. `looks/make.sh` draws the three for Hurdles again; the
others' scenes are in the games now. It needs ffmpeg, to write the PNGs.

A frame on a 2880 by 1800 screen takes the graphics chip of an Apple Silicon
Mac 1.6 milliseconds at the middle of the range and 2.8 at most, of the 8.3
there are at 120 frames a second. That was measured on one Mac, without the
camera picture.

## Checking it without a camera

```bash
cargo run --release -p arcade-check -- runs/check --packages target/games
```

This plays scripted rounds of every game with stand-in hands (and stand-in
bodies and faces for the games that use them), with no window,
camera or sound card: one-player rounds, two-player rounds, rounds for three,
the count of players and the pause screens. It saves pictures (BMP files) of each screen and a sound
recording (WAV file) of each round, which you can listen to. Where Pose Match
and Dance Routine show the camera picture, it is of a plain room with a toy
standing in for each player. It fails if a
stand-in hand scores nothing, a round never ends, a round's sound is silent or
clips, a hand resting on a button presses it, an open hand held still pauses a
round, a second face in view does not make it a two-player round, the quicker of two scripted
players does not win, or a spike ball ever appears in Blade Rush's Just fruit
mode.

Red Light Green Light's stand-ins are filmed by a stand-in camera with a real
one's faults: 30 pictures a second, 0.11 seconds late, joints that tremble,
drop out and are misread. On every level it fails if a lively dancer does not
outscore a lazy one, if either loses a heart though they freeze on red, if
someone who never freezes keeps one, or if ignoring the lights pays better
than minding them.

Dance Routine is played to the app's own tune, with the real music code and
mixer, and needs no network, no yt-dlp and no ffmpeg. The same music is mixed
with and without its clicks, and the two compared, to measure where every
click, count and clap falls. It fails if one is more than 0.002 seconds from
its beat, if a pose lands anywhere but on its downbeat, if the song moves on
while a round is paused, or if four dancers, one in time, one late, one sloppy
and one standing still, do not finish in that order with nothing for the last.

It then plays every one-player round again on Kids and on Advanced with the
same stand-ins, without saving pictures or sound. The stand-ins were written
for Normal, so there each only has to score and its round has to end. The
lines it prints show how the levels compare: the stand-in hand in Blade Rush
cuts about 70 fruit on Kids, 260 on Normal and 350 on Advanced.

While you work on one game, `--only` plays just the rounds you name, in a few
seconds:

```bash
target/release/arcade-check runs/check --only dodge,open-wide
```

It takes game ids, and `library` and `two-players` for the checks that are not
one game's.

With `--packages` it also loads every package in that folder the way the app
does and plays a little of each through its library, turning to the second
page and picking a game there, and has the packed Dance Routine play its
music. Then it checks that
packages the app must not run are turned away: one made for another SDK, one
holding another game's library, one whose library is not a library, and one
with an unreadable manifest. Pack the games first with
`target/release/arcade pack blade-rush`, and so on.

```bash
cargo test --release --workspace
```

This runs the unit tests: each game's rules for one and two players, the pause
rules, which hands belong to which player, counting the players from the
faces in view, seats for up to four people, reading a jump from the
shoulders, counting steps run on the spot, telling moving from standing still
with a trembling camera, reading a downward stroke of a hand, judging a body
against each pose, a made-up child who copies every pose badly and people who
are not copying it at all, reading a mouth from its lips, the motion grid, the
manifest reader, the library screen, gestures read from hand shapes, following
a fist by its knuckles and a chopping hand by its forearm, the sound
synthesiser, finding the beat of made-up songs, playing a song and holding it,
fetching one with stand-ins for yt-dlp and ffmpeg and leaving neither running,
what a dance is made of, and the simulated noisy hand.

To see how well the beat is found, style by style:

```bash
cargo test --release -p motion-arcade beats -- --nocapture
```

To see how forgiving Pose Match is, pose by pose and level by level, after
changing its numbers:

```bash
cargo test --release -p pose-match -- --ignored --nocapture
```

To play the same rounds on the screen of an iPhone or iPad, worked by touch,
add `--screen iphone`, `--screen ipad` or `--screen ipad-large`. It goes with
`--only`, which plays just the games named:

```bash
cargo run --release -p arcade-check -- runs/iphone --only blade-rush,pause --screen iphone
```

## Filming the games

To film a few seconds of a game, for the clips in the
[README at the top of the repository](../README.md#gameplay):

```bash
./film.sh dodge open-wide
```

With no names it films all seventeen, in about a minute, into
`docs/play/`. It needs ffmpeg and img2webp, to make the clips
(`brew install ffmpeg webp`). They are the scripted rounds again, drawn as the
app draws them, with a camera picture of a plain room behind: a toy stands in it
for each player, with its hands, body or mouth where the stand-in's are. Which
seconds of which round are filmed is set in `CLIPS`, at the top of
`check/src/film.rs`.

## What is here

| Folder or file | What it does |
| --- | --- |
| `src/` | The app (the host). It has no games in it |
| `src/app.rs` | Window, frame loop, keys, switching between screens, hot reload |
| `src/packages.rs` | Finds game packages, checks their fingerprints, loads them |
| `src/library.rs` | The screen where you pick a game |
| `src/pause.rs` | Pausing when players step away or Esc is pressed |
| `src/players.rs` | How many players there are, from the faces in view; which hands belong to which player, and which to ignore |
| `src/faces.rs` | Gives each face in view an id that stays the same, and reads how far open its mouth is |
| `src/motion.rs` | The motion grid |
| `src/bodies.rs` | Gives each body in view an id that stays the same from frame to frame |
| `src/capture.rs` | Camera and Apple Vision hand, body and face tracking (hands from the M0 spike) |
| `src/tracker.rs` | Smooths and predicts a fingertip or palm into a cursor; places a hand from its knuckles, wrist or forearm when the fingers cannot be read; reads gestures |
| `src/ios.rs` | What only the iPhone and iPad app needs: its window, how much of the screen is covered, and keeping the screen on |
| `src/stand_in.rs` | The player that follows a finger in the iOS simulator |
| `src/render.rs`, `src/shapes.wgsl` | Draws the camera picture, a game's shapes, and cut-outs of the camera picture on the GPU |
| `src/lettering.rs` | Makes the texture of letters from the system's font |
| `src/art.rs`, `src/noise.rs` | Makes games' sheets of pictures, and the roughness of wood, dirt and grass |
| `src/audio.rs` | Synthesises and plays sound, and mixes it with the music |
| `src/music/` | The music for Dance Routine: fetching a song (`fetch.rs`), keeping it (`songs.rs`), finding its beat (`beats.rs`), playing it (`player.rs`), the app's own tune (`tune.rs`), and doing what a game asks (`jukebox.rs`) |
| `src/clipboard.rs` | Reads the clipboard when something is pasted |
| `sdk/` | `arcade-sdk`, what a game is built against: input, shapes, sounds, the shared screens, seats for several players, the poses and how they are judged, jump, step and stroke reading, songs and their beats, the fruit drawings, the manifest reader and the export line |
| `games/` | The seventeen built-in games, one crate each, with their manifests |
| `ios/` | The iPhone and iPad app: the list of games linked into it (`src/lib.rs`), the Xcode project, and its icon, which `draw-icon.sh` draws |
| `cli/` | The `arcade` tool and the template for a new game |
| `looks/` | Mockups of how every game could look, and what draws them. Not part of the app |
| `check/` | `arcade-check`, the scripted test rounds: `src/main.rs` has the list of what is run and the rounds of the games played with the body or the face, `src/hands.rs` the hand games, `src/dance.rs` Dance Routine and its music, `src/host.rs` the library, pausing and packages, `src/film.rs` the filming of clips, and `src/stage.rs` what they all use |
| `setup.sh` | Checks the machine, builds everything and runs every check |
| `run.sh` | Builds the app with its games inside, and starts it |
| `film.sh` | Films the clips of the games in the README at the top of the repository |

## Not tried with real hands

Everything on this page was checked by unit tests, by scripted rounds with
stand-in hands, and by running the real app with nobody in front of the camera
(it starts every game from its package and drops no frames). Hardly any
of it has been played by a person yet. In particular:

- Buttons are pressed with the mouse only. That was checked by scripted
  clicks on the buttons, not with a real mouse in the app's window.
- Every number that Kids and Advanced change is set by reasoning, and no
  child has played Kids. The stand-in hands show that each level can be
  played and that Kids has less going on than Normal, not that it feels
  right for a five-year-old or that Advanced is fair.
- Pose Match was made more forgiving after it proved too strict in play, but
  no child has tried it since. Its limits were set with a made-up child: one
  who copies every pose with two limbs 35 to 45 degrees out and the rest up
  to 30 out, sways, jitters and loses a wrist now and then. Before, that
  child got 1 pose in 100 on Kids and none on Normal; now it gets 97 in 100
  on Kids, 93 on Normal and 4 on Advanced. A real child may be out in other
  ways.
- Standing with arms at the sides, or held up to 20 degrees out, matched
  nothing in 100 tries at each pose on each level. Hands on hips,
  Superhero and Penguin are so near to it, though, that they ask for more than
  the rest: an arm left hanging fails them, and on Kids the made-up child gets
  the first two only two times in three and Penguin three times in four.
  Somebody waiting with their hands on their hips and elbows wide is now and
  then given Robot, Wave hello or Teapot, mostly on Kids.
  Somebody scratching their head with an elbow out is given Wave hello about
  one time in three on Kids and one in five on Normal, and Salute and the
  letter P, which it is.
- Some poses in Pose Match accept each other, since only the one on screen
  is judged. An arm pose is matched by the same arms over any legs: a Star
  is a letter T. On every level these pairs count as each other: I or V and
  Arms up, V and Y, U and Muscles, W and Jazz hands, P and Salute, F and C, G
  and S. On Kids and Normal so do Hands on head and O or M, J and One out one
  up, and D and G or S, and on Kids a few more. So do leg poses whose arms are
  the same or nearly so, such as Star and Side lunge, or Q and Ballerina.
  Neither game asks for one straight after the other.
- Twelve of the poses were taken from a chart of people's stances: Wave hello,
  Salute, Teapot, Jazz hands, Superhero, Superstar, Crown, Stork, Airplane,
  Ballerina, Charleston and This way. Only stand-in bodies have struck them.
  Crossed legs and sitting were left out: from the front the camera easily
  takes one crossed leg for the other, and players may have no chair.
- Every letter but Y, T, L, O and X, and Flamingo, were added to Pose Match
  without anyone striking them. Since then the app has been open on it for
  one short go of under four minutes on Normal, with up to two people in view,
  and the letters that came up worked. Which ones those were was not noted,
  so any one of them may still be untried. C, D, E, F, G, M, N, S and Z ask for bent arms
  that a flat picture may read badly, B, K and Flamingo are balances, and A's
  arms are only 27 degrees from Arms up, so it is told apart by the feet. N, S
  and Z are the most awkward to copy.
- Placing a hand from its knuckles, wrist or forearm has only been tried
  with made-up camera frames. Nobody has made a fist or chopped in front of
  it. Not known: how much of a fist the camera really reads; how far body
  tracking's wrist is from hand tracking's; whether a fifth of the forearm
  is the right place; whether an arm hanging at someone's side, or the arms
  of whoever is at the Mac, put hands on screen that get in the way; and
  whether one real hand ever shows as two. In the real app, with nobody in
  view, a hand game with body tracking added still tracked 240 of 240
  camera frames with a delay of 54 ms, against 56 ms without.
- How much movement pops a bubble is a guess.
- In Pose Match and Dance Routine players see themselves in about half and a
  bit less than half of the screen's width. Whether that is large enough to
  copy a pose by from across a room, whether the dancers coming round the
  record say soon enough which pose is next, and whether a dancer at the front
  hides too much of someone in the middle, nobody has tried.
- The scenes round Blade Rush, Bubble Pop, Volleyball, Catch, Goalie and
  Whack-a-Mole have only been looked at in still pictures, most of them over a
  plain background instead of a real room. Whether everything you play with
  stands out from the scene and your own room while it moves, and whether the
  small mirror in Goalie is enough to see yourself by, nobody has tried.
- With no check before a round, nothing tells a player they are too near,
  too far or in the dark; the start screens only say how many hands or
  people are in view. Bystanders' hands are no longer told from players'
  by size: each player just keeps their two nearest.
- Counting the players from the faces in view has only been tried with a
  scripted count. Nobody has checked that two children side by side are both
  found. Any second face in view for half a second makes a hand game a
  two-player round, so a parent watching from behind would too; key T swaps
  it back. The half second and the 2 seconds are set by reasoning.
- Goalie's 60-second round on Kids, and the 26 or so shots in it, are set by
  reasoning.
- The view down the track in Hurdles has only been looked at in still
  pictures. A hurdle grows quickly over its last stretch, and nobody knows
  yet whether the moment it reaches the runner is easy to judge.
- Chop Chop and Drum Roll have only been played by stand-in hands. The camera
  sees about 30 pictures a second and the app smooths what it sees, so a fast
  chop or hit may read as shorter than it was, or the hand may be lost for
  longer than the 0.3 seconds allowed for. How far a hand must move, and the
  0.35 seconds, are set by reasoning. A wave, or a hand dropping out of view,
  may count as a chop or a beat. Drumming fast with small movements, as on a
  real drum, will probably not count: it wants big swings.
- Nobody has heard Drum Roll's drums. Seven or more beats a second, each two
  sounds, may come out as a blur.
- Balloon Pump has only been played by stand-in bodies. Whether real running
  on the spot is counted step for step is not known. A laptop's camera
  rarely sees knees, a gentle jog may bounce the shoulders by less than 0.05
  shoulder widths, a fast one may be too quick for 30 pictures a second, and
  swaying or nodding may count as steps. 50 steps may be too many or too
  few.
- Hippo Chomp has only been played by stand-in bodies. Nobody knows yet how
  well the camera follows two wrists held out in front of a body, or how
  often it loses them as the hands meet. Counting wrists lost while closing
  fast as a chomp is a guess at that. A clap in passing, or arms dropped to
  the sides and lifted again, may count as a chomp. How far apart is "open",
  how near is "shut", the reach of a bite and the fruit's speed are set by
  reasoning. Fruit floats level with one player's arms in turn, so a small
  child beside an adult may find some of it out of reach.
- Red Light Green Light has only been played by stand-in bodies. How much a
  real body's joints tremble on this camera has not been measured. The
  stand-ins' tremble by a fiftieth of a shoulder width, a guess, and keep
  every heart at twice that. If a real camera is much worse, people who stand
  still will be caught; if it loses fast hands, wild shaking will score less
  than it should. How fast is "moving", the 0.9 seconds to stop and how hard
  one must shake to fill the meter are set by reasoning, and so is all of
  Kids, where it matters most: a small child may take longer than 1.4 seconds
  to stop, or fidget faster than 1.3 shoulder widths a second. On Kids one
  small hop gets away, and hopping does not. Shaking only the head may get
  away on any level. Two people who cross or stand in front of each other may
  be read as one of them moving.
- Dance Routine has never fetched a real song. Fetching was tried with
  stand-ins for yt-dlp and ffmpeg, and the real two were run once on a made-up
  sound file on this Mac with the network shut off. So how the app asks for a
  song and reads the answers has been tried, but YouTube has not been asked for
  one. That is the first thing to try.
- Nobody has danced it. The stand-in dancers know the dance. How well a child
  reads a pose on the board while the music plays, whether a pose every 3 to 6
  seconds on Kids is dull or a rush, whether the figures are large enough from
  across a room, and whether 0.85 seconds late still feels in time are not
  known. A made-up child whose arms are about 20 degrees out, who is 0.3
  seconds late give or take 0.4, and whom the camera sees trembling and now
  and then without a wrist, got all of 102 poses on Kids.
- Somebody going from one real pose to another at random, taking no notice of
  the board, was given 10 poses in 100 on Kids, 6 on Normal and 2 on Advanced.
  Waving the arms round and round got none, and flapping them up and down 3 in
  100 or fewer.
- Whether the music, the clicks and the pictures agree on a real screen with
  real speakers has not been heard or seen by anyone. Neither has the app's
  own tune, or whether songs are loud enough beside the sounds of the game.
- Dance Routine has only been played in the scripted rounds and the tests. It
  has not been started in the real app, not even with nobody in view. Nor has
  it been tried with the lights low, as at a party, which the camera may not
  see well in.
- Nobody has listened to the sounds.
- Volleyball's slow fall and points, and Whack-a-Mole's timings (how long a mole stays up,
  how close the mallet must be, how far it must lift before it can hit the
  same mole again) are set by reasoning, not by play.
- How Pose Match judges now has been tried on stand-in bodies and in that one
  short go. Nobody knows yet whether Vision finds elbows and wrists reliably with several
  people in view, whether 32 degrees on average is right, whether holding
  about still for 0.25 seconds is easy for a child who cannot stop moving,
  or whether a pose such as Hands on head reads well when the hands
  hide behind the head. Its skeletons follow the body tracking with no
  smoothing. The leg poses are the least sure: a laptop camera has to be a
  long way off to see a person's feet, and that a knee lifted towards the
  camera shows as a raised foot is reasoning, not something anyone has seen
  it do.
- Dodge has only been played by stand-in bodies too. Its warning times, fall
  and flight speeds, and how far you must step or duck are set by reasoning.
  The camera sees about 30 pictures a second, a little behind, so a quick
  stone head may seem to hit a player who felt they had moved.

- Open Wide has only been played by stand-in faces. In one 8-second run of
  the real app a face was found in 237 of 238 camera frames and its shut
  mouth read 0.03, with no frames dropped. That is all that is known: an
  open mouth has not been tried, nor how steady the reading is, what it
  makes of a beard, a smile or a face turned aside, or whether 0.18 is the
  right mark for "open". So is how well faces are followed with four people in view, and
  whether the cut-out is framed well on a real face. Press `` ` `` in the
  game to see the number of faces and the widest mouth reading.
- Jump Rope and Hurdles have only been played by stand-in bodies. Nobody has
  jumped in front of them. How far the shoulders must rise, the 0.15 seconds
  of grace, the rope's speeds and the hurdles' spacing are set by reasoning.
  The "usual height" a jump is measured from is where the shoulders have
  mostly been for 2.5 seconds, which may creep up for someone jumping
  without a pause. A nod, a shrug or a step towards the camera may read as a
  jump. The camera's delay is allowed for from the measured figure, up to
  0.2 seconds, and may still make a well-timed jump feel late.

### Hardly tried on a real iPhone or iPad

The app has run on a real iPhone, a 12 Pro with iOS 27.3.1. In the one session
with a log, 145 seconds long, the front camera gave 1280 by 720 at 60 pictures
a second. All 8649 were tracked, with a delay of 48 ms. But only the library
was open, with a hand in view in 35 of them. The person holding it said it
plays well, but there is no record of a game being opened, and no finished
round was saved on the phone. It has never run on a real iPad.

Before that the iPhone and iPad app was run in the simulator: on an iPhone 17 Pro with iOS
26.4, and an iPhone 18 Pro and a 13-inch iPad Pro with iOS 27.3. Every game's
scripted rounds were also played and looked at on those shapes of screen, and
on that of a smaller iPad. What is still not known:

- whether the front camera's picture is the right way up and mirrored both
  ways round the device can be held, and on an iPad at all;
- how well hands, bodies and faces are followed during a game, and how fast:
  games look for bodies and faces as well as hands, which is more work than the
  library is;
- whether the device gets hot or slows down in a long session. The app writes
  its numbers to its log each time it is left;
- whether the camera sees enough from where the device stands, above all for
  the games that need a whole body in view;
- what happens to the sound after a phone call, and with the silent switch on;
- whether the games can be read from across a room on a phone.

## Where it differs from the design document

- The design document is for a Mac app alone. The iPhone and iPad app is an
  addition, and its games are linked in and not loaded as packages.
- The motion grid is worked out on the CPU from the camera picture, not in a
  GPU pass.
- A game's library card picture is drawn by the game's own code. There is no
  `cover.png`. Nor are there texture atlases to load: a game's pictures are
  made on the GPU from shaders in its own code.
- The design document asks for bright flat shapes. The menus, the fruit and
  the games have light, texture and depth.
- The manifest is read by a small reader of its own that understands only the
  parts of TOML shown above.
- The fingerprint includes a hash of the SDK's source as well as its version
  and the compiler's, so any change to the SDK means rebuilding the games.
  `run.sh` does that for the built-in ones.
- A game's code decides how bright the camera picture is behind it from moment
  to moment. Of the manifest's `camera_layer` values only `"off"` changes
  anything. `hands = false` only stops the app tracking bodies to place hands; every
  game gets hand tracking.
- Menus are worked with the mouse and the keyboard. The design document has
  a fingertip held on a target for 0.8 seconds select it, and an open palm
  held still mean "back". Both were built and then taken out: hands that are
  in view to play kept pressing buttons and pausing rounds by accident.
- There is no framing check. Picking a game opens its start screen, the
  hand games count the faces in view there to choose between one player and
  two, and no lanes or hand sizes are recorded, so a bystander's hands are
  not told from a player's by size.
- The hand games take at most two players. The body and face games take up
  to four, who are not enrolled: everyone in view plays.
- Faces are tracked as well as hands and bodies, which the design document
  does not ask for.
- The design document tracks hands by their fingertips alone. Here a hand
  the camera cannot read is placed from its knuckles, its wrist or its
  forearm, and bodies are tracked in every hand game for that.
- Dance Routine fetches the sound of YouTube videos with two programs that the
  owner of the Mac installs. The design document has no music from outside,
  and no game that needs a network. Without them the game plays a tune of the
  app's own, and no other game is affected.
- When a game is hot-reloaded, the old build stays in memory until the app
  quits.
- A crash inside a game ends the app.
- `arcade` has no command to list or remove installed games.
