# M0 latency spike

A throwaway program for milestone M0 of the Motion Arcade design document. It
answers one question before any platform code is written: how long is it from a
hand moving to the pixels changing?

It opens the built-in camera, runs Apple Vision hand pose on every frame, and
draws the fingertips with wgpu. When an index fingertip crosses the dashed trip
line, the whole screen flashes white.

**Gate from the design doc:** under 80 ms measured, or switch the vision backend
before building more. The goal for v1 is under 60 ms.

## Run it

```sh
./run.sh
```

This builds the program, wraps it in an ad-hoc signed app so macOS can ask for
camera access, and runs it fullscreen. Press Esc to quit. The report prints in
the terminal and is saved with the per-frame numbers in `runs/<date>/`.

Needs Rust 1.87 or newer and Xcode's command line tools. macOS may ask for
camera access again after a rebuild, because an ad-hoc signature changes with
the binary.

| Key | Does |
| --- | --- |
| Esc or Q | Quit and write the report |
| Left / Right | Move the trip line |
| Space | Flash the screen, to check the phone can see it |
| C | Camera layer on or off |
| H | Hide the numbers |

`./run.sh --help` lists the options: a window instead of fullscreen, a time
limit, how many hands Vision looks for, which chip Vision runs on, and how many
frames the display queue may hold.

## Measure the real latency with a phone

The numbers on screen only cover what software can time. The gate is decided by
filming the hand and the screen together at 240 fps.

1. Run `./run.sh` in good light. Bright light shortens the camera's exposure,
   which lowers latency and motion blur.
2. Stand something thin and upright where your finger will pass, about an arm's
   length from the Mac: a pen taped to a box works. Your fingertip must pass
   right next to it, at the same distance from the camera.
3. Find the marker in the camera image on screen, and press Left or Right until
   the dashed line sits on it.
4. Prop a phone where it sees both the marker and the Mac's screen. Set it to
   slow motion at 240 fps. Press Space once to check the flash shows up.
5. Record. Sweep your index finger across the marker 5 to 10 times, at an easy
   pace, with a pause between sweeps.
6. Step through the video. For each sweep, count the frames from the fingertip
   passing the marker to the first frame where the screen turns white.
   One frame is 4.2 ms. Average the sweeps.

The result is the motion-to-photon latency. It is good to about one phone frame
either way. Compare it with 80 ms.

## What the report shows

- **Camera timestamp -> delivered:** from the frame's capture timestamp to the
  program receiving it. This is the camera and macOS, not this program.
- **Vision hand pose:** the time Apple Vision takes on one frame.
- **Tracked -> frame queued:** waiting for the next display frame, plus drawing.
- **Motion-to-photon estimate:** those three, plus half a camera frame (motion
  waits that long on average to be captured) and the display queue. It leaves
  out sensor exposure before the timestamp and the panel's response, so the
  phone measurement will be somewhat higher.

## First results

Measured on 12 Dec 2026 on a MacBook Pro with an M3 Pro, indoors in the
evening. The design doc targets an M4-family MacBook, so these need repeating
there. Each run was 6 to 8 seconds. The phone measurement has not been done.

| Stage | Budget in the doc | Measured (median) |
| --- | --- | --- |
| Camera frame rate at 1280x720 | 30 or 60 fps | 30 fps; no format offers more |
| Camera timestamp -> delivered | 17 to 33 ms | 38 to 62 ms, usually about 50 |
| Vision hand pose, hand in view | 5 to 10 ms | 25 to 33 ms |
| Vision hand pose, no hand | | 8 to 20 ms |
| Tracked -> frame queued | about one 120 Hz frame, 8.3 ms | 6 to 9 ms at 120 fps |
| Camera timestamp -> frame queued | | 70 to 91 ms |
| CPU to build and submit a frame | under 1 ms to update | about 0.9 ms; up to 5 ms when a camera image is uploaded |

**Software estimate of motion-to-photon: about 105 to 125 ms.** That is over the
80 ms gate before the phone has added anything.

What this says about the design:

1. **The camera is the largest cost, and it is 30 fps only.** About 50 ms passes
   between a frame's timestamp and its delivery, and motion waits another 17 ms
   on average to be captured. That is about 67 ms before Vision runs. This
   answers the doc's open question for this Mac: no 60 fps at 720p, or at any
   size.
2. **Vision hand pose takes about 30 ms, three times its budget.** It is the same
   on the Neural Engine (26.5 ms), the GPU (27.1 ms) and the CPU (25.0 ms), so
   choosing the chip does not help. Limiting Vision to one hand was not measured
   with a hand in view.
3. **One queued frame caps fullscreen at 40 fps.** The doc's
   `desired_maximum_frame_latency = 1` gives Metal only two drawables. Fullscreen
   on the 120 Hz display then ran at 40 fps. With 2 it ran at 120 fps, so 2 is
   this spike's default. Windowed, 1 also reached 120 fps.
4. **Rendering is not the problem.** It averaged 120 fps at about 1 ms of CPU per
   frame. Most runs had 0 to 5 late frames in 6 seconds; one windowed run had 45
   of 601. The doc's target of no dropped frames over 10 minutes was not tested.

## What the spike leaves out

- No smoothing or prediction. The doc's tracker predicts hands forward to
  display time, which hides part of this latency. That is M1.
- The camera layer copies pixels on the CPU. The real host shares the buffer
  with the GPU. The copy happens after tracking is published, so it does not
  delay the dots.
- Up to 2 hands by default, where the doc's host tracks up to 6.
