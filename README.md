# Motion Arcade

A Mac app that runs games you play by moving your hands in front of the
built-in camera: slice fruit, pop bubbles, keep a ball in the air, catch fruit
in a pan of jam, keep goal, and hit moles with a mallet, or dance to a song of
your own choosing. One or two players, and up to four in some games.

![Blade Rush being played: a toy player slices fruit out of the air](motion-arcade/docs/play/blade-rush.webp)

That is Blade Rush. The other sixteen games are [further down](#gameplay).

## Set it up and run it

You need a Mac with Apple Silicon, macOS 14 or newer, Apple's command line
tools and Rust 1.87 or newer. Nothing else has to be installed, unless you want
to add your own songs to Dance Routine, which needs yt-dlp and ffmpeg.

```bash
cd motion-arcade && ./setup.sh
```

This checks the machine, builds everything and runs every check that needs no
camera. If something is missing it says what, and how to get it. Then:

```bash
./run.sh
```

The first run asks for camera access. The app opens fullscreen on the library;
`./run.sh --windowed` keeps it in a window.

There is an iPhone and iPad version too, built from the same code with Xcode. It
has been started on a real iPhone, and on an iPad only in Apple's simulator:
[how to build it](motion-arcade/README.md#on-an-iphone-or-ipad).

[motion-arcade/README.md](motion-arcade/README.md) has the full instructions,
every game's rules and how to write a new game.

![The library screen, where you pick a game](motion-arcade/docs/0-library.png)

## Gameplay

These clips are of the real games, drawn by the app itself, but nobody is
playing them: they are scripted rounds with stand-in players. The toys are
where the camera would show you.

<table>
<tr>
<td width="50%" valign="top"><img src="motion-arcade/docs/play/bubble-pop.webp" alt="Bubble Pop being played" width="100%"><br><b>Bubble Pop</b><br>Pop rising bubbles with any part of a hand.</td>
<td width="50%" valign="top"><img src="motion-arcade/docs/play/volleyball.webp" alt="Volleyball being played" width="100%"><br><b>Volleyball</b><br>Keep the balls in the air with your palms.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="motion-arcade/docs/play/catch.webp" alt="Catch being played" width="100%"><br><b>Catch</b><br>Catch falling fruit in a pan of jam.</td>
<td width="50%" valign="top"><img src="motion-arcade/docs/play/goalie.webp" alt="Goalie being played" width="100%"><br><b>Goalie</b><br>Block penguins' shots with both hands.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="motion-arcade/docs/play/whack-a-mole.webp" alt="Whack-a-Mole being played" width="100%"><br><b>Whack-a-Mole</b><br>Hit the moles as they pop up out of a golf green.</td>
<td width="50%" valign="top"><img src="motion-arcade/docs/play/chop-chop.webp" alt="Chop Chop being played" width="100%"><br><b>Chop Chop</b><br>Chop carrots for three hungry rabbits.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="motion-arcade/docs/play/drum-roll.webp" alt="Drum Roll being played" width="100%"><br><b>Drum Roll</b><br>Pound two thunder drums as fast as you can.</td>
<td width="50%" valign="top"><img src="motion-arcade/docs/play/pose-match.webp" alt="Pose Match being played" width="100%"><br><b>Pose Match</b><br>Copy the statue before anyone else does.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="motion-arcade/docs/play/dance-routine.webp" alt="Dance Routine being played" width="100%"><br><b>Dance Routine</b><br>Strike each pose on the beat of a song.</td>
<td width="50%" valign="top"><img src="motion-arcade/docs/play/dodge.webp" alt="Dodge being played" width="100%"><br><b>Dodge</b><br>Step aside from stone heads and duck under logs.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="motion-arcade/docs/play/jump-rope.webp" alt="Jump Rope being played" width="100%"><br><b>Jump Rope</b><br>Jump each time the vine sweeps the floor.</td>
<td width="50%" valign="top"><img src="motion-arcade/docs/play/hurdles.webp" alt="Hurdles being played" width="100%"><br><b>Hurdles</b><br>Jump on the spot to send your runner over the gates.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="motion-arcade/docs/play/balloon-pump.webp" alt="Balloon Pump being played" width="100%"><br><b>Balloon Pump</b><br>Run on the spot to pump up your balloon.</td>
<td width="50%" valign="top"><img src="motion-arcade/docs/play/hippo-chomp.webp" alt="Hippo Chomp being played" width="100%"><br><b>Hippo Chomp</b><br>Your arms are a hippo's jaws. Snap them shut on fruit.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="motion-arcade/docs/play/open-wide.webp" alt="Open Wide being played" width="100%"><br><b>Open Wide</b><br>Catch falling food in your mouth, and nothing gross.</td>
<td width="50%" valign="top"><img src="motion-arcade/docs/play/red-light.webp" alt="Red Light Green Light being played" width="100%"><br><b>Red Light Green Light</b><br>Shake on green, freeze on red.</td>
</tr>
</table>

`motion-arcade/film.sh` films them again.

## What is in this repository

| Folder or file | What it is |
| --- | --- |
| [`motion-arcade/`](motion-arcade) | The app, its seventeen games, the SDK games are built against, and the tools |
| [`Design Document`](Design%20Document) | The specification the app is built from |
| [`mockups/`](mockups) | The first designs for the library, game and score screens |
| [`m0-latency-spike/`](m0-latency-spike) | A finished experiment that measured the delay from a hand moving to the screen changing |
| [`CLAUDE.md`](CLAUDE.md) | Setup and working notes for Claude agents |
