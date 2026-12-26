"""Compares MusicLine's waveforms byte by byte with what a UADE dump plays, tick by tick.

usage: compare_waves.py OURS UADE FRAMES_LATE [SHOW]   (OURS from tools/src/bin/dump_ml.rs)
"""
import sys
import numpy as np

t = np.fromfile(sys.argv[1] + ".aticks", "<u4").reshape(-1, 9)
waves = np.fromfile(sys.argv[1] + ".waves", "u1").reshape(-1, 4, 258)
b = np.fromfile(sys.argv[2] + ".f32", "<f4").reshape(-1, 4)
late, show = int(sys.argv[3]), int(sys.argv[4]) if len(sys.argv) > 4 else 0
clock, errors, short = t[:, 0] / 80, [], 0
for k in range(1, len(t) - 1):
    for c in range(4):
        period, volume = int(t[k, 1 + 2 * c]), int(t[k, 2 + 2 * c])
        n = int.from_bytes(waves[k, c, :2].tobytes(), "little")
        # Fast voices change several times per frame of the dump.
        if n == 0 or volume < 4 or period < 240:
            continue
        w = waves[k, c, 2:2 + n].view("i1").astype(float)
        step = period / 80
        count = min(int(560 / step), 2 * n)
        at = clock[k] + late + 300 + np.arange(count) * step
        if at[-1] + 2 >= len(b):
            continue
        # Any place in the waveform will do, and any place within a byte.
        best = np.inf
        for f in np.arange(0, 1, 0.125):
            y = b[(at + f * step).astype(int), c] * 256 * 64 / volume
            r = np.tile(w, 1 + -(-count // n))
            e = np.abs(np.lib.stride_tricks.sliding_window_view(r, count)[:n] - y).mean(1).min()
            best = min(best, e)
        errors.append((best, k, c, period, volume, n))
e = np.array([x[0] for x in errors])
print(f"{len(e)} waveforms: {(e < 0.5).mean():.1%} the same byte by byte, {(e < 2).mean():.1%} within two steps of 128")
for x in [x for x in errors if x[0] >= 2][:show]:
    print("  error %.1f tick %d voice %d period %d volume %d length %d" % x)
