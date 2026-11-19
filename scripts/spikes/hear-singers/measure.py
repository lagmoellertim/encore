# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy", "scipy", "sounddevice", "soundfile"]
# ///
"""Spike bd-p2.36.1: measure speaker bleed, feedback headroom and latency on the party setup.

Throwaway. Nothing here ships. Run from this folder with uv:

    uv run measure.py devices
    uv run measure.py mic --name "Mic 1" --in "USB Receiver" --channel 1
    uv run measure.py drift --in "USB Receiver" --in "Shure"
    uv run measure.py buffers
    uv run measure.py report

Results land in out/ (git-ignored). See README.md for the session walkthrough.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import math
import re
import subprocess
import sys
import threading
import time
from pathlib import Path

import numpy as np
import sounddevice as sd
import soundfile as sf
from scipy import signal

HERE = Path(__file__).resolve().parent
OUT = HERE / "out"
FS = 48000
DEFAULT_SONG = Path("/Volumes/SSD/Musik/UltraStarPlay/Jessie J feat. B.o.B - Price Tag")

# What the app does today (doc-35, bd-p2.36.7): voice gain = volume_to_gain(v) = v**3, guide vocal
# gain is linear, voice bus is summed before master gain (music_volume, default 1.0).
GUIDE_VOCAL = 0.5
SINGERS_DEFAULT = 0.5
LIMITER_LOOKAHEAD_MS = 1.5
THIRD_OCTAVES = [100, 125, 160, 200, 250, 315, 400, 500, 630, 800, 1000, 1250, 1600, 2000,
                 2500, 3150, 4000, 5000, 6300, 8000, 10000]


# ---------- helpers ----------

def db(x: float) -> float:
    return 20 * math.log10(max(float(x), 1e-12))


def slug(name: str) -> str:
    return re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-") or "mic"


def find_device(spec: str | None, kind: str) -> int:
    """Device by index or by a case-insensitive part of its name."""
    if spec is None:
        return sd.default.device[0 if kind == "input" else 1]
    if spec.isdigit():
        return int(spec)
    key = "max_input_channels" if kind == "input" else "max_output_channels"
    hits = [i for i, d in enumerate(sd.query_devices()) if d[key] > 0 and spec.lower() in d["name"].lower()]
    if not hits:
        sys.exit(f"No {kind} device matches '{spec}'. Run: uv run measure.py devices")
    if len(hits) > 1:
        names = ", ".join(sd.query_devices(i)["name"] for i in hits)
        sys.exit(f"'{spec}' matches several {kind} devices ({names}); be more specific or use the index.")
    return hits[0]


def dev_name(i: int) -> str:
    return sd.query_devices(i)["name"]


def ask(msg: str) -> None:
    input(f"\n>>> {msg}\n    Press Enter when ready… ")


def highpass(x: np.ndarray, fs: int, hz: float = 100.0) -> np.ndarray:
    sos = signal.butter(2, hz, "highpass", fs=fs, output="sos")
    return signal.sosfilt(sos, x)


def frame_rms(x: np.ndarray, fs: int, ms: float = 100.0) -> np.ndarray:
    n = max(1, int(fs * ms / 1000))
    k = len(x) // n
    if k == 0:
        return np.array([np.sqrt(np.mean(x ** 2))])
    return np.sqrt(np.mean(x[: k * n].reshape(k, n) ** 2, axis=1))


def duplex(in_dev: int, in_ch: int, out_dev: int, play: np.ndarray, fs: int = FS):
    """Plays mono `play` on both output channels while recording input channel `in_ch` (1-based),
    sample-locked. Returns (recording, (input_latency_s, output_latency_s), underflows)."""
    n_in = in_ch
    rec = np.zeros(len(play), dtype=np.float32)
    pos = [0]
    bad = [0]
    done = threading.Event()

    def cb(indata, outdata, frames, _t, status):
        if status.output_underflow or status.input_overflow:
            bad[0] += 1
        p = pos[0]
        m = min(frames, len(play) - p)
        outdata[:m, 0] = play[p:p + m]
        outdata[:m, 1] = play[p:p + m]
        outdata[m:] = 0
        rec[p:p + m] = indata[:m, in_ch - 1]
        pos[0] = p + m
        if pos[0] >= len(play):
            raise sd.CallbackStop

    with sd.Stream(device=(in_dev, out_dev), samplerate=fs, channels=(n_in, 2), dtype="float32",
                   latency="low", callback=cb, finished_callback=done.set) as st:
        lat = st.latency
        done.wait(timeout=len(play) / fs + 10)
    return rec, lat, bad[0]


def record(in_dev: int, in_ch: int, seconds: float, fs: int = FS) -> np.ndarray:
    x = sd.rec(int(seconds * fs), samplerate=fs, device=in_dev, channels=in_ch, dtype="float32")
    sd.wait()
    return x[:, in_ch - 1].copy()


def load_audio(path: Path, fs: int = FS) -> np.ndarray:
    x, sr = sf.read(str(path), dtype="float32", always_2d=True)
    x = x.mean(axis=1)
    if sr != fs:
        g = math.gcd(sr, fs)
        x = signal.resample_poly(x, fs // g, sr // g).astype(np.float32)
    return x


def song_mix(folder: Path, seconds: float, fs: int = FS):
    """What the app plays for this song: instrumental + guide vocal at 50 %, or the full mix when the
    song has no vocal stem. Picks the `seconds` with the most guide vocal. Returns (mix, vocals or
    None, start_s, description)."""
    txt = next(folder.glob("*.txt"), None)
    if txt is None:
        sys.exit(f"No UltraStar .txt in {folder}")
    tags = {}
    for line in txt.read_text(errors="ignore").splitlines():
        m = re.match(r"#(\w+):(.*)", line.strip())
        if m:
            tags[m.group(1).upper()] = m.group(2).strip()
    inst, voc = tags.get("INSTRUMENTAL"), tags.get("VOCALS")
    if inst and voc and (folder / inst).exists() and (folder / voc).exists():
        music, vocals = load_audio(folder / inst, fs), load_audio(folder / voc, fs)
        n = min(len(music), len(vocals))
        music, vocals = music[:n], vocals[:n]
        desc = f"{folder.name}: instrumental + guide vocal at {int(GUIDE_VOCAL * 100)} %"
    else:
        music = load_audio(folder / (tags.get("AUDIO") or tags["MP3"]), fs)
        vocals = None
        desc = f"{folder.name}: full mix (no vocal stem, so the guide vocal is at 100 %)"
    win = int(seconds * fs)
    ref = vocals if vocals is not None else music
    hop = fs // 2
    energy = np.convolve(frame_rms(ref, fs, 500) ** 2, np.ones(int(seconds * 2)), "valid")
    start = int(np.argmax(energy)) * hop if len(energy) else 0
    start = min(start, max(0, len(ref) - win))
    mix = music[start:start + win] + (GUIDE_VOCAL * vocals[start:start + win] if vocals is not None else 0)
    peak = np.max(np.abs(mix))
    if peak > 1.0:  # The app's limiter would hold it at full scale; keep the same peak level.
        mix = mix / peak
    v = vocals[start:start + win] if vocals is not None else None
    return mix.astype(np.float32), v, start / fs, desc


def pitch_track(wav: Path):
    """Runs the app's mic pitch path on a WAV. Returns (t_ms, midi or nan)."""
    out = subprocess.run(
        ["cargo", "run", "--release", "--quiet", "--manifest-path", str(HERE / "pitch-check/Cargo.toml"), "--", str(wav)],
        check=True, capture_output=True, text=True,
    ).stdout.strip().splitlines()[1:]
    t, m = [], []
    for line in out:
        a = line.split(",")
        t.append(float(a[0]))
        m.append(float(a[1]) if a[1] else math.nan)
    return np.array(t), np.array(m)


