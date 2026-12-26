"""Compares the sound of each voice with a UADE dump, tick by tick, at the best local lag.

usage: compare_voices.py OURS UADE RATE [FRAMES_LATE]
"""
import sys
import numpy as np

rate = float(sys.argv[3])
a = np.fromfile(sys.argv[1] + ".f32", "<f4"); b = np.fromfile(sys.argv[2] + ".f32", "<f4")
n = int(sys.argv[5]) if len(sys.argv) > 5 else 4
a, b = a.reshape(-1, n), b.reshape(-1, 4)
late = int(float(sys.argv[4])) if len(sys.argv) > 4 else 0
size, reach = int(rate * 0.04), 400
for c in range(4):
    x = a[:, c] if n == 4 else a[:, [[0, 1], [2, 3], [4, 5], [6, 7]][c]].sum(1)
    y = b[:, c]
    out, gains = [], []
    for at in range(reach, min(len(x), len(y) - late) - size - reach, size * 3):
        w = y[at + late:at + late + size].astype(float)
        w = w - w.mean()
        if np.sqrt((w ** 2).mean()) < 1e-4:
            continue
        s = x[at - reach:at + size + reach].astype(float)
        m = np.fft.irfft(np.fft.rfft(s, 8192) * np.conj(np.fft.rfft(w, 8192)), 8192)[:2 * reach + 1]
        k = np.cumsum(np.r_[0, s]); k2 = np.cumsum(np.r_[0, s ** 2])
        e = k2[size:] - k2[:-size] - (k[size:] - k[:-size]) ** 2 / size
        r = m / np.sqrt(np.maximum(e, 1e-12) * (w ** 2).sum())
        j = r.argmax(); out.append(r[j]); gains.append(m[j] / (w ** 2).sum())
    if out:
        print(f"voice {c}: {len(out)} windows, correlation median {np.median(out):.4f}, worst tenth {np.percentile(out, 10):.4f}, level spread {np.std(np.log2(np.maximum(gains, 1e-9)))*6.02:.2f} dB")
