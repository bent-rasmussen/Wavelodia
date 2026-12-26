"""Numbers for what the ear notices: balance, width, mono, dynamics.

usage: listen.py A.wav B.wav ...   (the first is the reference)
"""
import sys
import numpy as np
from scipy.io import wavfile
from scipy.signal import welch

BANDS = [(30, 80), (80, 200), (200, 500), (500, 1000), (1000, 2000), (2000, 4000), (4000, 8000), (8000, 14000), (14000, 20000)]
first = None
for path in sys.argv[1:]:
    rate, x = wavfile.read(path)
    x = x.astype(float) / np.abs(np.iinfo(x.dtype).min if x.dtype.kind == "i" else 1)
    mid, side = x.mean(1), (x[:, 0] - x[:, 1]) / 2
    f, m = welch(mid, rate, nperseg=8192); _, s = welch(side, rate, nperseg=8192)
    _, l = welch(x[:, 0], rate, nperseg=8192); _, r = welch(x[:, 1], rate, nperseg=8192)
    band = lambda p, b: p[(f >= b[0]) & (f < b[1])].sum()
    stereo = np.array([10 * np.log10((band(l, b) + band(r, b)) / 2 + 1e-14) for b in BANDS])
    width = [np.sqrt(band(s, b) / (band(m, b) + 1e-14)) for b in BANDS]
    lost = [10 * np.log10(band(m, b) / ((band(l, b) + band(r, b)) / 2 + 1e-14) + 1e-9) for b in BANDS]
    rms = np.sqrt((x ** 2).mean()); frames = x[:len(x) // 4800 * 4800].reshape(-1, 9600)
    level = 10 * np.log10((frames ** 2).mean(1) + 1e-12)
    first = stereo if first is None else first
    fmt = lambda v: " ".join(f"{q:6.1f}" for q in v)
    print(path.replace("\\", "/").split("/")[-1], f"rms {20*np.log10(rms):.1f} dB, crest {20*np.log10(np.abs(x).max()/rms):.1f} dB, loud-soft {np.percentile(level,95)-np.percentile(level,10):.1f} dB")
    print("   Hz      ", " ".join(f"{b[0]:6}" for b in BANDS)); print("   balance ", fmt(stereo - first)); print("   width   ", " ".join(f"{w:6.2f}" for w in width)); print("   mono dB ", fmt(lost))