# ---------- sweep analysis ----------

def log_sweep(fs: int = FS, seconds: float = 10.0, f1: float = 20.0, f2: float = 20000.0, amp: float = 0.5):
    t = np.arange(int(seconds * fs)) / fs
    k = math.log(f2 / f1)
    x = np.sin(2 * math.pi * f1 * seconds / k * (np.exp(t * k / seconds) - 1))
    fade = int(0.05 * fs)
    x[:fade] *= np.linspace(0, 1, fade)
    x[-fade:] *= np.linspace(1, 0, fade)
    return (amp * x).astype(np.float32)


def impulse_response(played: np.ndarray, rec: np.ndarray, fs: int = FS) -> np.ndarray:
    n = 1 << int(math.ceil(math.log2(len(played) + len(rec))))
    X = np.fft.rfft(played, n)
    R = np.fft.rfft(rec, n)
    f = np.fft.rfftfreq(n, 1 / fs)
    p = np.abs(X) ** 2
    H = R * np.conj(X) / (p + 1e-6 * p.max())
    H[(f < 30) | (f > 18000)] = 0
    return np.fft.irfft(H, n)


def analyse_ir(ir: np.ndarray, fs: int = FS) -> dict:
    search = ir[: fs]  # The loop is well under a second.
    peak = int(np.argmax(np.abs(search)))
    pv = abs(search[peak])
    pre = search[max(0, peak - int(0.01 * fs)):peak + 1]
    onset = max(0, peak - int(0.01 * fs)) + int(np.argmax(np.abs(pre) > 0.1 * pv))

    # Coupling: |H| of the first 300 ms after the direct sound, smoothed to 1/12 octave.
    a, b = max(0, onset - int(0.005 * fs)), onset + int(0.3 * fs)
    seg = ir[a:b].copy()
    tail = int(0.05 * fs)
    seg[-tail:] *= np.hanning(2 * tail)[tail:]
    H = np.abs(np.fft.rfft(seg, fs))  # 1 Hz bins
    f = np.arange(len(H))
    bands = {}
    for fc in THIRD_OCTAVES:
        lo, hi = fc * 2 ** (-1 / 6), fc * 2 ** (1 / 6)
        best = 0.0
        for c in np.geomspace(lo, hi, 12):
            sl = H[int(c * 2 ** (-1 / 24)):int(c * 2 ** (1 / 24)) + 1]
            if len(sl):
                best = max(best, float(np.sqrt(np.mean(sl ** 2))))
        bands[fc] = db(best)
    worst_fc = max(bands, key=bands.get)

    # Tail: Schroeder decay after the direct sound, noise floor subtracted.
    e = ir[onset:onset + 2 * fs] ** 2
    noise = float(np.mean(e[-int(0.3 * fs):]))
    e = np.clip(e - noise, 0, None)
    env = np.convolve(e, np.ones(int(0.01 * fs)) / int(0.01 * fs), "same")
    above = np.nonzero(env > 2 * noise)[0]
    end = int(above[-1]) if len(above) else len(e)
    edc = np.cumsum(e[:end][::-1])[::-1]
    edc_db = 10 * np.log10(edc / edc[0] + 1e-30)
    hit = np.nonzero(edc_db <= -40)[0]
    if len(hit):
        tail_ms, tail_how = hit[0] / fs * 1000, "measured"
    else:
        i5 = np.nonzero(edc_db <= -5)[0]
        i25 = np.nonzero(edc_db <= -25)[0]
        if len(i5) and len(i25) and i25[0] > i5[0]:
            slope = 20 / ((i25[0] - i5[0]) / fs)  # dB per second
            tail_ms, tail_how = (i5[0] / fs + 35 / slope) * 1000, "extrapolated from -5..-25 dB"
        else:
            tail_ms, tail_how = math.nan, "room too quiet or too noisy to tell"
    snr = db(pv) - 10 * math.log10(noise + 1e-30)

    return {
        "loop_delay_ms": onset / fs * 1000,
        "loop_peak_ms": peak / fs * 1000,
        "bands_db": bands,
        "worst_band_hz": worst_fc,
        "worst_band_db": bands[worst_fc],
        "tail_ms": tail_ms,
        "tail_how": tail_how,
        "ir_snr_db": snr,
    }


