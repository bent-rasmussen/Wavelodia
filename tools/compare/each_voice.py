"""Every voice of a song by itself, in Enhanced against Clean: which of them has lost something, in which band, and what took it?

In a whole song a soft voice at the back drowns in the others, and no measure of the song tells that it became dull. And what
each switch does to a sound by itself says nothing of what all of them do together, with the knobs as somebody has them. So
here everything stays on that is on for a listener: Depth, Room, echoes, the output stage, headphones.

    each_voice.py PROGRAM SONGS [--seconds 60] [--voices 1,3] [--sound "--depth 0.7 --stage tape"] [--headphones] [--why]
                  [--against OLD] [--limit 1.5] [--jobs 3] [--all] [--keep FOLDER] [--table FILE]
                  [--findings FILE]
    each_voice.py --prove

PROGRAM is the command line program. SONGS is a file (.txt) with one path in each line, or one song. Every switch is on, and the knobs
stand as in HARD below, which is more than any preset has; --sound turns some of them otherwise. With --against each voice is also held
against the same in an older build.

How it counts: each voice is as strong as in the song, for what the program does to the strength of a file is taken out. How
much louder Enhanced is as a whole is taken out too. Against Clean, what all voices got alike is told once, as "all voices", and taken out
of each of them: that is Balance, the output stage and the deeper bass, and it would hide what one voice lost by itself. The song is cut into pieces of 3 seconds, and in each of them a band counts
if it is less than 35 dB below all of that voice. A line tells how far each band is from Clean in the middle piece, and then
in which bands more than a quarter of the pieces are below --limit. "heard" is how far the voice lies below the song in the band that lost
most: what is 20 dB below is hidden by the others here, but may not be in the next song. "^" tells where a voice has more than --more dB
too much, for that is a fault as well. A line that begins with "start" is about the first 6 seconds, where the whole voice does not tell the same. "(hiss)" stands beside a band that has hardly
any tone in Clean: in a cymbal it is the cymbal. Hiss that lies more than 28 dB below the voice is not counted against Clean. Behind a tone
of 8 bits that is the rounding, which Enhanced takes away on purpose.
"(as in Clean)" stands beside one that has less than in the older build, but no less than Clean: it was too strong before.

--why turns off one thing at a time for the voices that lost something, and tells what gives how much back.

At the end the worst come first, by what is missing and how well it is heard. --table writes all voices to a file, with what all of them got still in it, --findings only what was
found, one band in each line, and --keep keeps what
was measured, so that the next build is only held against what is known already. --prove gives it sounds in which it is known what is
missing, and tells what it found: run it after every change to this file.

What it cannot tell: whether less is worse. Less hiss takes hiss, and a voice that stands far back is meant to be duller than
one in front. But each loss needs a reason that can be told. It says 1 to whoever started it if there is any.
Needs numpy, and a program with the command `voices`. A song of 12 voices takes about as long as it plays.
"""
import argparse, hashlib, os, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")
import numpy as np
from switches import SWITCHES, known, knows

RATE, LONG = 48000, 9600
HARD = {"width": "0.6", "depth": "0.7", "room": "1", "bass": "0.3", "body": "0.3", "strings": "0", "punch": "0.4", "warmth": "0.5", "stage": "tape"}
NOTHING = {"stage": "off"}
BANDS = (20, 60, 120, 250, 500, 1000, 2000, 3500, 5000, 7000, 9000, 12000, 16000, 20000)
# How much each band counts for loudness, as in ITU-R BS.1770, roughly.
WEIGHT = np.array([-14, -5, -1, 0, 0, .7, 2, 3.5, 4, 4, 4, 4, 4.0])
PIECE, COUNTS = 15, -35.0
NEAR = 40
# A band with a smaller share of tone than this is hiss, and if it lies so many dB below the voice, it is the rounding of 8 bits. A cymbal is far
# above that, and so is the breath of a flute.
HISS, ROUNDING = 0.25, -28.0
# Pieces at the beginning that are looked at by themselves.
START = 2
FREQ = np.fft.rfftfreq(LONG, 1 / RATE)


