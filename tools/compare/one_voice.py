"""One voice of a song at one place, as somebody heard it there: what is different in Enhanced, and what made it so?

    one_voice.py PROGRAM SONG VOICE FROM TO [--against original|clean|PROGRAM] [--why | --each] [--sound "--room 0"] [--headphones]
    one_voice.py --prove

FROM and TO are seconds. Three things are told for each band, as Enhanced less the other, in dB:

    level    how strong it is.
    edge     how much it comes in strokes, once in each turn of a tone. A pulse or a pluck stands out like that, and with the same
             strength spread evenly over the turn it sounds soft and far away. No measure of strength sees it.
    between  how strong what lies between the tones is: hiss, and tones that do not belong there.

Beside them stands how far the band lies below the whole voice in the other one. --why turns off one thing at a time, and --each turns
them on one at a time, with all others off.

--prove plays it sounds in which it is known what is different, and tells what it found and what it told that was not there. A measure
that has not been proven on something known is worth nothing: run it after every change to this file. Two sounds that differ in pitch by
a few cents, in strength as a whole or in time have to give nothing, for Enhanced does all of that on purpose.

What it cannot tell: two notes of one voice that overlap have tones of both, and a slide of the pitch fills what lies between. Then only
what differs counts, not the number itself. Needs numpy.
"""
import argparse, os, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")
import numpy as np
from each_voice import HARD, NOTHING
from switches import SWITCHES, known

RATE = 48000
MIDDLES = np.array([63, 125, 250, 400, 630, 1000, 1600, 2500, 4000, 6300, 10000, 16000])
LOOK = 16384
# From here on somebody may hear it. All are set so that `prove` finds what it should and nothing else.
LEVEL, EDGE, BETWEEN = 1.0, 0.7, 3.0
# What lies so far below the voice is not told of, and for what lies between its tones so far.
DEEP, DEEPER = -60.0, -62.0


