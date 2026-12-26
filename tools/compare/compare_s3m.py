"""Our Scream Tracker 3 player against the original, frame by frame.

The original is st3play by Olav Sorensen (https://github.com/8bitbubsy/st3play), compiled here by cc.py. It is taken
at the rate of the card, before it is made ready for the sound card of today.
Needs numpy, pycparser and llvmlite, and `cargo build --release -p wavelodia-tools` (but not for --alone).

    compare_s3m.py FOLDER_OF_ST3PLAY SECONDS SONG...
    compare_s3m.py FOLDER_OF_ST3PLAY SECONDS --random HOW_MANY FIRST
    compare_s3m.py FOLDER_OF_ST3PLAY SECONDS --alone FOLDER_FOR_WAVS SONG...

--alone plays the original only, tells what it is like and writes WAVs of it. A FOLDER_FOR_WAVS of - writes none.
--card sb or --card gus, anywhere, gives the original that card and not the one the song asks for.
--mend WHAT, anywhere, puts right what st3play may have wrong, one or more of these with commas between them:
    speed   notes above 65535 Hz: st3play loses their speed when it takes a number for one below nothing
    ticks   on a Sound Blaster, a whole number of frames to a tick
    level   on a Sound Blaster, louder in stereo, as checkheader() has it
    sides   on a Sound Blaster, the first eight channels on the left
    loops   on a Sound Blaster, loops of more than 32768 points
    all     all of these
"""
import ctypes, os, subprocess, sys, tempfile, wave
from functools import partial
import numpy as np
from cc import Unit
from ours import program
from make_s3m import scramble

HERE = os.path.dirname(os.path.abspath(__file__))
OURS = program("dump_tracker")
CARDS = {"own": -1, "gus": 0, "sb": 1}
MENDS = {"speed": 1, "ticks": 2, "level": 4, "sides": 8, "loops": 16, "all": 31}
REFUSED = {1: "cannot be loaded", 2: "cannot be started", 3: "hangs as it begins", 4: "has no tempo", 5: "crashes as it loads"}


def build(source):
    # All of it is in the stub, which has to lie beside the headers it asks for.
    u = Unit(packed={"ds_fileheader", "ds_smp", "ds_adl"})
    text = open(os.path.join(HERE, "s3m_stub.c")).read().replace('#include "', '#include "' + os.path.abspath(source).replace("\\", "/") + "/")
    with tempfile.TemporaryDirectory(dir=os.path.join(HERE, "../../target")) as t:
        stub = os.path.join(t, "stub.c")
        open(stub, "w").write(text)
        u.add(stub, {"AUDIODRIVER_SDL": ""})
        return u.finish()


class Played:
    """What the original made of a song: `why` it did not, or its sound, and for every tick the frames of both, order, row and tick."""

    def __init__(self, u, song, seconds, card=-1, mend=0):
        data, info = open(song, "rb").read(), np.zeros(4, "<i4")
        self.why = REFUSED.get(u.fn("ref_load", ctypes.c_int, ctypes.c_char_p, ctypes.c_uint, ctypes.c_int, ctypes.c_int, ctypes.c_void_p)(data, len(data), card, mend, info.ctypes.data))
        if self.why:
            return
        self.rate, self.fm_rate = (u.fn(f, ctypes.c_double)() for f in ("ref_rate", "ref_fm_rate"))
        self.card = f"SB Pro {'stereo' if info[1] else 'mono'}" if info[0] else f"GUS {info[2]} voices{'' if info[1] else ' mono'}"
        tick = u.fn("ref_tick", ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p)
        out, fm, state = np.zeros(40000, "<i2"), np.zeros(40000, "<i2"), np.zeros(6, "<i4")
        pcm, opl, ticks, n, self.ends, behind, lost = [], [], [], 0, "", None, None
        while n < seconds * self.rate:
            k = tick(out.ctypes.data, fm.ctypes.data, state.ctypes.data)
            if k < 0:
                self.ends = f" (the original {'hangs' if k == -1 else 'crashes'} at tick {len(ticks)})"
                break
            pcm.append(out[:2 * k].copy())
            opl.append(fm[:state[3]].copy())
            if state[4] and behind is None:
                behind = len(ticks)
            if state[5] and lost is None:
                lost = len(ticks)
            ticks.append((k, state[3], *state[:3]))
            n += k
        if behind is not None:
            # Not wrong, but a difference from here on may be one of what each of us thinks is there.
            self.ends += f" (the original reads behind a pattern from tick {behind} on)"
        if lost is not None and not mend & MENDS["speed"]:
            self.ends += f" (the original loses the speed of a note at tick {lost}: see --mend speed)"
        nothing = [np.zeros(0, "<i2")]
        self.pcm = np.concatenate(nothing + pcm).reshape(-1, 2).astype(int)
        self.fm = np.concatenate(nothing + opl).reshape(-1, 1).astype(int) if info[3] else None
        self.ticks = np.array(ticks).reshape(-1, 5)


def apart(theirs, ours, lengths, ticks):
    """Nothing if both are alike, or where they first are not."""
    n = min(len(theirs), len(ours))
    # The last tick may be missing, but not more.
    if len(theirs) - n > 2 * lengths.max(initial=0):
        return f"we stop after {n} of {len(theirs)} frames"
    by = np.abs(theirs[:n] - ours[:n]).max(1)
    bad = np.flatnonzero(by)
    if not len(bad):
        return None
    start = np.concatenate([[0], np.cumsum(lengths)])
    k = np.searchsorted(start, bad[0], "right") - 1
    order, row, tick = ticks[k, 2:]
    at = bad[0]
    return f"{100 * (1 - len(bad) / n):.3f} % alike, first apart at tick {k} (order {order} row {row} tick {tick}), frame {at - start[k]}, {theirs[at].tolist()} but ours {ours[at].tolist()}, by {by.max()} at most"


