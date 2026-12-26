"""Compares our registers and voices with a UADE dump (the real AHX player on an emulated Amiga).

usage: compare_uade.py OURS UADE RATE   (path stems; see tools/src/bin/dump.rs)
RATE is the one the UADE dump was made at, 44336 Hz for a clock of 3546895 / 80.

Paula's loops run freely, so each voice may start at another point of its 640-byte
loop. The script reports that offset; pass it to the program dump and run again.
"""
import sys
import numpy as np

ours, ref, rate = sys.argv[1], sys.argv[2], float(sys.argv[3])
CLOCK = 3546895
spt = rate * 14210 * 5 / CLOCK
ticks = np.fromfile(ours + ".ticks", "<u2").reshape(-1, 4, 3).astype(int)
regs = np.fromfile(ref + ".regs", "<u2").reshape(-1, 4, 2).astype(int)

scores = []
for off in np.arange(-spt * 4, spt * 12, spt / 16):
    at = (off + (np.arange(len(ticks)) + 0.5) * spt).astype(int)
    ok = (at >= 0) & (at < len(regs))
    scores.append(((regs[at[ok]] == ticks[ok][:, :, :2]).mean(), off))
top = max(scores)[0]
# Every offset that samples the right tick scores the same: take the middle one.
off = np.mean([o for q, o in scores if q == top])
at = (off + (np.arange(len(ticks)) + 0.5) * spt).astype(int)
ok = (at >= 0) & (at < len(regs))
r, t = regs[at[ok]], ticks[ok]
print(f"{ok.sum()} ticks, UADE starts {off / spt:.2f} ticks later")
for c in range(4):
    eq = (r[:, c] == t[:, c, :2]).mean(axis=0)
    print(f"voice {c}: period equal {eq[0]:.2%}, volume equal {eq[1]:.2%}")

a = np.fromfile(ours + ".f32", "<f4").reshape(-1, 4)
b = np.fromfile(ref + ".f32", "<f4").reshape(-1, 4)
names = ["triangle", "sawtooth", "square", "noise"]
N, LAG = 480, 180
for c in range(4):
    found = {}
    for k in range(4, len(t) - 2):
        s = int(k * spt) + LAG + 40
        x = a[s:s + N, c]
        y = b[s + int(off) - LAG:s + int(off) + N + LAG, c]
        if t[k, c, 1] < 4 or len(x) < N or len(y) < N + 2 * LAG or x.std() < 1e-3:
            continue
        x = x - x.mean()
        w = np.lib.stride_tricks.sliding_window_view(y, N)
        w = w - w.mean(axis=1, keepdims=True)
        q = (w @ x) / np.sqrt((x @ x) * (w * w).sum(axis=1) + 1e-20)
        l = q.argmax()
        found.setdefault(t[k, c, 2], []).append((q[l], (l - LAG) * 80 / t[k, c, 0], (w[l] @ x) / (x @ x)))
    for kind, v in sorted(found.items()):
        v = np.array(v)
        good = v[v[:, 0] > 0.98] if (v[:, 0] > 0.98).any() else v
        print(f"voice {c} {names[kind]:8}: {len(v):4} ticks, correlation median {np.median(v[:, 0]):.5f}, worst 5% {np.percentile(v[:, 0], 5):.4f}, "
              f"level x{np.median(v[:, 2]):.3f}, loop offset {np.median(good[:, 1]):.1f} (spread {np.percentile(good[:, 1], 75) - np.percentile(good[:, 1], 25):.1f})")
