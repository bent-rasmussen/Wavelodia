"""Our Impulse Tracker player against the original, frame by frame.

The original is it2play by Olav Sorensen (https://github.com/8bitbubsy/it2play), compiled here by cc.py.
Needs numpy, pycparser and llvmlite, and `cargo build --release -p wavelodia-tools`.

    compare_it.py FOLDER_OF_IT2PLAY SECONDS SONG...
    compare_it.py FOLDER_OF_IT2PLAY SECONDS --random HOW_MANY FIRST
"""
import ctypes, os, subprocess, sys, tempfile
from functools import partial
import numpy as np
from cc import Unit
from ours import program
import make_it as m

HERE = os.path.dirname(os.path.abspath(__file__))
OURS = program("dump_tracker")
RATE = 45454
FILES = ["it_structs.c", "it_tables.c", "it_m_eff.c", "it_music.c", "it_d_rm.c", "loaders/it.c", "loaders/s3m.c", "loaders/mmcmp/mmcmp.c"] + [
    f"it2drivers/{f}.c" for f in ("sb16mmx", "sb16mmx_m", "zerovol", "sb16", "sb16_m", "wavwriter", "wavwriter_m", "hq", "hq_m", "hq_fixsample")]


def build(source):
    u = Unit()
    for f in FILES:
        u.add(os.path.join(source, f), {"AUDIODRIVER_SDL": ""})
    # It has to lie beside the headers it asks for.
    text = open(os.path.join(HERE, "it_stub.c")).read().replace('#include "', '#include "' + source.replace("\\", "/") + "/")
    with tempfile.TemporaryDirectory() as t:
        stub = os.path.join(t, "stub.c")
        open(stub, "w").write(text)
        u.add(stub, {"AUDIODRIVER_SDL": ""})
        return u.finish()


def original(u, song, seconds):
    """Its sound, and the length, order and row of every tick."""
    r = u.fn("ref_load", ctypes.c_int, ctypes.c_char_p, ctypes.c_int)(song.encode("mbcs"), RATE)
    if r:
        return None
    tick = u.fn("ref_tick", ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p)
    out, state = np.zeros(20000, "<i2"), np.zeros(128 * 7 + 4, "<i4")
    sound, ticks, n = [], [], 0
    while n < seconds * RATE:
        k = tick(out.ctypes.data, state.ctypes.data)
        if k < 0:
            break
        sound.append(out[:2 * k].copy())
        ticks.append((k, state[-4], state[-3]))
        n += k
    return np.concatenate(sound).reshape(-1, 2).astype(int), np.array(ticks)


def compare(original, song, seconds, folder):
    """`original` gives the sound of a song, and the length, order and row of every tick."""
    r = subprocess.run([OURS, song, str(seconds), os.path.join(folder, "ours")], capture_output=True, text=True)
    if r.returncode:
        return "WE FAILED: " + r.stderr[-300:]
    theirs = original(song, seconds)
    if theirs is None:
        return "the original refuses it, we play it"
    sound, ticks = theirs
    ours = np.fromfile(os.path.join(folder, "ours.pcm"), "<i2").reshape(-1, 2).astype(int)
    n = min(len(sound), len(ours))
    apart = np.abs(sound[:n] - ours[:n]).max(1)
    bad = np.flatnonzero(apart)
    if not len(bad):
        return f"same, {n} frames"
    start = np.concatenate([[0], np.cumsum(ticks[:, 0])])
    k = np.searchsorted(start, bad[0], "right") - 1
    return f"{100 * (1 - len(bad) / n):.3f} % alike, first apart at tick {k} (order {ticks[k, 1]} row {ticks[k, 2]}), frame {bad[0] - start[k]}, by {apart.max()} at most"


KINDS = {"plain": (9, False), "amiga": (1, False), "mono old": (24, False), "old G": (49, False), "no instruments": (9, True), "no instruments old": (49, True)}


def scramble(seed, flags, bare):
    r = m.rnd
    r.seed(seed)
    s = m.sounds()
    channels = r.choice([4, 12, 30, 64])
    if r.random() < 0.5:
        s += [m.sample("nothing", []), m.sample("one point", [0.5]), m.sample("tiny", [0.9, -0.9], flags=m.LOOP, loop=(0, 2)),
              m.sample("three", [0.9, 0, -0.9], wide=True, flags=m.LOOP | m.PINGPONG, loop=(0, 3)), m.sample("fast", m.noise[:900], flags=m.LOOP | m.PINGPONG, loop=(3, 7), c5=400000),
              m.sample("slow", m.noise[:40], wide=True, c5=60), m.sample("held", m.noise[:500], flags=m.SUSTAIN | m.SUSTAIN_PINGPONG, held=(20, 23))]
    i = [] if bare else m.random_instruments(20, len(s))
    patterns = [m.scribble(len(s), len(i), channels, r.choice([16, 64, 100]), r.choice([m.STILL, m.MOVING]), notes=r.choice([(0, 119), (30, 90)]), chance=r.choice([0.1, 0.35, 0.8])) for _ in range(3)]
    return m.module("many", i, s, patterns, [0, 1, 254, 2, 1], flags=flags, speed=r.choice([1, 3, 6, 9]), tempo=r.choice([80, 125, 220]), whole=r.choice([128, 90]), mix=r.choice([20, 48, 128]),
                    apart=r.choice([128, 70, 0]), pans=[r.choice([0, 16, 32, 48, 64, 100, 40]) for _ in range(64)], volumes=[r.choice([64, 64, 40]) for _ in range(64)], macros=m.macros() if r.random() < 0.4 else None)


if __name__ == "__main__":
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    u, seconds = build(sys.argv[1]), int(sys.argv[2])
    with tempfile.TemporaryDirectory(dir=os.path.join(HERE, "../../target")) as t:
        if sys.argv[3] != "--random":
            for song in sys.argv[3:]:
                print(os.path.basename(song), compare(partial(original, u), song, seconds, t), flush=True)
        else:
            many, first = int(sys.argv[4]), int(sys.argv[5])
            for seed in range(first, first + many):
                for name, kind in KINDS.items():
                    song = os.path.join(t, "song.it")
                    open(song, "wb").write(scramble(seed, *kind))
                    print(seed, name + ":", compare(partial(original, u), song, seconds, t), flush=True)
