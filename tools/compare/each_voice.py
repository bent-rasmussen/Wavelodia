"""Every voice of a song by itself, in Enhanced against Clean: which of them has lost something, in which band, and what took it?

In a whole song a soft voice at the back drowns in the others, and no measure of the song tells that it became dull. And what
each switch does to a sound by itself says nothing of what all of them do together, with the knobs as somebody has them. So
here everything stays on that is on for a listener: Depth, Room, echoes, the output stage, headphones.

    each_voice.py PROGRAM SONGS [--seconds 60] [--voices 1,3] [--sound "--depth 0.7 --stage tape"] [--headphones] [--why]
                  [--against OLD] [--limit 1.5] [--jobs 3] [--all]

PROGRAM is the command line program. SONGS is a file (.txt) with one path in each line, or one song. Every switch is on, and the knobs
stand as in HARD below, which is more than any preset has; --sound turns some of them otherwise. With --against each voice is also held
against the same in an older build.

How it counts: each voice is as strong as in the song, for what the program does to the strength of a file is taken out. How
much louder Enhanced is as a whole is taken out too. The song is cut into pieces of 3 seconds, and in each of them a band counts
if it is less than 35 dB below all of that voice. A line tells how far each band is from Clean in the middle piece, and then
in which bands more than a quarter of the pieces are below --limit. "heard" is how far the voice lies below the song in the band that lost
most: what is 20 dB below is hidden by the others here, but may not be in the next song. "(hiss)" stands beside a band that has hardly
any tone in Clean. Behind a soft tone of 8 bits that is the rounding, and nobody misses it. In a cymbal it is the cymbal.
"(as in Clean)" stands beside one that has less than in the older build, but no less than Clean: it was too strong before.

--why turns off one thing at a time for the voices that lost something, and tells what gives how much back.

What it cannot tell: whether less is worse. Less hiss takes hiss, and a voice that stands far back is meant to be duller than
one in front. But each loss needs a reason that can be told. It says 1 to whoever started it if there is any.
Needs numpy, and a program with the command `voices`. A song of 12 voices takes about as long as it plays.
"""
import argparse, os, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")
import numpy as np

RATE, LONG = 48000, 9600
SWITCHES = "balance movement varied-hits placed-echoes written-echoes ringing-drums full-tails fixed-places clean-loops flowing-loops less-hiss fresh-hiss true-tuning rebuilt-synths fuller-synths separate-voices both-sides treble".split()
HARD = {"width": "0.6", "depth": "0.7", "room": "1", "bass": "0.3", "body": "0.3", "strings": "0", "punch": "0.4", "warmth": "0.5", "stage": "tape"}
NOTHING = {"stage": "off"}
BANDS = (20, 120, 250, 500, 1000, 2000, 3500, 5000, 7000, 9000, 12000, 16000, 20000)
# How much each band counts for loudness, as in ITU-R BS.1770, roughly.
WEIGHT = np.array([-9, -1, 0, 0, .7, 2, 3.5, 4, 4, 4, 4, 4.0])
PIECE, COUNTS = 15, -35.0
FREQ = np.fft.rfftfreq(LONG, 1 / RATE)


