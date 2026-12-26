"""Compares our copy of MusicLine's 8-voice mixer (tools/src/bin/mix.rs) with a UADE dump.

usage: compare_mix.py OURS UADE [SHOW]

The Amiga makes one buffer per tick, and starts to play it before it is quite written: the first
48 samples may still be old. Now and then it is late and plays a buffer twice. So each stretch is
looked for again when it does not fit, and stretches with old samples in them are counted apart.
Art of Noise's mixer has its own check, since its buffers do not follow the ticks.
"""
import sys
import numpy as np

PERIOD, WINDOW, REACH = 126, 64, 1400
show = int(sys.argv[3]) if len(sys.argv) > 3 else 0
a = np.fromfile(sys.argv[1] + ".mix", "i1").reshape(-1, 4).astype(np.float32)
f = np.fromfile(sys.argv[2] + ".f32", "<f4").reshape(-1, 4) * 256
# A frame of the dump is the mean of 80 clocks. Only one that lies within a sample says anything exact.
def pick(late, n=None):
    k = np.arange(int((len(f) * 80 - late) / PERIOD) - 1)[:n]
    start = k * PERIOD + late
    frame = -(-start // 80)
    b = f[frame]
    b[frame * 80 + 80 > start + PERIOD] = np.nan
    return b
first = int(np.flatnonzero(np.abs(f).max(1) > .5)[0] * 80) // PERIOD * PERIOD
def rough(late):
    b = pick(late + first, 6000); b = b[~np.isnan(b[:, 0])]
    return np.abs(b - np.round(b)).mean()
rows = [rough(l) for l in range(PERIOD)]
# Several phases fit; the middle one is right.
run = [l for l in range(PERIOD) if rows[l] < min(rows) + 1e-4]
if run[-1] - run[0] > PERIOD // 2: run = sorted(l - PERIOD if l > PERIOD // 2 else l for l in run)
late = run[len(run) // 2] % PERIOD
b = pick(late)
blank, filled = np.isnan(b[:, 0]), np.where(np.isnan(b), 0, b)
def same(i, j, n=WINDOW):
    ok = ~blank[j:j + n]
    return (np.abs(a[i:i + n][ok] - b[j:j + n][ok]) < .5).mean() if j >= 0 and ok.sum() > n // 4 else 0
def find(i, n, lo, hi):
    lo = max(lo, -i); y = filled[i + lo:i + hi + n]; x = a[i:i + n]
    if len(y) < n: return lo, 0
    size = 1 << int(np.ceil(np.log2(len(y) + n)))
    c = np.fft.irfft(np.fft.rfft(y, size, axis=0) * np.conj(np.fft.rfft(x, size, axis=0)), size, axis=0).sum(1)[:len(y) - n + 1]
    e = np.r_[0, np.cumsum((y ** 2).sum(1))]
    return max(((int(o) + lo, same(i, i + int(o) + lo, n)) for o in np.argsort(c / np.sqrt(e[n:] - e[:-n] + 1e-3))[-12:]), key=lambda t: t[1])
# Where there is most to hear, and first of all close by: a steady tone fits in many places.
at = 500 * int(np.argmax([np.abs(np.diff(a[i:i + 3000], axis=0)).sum() for i in range(0, len(a) - 4000, 500)]))
off, fit = max(((o, same(at, at + o, 3000)) for o in range(-60, 120)), key=lambda t: t[1])
if fit < .9: off = find(at, 3000, -5000, 30000)[0]
ticks = np.fromfile(sys.argv[1] + ".ticks", "<u4").astype(int)
starts = np.r_[0, np.cumsum(ticks)]
OLD = 48
good, slips, bad = [], [], []
for t, n in enumerate(ticks):
    i = starts[t] + OLD; n -= OLD
    if i + off < 0 or i + off + n + REACH > len(b): continue
    if np.abs(a[i:i + n]).max() < .5: continue
    s = same(i, i + off, n)
    if s < .99:
        o, u = find(i, n, off - REACH, off + REACH)
        if u > max(.99, s): slips.append((t, o - off)); off, s = o, u
    ok = ~blank[i + off:i + off + n]
    each = (np.abs(a[i:i + n][ok] - b[i + off:i + off + n][ok]) < .5).mean(0)
    good.append(s)
    if s < 1: bad.append((t, each))
good = np.array(good)
if len(sys.argv) > 4: np.savez(sys.argv[4], a=a, b=b, starts=starts, off=off)
print(f"phase {late} of {run[0]}..{run[-1]}; {len(ticks)} ticks of {sorted(set(ticks.tolist()))} samples, starts {off} later")
print(f"{len(good)} ticks heard: {(good == 1).mean():.2%} completely the same, {good.mean():.2%} of all samples; {len(slips)} slips {slips[:8]}")
for t, each in bad[:show]: print(f"  tick {t}: channels {' '.join(f'{x:.1%}' for x in each)}")
