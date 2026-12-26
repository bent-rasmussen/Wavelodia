"""Compares an 8-voice MusicLine song with a UADE dump, tick by tick.

The Amiga mixes voices i and i + 4 into channel i, about 28 kHz without interpolation.
usage: compare_pairs.py TICKS OURS UADE RATE [SHOW]   (TICKS from dump_ml.rs, OURS from dump.rs)
"""
import sys
import numpy as np

t = np.fromfile(sys.argv[1] + ".aticks", "<u4").reshape(-1, 9)[:, 0] / 80
a = np.fromfile(sys.argv[2] + ".f32", "<f4").reshape(-1, 8)
a = a[:, :4] + a[:, 4:]
b = np.fromfile(sys.argv[3] + ".f32", "<f4").reshape(-1, 4)
rate, show = float(sys.argv[4]), int(sys.argv[5]) if len(sys.argv) > 5 else 0
ratio = rate / (3546895 / 80)
at = np.arange(int(len(a) / ratio)) * ratio
a = np.stack([np.interp(at, np.arange(len(a)), a[:, c]) for c in range(4)], 1)

def find(x, y, reach):
    """The best correlation of y with a part of x, and where."""
    n = len(y)
    f = np.fft.rfft(x, 2 * len(x)); c = np.fft.irfft(f * np.conj(np.fft.rfft(y, 2 * len(x))))[:reach]
    p = np.cumsum(np.r_[0, x * x]); e = p[n:n + reach] - p[:reach]
    r = c / np.sqrt(np.maximum(e, 1e-9) * (y * y).sum())
    return r.max(), r.argmax()

# First the delay of the whole song, then a few frames either way for each tick.
n, early, whole = 40000, 1000, []
for c in range(4):
    if (a[:n, c] ** 2).sum() > 1: whole.append(find(b[:n + 5000, c], a[early:n, c], 3000))
late = int(max(whole)[1]) - early
out = []
for k in range(3, len(t) - 2):
    s, e = int(t[k]), int(t[k + 1])
    for c in range(4):
        y = a[s:e, c]
        if e + late + 60 > len(b) or (y * y).mean() < 1e-5: continue
        x = b[s + late - 40:e + late + 40, c]
        out.append((*find(x, y, 81), k, c))
r = np.array([o[0] for o in out])
print(f"delay {late} frames; {len(r)} ticks: median {np.median(r):.4f}, worst twentieth {np.quantile(r, .05):.4f}, above 0.95: {(r > .95).mean():.1%}")
for o in sorted(out)[:show]: print("  %.3f lag %d tick %d pair %d" % (o[0], o[1] - 40, o[2], o[3]))
