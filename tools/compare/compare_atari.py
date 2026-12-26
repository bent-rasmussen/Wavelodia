"""Compares a TFMX song for the Atari ST with a dump of the player that UADE has for it.

usage: compare_atari.py SONG UADE [SHOW] [TUNE]
UADE is a path stem: .regs holds the period and volume of four voices, once every 80 clocks. The player there has the
Amiga stand in for the Atari's chip, so this works out what it tells the Amiga from what ours tells the Atari's.
"""
import os, subprocess, sys, tempfile
import numpy as np
from ours import program

song, uade, show, tune = sys.argv[1], sys.argv[2], int(sys.argv[3]) if len(sys.argv) > 3 else 0, sys.argv[4] if len(sys.argv) > 4 else "0"
TICK = 70937.5 / 80
theirs = np.fromfile(uade + ".regs", "<u2").reshape(-1, 4, 2).astype(int)[:, (0, 3, 2)]
with tempfile.TemporaryDirectory() as d:
    r = subprocess.run([program("dump_atari"), song, d + "/x", str(int(len(theirs) / TICK)), tune], capture_output=True, text=True)
    if r.returncode: sys.exit(r.stderr[-300:])
    r = np.fromfile(d + "/x", "u1").reshape(-1, 14).astype(int)
LOUD = np.array([0, 1, 2, 3, 4, 6, 8, 10, 13, 16, 20, 24, 30, 38, 48, 64] + [32] * 16)
ours = np.zeros((len(r), 3, 2), int)
for v in range(3):
    tone, noise = r[:, 7] >> v & 1 == 0, r[:, 7] >> (3 + v) & 1 == 0
    # It plays the tone or the noise, but never both.
    ours[:, v, 0] = np.where(tone, (r[:, 2 * v] | (r[:, 2 * v + 1] & 15) << 8) * 7 + 1, np.where(noise, 640 - 16 * (r[:, 6] & 31), 256))
    ours[:, v, 1] = np.where(tone | noise, LOUD[r[:, 8 + v] & 31], 0)
def at(start): return theirs[np.minimum((start + np.arange(len(ours)) * TICK).astype(int), len(theirs) - 1)]
start = max(range(0, 30000, 100), key=lambda s: (at(s)[:-40] == ours[:-40]).mean())
start = max(range(start - 900, start + 900, 20), key=lambda s: (at(s)[:-40] == ours[:-40]).mean())
n = len(ours) - 40; ours, theirs = ours[:n], at(start)[:n]
same = ours == theirs
heard = (ours[:, :, 1] > 0) | (theirs[:, :, 1] > 0)
print(f"{os.path.basename(song)}: period {same[:, :, 0].mean():.3%}, while heard {same[:, :, 0][heard].mean():.3%}, volume {same[:, :, 1].mean():.3%} ({n / 50:.0f} s from frame {start})")
for t, v, k in np.argwhere(~same)[:show]: print(f"    tick {t} voice {v} {('period', 'volume')[k]}: ours {ours[t, v, k]}, theirs {theirs[t, v, k]}  {r[t]}")