def powers(path, gain):
    """Power in each band in each fifth of a second, as strong as it was before the file was turned up by `gain` dB, and then how much
    of it is tone: what stands out of the frequencies around it by 9 dB. In hiss that is 3 %."""
    with open(path, "rb") as f:
        b = f.read()
    i = b.index(b"data") + 4
    size = int.from_bytes(b[i:i + 4], "little")
    a = np.frombuffer(b, np.uint8, size // 6 * 6, i + 4).reshape(-1, 2, 3).astype(np.int32)
    x = ((a[:, :, 0] << 8 | a[:, :, 1] << 16 | a[:, :, 2] << 24) >> 8) / 8388608 * 10 ** (-gain / 20)
    n = len(x) // LONG
    p = (abs(np.fft.rfft(x[:n * LONG].reshape(n, LONG, 2) * np.hanning(LONG)[None, :, None], axis=1)) ** 2).sum(axis=2) / LONG ** 2
    return in_bands(p), in_bands(toned(p))


def in_bands(p):
    return np.array([p[:, (FREQ >= lo) & (FREQ < hi)].sum(axis=1) for lo, hi in zip(BANDS, BANDS[1:])]).T


def toned(p):
    """What of it stands out of the 200 Hz around it. Of a whole band, half might be empty above the top of a sample, and hiss stand out of that."""
    n = p.shape[1] // NEAR * NEAR
    near = np.median(p[:, :n].reshape(len(p), -1, NEAR), axis=2).repeat(NEAR, axis=1)
    return np.pad(np.where(p[:, :n] > 8 * near, p[:, :n], 0), ((0, 0), (0, p.shape[1] - n)))


def play(program, song, mode, flags, seconds, voices=None, keep=None):
    """The powers of the whole song (None) and of each voice that is heard."""
    options, who = knows(program)
    # An older one may not have all of them yet, or call them otherwise.
    flags = known(program, flags)
    flags = [f for n, v in zip(flags[::2], flags[1::2]) if n in options for f in (n, v)]
    flags = [*flags, *(["--voices", ",".join(map(str, voices))] if voices else [])]
    if keep:
        mark = hashlib.sha256(repr((who, hashlib.sha256(open(song, "rb").read()).hexdigest(), mode, flags, seconds, BANDS, LONG)).encode()).hexdigest()[:24]
        path = os.path.join(keep, mark + ".npz")
        if os.path.exists(path):
            with np.load(path) as z:
                return {None if k == "song" else int(k): (z[k][0], z[k][1]) for k in z.files}
        all_of_it = play(program, song, mode, flags, seconds)
        os.makedirs(keep, exist_ok=True)
        np.savez_compressed(path + ".part.npz", **{"song" if k is None else str(k): np.array(v, np.float32) for k, v in all_of_it.items()})
        os.replace(path + ".part.npz", path)
        return all_of_it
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


def held(clean, own, off, tones=None):
    """dB of `own` over `clean` in each piece and band, and nan where there is nothing to hear. With the `tones` of Clean, what is only the
    rounding of a sample is not counted either: hiss far below the voice."""
    n = min(len(clean), len(own))
    a, b = pieces(clean[:n]), pieces(own[:n])
    of_all = a.sum(axis=1, keepdims=True)
    counts = (a > of_all * 10 ** (COUNTS / 10)) & (of_all > of_all.max() * 1e-3)
    if tones is not None:
        counts &= (pieces(tones[:n]) > HISS * a) | (a > of_all * 10 ** (ROUNDING / 10))
    return np.where(counts, 10 * np.log10((b + 1e-20) / (a + 1e-20)) - off, np.nan)


def alike(all_of_them):
    """What the voices of a song got alike in each band, from the middle of each of them. Of fewer than three nobody can tell."""
    return np.array([np.nanmedian(c) if (~np.isnan(c)).sum() > 2 else 0.0 for c in np.array(all_of_them).T])


def middle(d):
    return np.array([np.nan if np.isnan(c).all() else np.nanmedian(c) for c in d.T])


def less(d, limit):
    """The bands in which more than a quarter of the pieces lost more than `limit`."""
    return [i for i, c in enumerate(d.T) if (~np.isnan(c)).sum() and (c[~np.isnan(c)] < -limit).mean() > 0.25]


def more(d, limit):
    """Those in which more than a quarter of the pieces have more than `limit` too much."""
    return [i for i, c in enumerate(d.T) if (~np.isnan(c)).sum() and (c[~np.isnan(c)] > limit).mean() > 0.25]


def prove():
    """A tone with many overtones, and the same with something done to it. What is told has to be that and nothing else."""
    t = np.arange(30 * RATE) / RATE
    x = sum(np.sin(2 * np.pi * 41.2 * k * t + k * k) / k for k in range(1, 400))
    f = np.fft.rfftfreq(len(x), 1 / RATE)

    def power(y):
        n = len(y) // LONG
        p = abs(np.fft.rfft(y[:n * LONG].reshape(n, LONG) * np.hanning(LONG), axis=1)) ** 2 / LONG ** 2
        return np.array([p[:, (FREQ >= lo) & (FREQ < hi)].sum(axis=1) for lo, hi in zip(BANDS, BANDS[1:])]).T

    def turned(lo, hi, db, until=99.0):
        y = np.fft.irfft(np.fft.rfft(x) * np.where((f >= lo) & (f < hi), 10 ** (db / 20), 1), len(x))
        return np.where(t < until, y, x)
    was, wrong = power(x), 0
    for name, y, want in [("nothing", x, ([], [], [])), ("4 dB softer as a whole", x * 10 ** -0.2, ([], [], [])), ("no deep bass", turned(0, 60, -17), ([20], [], [20])),
                          ("no bass in the first 5 seconds", turned(0, 120, -9, 5.0), ([], [], [20, 60])), ("less treble", turned(5000, 9000, -3), ([5000, 7000], [], [5000, 7000])),
                          ("too much treble", turned(3500, 20000, 6), ([], [3500, 5000, 7000, 9000, 12000], []))]:
        p = power(y)
        d = held(was, p, 10 * np.log10(np.median(p / was)))
        got = tuple([BANDS[i] for i in g] for g in (less(d, 1.5), more(d, 4.0), less(d[:START], 1.5)))
        # A band that hardly counts is not told of.
        right = all(set(g) == set(w) for g, w in zip(got, want))
        wrong += not right
        print(f"{'right' if right else 'WRONG'}: {name}: less {got[0]}, more {got[1]}, less at the start {got[2]}" + ("" if right else f", and it should be {want}"))
    # Rounding is told from tone and from the hiss of a cymbal, also where the top of the sample leaves half of a band empty.
    hiss = np.fft.irfft(np.fft.rfft(np.random.default_rng(1).standard_normal(len(x))) * (f < 2600), len(x))
    bass = sum(np.sin(2 * np.pi * 110 * k * t) / k ** 3 for k in range(1, 6))
    for name, much, want in (("rounding goes", -32, []), ("the breath of a flute goes", -12, [250, 500, 1000, 2000])):
        loud = hiss * np.sqrt((bass ** 2).mean() / (hiss ** 2).mean()) * 10 ** (much / 20)
        n = len(x) // LONG
        p, q = [abs(np.fft.rfft(y[:n * LONG].reshape(n, LONG) * np.hanning(LONG), axis=1)) ** 2 / LONG ** 2 for y in (bass + loud, bass + loud * 0.3)]
        got = [BANDS[i] for i in less(held(in_bands(p), in_bands(q), 0.0, in_bands(toned(p))), 1.5)]
        right = got == want
        wrong += not right
        print(f"{'right' if right else 'WRONG'}: {name}: less {got}" + ("" if right else f", and it should be {want}"))
    # What all voices got alike is taken out of each, and what one lost by itself is left.
    got = alike([[-2.0, 1.0, np.nan], [-2.2, 1.0, -4.0], [-1.8, 1.0, -4.0], [-7.0, 1.0, np.nan]])
    right = np.allclose(got, [-2.1, 1.0, 0.0])
    wrong += not right
    print(f"{'right' if right else 'WRONG'}: what all voices got alike: {got}")
    sys.exit(bool(wrong))


def in_line(d):
    return " ".join("     ." if np.isnan(v) else f"{v:+6.1f}" for v in d)


def main():
    for s in (sys.stdout, sys.stderr):
        s.reconfigure(encoding="utf-8", errors="replace")
    if os.name == "nt":  # somebody may be listening to music on this computer
        import ctypes
        ctypes.windll.kernel32.SetPriorityClass(ctypes.c_void_p(-1), 0x4000)
    if "--prove" in sys.argv:
        prove()
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("program")
    p.add_argument("songs")
    p.add_argument("--seconds", type=int, default=60)
    p.add_argument("--voices", help="only these")
    p.add_argument("--sound", default="", help="knobs and switches that stand otherwise")
    p.add_argument("--headphones", action="store_true", help="in both modes")
    p.add_argument("--against", help="an older build, beside Clean")
    p.add_argument("--limit", type=float, default=1.5)
    p.add_argument("--more", type=float, default=4.0, help="so many dB more than that are told of too")
    p.add_argument("--keep", help="a folder for what was measured")
    p.add_argument("--table", help="a file for the numbers of all voices, one in each line")
    p.add_argument("--findings", help="a file for what was found, one band of one voice in each line")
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
    told, lost, much, failed, worst_of_all = 0, dict.fromkeys(bases, 0), dict.fromkeys(bases, 0), 0, []
    found = a.findings and open(a.findings, "w", encoding="utf-8")
    table = a.table and open(a.table, "w", encoding="utf-8")
    if table:
        print("song", "voice", "against", "heard", *BANDS[:-1], *(f"start {b}" for b in BANDS[:-1]), sep="\t", file=table)
    with ThreadPoolExecutor(a.jobs) as pool:
        for song in songs:
            name = os.path.splitext(os.path.basename(song))[0]
            only = [int(v) for v in a.voices.split(",")] if a.voices else None
            try:
                own, *olds = [pool.submit(play, t[0], song, *t[1:], a.seconds, only, a.keep) for t in (new, *bases.values())]
                own, olds = own.result(), {n: o.result() for n, o in zip(bases, olds)}
            except (RuntimeError, OSError) as e:
                print(f"{name}: failed, {e}", flush=True)
                failed += 1
                continue
            offs = {n: loud(own[None][0]) - loud(o[None][0]) for n, o in olds.items()}
            if not np.isfinite(own[None][0]).all() or min(o[None][0].sum() for o in (own, *olds.values())) < 1e-12:
                continue
            print(f"{name}: {', '.join(f'{d:+.1f} dB over {n}' for n, d in offs.items())} as a whole, taken out below\n" + " " * 28 + " ".join(f"{b:>6}" for b in BANDS[:-1]), flush=True)
            voices = sorted(k for k in own if k and all(k in o for o in olds.values()))
            same = alike([middle(held(olds["Clean"][v][0], own[v][0], offs["Clean"], olds["Clean"][v][1])) for v in voices] or [[np.nan] * (len(BANDS) - 1)])
            if same.any():
                out = [(i, "less" if z < 0 else "more") for i, z in enumerate(same) if z < -a.limit or z > a.more]
                print(f"  all voices {'':>9} Clean   {in_line(same)}" + (f"  ! {', '.join(str(BANDS[i]) for i, _ in out)}" if out else ""), flush=True)
                for i, which in out if found else []:
                    print(song, "all", "Clean", BANDS[i], which, f"{same[i]:.1f}", 0, sep="\t", file=found, flush=True)
            for v in voices:
                told += 1
                clean = None
                for n, old in olds.items():
                    (x, tones), whole, off = old[v], old[None][0], offs[n]
                    d = plain = held(x, own[v][0], off, tones if n == "Clean" else None)
                    if n == "Clean":
                        clean = middle(d)
                        d = d - same
                    gone, over, mid = less(d, a.limit), more(d, a.more), middle(d)
                    first = [i for i in less(d[:START], a.limit) if i not in gone]
                    if table:
                        print(name, v, n, f"{loud(x) - loud(whole):.1f}", *(f"{z:.1f}" for z in (*middle(plain), *middle(plain[:START]))), sep="\t", file=table, flush=True)
                    for i in over if found else []:
                        print(song, v, n, BANDS[i], "more", f"{np.nanpercentile(d[:, i], 75):.1f}", f"{min(0.0, 10 * np.log10(own[v][0][:, i].mean() / own[None][0][:len(own[v][0]), i].mean() + 1e-20)):.0f}", sep="\t", file=found, flush=True)
                    for i in gone + first:
                        # How much is missing, and how well one would hear it: 20 dB below the others it is nearly hidden.
                        part = d[:START] if i in first else d
                        under = min(0.0, 10 * np.log10(x[:, i].mean() / whole[:len(x), i].mean() + 1e-20))
                        if not (n != "Clean" and clean[i] > -1):
                            if found:
                                print(song, v, n, BANDS[i], "start" if i in first else "less", f"{np.nanpercentile(part[:, i], 25):.1f}", f"{under:.0f}", sep="\t", file=found, flush=True)
                            worst_of_all.append((min(0.0, np.nanpercentile(part[:, i], 25)) * 10 ** (under / 20), name, v, n, BANDS[i], np.nanpercentile(part[:, i], 25), under, i in first))
                    much[n] += bool(over)
                    if not gone and not over and not first and not a.all:
                        continue
                    # What was stronger than in Clean before and is as in Clean now was a fault that is gone.
                    well = [n != "Clean" and clean[i] > -1 for i in gone]
                    lost[n] += not all(well) or bool(first)
                    line = f"  voice {v:<2} {loud(x) - loud(whole):+6.1f} dB {n:>6}   {in_line(mid)}"
                    if gone:
                        worst = min(gone, key=lambda i: np.nanpercentile(d[:, i], 25))
                        under = 10 * np.log10(x[:, worst].mean() / whole[:len(x), worst].mean() + 1e-20)
                        hiss = [" (as in Clean)" if w else " (hiss)" if tones[:, i].sum() < 0.15 * x[:, i].sum() else "" for i, w in zip(gone, well)]
                        line += f"  ! {', '.join(f'{BANDS[i]}{h}' for i, h in zip(gone, hiss))}; heard {under:+.0f}"
                    if over:
                        line += f"  ^ {', '.join(str(BANDS[i]) for i in over)}"
                    print(line, flush=True)
                    if first:
                        print(f"  start {'':<11}{n:>6}   {in_line(middle(d[:START]))}  ! {', '.join(str(BANDS[i]) for i in first)}", flush=True)
                    if gone and a.why:
                        tries = {k: pool.submit(play, a.program, song, "enhanced", flags({**knobs, k: NOTHING.get(k, "off" if k in SWITCHES else "0")}), a.seconds, [v]) for k in knobs if k not in ("width", "warmth") and knobs[k] not in ("0", "off")}
                        back = []
                        for k, j in tries.items():
                            z = j.result().get(v)
                            if z is not None:
                                e = middle(held(x, z[0], off, tones if n == "Clean" else None) - (same if n == "Clean" else 0)) - mid
                                back.append((np.nanmean(e[gone]), k, e))
                        for s, k, e in sorted(back, key=lambda t: -t[0])[:4]:
                            if s > 0.2:
                                print(f"    without {k:<22}{in_line(e)}", flush=True)
    if worst_of_all:
        print("\nThe worst first, by what is missing and how well it is heard:")
        seen = set()
        for _, name, v, n, band, d, under, first in sorted(worst_of_all, key=lambda w: w[0]):
            if (name, v, n) not in seen and len(seen) < 40:
                seen.add((name, v, n))
                print(f"  {d:+6.1f} dB from {band} Hz against {n}{', at the start' if first else ''}, {under:+.0f} dB in the song: {name}, voice {v}")
    print(f"{told} voices in {len(songs)} songs" + "".join(f"; {c} lost more than {a.limit} dB in a band against {n}" for n, c in lost.items()) + "".join(f"; {c} have more than {a.more} dB too much against {n}" for n, c in much.items() if c) + (f"; {failed} songs failed" if failed else ""))
    sys.exit(bool(failed or any(lost.values())))


if __name__ == "__main__":
    main()
