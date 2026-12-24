# Motion Arcade

A Mac app that runs games you play by moving your hands in front of the
built-in camera: slice fruit, pop bubbles, keep a ball in the air, catch fruit
in a pan of jam, keep goal, and hit moles with a mallet, or dance to a song of
your own choosing. One or two players, and up to four in some games.

![The library screen](motion-arcade/docs/0-library.png)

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

[motion-arcade/README.md](motion-arcade/README.md) has the full instructions,
every game's rules and how to write a new game.

## What is in this repository

| Folder or file | What it is |
| --- | --- |
| [`motion-arcade/`](motion-arcade) | The app, its seventeen games, the SDK games are built against, and the tools |
| [`Design Document`](Design%20Document) | The specification the app is built from |
| [`mockups/`](mockups) | The first designs for the library, game and score screens |
| [`m0-latency-spike/`](m0-latency-spike) | A finished experiment that measured the delay from a hand moving to the screen changing |
| [`CLAUDE.md`](CLAUDE.md) | Setup and working notes for Claude agents |
