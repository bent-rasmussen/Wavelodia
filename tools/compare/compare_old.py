"""Compares modules with 15 samples with the players of their time on an emulated Amiga: pitch and volume of each voice.

usage: compare_old.py SONG UADE [SECONDS] [SHOW]
UADE is a path stem: .regs holds period and volume of four voices, once every 80 clocks. Lasts a few seconds a song.
"""
import os, subprocess, sys, tempfile
import numpy as np
from ours import program

song, uade = sys.argv[1], sys.argv[2]
seconds, show = (int(sys.argv[k]) if len(sys.argv) > k else d for k, d in ((3, 28), (4, 6)))
RATE, TICK = 44336, 70940 / 80
theirs = np.fromfile(uade + ".regs", "<u2").reshape(-1, 4, 2).astype(int)
with tempfile.TemporaryDirectory() as d:
    ran = subprocess.run([program("dump_chip"), song, d + "/x", str(seconds * RATE)], capture_output=True, text=True)
    if ran.returncode: sys.exit(ran.stderr[-300:])
    ours = np.fromfile(d + "/x.regs", "<u2").reshape(-1, 4, 2).astype(int)
ours[:, :, 0] = np.maximum(ours[:, :, 0], 113)
# Theirs begins with the first note that is heard, and so does ours. From there to the frame.
sounds = lambda x: int(np.argmax((x[:, :, 1] > 0).any(axis=1)))
guess = sounds(theirs) - sounds(ours)
# Players do not agree on the tempo: whether 120 means fifty times a second, and whether it is heeded at all.
own = (240 - min(open(song, 'rb').read()[471], 239)) * 122 / (709379 / 50)
def alike(k, r=1.0, long=12):
    a = ours[:long * RATE:101]
    at = (k + np.arange(len(a)) * 101 * r).astype(int)
    ok = (at >= 0) & (at < len(theirs))
    return (a[ok] == theirs[at[ok]]).mean() if ok.sum() > 200 else 0
start, r = max(((guess + t * 222, r) for t in range(-32, 33) for r in {1.0, own, 1 / own}), key=lambda x: alike(*x))
start = max(range(start - 300, start + 301, 20), key=lambda k: alike(k, r))
n = int(min(len(ours), (len(theirs) - start - 400) / r))
# Every tenth frame is enough: that is 0.2 thousandths of a second.
STEP = 10
a = ours[:n:STEP]
at = (start + np.arange(len(a)) * STEP * r).astype(int)
# The interrupt is at another moment than ours in some players, so what is right within a third of a tick is right.
same = np.zeros(a.shape, bool)
for d in range(-300, 301, 20):
    same |= a == theirs[np.clip(at + d, 0, len(theirs) - 1)]
quiet = (a[:, :, 1] == 0) & (theirs[np.clip(at, 0, len(theirs) - 1), :, 1] == 0)
same[:, :, 0] |= quiet
name = os.path.splitext(os.path.basename(song))[0]
print(f"{name}: {ran.stderr.splitlines()[0][:70]} | pitch {same[:, :, 0].mean():.2%} volume {same[:, :, 1].mean():.2%} (begins {start / TICK:.2f} ticks later, tempo {r:.3f}, {n / RATE:.0f} s)")
last = {}
for f, v, k in np.argwhere(~same) * [STEP, 1, 1]:
    if show and f > last.get((v, k), -9000) + 2 * TICK:
        print(f"    {f / RATE:6.2f} s, tick {f / TICK:7.2f}, voice {v + 1} {('period', 'volume')[k]}: ours {ours[f, v, k]}, theirs {theirs[min(int(start + f * r), len(theirs) - 1), v, k]}"); show -= 1
    last[v, k] = f
