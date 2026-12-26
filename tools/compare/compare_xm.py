"""Our FastTracker 2 player against the original, frame by frame.

The original is ft2play by Olav Sorensen (https://github.com/8bitbubsy/ft2play), compiled here by cc.py.
Needs numpy, pycparser and llvmlite, and `cargo build --release -p wavelodia-tools`.

    compare_xm.py FOLDER_OF_FT2PLAY SECONDS SONG...
    compare_xm.py FOLDER_OF_FT2PLAY SECONDS --random HOW_MANY FIRST
"""
import ctypes, os, sys, tempfile
from functools import partial
import numpy as np
from cc import Unit
from compare_it import compare
from make_xm import scramble

HERE = os.path.dirname(os.path.abspath(__file__))
RATE = 44100
FILES = ["tables.c", "snd_masm.c", "pmp_mix.c", "pmp_main.c", "pmplay.c"]


def build(source):
    u = Unit(packed={f"{n}Typ_t" for n in ("songHeader", "sampleHeader", "instrHeader", "patternHeader", "ton")} | {"modSampleTyp", "songMOD31HeaderTyp", "songMOD15HeaderTyp"})
    for f in FILES:
        u.add(os.path.join(source, f), {"AUDIODRIVER_SDL": ""})
    # It has to lie beside the headers it asks for.
    text = open(os.path.join(HERE, "xm_stub.c")).read().replace('#include "', '#include "' + source.replace("\\", "/") + "/")
    with tempfile.TemporaryDirectory() as t:
        stub = os.path.join(t, "stub.c")
        open(stub, "w").write(text)
        u.add(stub, {"AUDIODRIVER_SDL": ""})
        return u.finish()


def original(u, song, seconds):
    if u.fn("ref_load", ctypes.c_int, ctypes.c_char_p, ctypes.c_int)(song.encode("mbcs"), RATE):
        return None
    tick = u.fn("ref_tick", ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p)
    out, state = np.zeros(2 * RATE * 3, "<i2"), np.zeros(4, "<i4")
    sound, ticks, n = [], [], 0
    while n < seconds * RATE:
        k = tick(out.ctypes.data, state.ctypes.data)
        sound.append(out[:2 * k].copy())
        ticks.append((k, state[0], state[1]))
        n += k
    return np.concatenate(sound).reshape(-1, 2).astype(int), np.array(ticks)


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
                song = os.path.join(t, "song.xm")
                open(song, "wb").write(scramble(seed))
                print(seed, compare(partial(original, u), song, seconds, t), flush=True)