def powers(path, gain):
    """Power in each band in each fifth of a second, as strong as it was before the file was turned up by `gain` dB, and then how much
    of it is tone: what stands out of the other frequencies of the band by 9 dB. In hiss that is 3 %."""
    with open(path, "rb") as f:
        b = f.read()
    i = b.index(b"data") + 4
    size = int.from_bytes(b[i:i + 4], "little")
    a = np.frombuffer(b, np.uint8, size // 6 * 6, i + 4).reshape(-1, 2, 3).astype(np.int32)
    x = ((a[:, :, 0] << 8 | a[:, :, 1] << 16 | a[:, :, 2] << 24) >> 8) / 8388608 * 10 ** (-gain / 20)
    n = len(x) // LONG
    p = (abs(np.fft.rfft(x[:n * LONG].reshape(n, LONG, 2) * np.hanning(LONG)[None, :, None], axis=1)) ** 2).sum(axis=2) / LONG ** 2
    bands = [p[:, (FREQ >= lo) & (FREQ < hi)] for lo, hi in zip(BANDS, BANDS[1:])]
    tones = [np.where(b > 8 * np.median(b, axis=1, keepdims=True), b, 0).sum(axis=1) for b in bands]
    return np.array([b.sum(axis=1) for b in bands]).T, np.array(tones).T


def play(program, song, mode, flags, seconds, voices=None):
    """The powers of the whole song (None) and of each voice that is heard."""
    flags = [*flags, *(["--voices", ",".join(map(str, voices))] if voices else [])]
    with tempfile.TemporaryDirectory() as d:
        r = subprocess.run([program, "voices", song, "--mode", mode, "--quality", "live", "--seconds", str(seconds), "--out", d, *flags], capture_output=True, text=True, encoding="utf-8", errors="replace")
        if r.returncode:
            raise RuntimeError((r.stderr + r.stdout).strip()[:300])
        told = re.findall(r"^(song|voice\d+): ([-+\d.]+) dB for the file, (.+)$", r.stdout, re.M)
        return {None if who == "song" else int(who[5:]): powers(path.strip(), float(gain)) for who, gain, path in told}


def loud(p):
    return 10 * np.log10((p.mean(axis=0) * 10 ** (WEIGHT / 10)).sum() + 1e-20)


def pieces(p):
    n = len(p) // PIECE
    return p[:n * PIECE].reshape(n, PIECE, -1).mean(axis=1)


def held(clean, own, off):
    """dB of `own` over `clean` in each piece and band, and nan where there is nothing to hear."""
    n = min(len(clean), len(own))
    a, b = pieces(clean[:n]), pieces(own[:n])
    of_all = a.sum(axis=1, keepdims=True)
    counts = (a > of_all * 10 ** (COUNTS / 10)) & (of_all > of_all.max() * 1e-3)
    return np.where(counts, 10 * np.log10((b + 1e-20) / (a + 1e-20)) - off, np.nan)


def middle(d):
    return np.array([np.nan if np.isnan(c).all() else np.nanmedian(c) for c in d.T])


def less(d, limit):
    """The bands in which more than a quarter of the pieces lost more than `limit`."""
    return [i for i, c in enumerate(d.T) if (~np.isnan(c)).sum() and (c[~np.isnan(c)] < -limit).mean() > 0.25]


def in_line(d):
    return " ".join("     ." if np.isnan(v) else f"{v:+6.1f}" for v in d)


def main():
    for s in (sys.stdout, sys.stderr):
        s.reconfigure(encoding="utf-8", errors="replace")
    if os.name == "nt":  # somebody may be listening to music on this computer
        import ctypes
        ctypes.windll.kernel32.SetPriorityClass(ctypes.c_void_p(-1), 0x4000)
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("program")
    p.add_argument("songs")
    p.add_argument("--seconds", type=int, default=60)
    p.add_argument("--voices", help="only these")
    p.add_argument("--sound", default="", help="knobs and switches that stand otherwise")
    p.add_argument("--headphones", action="store_true", help="in both modes")
    p.add_argument("--against", help="an older build, beside Clean")
    p.add_argument("--limit", type=float, default=1.5)
    p.add_argument("--jobs", type=int, default=2, help="how many programs at once; each uses three threads")
    p.add_argument("--why", action="store_true")
    p.add_argument("--all", action="store_true", help="also the voices that lost nothing")
    a = p.parse_args()
    a.program = os.path.abspath(a.program)
    a.against = a.against and os.path.abspath(a.against)
    songs = [l.strip() for l in open(a.songs, encoding="utf-8") if l.strip() and not l.startswith("#")] if a.songs.endswith(".txt") else [a.songs]
    ears = ["--headphones", "on"] if a.headphones else []
    knobs = {**HARD, **{s: "on" for s in SWITCHES}}
    said = a.sound.split()
    knobs.update({k.removeprefix("--"): v for k, v in zip(said[::2], said[1::2])})
    flags = lambda k: [f for n, v in k.items() for f in ("--" + n, v)] + ears
    bases = {"Clean": (a.program, "clean", ["--width", knobs["width"], *ears])}
    if a.against:
        bases["before"] = (a.against, "enhanced", flags(knobs))
    new = (a.program, "enhanced", flags(knobs))
    told, lost, failed = 0, dict.fromkeys(bases, 0), 0
    with ThreadPoolExecutor(a.jobs) as pool:
        for song in songs:
            name = os.path.splitext(os.path.basename(song))[0]
            only = [int(v) for v in a.voices.split(",")] if a.voices else None
            try:
                own, *olds = [pool.submit(play, t[0], song, *t[1:], a.seconds, only) for t in (new, *bases.values())]
                own, olds = own.result(), {n: o.result() for n, o in zip(bases, olds)}
            except (RuntimeError, OSError) as e:
                print(f"{name}: failed, {e}", flush=True)
                failed += 1
                continue
            offs = {n: loud(own[None][0]) - loud(o[None][0]) for n, o in olds.items()}
            if not np.isfinite(own[None][0]).all() or min(o[None][0].sum() for o in (own, *olds.values())) < 1e-12:
                continue
            print(f"{name}: {', '.join(f'{d:+.1f} dB over {n}' for n, d in offs.items())} as a whole, taken out below\n" + " " * 28 + " ".join(f"{b:>6}" for b in BANDS[:-1]), flush=True)
            for v in sorted(k for k in own if k and all(k in o for o in olds.values())):
                told += 1
                clean = None
                for n, old in olds.items():
                    (x, tones), whole, off = old[v], old[None][0], offs[n]
                    d = held(x, own[v][0], off)
                    gone, mid = less(d, a.limit), middle(d)
                    if n == "Clean":
                        clean = mid
                    if not gone and not a.all:
                        continue
                    # What was stronger than in Clean before and is as in Clean now was a fault that is gone.
                    well = [n != "Clean" and clean[i] > -1 for i in gone]
                    lost[n] += not all(well)
                    line = f"  voice {v:<2} {loud(x) - loud(whole):+6.1f} dB {n:>6}   {in_line(mid)}"
                    if gone:
                        worst = min(gone, key=lambda i: np.nanpercentile(d[:, i], 25))
                        under = 10 * np.log10(x[:, worst].mean() / whole[:len(x), worst].mean() + 1e-20)
                        hiss = [" (as in Clean)" if w else " (hiss)" if tones[:, i].sum() < 0.15 * x[:, i].sum() else "" for i, w in zip(gone, well)]
                        line += f"  ! {', '.join(f'{BANDS[i]}{h}' for i, h in zip(gone, hiss))}; heard {under:+.0f}"
                    print(line, flush=True)
                    if gone and a.why:
                        tries = {k: pool.submit(play, a.program, song, "enhanced", flags({**knobs, k: NOTHING.get(k, "off" if k in SWITCHES else "0")}), a.seconds, [v]) for k in knobs if k not in ("width", "warmth") and knobs[k] not in ("0", "off")}
                        back = []
                        for k, j in tries.items():
                            z = j.result().get(v)
                            if z is not None:
                                e = middle(held(x, z[0], off)) - mid
                                back.append((np.nanmean(e[gone]), k, e))
                        for s, k, e in sorted(back, key=lambda t: -t[0])[:4]:
                            if s > 0.2:
                                print(f"    without {k:<22}{in_line(e)}", flush=True)
    print(f"{told} voices in {len(songs)} songs" + "".join(f"; {c} lost more than {a.limit} dB in a band against {n}" for n, c in lost.items()) + (f"; {failed} songs failed" if failed else ""))
    sys.exit(bool(failed or any(lost.values())))


if __name__ == "__main__":
    main()
