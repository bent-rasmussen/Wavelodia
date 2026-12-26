"""Compares each voice of two modes tick by tick: is it the same waveform or at least the same
colour, and as loud?

Only what both should have in common is compared, the sound below 4 kHz.
usage: compare_modes.py A B VOICES [SHOW]   (from tools/src/bin/voices.rs)
"""
import sys
import numpy as np

v, show = int(sys.argv[3]), int(sys.argv[4]) if len(sys.argv) > 4 else 0
a, b = (np.fromfile(p + ".f32", "<f4").reshape(-1, v).astype(float) for p in sys.argv[1:3])
t = np.r_[0, np.cumsum(np.fromfile(sys.argv[1] + ".ticks", "<u4"))]
n = min(len(a), len(b)); a, b = a[:n], b[:n]
def low(x):
    f = np.fft.rfft(x, axis=0); hz = np.fft.rfftfreq(len(x), 1 / 48000)
    return np.fft.irfft(f * (np.clip((5000 - hz) / 2000, 0, 1) * (hz > 30))[:, None], len(x), axis=0)
a, b = low(a), low(b)
out = []
for k in range(1, len(t) - 2):
    s, e = t[k], t[k + 1]
    if e + 300 > n: break
    for c in range(v):
        y = b[s:e, c]
        if y.std() < 3e-3 and a[s:e, c].std() < 3e-3: continue
        # Notes of the Amiga may wait up to 5 ms.
        best = max(((a[s + l:e + l, c] * y).sum() / (np.linalg.norm(a[s + l:e + l, c]) * np.linalg.norm(y) + 1e-9), l) for l in range(-20, 260, 1 if e - s < 500 else 2) if s + l >= 0)
        # The colour alone: spectra, blurred a little, which do not mind another phase.
        w = np.hanning(e - s)
        x, z = (np.convolve(np.abs(np.fft.rfft(q * w, 4096))[:420], np.hanning(9), "same") for q in (a[s + best[1]:e + best[1], c], y))
        best = (max(best[0], (x * z).sum() / (np.linalg.norm(x) * np.linalg.norm(z) + 1e-9)), best[1])
        l = best[1]; out.append((best[0], 20 * np.log10((y.std() + 1e-5) / (a[s + l:e + l, c].std() + 1e-5)), k, c, l))
r = np.array(out)
print(f"{len(r)} ticks: same sound {np.median(r[:, 0]):.4f} (worst twentieth {np.quantile(r[:, 0], .05):.3f}, above 0.95 {(r[:, 0] > .95).mean():.1%}); level {np.median(r[:, 1]):+.2f} dB, 95% between {np.quantile(r[:, 1], .025):+.2f} and {np.quantile(r[:, 1], .975):+.2f}")
for x in sorted(out)[:show]: print("  same %.3f level %+.1f dB tick %d voice %d lag %d" % x)
