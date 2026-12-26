"""Compares the waveform of each AHX voice in each tick with the real player on an emulated Amiga.

usage: compare_ahx_waves.py UADE SECONDS SONG...

UADE is a program that writes a dump of a song at 443361.875 Hz (see tools/README.md): UADE SONG OUT FRAMES.
compare_uade.py looks at pitch and volume, which can be right while the waveform is wrong.

The chip's loop of 640 bytes runs freely, so where it stands depends on all that was played before. Each tick is
therefore compared with ours from each of the 640 places, and the best counts. A wrong waveform fits none of them.
At period 113 the chip has no time to fetch every byte, and which ones it repeats is chance: those are counted apart.
In songs with 100 ticks a second or more, a few ticks may differ because AHX is still copying the wave while it plays.
"""
import os, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
import numpy as np
import ours

FINE = 443361.875
RATE = FINE / 10
CLOCK = 3546895
# Our voices go to 1, those of UADE to a half.
GAIN = 2.0
LIMIT = 113

def pieces(voice, length):
    return np.lib.stride_tricks.sliding_window_view(voice, length)

def check(uade, seconds, song, folder):
    theirs, mine = os.path.join(folder, "theirs"), os.path.join(folder, "mine")
    def play(start):
        subprocess.run([ours.program("dump"), song, mine, str(RATE), str(seconds), *[str(start)] * 4], check=True, capture_output=True)
        return np.fromfile(mine + ".f32", "<f4").reshape(-1, 4)
    subprocess.run([uade, song, theirs, str(int(FINE * (seconds + 1)))], capture_output=True)
    play(0)
    regs = np.fromfile(theirs + ".regs", "<u2").reshape(-1, 4, 2).astype(int)
    sound = np.fromfile(theirs + ".f32", "<f4").reshape(-1, 4)
    sound = sound[:len(sound) // 10 * 10].reshape(-1, 10, 4).mean(1)
    ticks = np.fromfile(mine + ".ticks", "<u2").reshape(-1, 4, 3).astype(int)
    with open(song, "rb") as f:
        cia = [14209, 7104, 4736, 3552][f.read(7)[6] >> 5 & 3] + 1
    tick = RATE * cia * 5 / CLOCK

    # How much later the emulator begins: about, and then for each voice from the moments its pitch changes.
    def alike(late):
        at = ((late + np.arange(len(ticks)) + 0.5) * tick * 10).astype(int)
        at = at[at < len(regs)]
        return (regs[at] == ticks[:len(at), :, :2]).mean()
    lates = np.arange(0, 4, 0.05)
    scores = np.array([alike(l) for l in lates])
    about = lates[scores == scores.max()].mean()
    late = []
    for c in range(4):
        when = (np.flatnonzero(np.diff(regs[:, c, 0])) + 1) / 10 / tick - about
        off = (when - np.round(when))[(np.round(when) >= 1) & (np.round(when) < len(ticks))]
        late.append(round((about + (np.median(off) if len(off) else 0)) * tick))

    skip, length = int(tick * 0.25), int(tick * 0.6)
    def left(voices, c, k):
        """What remains of ours without theirs: 0 is the same, 1 and more nothing in common."""
        slack = ticks[k, c, 0] * 10 // 800 + 4
        at = int(k * tick) + skip
        x, y = voices[at:at + length, c], sound[at + late[c] - slack:at + late[c] + length + slack, c]
        if len(x) < length or len(y) < length + 2 * slack:
            return None
        w = pieces(y, length)
        power, other = x @ x, (w * w).sum(1)
        if power < 1e-5:
            return 0.0 if other.min() < 1e-5 else 9.0
        return float(np.sqrt(max((power - 2 * GAIN * (w @ x) + GAIN ** 2 * other).min(), 0) / power))

    some = np.random.default_rng(1)
    looked = []
    for c in range(4):
        steady = [k for k in range(3, len(ticks) - 3) if ticks[k, c, 1] >= 4 and (ticks[k - 1:k + 2, c, 0] == ticks[k, c, 0]).all()]
        looked += [(c, int(k)) for k in (steady if len(steady) < 150 else some.choice(steady, 150, False))]
    best = {}
    for start in range(640):
        voices = play(start)
        for j in looked:
            if best.get(j, 9) > 0.1 and (v := left(voices, *j)) is not None:
                best[j] = min(best.get(j, 9), v)
    wrong = [(k, c, round(v, 2), ["triangle", "sawtooth", "square", "noise"][ticks[k, c, 2]], int(ticks[k, c, 0])) for (c, k), v in sorted(best.items()) if v > 0.4]
    chance = [w for w in wrong if w[4] <= LIMIT]
    wrong = [w for w in wrong if w[4] > LIMIT]
    return f"{len(best)} ticks, {len(wrong)} wrong, {len(chance)} apart at the chip's limit" + (f": {wrong[:5]}" if wrong else "")

if __name__ == "__main__":
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    def one(song):
        with tempfile.TemporaryDirectory() as folder:
            return os.path.basename(song), check(sys.argv[1], float(sys.argv[2]), song, folder)
    with ThreadPoolExecutor(4) as pool:
        for name, said in pool.map(one, sys.argv[3:]):
            print(name, said, flush=True)