def compare(original, song, seconds, folder):
    for end in (".pcm", ".fm"):
        if os.path.exists(os.path.join(folder, "ours" + end)):
            os.remove(os.path.join(folder, "ours" + end))
    try:
        r = subprocess.run([OURS, song, str(seconds), os.path.join(folder, "ours")], capture_output=True, text=True, timeout=60 + 10 * seconds)
    except subprocess.TimeoutExpired:
        return "WE HANG"
    theirs = original(song, seconds)
    if "Nothing" in r.stderr and not theirs.why:
        return "we refuse it, and the original plays its first pattern"
    if r.returncode:
        return "WE FAILED: " + r.stderr[-300:] + (f" (the original: {theirs.why})" if theirs.why else "")
    if theirs.why:
        return f"the original {theirs.why}, we play it"
    pcm = np.fromfile(os.path.join(folder, "ours.pcm"), "<i2").reshape(-1, 2).astype(int)
    fm = os.path.join(folder, "ours.fm")
    wrong = [("", apart(theirs.pcm, pcm, theirs.ticks[:, 0], theirs.ticks))]
    if theirs.fm is not None:
        wrong.append(("FM: ", apart(theirs.fm, np.fromfile(fm, "<i2").reshape(-1, 1).astype(int), theirs.ticks[:, 1], theirs.ticks) if os.path.exists(fm) else "we give none"))
    elif os.path.exists(fm):
        wrong.append(("FM: ", "we give some, and there is no channel for it"))
    said = "; ".join(name + w for name, w in wrong if w)
    if said:
        return f"{theirs.card}: {said}{theirs.ends}"
    return f"same, {min(len(theirs.pcm), len(pcm))} frames ({theirs.card})" + (f", {len(theirs.fm)} of FM" if theirs.fm is not None else "") + theirs.ends


def at_rate(sound, rate, to):
    """All of it at another rate, by way of its spectrum. Silence at the end, for what is there comes round to the beginning."""
    n = 1 << int(np.ceil(np.log2(len(sound) + rate)))
    m = round(n * to / rate / 2) * 2
    bins = np.fft.rfft(sound, n, axis=0)[:m // 2 + 1]
    return np.fft.irfft(bins, m, axis=0)[:int(len(sound) * to / rate)] * m / n


def together(p, to=48000):
    """Both chips in one, as st3play mixes them."""
    out = at_rate(p.pcm, p.rate, to)
    if p.fm is not None and p.fm.any():
        fm = at_rate(p.fm - p.fm.mean(), p.fm_rate, to)
        n = min(len(out), len(fm))
        out = out[:n] * 2 / 3 + fm[:n]
    return out


def alone(p, wav):
    if p.why:
        return "the original " + p.why
    clipped = lambda v, low, high: 100 * ((v <= low) | (v >= high)).any(1).mean()
    said = f"{p.card}, {p.rate:.2f} per second, {len(p.pcm)} frames, peak {np.abs(p.pcm).max(initial=0)}, rms {np.sqrt((p.pcm ** 2.0).mean()):.0f}, {clipped(p.pcm, -32768, 127 << 8 if p.card[0] == 'S' else 32767):.3f} % clipped"
    if p.fm is not None:
        said += f"; FM {len(p.fm)} frames, peak {np.abs(p.fm).max(initial=0)}, rms {np.sqrt((p.fm ** 2.0).mean()):.0f}, {clipped(p.fm, -32768, 32767):.3f} % clipped"
    if wav:
        both = together(p)
        said += f"; both {np.abs(both).max():.0f}"
        with wave.open(wav, "wb") as w:
            w.setparams((2, 2, 48000, 0, "NONE", ""))
            w.writeframes(np.clip(np.round(both), -32768, 32767).astype("<i2").tobytes())
    return said + p.ends


if __name__ == "__main__":
    args = sys.argv[1:]
    def option(name, usual):
        if name not in args: return usual
        k = args.index(name)
        value = args[k + 1:k + 2]
        del args[k:k + 2]
        return value[0] if value else ""
    card, mend = option("--card", "own"), [m for m in option("--mend", "").split(",") if m]
    if len(args) < 3 or card not in CARDS or not set(mend) <= set(MENDS):
        sys.exit(__doc__)
    seconds = int(args[1])
    original = partial(Played, build(args[0]), card=CARDS[card], mend=31 if "all" in mend else sum(MENDS[m] for m in set(mend)))
    with tempfile.TemporaryDirectory(dir=os.path.join(HERE, "../../target")) as t:
        if args[2] == "--alone":
            for song in args[4:]:
                name = os.path.basename(song)
                print(name + ":", alone(original(song, seconds), None if args[3] == "-" else os.path.join(args[3], name + ".wav")), flush=True)
        elif args[2] == "--random":
            many, first = int(args[3]), int(args[4])
            for seed in range(first, first + many):
                song = os.path.join(t, "song.s3m")
                open(song, "wb").write(scramble(seed))
                print(seed, compare(original, song, seconds, t), flush=True)
        else:
            for song in args[2:]:
                print(os.path.basename(song), compare(original, song, seconds, t), flush=True)
