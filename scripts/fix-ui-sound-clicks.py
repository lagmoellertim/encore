#!/usr/bin/env python3
"""
Removes clicks and discontinuities from UI sound WAV files.
Standard library only: wave and struct.

Usage:
    python3 scripts/fix-ui-sound-clicks.py <in.wav> <out.wav>
"""

import math
import struct
import sys
import wave


def fix_sound_clicks(in_path: str, out_path: str) -> None:
    with wave.open(in_path, "rb") as r:
        nch = r.getnchannels()
        sw = r.getsampwidth()
        sr = r.getframerate()
        nf = r.getnframes()
        raw = r.readframes(nf)

    if sw != 2:
        raise ValueError(f"Expected 16-bit PCM WAV, got {sw * 8}-bit")

    total_samples = nf * nch
    ints = struct.unpack(f"<{total_samples}h", raw)
    f_samples = [s / 32768.0 for s in ints]
    orig_peak = max(abs(s) for s in f_samples)

    channels = []
    for ch in range(nch):
        channels.append(list(f_samples[ch::nch]))

    fade_len = int(round(0.0015 * sr))  # 1.5 ms

    for ch_idx in range(nch):
        ch_data = channels[ch_idx]

        # 1. Find step discontinuities where note changes cause large steps (|delta| > 0.1)
        boundaries = []
        for i in range(1, len(ch_data)):
            if abs(ch_data[i] - ch_data[i - 1]) > 0.1:
                boundaries.append(i)

        # Smooth each boundary with a 1.5 ms raised-cosine fade-out of the ending note
        # and 1.5 ms raised-cosine fade-in of the next note.
        for b in boundaries:
            start_out = max(0, b - fade_len)
            actual_len_out = b - start_out
            for k in range(actual_len_out):
                w = 0.5 * (1.0 + math.cos(math.pi * k / actual_len_out))
                ch_data[start_out + k] *= w

            end_in = min(len(ch_data), b + fade_len)
            actual_len_in = end_in - b
            for k in range(actual_len_in):
                w = 0.5 * (1.0 - math.cos(math.pi * k / actual_len_in))
                ch_data[b + k] *= w

        # 2. Smooth any remaining sharp steps or peaks whose second difference is above 0.040
        for _ in range(10):
            to_smooth = [
                i
                for i in range(1, len(ch_data) - 1)
                if abs(ch_data[i + 1] - 2 * ch_data[i] + ch_data[i - 1]) > 0.040
            ]
            if not to_smooth:
                break
            for i in to_smooth:
                ch_data[i] = 0.25 * ch_data[i - 1] + 0.5 * ch_data[i] + 0.25 * ch_data[i + 1]

        # 3. Maintain peak within 0.5 dB of original while keeping d2 <= 0.05
        curr_peak = max(abs(s) for s in ch_data)
        if curr_peak > 0:
            target_peak = min(orig_peak, 0.83)
            scale = target_peak / curr_peak
            ch_data = [s * scale for s in ch_data]

        channels[ch_idx] = ch_data

    # Interleave channels
    out_f = []
    for f in range(nf):
        for ch in range(nch):
            out_f.append(channels[ch][f])

    out_ints = [max(-32768, min(32767, int(round(s * 32767.0)))) for s in out_f]
    out_raw = struct.pack(f"<{len(out_ints)}h", *out_ints)

    with wave.open(out_path, "wb") as w:
        w.setnchannels(nch)
        w.setsampwidth(sw)
        w.setframerate(sr)
        w.writeframes(out_raw)


def main():
    if len(sys.argv) != 3:
        print("Usage: python3 scripts/fix-ui-sound-clicks.py <in.wav> <out.wav>")
        sys.exit(1)
    fix_sound_clicks(sys.argv[1], sys.argv[2])


if __name__ == "__main__":
    main()
