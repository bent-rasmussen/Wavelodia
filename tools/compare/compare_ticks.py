"""Compares the sound of each voice with a UADE dump inside every tick, so that notes that
change from tick to tick do not blur the picture.

usage: compare_ticks.py TICKS OURS UADE RATE FRAMES_LATE [SHOW]
TICKS.aticks from tools/src/bin/dump_ml.rs, OURS.f32 from tools/src/bin/dump.rs, UADE.f32 raw voices.
"""
import sys
import numpy as np

t = np.fromfile(sys.argv[1] + ".aticks", "<u4").reshape(-1, 9)
a = np.fromfile(sys.argv[2] + ".f32", "<f4").reshape(-1, 4)
b = np.fromfile(sys.argv[3] + ".f32", "<f4").reshape(-1, 4)
rate, late, show = float(sys.argv[4]), int(float(sys.argv[5])), int(sys.argv[6]) if len(sys.argv) > 6 else 0
clock = t[:, 0] * rate / (44336 * 80)
found = []
for c in range(4):
    x, y = a[:, c].astype(float), b[:, c].astype(float)
    for k in range(1, len(clock) - 2):
        span = clock[k + 1] - clock[k]
        # Paula cannot fetch faster than every 124 clocks.
        if t[k, 2 + 2 * c] < 3 or t[k, 1 + 2 * c] < 124:
            continue
        reach, size = int(0.3 * span), int(0.35 * span)
        at = int(clock[k] + 0.45 * span)
        if at + size + reach + late >= min(len(x), len(y)):
            break
        w = y[at + late:at + late + size]
        w = w - w.mean()
        s = x[at - reach:at + size + reach]
        full = np.lib.stride_tricks.sliding_window_view(s, size)
        m = full @ w
        e = (full ** 2).sum(1) - full.mean(1) ** 2 * size
        # The Amiga side has whole samples only, so quiet voices carry noise of their own.
        if (w ** 2).mean() < 1e-6:
            continue
        r = m / np.sqrt(np.maximum(e, 1e-12) * (w ** 2).sum())
        found.append((r.max(), k, c))
r = np.array([f[0] for f in found])
print(f"{len(r)} ticks: median {np.median(r):.4f}, worst twentieth {np.percentile(r, 5):.4f}, above 0.98: {(r > 0.98).mean():.1%}")
for v, k, c in sorted(found, key=lambda f: (f[1], f[2])):
    if v < 0.9 and show > 0:
        show -= 1
        print(f"  tick {k} voice {c}: {v:.3f}  period {t[k, 1 + 2 * c]} volume {t[k, 2 + 2 * c]}")
