# Spike bd-p2.36.1: measure the party setup

Throwaway. Nothing here ships. Results go to `out/` (git-ignored).

Needs `uv` and `cargo` (both already on this Mac). The first run downloads the Python packages and builds
`pitch-check`, a small helper that runs recordings through the app's own mic pitch detector.

## Before you start

- Plug in every mic you'd use at a party, and the wired speaker. Close Encore and anything else using audio.
- Mac output: the wired speaker. Mac volume and the speaker's knob at **party volume**.
- Know where a singer stands, about how far that is from the speaker, and the room.
- The first time, macOS asks whether the terminal may use the microphone. Allow it.

## 1. Find the device names

```bash
uv run measure.py devices
```

Use a unique part of a name (or its index) with `--in` and `--out`. A receiver with two mics shows as one
device with two input channels; pick the mic with `--channel 1` or `--channel 2`.

## 2. Each mic (about 1 minute each)

```bash
uv run measure.py mic --name "Mic 1 (model, receiver/USB)" --in "<input device>" --channel 1 --out "<speaker>" --notes "2 m from speaker, living room"
```

Hold the mic where a singer stands. The script then:
1. records 3 s of room noise (stay quiet);
2. plays a **loud** 10 s sweep (stay quiet);
3. plays 30 s of *Price Tag* with the guide vocal at 50 %, as the app does (stay quiet);
4. asks you to **sing a normal phrase for 8 s** at your usual distance and loudness.

It prints that mic's numbers at the end. If it says the mic clipped or the sweep was too quiet, fix that and run it
again. A rerun with the same `--name` replaces the old result. `--song "<UltraStar folder>"` picks another song;
one with a vocal stem is best.

## 3. Clock drift (5 minutes, nothing plays)

All mic devices at once:

```bash
uv run measure.py drift --in "<mic device 1>" --in "<mic device 2>" --out "<speaker>"
```

## 4. Output buffer (about 1.5 minutes, plays music)

```bash
uv run measure.py buffers --out "<speaker>" --in "<mic device 1>"
```

It plays 15 s at 32, 64, 128, 256 and 512 frames and asks after each whether you heard crackles.

## 5. Report

```bash
uv run measure.py report
```

Writes `out/report.md`. Hand that over (and the setup notes, if they're not in `--notes`), and the close reason
for bd-p2.36.1 gets written from it.

## Optional: the app's own number

With the party setup connected, start a song in Encore and look in the log for
`Sing start latency: mic to speaker is … ms`. That is what the app itself measured (bd-p2.36.7).

## What the numbers mean

- **Worst coupling band / headroom:** how much of the speaker's sound reaches the mic, per third-octave band. The
  headroom is the most gain the voice path may add in total (the mic's Input level × Singers × Music volume)
  before the loop howls in that band. *Highest Singers with 6 dB margin* turns that into a slider value.
- **Loop delay:** output to mic as the app sees it. *Acoustic* subtracts the latencies the streams report.
- **Tail:** how long the room keeps ringing until it is 40 dB down. That sets the echo canceller's length.
- **Bleed vs singing:** the song in the mic against your singing, both after a 100 Hz high-pass, loud moments
  (90th percentile) compared.
- **Guide vocal heard as its own note:** of the time the guide vocal sings, how often the app's detector hears
  that same note (octave-agnostic, ±1 semitone) from the mic with nobody singing. That's what could earn points.
- **Clock drift:** ppm of each mic device against the speaker's clock.