# ---------- commands ----------

def cmd_devices(_a):
    print(sd.query_devices())
    print("\nUse the name (or a unique part of it) or the index with --in / --out.")
    print("A receiver with several mics on one device: pick the mic with --channel (1-based).")


def cmd_mic(a):
    in_dev, out_dev = find_device(a.input, "input"), find_device(a.output, "output")
    folder = OUT / slug(a.name)
    folder.mkdir(parents=True, exist_ok=True)
    print(f"Mic '{a.name}': input {dev_name(in_dev)} channel {a.channel}, output {dev_name(out_dev)}")
    print(f"Saving to {folder}")
    mix, vocals, start_s, song_desc = song_mix(Path(a.song), 30.0)

    ask("Put the speaker at party volume (Mac volume and the speaker's knob as at a party).\n"
        "    Hold or stand the mic where a singer stands, pointing as a singer would hold it.\n"
        "    Nobody sings or talks during the next ~50 s. The first sound is a LOUD 10 s sweep.")

    print("Room noise (3 s)…")
    noise = record(in_dev, a.channel, 3.0)

    print("Sweep…")
    sweep = log_sweep()
    played = np.concatenate([np.zeros(FS // 2, np.float32), sweep, np.zeros(3 * FS, np.float32)])
    rec, lat, bad1 = duplex(in_dev, a.channel, out_dev, played)
    clipped = float(np.mean(np.abs(rec) > 0.99))
    sf.write(folder / "sweep.wav", rec, FS)
    ir = impulse_response(played, rec)
    sf.write(folder / "ir.wav", (ir[: 2 * FS] / max(1e-9, np.max(np.abs(ir)))).astype(np.float32), FS)
    ira = analyse_ir(ir)

    print(f"Song, 30 s from {start_s:.0f} s ({song_desc})…")
    bleed, _, bad2 = duplex(in_dev, a.channel, out_dev, mix)
    sf.write(folder / "bleed.wav", bleed, FS)
    if vocals is not None:
        sf.write(folder / "guide_vocal.wav", vocals, FS)

    ask("Now sing a normal phrase for 8 s, at your usual distance and loudness (no music plays).")
    print("Recording 8 s…")
    sing = record(in_dev, a.channel, 8.0)
    sf.write(folder / "singing.wav", sing, FS)

    print("Running the app's pitch detector on the recordings…")
    noise_db = db(np.sqrt(np.mean(highpass(noise, FS) ** 2)))
    bleed_hp = highpass(bleed, FS)
    sing_hp = highpass(sing, FS)
    bleed_p90 = db(np.percentile(frame_rms(bleed_hp, FS), 90))
    sing_p90 = db(np.percentile(frame_rms(sing_hp, FS), 90))

    tb, mb = pitch_track(folder / "bleed.wav")
    _, ms = pitch_track(folder / "singing.wav")
    pitch = {
        "bleed_voiced_pct": float(np.mean(~np.isnan(mb)) * 100),
        "singing_voiced_pct": float(np.mean(~np.isnan(ms)) * 100),
    }
    if vocals is not None:
        tg, mg = pitch_track(folder / "guide_vocal.wav")
        # The mic hears the guide vocal one loop delay later.
        mg_at = np.interp(tb - ira["loop_peak_ms"], tg, mg, left=math.nan, right=math.nan)
        guide_on = ~np.isnan(mg_at)
        both = guide_on & ~np.isnan(mb)
        d = np.abs(((mb[both] - mg_at[both]) + 6) % 12 - 6)  # octave-agnostic, as scoring
        pitch["guide_voiced_pct"] = float(np.mean(guide_on) * 100)
        pitch["guide_heard_as_note_pct"] = float(np.sum(d <= 1.0) / max(1, np.sum(guide_on)) * 100)

    worst = ira["worst_band_db"]
    headroom = -worst  # most voice-path gain (mic level x Singers x music volume) before howling
    result = {
        "name": a.name,
        "when": dt.datetime.now().isoformat(timespec="seconds"),
        "input": dev_name(in_dev),
        "channel": a.channel,
        "output": dev_name(out_dev),
        "notes": a.notes,
        "stream_latency_ms": {"input": lat[0] * 1000, "output": lat[1] * 1000},
        "dropouts": bad1 + bad2,
        "sweep_clipped_pct": clipped * 100,
        **ira,
        "headroom_db": headroom,
        "margin_at_default_db": headroom - db(SINGERS_DEFAULT ** 3),
        "margin_at_full_db": headroom,
        "max_singers_pct_6db_margin": min(100.0, 100 * (10 ** ((headroom - 6) / 20)) ** (1 / 3)),
        "acoustic_delay_est_ms": ira["loop_delay_ms"] - (lat[0] + lat[1]) * 1000,
        "room_noise_dbfs": noise_db,
        "song": song_desc,
        "bleed_p90_dbfs": bleed_p90,
        "singing_p90_dbfs": sing_p90,
        "bleed_vs_singing_db": bleed_p90 - sing_p90,
        **pitch,
    }
    (folder / "result.json").write_text(json.dumps(result, indent=2))
    print_mic(result)
    if clipped > 0.001:
        print("\n!! The mic clipped during the sweep. Turn the receiver/mic gain down a bit and run again.")
    if ira["ir_snr_db"] < 30:
        print("\n!! The sweep was barely above the room noise. Check the speaker is on and loud, then run again.")


def print_mic(r: dict) -> None:
    print(f"\n== {r['name']} ==")
    print(f"  Loop delay (output -> mic as recorded):  {r['loop_delay_ms']:.1f} ms "
          f"(streams report in {r['stream_latency_ms']['input']:.1f} + out {r['stream_latency_ms']['output']:.1f} ms; "
          f"acoustic ~{r['acoustic_delay_est_ms']:.1f} ms)")
    print(f"  Room tail to -40 dB:                     {r['tail_ms']:.0f} ms ({r['tail_how']})")
    print(f"  Worst coupling band:                     {r['worst_band_hz']} Hz at {r['worst_band_db']:+.1f} dB")
    print(f"  Headroom before howl:                    {r['headroom_db']:.1f} dB "
          f"(margin at Singers 50 %: {r['margin_at_default_db']:.1f} dB, at 100 %: {r['margin_at_full_db']:.1f} dB)")
    print(f"  Highest Singers with 6 dB margin:        {r['max_singers_pct_6db_margin']:.0f} %")
    print(f"  Room noise / bleed / singing (90th pct): {r['room_noise_dbfs']:.1f} / {r['bleed_p90_dbfs']:.1f} / "
          f"{r['singing_p90_dbfs']:.1f} dBFS  -> bleed is {r['bleed_vs_singing_db']:+.1f} dB vs singing")
    print(f"  Pitch: bleed voiced {r['bleed_voiced_pct']:.0f} % of hops, singing {r['singing_voiced_pct']:.0f} %", end="")
    if "guide_heard_as_note_pct" in r:
        print(f"; guide vocal heard as its own note {r['guide_heard_as_note_pct']:.0f} % of its sung time")
    else:
        print()
    print("  Third-octave coupling (dB): " + "  ".join(f"{k}:{v:+.0f}" for k, v in r["bands_db"].items()))


def cmd_drift(a):
    out_dev = find_device(a.output, "output")
    ins = [find_device(s, "input") for s in a.input]
    secs = a.minutes * 60
    ask(f"Clock drift: keep all mics plugged in and the receivers on for {a.minutes} min. "
        "Nothing plays; you can leave the room.")
    logs = {}
    streams = []

    def logger(key):
        rows = []
        logs[key] = rows
        count = [0]

        def cb(*args):
            frames = args[-3]
            count[0] += frames
            rows.append((time.perf_counter(), count[0]))
            if isinstance(args[0], np.ndarray) and args[0].ndim == 2 and len(args) == 4 and key == "out":
                args[0].fill(0)
        return cb

    out_cb = logger("out")

    def out_wrap(outdata, frames, t, status):
        outdata.fill(0)
        out_cb(outdata, frames, t, status)

    streams.append(sd.OutputStream(device=out_dev, samplerate=FS, channels=2, dtype="float32", callback=out_wrap))
    for i in ins:
        streams.append(sd.InputStream(device=i, samplerate=FS, channels=1, dtype="float32", callback=logger(i)))
    for s in streams:
        s.start()
    t0 = time.time()
    while time.time() - t0 < secs:
        left = secs - (time.time() - t0)
        print(f"\r  {left:5.0f} s left", end="", flush=True)
        time.sleep(1)
    for s in streams:
        s.stop()
        s.close()
    print()

    def rate(rows):
        r = np.array(rows)
        r = r[r[:, 0] > r[0, 0] + 10]  # skip start-up
        return np.polyfit(r[:, 0], r[:, 1], 1)[0]

    out_rate = rate(logs["out"])
    res = {"output": dev_name(out_dev), "minutes": a.minutes, "output_vs_system_ppm": (out_rate / FS - 1) * 1e6, "inputs": {}}
    print(f"Output {dev_name(out_dev)}: {res['output_vs_system_ppm']:+.1f} ppm against the Mac's clock")
    for i in ins:
        ppm = (rate(logs[i]) / out_rate - 1) * 1e6
        res["inputs"][dev_name(i)] = ppm
        print(f"Input  {dev_name(i)}: {ppm:+.1f} ppm against the output")
    OUT.mkdir(exist_ok=True)
    (OUT / "drift.json").write_text(json.dumps(res, indent=2))


def cmd_buffers(a):
    out_dev = find_device(a.output, "output")
    ins = [find_device(s, "input") for s in (a.input or [])]
    mix, _, _, desc = song_mix(Path(a.song), a.seconds)
    ask(f"Buffer test: plays {a.seconds:.0f} s of music per buffer size ({desc}). Listen for crackles.")
    res = {"output": dev_name(out_dev), "sizes": []}
    for bs in [32, 64, 128, 256, 512]:
        pos, bad = [0], [0]
        done = threading.Event()

        def cb(outdata, frames, _t, status):
            if status.output_underflow:
                bad[0] += 1
            p = pos[0]
            m = min(frames, len(mix) - p)
            outdata[:m, 0] = mix[p:p + m]
            outdata[:m, 1] = mix[p:p + m]
            outdata[m:] = 0
            pos[0] = p + m
            if pos[0] >= len(mix):
                raise sd.CallbackStop

        try:
            with sd.OutputStream(device=out_dev, samplerate=FS, channels=2, dtype="float32", blocksize=bs,
                                 latency=bs / FS, callback=cb, finished_callback=done.set) as st:
                out_lat = st.latency
                ins_lat = []
                in_streams = []
                in_bad = [0]
                for i in ins:
                    def icb(_in, _f, _t, status):
                        if status.input_overflow:
                            in_bad[0] += 1
                    s = sd.InputStream(device=i, samplerate=FS, channels=1, dtype="float32", blocksize=bs,
                                       latency=bs / FS, callback=icb)
                    s.start()
                    in_streams.append(s)
                    ins_lat.append(s.latency)
                done.wait(timeout=a.seconds + 10)
                for s in in_streams:
                    s.close()
        except Exception as e:  # noqa: BLE001
            print(f"  {bs:4d} frames: refused ({e})")
            res["sizes"].append({"frames": bs, "refused": str(e)})
            continue
        crackled = input(f"  {bs:4d} frames: {bad[0]} underflows, {in_bad[0]} overflows. Did you hear crackles? [y/N] ")
        ring = min(1024, max(256, 2 * bs))  # the voice ring's target fill (bd-p2.36.7)
        in_ms = max(ins_lat) * 1000 if ins_lat else bs / FS * 1000
        total = in_ms + out_lat * 1000 + ring / FS * 1000 + LIMITER_LOOKAHEAD_MS
        res["sizes"].append({
            "frames": bs, "underflows": bad[0], "overflows": in_bad[0], "heard_crackles": crackled.strip().lower() == "y",
            "output_latency_ms": out_lat * 1000, "input_latency_ms": in_ms, "mic_to_speaker_ms": total,
        })
    stable = [s for s in res["sizes"] if "refused" not in s and s["underflows"] == 0 and s["overflows"] == 0 and not s["heard_crackles"]]
    res["smallest_stable"] = stable[0] if stable else None
    print("\nframes  out ms   in ms  mic->speaker ms  underflows  crackles")
    for s in res["sizes"]:
        if "refused" in s:
            print(f"{s['frames']:6d}  refused")
        else:
            print(f"{s['frames']:6d}  {s['output_latency_ms']:6.1f}  {s['input_latency_ms']:6.1f}  {s['mic_to_speaker_ms']:15.1f}"
                  f"  {s['underflows']:10d}  {'yes' if s['heard_crackles'] else 'no'}")
    if stable:
        print(f"\nSmallest stable: {stable[0]['frames']} frames, mic to speaker ~{stable[0]['mic_to_speaker_ms']:.1f} ms")
    print("Python adds overhead the app doesn't have, so a size that crackles here may still work in the app.")
    OUT.mkdir(exist_ok=True)
    (OUT / "buffers.json").write_text(json.dumps(res, indent=2))


def cmd_report(_a):
    lines = ["# bd-p2.36.1 measurements", ""]
    for f in sorted(OUT.glob("*/result.json")):
        r = json.loads(f.read_text())
        lines += [
            f"## {r['name']}  ({r['input']} ch {r['channel']} -> {r['output']}){'  — ' + r['notes'] if r['notes'] else ''}",
            f"- Worst coupling: {r['worst_band_hz']} Hz at {r['worst_band_db']:+.1f} dB -> headroom {r['headroom_db']:.1f} dB; "
            f"margin at Singers 50 % {r['margin_at_default_db']:.1f} dB; highest Singers with 6 dB margin {r['max_singers_pct_6db_margin']:.0f} %",
            f"- Loop delay {r['loop_delay_ms']:.1f} ms (acoustic ~{r['acoustic_delay_est_ms']:.1f} ms); tail to -40 dB {r['tail_ms']:.0f} ms ({r['tail_how']})",
            f"- Bleed {r['bleed_p90_dbfs']:.1f} dBFS vs singing {r['singing_p90_dbfs']:.1f} dBFS ({r['bleed_vs_singing_db']:+.1f} dB); room noise {r['room_noise_dbfs']:.1f} dBFS",
            f"- Pitch: bleed voiced {r['bleed_voiced_pct']:.0f} % of hops"
            + (f"; guide vocal heard as its own note {r['guide_heard_as_note_pct']:.0f} % of its sung time" if "guide_heard_as_note_pct" in r else ""),
            f"- Song: {r['song']}",
            "",
        ]
    d = OUT / "drift.json"
    if d.exists():
        r = json.loads(d.read_text())
        lines += [f"## Clock drift ({r['minutes']} min, against {r['output']})"]
        lines += [f"- {k}: {v:+.1f} ppm" for k, v in r["inputs"].items()] + [""]
    b = OUT / "buffers.json"
    if b.exists():
        r = json.loads(b.read_text())
        s = r.get("smallest_stable")
        lines += [f"## Output buffer ({r['output']})",
                  f"- Smallest stable: {s['frames']} frames, mic to speaker ~{s['mic_to_speaker_ms']:.1f} ms" if s else "- No size was stable", ""]
    text = "\n".join(lines)
    (OUT / "report.md").write_text(text)
    print(text)
    print(f"Saved {OUT / 'report.md'}")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    sub.add_parser("devices").set_defaults(fn=cmd_devices)

    m = sub.add_parser("mic", help="sweep, bleed and singing for one mic")
    m.add_argument("--name", required=True, help='how the report calls it, e.g. "Mic 1 (Shure SM58, receiver A)"')
    m.add_argument("--in", dest="input", required=True)
    m.add_argument("--channel", type=int, default=1, help="1-based input channel")
    m.add_argument("--out", dest="output")
    m.add_argument("--song", default=str(DEFAULT_SONG), help="UltraStar song folder (one with a vocal stem is best)")
    m.add_argument("--notes", default="", help='free text for the report, e.g. "1.5 m from speaker, living room"')
    m.set_defaults(fn=cmd_mic)

    d = sub.add_parser("drift", help="clock drift of each input against the output")
    d.add_argument("--in", dest="input", action="append", required=True)
    d.add_argument("--out", dest="output")
    d.add_argument("--minutes", type=float, default=5)
    d.set_defaults(fn=cmd_drift)

    b = sub.add_parser("buffers", help="smallest output buffer without dropouts")
    b.add_argument("--out", dest="output")
    b.add_argument("--in", dest="input", action="append")
    b.add_argument("--song", default=str(DEFAULT_SONG))
    b.add_argument("--seconds", type=float, default=15)
    b.set_defaults(fn=cmd_buffers)

    sub.add_parser("report").set_defaults(fn=cmd_report)
    a = p.parse_args()
    a.fn(a)


if __name__ == "__main__":
    main()
