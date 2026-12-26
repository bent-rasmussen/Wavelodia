"""Compares a TFMX or ProTracker song with a dump of the emulated Amiga: registers and the raw sound of each voice.

usage: compare_chip.py SONG UADE SEVEN|- [SECONDS] [SHOW] [TUNE]
A TFMX song is the mdat file with its smpl beside it. UADE is a path stem: .regs holds the period and volume of
four voices and .f32 their sound, once every 80 clocks. SEVEN says that seven voices play.

Where on the screen the Amiga is when the song begins is up to chance, and it decides when notes are heard.
So the program dump_chip plays the song from many places, and the best one counts.
"""
import os, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
import numpy as np
from ours import program

EXE = program("dump_chip")
song, uade, seven = sys.argv[1], sys.argv[2], sys.argv[3].upper() == "SEVEN"
seconds, show, tune = (int(sys.argv[k]) if len(sys.argv) > k else d for k, d in ((4, 20), (5, 0), (6, 0)))
WANTED, TICK = seconds * 44336, 70940 / 80
their_regs = np.fromfile(uade + ".regs", "<u2").reshape(-1, 4, 2).astype(int)
their_sound = np.fromfile(uade + ".f32", "<f4").reshape(-1, 4)
# With seven voices the song begins a moment before the dump does.
EARLY = 1000 if seven else 0
their_regs = np.concatenate([np.repeat(their_regs[:1], EARLY, 0), their_regs])
their_sound = np.concatenate([np.zeros((EARLY, 4), "<f4"), their_sound])

def dump(line, clock, frames):
    """Our song, begun on this line of the picture and so many clocks into it."""
    with tempfile.TemporaryDirectory() as d:
        r = subprocess.run([EXE, song, d + "/x", str(frames), str(tune), "80", str(line % 227), str(clock % 80)], capture_output=True, text=True)
        if r.returncode: sys.exit(r.stderr[-300:])
        return np.fromfile(d + "/x.regs", "<u2").reshape(-1, 4, 2).astype(int), np.fromfile(d + "/x.f32", "<f4").reshape(-1, 4)

db = lambda e, s: 10 * np.log10((e + 1e-12) / (s + 1e-12))
regs, _ = dump(119, 73, WANTED)
n = min(60000, len(their_regs) - 6000)
start = max(range(980, 1010) if seven else range(300, 12000), key=lambda k: (their_regs[k:k + n:97] == regs[:n:97]).mean())
start = max(range(start - 5, start + 6) if seven else range(start - 50, start + 51), key=lambda k: (their_regs[k:k + n:5] == regs[:n:5]).mean())
# Enough to hear something.
room = min(len(their_sound) - start - 20, WANTED); heard = min(30000, room)
while heard < room and (their_sound[start:start + heard] ** 2).mean() < 1e-6: heard = min(heard + 20000, room)

def score(place):
    line, clock, starts = place; _, sound = dump(line, clock, heard)
    return min((round(db(((sound - their_sound[k:k + heard]) ** 2).mean(), (their_sound[k:k + heard] ** 2).mean()), 2), line, clock, k) for k in starts)
with ThreadPoolExecutor(3) as pool:
    starts = range(985, 1005) if seven else range(start - 5, start + 6)
    best = min(pool.map(score, [(l, c, starts) for l in range(0, 227, 16) for c in range(0, 80, 16)]))
    for reach, by in ((12, 4), (3, 1)):
        _, line, clock, start = best
        best = min(pool.map(score, [(l % 227, c % 80, range(start - 1, start + 2)) for l in range(line - reach, line + reach + 1, by) for c in range(clock - reach, clock + reach + 1, by)]))
_, line, clock, start = best
regs, sound = dump(line, clock, WANTED)
n = min(len(sound), len(their_sound) - start) - 2
ours, theirs, sound, their_sound = regs[:n], their_regs[start:start + n], sound[:n], their_sound[start:start + n]
# The emulated chip has nothing shorter than 113.
ours[:, :, 0] = np.maximum(ours[:, :, 0], 113)
# A register may be written just before or just after the moment that is looked at. The pitch of silence does not count.
same = ours == theirs
for d in (-1, 1): same |= ours == np.roll(their_regs, d, 0)[start:start + n]
same[:, :, 0] |= (ours[:, :, 1] == 0) & (theirs[:, :, 1] == 0)
print(f"{os.path.basename(song)}, line {line}: period {same[:, :, 0].mean():.3%}, volume {same[:, :, 1].mean():.3%}, sound "
      + " ".join("-" if (their_sound[:, v] ** 2).mean() < 1e-9 else f"{db(((sound[:, v] - their_sound[:, v]) ** 2).mean(), (their_sound[:, v] ** 2).mean()):.1f}" for v in range(4)) + f" dB ({n / 44336:.0f} s)")
last = {}
for f, v, k in np.argwhere(~same):
    if show and f > last.get((v, k), -9000) + 800:
        print(f"    tick {f / TICK:.2f} voice {v} {('period', 'volume')[k]}: ours {ours[f, v, k]}, theirs {theirs[f, v, k]}"); show -= 1
    last[v, k] = f