def read(path):
    b = open(path, "rb").read()
    i = b.index(b"data") + 4
    size = int.from_bytes(b[i:i + 4], "little")
    a = np.frombuffer(b, np.uint8, size // 6 * 6, i + 4).reshape(-1, 2, 3).astype(np.int32)
    return ((a[:, :, 0] << 8 | a[:, :, 1] << 16 | a[:, :, 2] << 24) >> 8) / 8388608


def measure(x):
    """Of each band: its power, its edge and what lies between its tones, all in dB."""
    # It neither begins nor ends with a click, which would be told as an edge.
    n, soft = len(x), RATE // 20
    x = x.copy()
    slope = (0.5 - 0.5 * np.cos(np.pi * np.arange(soft) / soft))[:, None]
    x[:soft] *= slope
    x[-soft:] *= slope[::-1]
    f = np.fft.rfftfreq(n, 1 / RATE)

    def smooth(v):
        for _ in range(2):
            c = np.cumsum(np.pad(v, (soft // 2, soft // 2)))
            v = (c[soft:] - c[:-soft]) / soft
            v = np.pad(v, (0, n - len(v)), mode="edge") if len(v) < n else v[:n]
        return v

    level, edge = np.zeros((2, len(MIDDLES))), np.full((2, len(MIDDLES)), np.nan)
    for ear in range(2):
        s = np.fft.rfft(x[:, ear])
        for b, mid in enumerate(MIDDLES):
            level[ear, b] = 2 * (abs(s[(f >= mid * 2 ** (-1 / 3)) & (f < mid * 2 ** (1 / 3))]) ** 2).sum() / n ** 2
            # An octave and a half, so that there are some tones in it also where they lie far apart.
            width = np.clip((0.75 - abs(np.log2(np.maximum(f, 1e-3) / mid))) / 0.25, 0, 1)
            z = np.zeros(n, complex)
            z[:len(s)] = s * width
            power = abs(np.fft.ifft(z)) ** 2
            near, square = smooth(power), smooth(power ** 2)
            loud = near > near.max() * 1e-4
            edge[ear, b] = (square[loud] / near[loud]).sum() / max(near[loud].sum(), 1e-30)
    power = level.sum(0)
    edge = (edge * (level + 1e-30)).sum(0) / (level + 1e-30).sum(0)
    # Hann four times over has no side lobes that anybody would take for hiss.
    w = np.hanning(LOOK) ** 2
    g = np.fft.rfftfreq(LOOK, 1 / RATE)
    low = np.zeros(len(MIDDLES))
    hops = range(0, max(n - LOOK, 1), LOOK // 4)
    for i in hops:
        q = (abs(np.fft.rfft(np.pad(x[i:i + LOOK], ((0, max(0, LOOK - len(x[i:i + LOOK]))), (0, 0))) * w[:, None], axis=0)) ** 2).sum(1) * 2 / (w ** 2).sum() / LOOK
        for b, mid in enumerate(MIDDLES):
            part = q[(g >= mid * 2 ** (-1 / 3)) & (g < mid * 2 ** (1 / 3))]
            # A quarter of all hiss lies below 0.29 of its mean, and with two ears a little higher.
            # In the lowest there is hardly room for anything between two tones.
            low[b] += 0 if mid < 200 else np.quantile(part, 0.25) / 0.38 * len(part)
    db = lambda v: 10 * np.log10(v + 1e-16)
    return db(power), db(edge), db(low / len(hops))


def differ(other, own, known=None):
    """Level, edge and between of `own` less `other`, and how deep each band is in `other`. What is louder as a whole is taken out."""
    n = min(len(other), len(own))
    (p, e, l), (q, f, m) = known or measure(other[:n]), measure(own[:n])
    whole = lambda p: 10 * np.log10((10 ** (p / 10)).sum())
    off = np.median((q - p)[p > whole(p) - 40])
    deep = np.maximum(p, q - off) - whole(p)
    floor = np.maximum(l, m - off) - whole(p)
    return {"level": np.where(deep > DEEP, q - p - off, np.nan), "edge": np.where(deep > DEEP, f - e, np.nan), "between": np.where(floor > DEEPER, m - l - off, np.nan)}, p - whole(p), off


def found(d):
    """What is worth telling: which of the three, the band and how much."""
    limits = {"level": LEVEL, "edge": EDGE, "between": BETWEEN}
    return [(what, int(MIDDLES[i]), float(v)) for what, row in d.items() for i, v in enumerate(row) if not np.isnan(v) and abs(v) > limits[what]]


def line(name, row):
    return f"{name[-30:]:30}" + " ".join("     ." if np.isnan(v) else f"{v:+6.1f}" for v in row)


def prove():
    """Sounds that differ in something known."""
    rng = np.random.default_rng(1)
    n = 6 * RATE
    t = np.arange(n) / RATE

    def tone(cents=0.0, later=0.0, filed=lambda hz: 1.0, phase=None, keep=lambda k: True):
        u, hz = t - later, 58.3 * 2 ** (cents / 1200)
        swell = 1 + 0.3 * np.sin(2 * np.pi * 0.4 * u)
        out = np.zeros(n)
        for k in range(1, int(15000 / hz)):
            if keep(k):
                out += filed(k * hz) * k ** -1.2 * np.cos(2 * np.pi * k * hz * u + (phase(k) if phase else 0.2 * k / (1 + k / 40)))
        return 0.1 * swell * out

    hiss = rng.normal(size=n)
    both = lambda x, noise=3e-5: np.stack([x + noise * hiss, x + noise * np.roll(hiss, 977)], 1)
    usual = both(tone())
    random = rng.uniform(0, 2 * np.pi, 400)
    between = lambda a, b: {int(m) for m in MIDDLES if a <= m <= b}
    everything = set(map(int, MIDDLES))
    # Name, sound, what has to be told where, and where nothing may be told. Beside an edge of a filter both are allowed.
    cases = [
        ("the same", usual, {}, everything),
        ("three cents higher", both(tone(cents=3)), {}, everything),
        ("seven cents lower and 31 ms later", both(tone(cents=-7, later=0.031)), {}, everything),
        ("6 dB softer", usual * 0.5, {}, everything),
        ("3 dB less at 2 to 8 kHz", both(tone(filed=lambda hz: 0.708 if 2000 < hz < 8000 else 1)), {"level": between(2500, 6300)}, between(0, 1600) | between(10000, 20000)),
        ("2 dB more below 300 Hz", both(tone(filed=lambda hz: 1.26 if hz < 300 else 1)), {"level": between(63, 250)}, between(630, 20000)),
        ("spread over the turn from 1.5 kHz", both(tone(phase=lambda k: random[k] if k * 58.3 > 1500 else 0.2 * k / (1 + k / 40))), {"edge": between(2500, 10000)}, between(0, 630)),
        ("hiss 50 dB below", both(tone(), 7e-4), {"between": between(1600, 10000)}, set()),
        ("half a turn of its own, 40 dB softer", both(tone() + 0.001 * sum(np.sin(2 * np.pi * (k + 0.5) * 58.3 * t) for k in range(40, 90))), {}, between(0, 1600)),
        ("five copies, a little out of tune", both(sum(tone(cents=c, later=0.003 * i) for i, c in enumerate((-9, -4, 0, 5, 8))) / 5 ** 0.5), {"edge": between(1600, 10000)}, set()),
    ]
    wrong, known = 0, measure(usual)
    with ThreadPoolExecutor(4) as pool:
        heard = list(pool.map(lambda c: found(differ(usual, c[1], known)[0]), cases))
    for (name, _, wanted, silent), told in zip(cases, heard):
        missed = [(what, b) for what, bands in wanted.items() for b in sorted(bands) if not any(w == what and h == b for w, h, _ in told)]
        too_much = [f"{w} {h}: {v:+.1f}" for w, h, v in told if h in silent]
        wrong += bool(missed or too_much)
        print(f"{'!!' if missed or too_much else 'ok'} {name}: {len(told)} told" + (f", missed {missed}" if missed else "") + (f", not there {too_much}" if too_much else ""))
    print(f"{len(cases) - wrong} of {len(cases)} are right")
    return int(wrong > 0)


def flags(knobs, ears):
    return [f for n, v in knobs.items() for f in ("--" + n, v)] + ears


def take(program, song, voice, mode, extra, start, end):
    with tempfile.TemporaryDirectory() as d:
        r = subprocess.run([program, "voices", song, "--mode", mode, "--quality", "live", "--bits", "24", "--seconds", str(end), "--voices", str(voice), "--out", d, *known(program, extra)], capture_output=True, text=True, encoding="utf-8", errors="replace")
        told = re.search(rf"^voice{voice}: ([-+\d.]+) dB for the file, (.+)$", r.stdout, re.M)
        if r.returncode or not told:
            raise RuntimeError(f"{mode}: voice {voice} is not heard. " + (r.stderr + r.stdout).strip()[:300])
        x = read(told[2].strip()) * 10 ** (-float(told[1]) / 20)
    return x[int(start * RATE):int(end * RATE)]


def main():
    for s in (sys.stdout, sys.stderr):
        s.reconfigure(encoding="utf-8", errors="replace")
    if sys.argv[1:] == ["--prove"]:
        return prove()
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("program")
    p.add_argument("song")
    p.add_argument("voice", type=int)
    p.add_argument("start", type=float)
    p.add_argument("end", type=float)
    p.add_argument("--against", default="clean", help="original, clean or an older program")
    p.add_argument("--sound", default="", help="knobs and switches that stand otherwise")
    p.add_argument("--headphones", action="store_true")
    p.add_argument("--why", action="store_true")
    p.add_argument("--each", action="store_true")
    p.add_argument("--only", help="with --why or --each: these things, and a+b for two at once")
    p.add_argument("--jobs", type=int, default=3)
    p.add_argument("--save", help="a file (.npz) with all that was played")
    a = p.parse_args()
    a.program = os.path.abspath(a.program)
    if os.name == "nt" and a.jobs > 2:  # somebody may be listening to music on this computer
        import ctypes
        ctypes.windll.kernel32.SetPriorityClass(ctypes.c_void_p(-1), 0x4000)
    ears = ["--headphones", "on" if a.headphones else "off"]
    knobs = {**HARD, **{s: "on" for s in SWITCHES}}
    said = a.sound.split()
    knobs.update({k.removeprefix("--"): v for k, v in zip(said[::2], said[1::2])})
    things = [*SWITCHES, "stage", "bass", "body", "punch", "depth", "room", "width"]
    off = lambda names: {n: NOTHING.get(n, "off" if n in SWITCHES else "0") for n in names}
    other = (a.program, "clean", ["--width", knobs["width"], *ears]) if a.against == "clean" else (a.program, "original", []) if a.against == "original" else (os.path.abspath(a.against), "enhanced", flags(knobs, ears))
    asks = {a.against: other, "Enhanced": (a.program, "enhanced", flags(knobs, ears))}
    for t in (a.only.split(",") if a.only else things) if a.why or a.each else []:
        names = t.split("+")
        asks[("without " if a.why else "only ") + t] = (a.program, "enhanced", flags({**knobs, **off(names if a.why else [n for n in things if n not in names and n != "width"])}, ears))
    if a.each:
        asks["nothing on"] = (a.program, "enhanced", flags({**knobs, **off([n for n in things if n != "width"])}, ears))
    with ThreadPoolExecutor(a.jobs) as pool:
        got = {n: pool.submit(take, program, a.song, a.voice, mode, extra, a.start, a.end) for n, (program, mode, extra) in asks.items()}
        got = {n: g.result() for n, g in got.items()}
    if a.save:
        np.savez(a.save, **{n: x.astype(np.float32) for n, x in got.items()})
    base = got.pop(a.against)
    told = {n: differ(base, x) for n, x in got.items()}
    print(f"{'Hz':30}" + " ".join(f"{m:6}" for m in MIDDLES))
    print(line(f"{a.against}, below the voice", next(iter(told.values()))[1]))
    for what in ("level", "edge", "between"):
        print(what)
        for n, (d, _, whole) in told.items():
            print(line(f"  {n}" + (f" ({whole:+.1f})" if what == "level" else ""), d[what]))
    return int(bool(found(told["Enhanced"][0])))


if __name__ == "__main__":
    sys.exit(main())
