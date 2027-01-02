"""Two builds of the player, or two ways to play, side by side: what can be heard in one and not in the other?

A measure that looks for one fault finds only that one. This looks for none in particular. It asks of every moment, from
20 Hz to 20 kHz, how strong an ear would have it: what is near in pitch or in time hides what is softer, and nobody hears
below the threshold of hearing. Then it tells everything that differs, by kind:

    click        treble that is over in a moment and stands out of what is just before and after it
    sudden       a leap in the wave: a click too, but sharp enough to stand out of everything
    uneven       strength that comes in ticks where it was even, or the other way round
    unclean      more between the overtones of a tone (only with --alone, where there is but one)
    pitch, late  out of tune, out of time
    more, less   something came or went, for a moment or all along
    place        moved between left, right and middle
    whole        bands over the whole song, peaks, length, a middle that is not zero

The first five kinds are never what somebody wants: they are told first, marked with "!!", and are faults whatever the change was
for. The others are not always wrong. For each of them ask if the change was meant to do that; if nobody can say so, it is a
fault as well. --faults tells only the first, for a change that is meant to be heard.

    compare_builds.py OLD NEW SONGS [--ways "original,clean,enhanced,all"] [--seconds 40] [--jobs 2] [--show 6]
    compare_builds.py --against clean PROGRAM SONGS [...]   one build: what it has for a moment that the song in Clean has
                                                            not, or in another way to play
    compare_builds.py --prove PROGRAM SONG                  puts known faults into a song and sees that all are found
    ... --alone [--voices 1,3]                              each voice of the song by itself and without the room: what others
                                                            hide in this song is heard in the next

OLD and NEW are the command line programs, built with the same compiler. SONGS is a file with one path in each line, or one
song. "all" is Enhanced with every switch on, "none" with every one off, "NAME" with that one alone, such as rebuilt-synths,
and "NAME+NAME" with these two.
Needs numpy. 40 seconds of a song take about 10 seconds for each way. It says 1 to whoever started it if there is anything to
look at.
"""
import argparse, os, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")  # threads that wait for each other took a hundred times as long
import numpy as np
from switches import BEFORE, SWITCHES, known

RATE = 48000
MODES = ("original", "clean", "enhanced")
# How strong the loudest part is thought to be played, in dB. Loud, so that much can be heard.
LOUD = 90.0
# From here on a difference counts: in one moment, and over the whole song. In dB.
MOMENT, WHOLE = 3.0, 1.0
# So far a click stands out of what is around it, and so much further than at the same moment in the other sound.
OUT, FURTHER = 6.0, 4.0
# Without what makes one voice sound in the time of the next.
DRY = ["--room", "0", "--depth", "0", "--strings", "0", "--body", "0"]
# Nobody ever wants these.
FAULTS = ("click", "sudden", "uneven", "unclean", "pitch", "late", "failed")
WIDE = ((30, 150), (150, 600), (600, 2500), (2500, 7000), (7000, 14000), (14000, 20000))


def play(program, song, way, seconds, out, voice=None):
    """The song as the program plays it, or one voice of it. Switches that it does not know yet are left out, and told."""
    flags = ["--mode", way if way in MODES else "enhanced"]
    if way not in MODES:
        flags += [f for s in SWITCHES for f in ("--" + s, "on" if way == "all" or s in way.split("+") else "off")]
    if voice:
        flags = [f for i, f in enumerate(flags) if not {"--early-reflections", "--distant-echoes"} & {f, flags[i - 1]}]
        flags += ["--voices", str(voice), *DRY, "--early-reflections", "off", "--distant-echoes", "off"]
    flags = known(program, flags)
    without = []
    while True:
        r = subprocess.run([program, "render", song, "--quality", "live", "--preset", "neutral", "--seconds", str(seconds), "--out", out, *flags], capture_output=True, text=True, encoding="utf-8", errors="replace")
        if r.returncode == 0:
            break
        said = r.stderr + r.stdout
        unknown = [s for s in (*SWITCHES, *BEFORE.values()) if "--" + s in flags and re.search(rf"unknown option --{s}\b", said)]
        if len(unknown) != 1:
            raise RuntimeError(said.strip()[:300] or f"ended with {r.returncode}")
        i = flags.index("--" + unknown[0])
        del flags[i:i + 2]
        without += unknown
    with open(out, "rb") as f:
        b = f.read()
    os.remove(out)
    at = b.index(b"data")  # after the sound come title and time, which are no sound
    b = np.frombuffer(b[at + 8:at + 8 + int.from_bytes(b[at + 4:at + 8], "little")], np.uint8)
    b = b[:len(b) // 6 * 6].reshape(-1, 3).astype(np.int32)
    return ((b[:, 0] << 8 | b[:, 1] << 16 | b[:, 2] << 24) >> 8).reshape(-1, 2) / 2.0**23, without


def voices(program, song):
    said = subprocess.run([program, "info", song], capture_output=True, text=True, encoding="utf-8", errors="replace").stdout
    many = re.search(r"\b(\d+) (?:channels|voices)\b", said)
    return int(many[1]) if many else 4


# --- what an ear has of it ---------------------------------------------------------------------------------------------

bark = lambda f: 26.81 * f / (1960.0 + f) - 0.53
STEP = 0.5  # of a Bark, the width of a band in the ear
CENTRE = np.arange(0.25, 23.9, STEP)
HERTZ = 1960.0 * (CENTRE + 0.53) / (26.28 - CENTRE)
QUIET = 3.64 * (HERTZ / 1e3) ** -0.8 - 6.5 * np.exp(-0.6 * (HERTZ / 1e3 - 3.3) ** 2) + 1e-3 * (HERTZ / 1e3) ** 4
# A tone hides what is above it better than what is below.
_far = CENTRE[:, None] - CENTRE[None]
HIDES = 10 ** (-np.where(_far > 0, 12.0 * _far, -27.0 * _far) / 10)


class Look:
    """One length of window: short ones see when, long ones see which tone."""
    def __init__(self, window, step, low, high):
        self.window, self.step = window, step
        self.bands = np.flatnonzero((HERTZ >= low) & (HERTZ < high))
        f = np.fft.rfftfreq(window, 1 / RATE)
        near = np.clip(1 - abs(bark(f)[None] - CENTRE[:, None]) / STEP, 0, 1)  # each line belongs to the two bands beside it
        near[:, 0] = 0
        self.lines, self.shape = near, np.hanning(window + 1)[:-1]

    def strengths(self, x):
        """Power in each band of the ear and each moment, without what others hide: moments x bands."""
        n, out = max((len(x) - self.window) // self.step, 0), []
        for a in range(0, n, 4000):
            at = np.arange(self.window) + self.step * np.arange(a, min(n, a + 4000))[:, None]
            out.append((abs(np.fft.rfft(x[at] * self.shape, axis=1)) ** 2 @ self.lines.T) * 2 / (self.shape**2).sum() / self.window)
        return np.concatenate(out) if out else np.zeros((0, len(CENTRE)))

    def heard(self, p, loud):
        """In dB, with what is hidden and what is below the threshold filled up."""
        return 10 * np.log10(p @ HIDES.T + 10 ** ((QUIET - LOUD) / 10) * loud)[:, self.bands]


LOOKS = (Look(4096, 1024, 30, 1300), Look(512, 128, 1000, 20000), Look(96, 48, 4000, 20000))


def around(d, by):
    """The most there is within `by` steps before and after."""
    out = d.copy()
    for i in range(1, by + 1):
        np.maximum(out[i:], d[:-i], out=out[i:])
        np.maximum(out[:-i], d[i:], out=out[:-i])
    return out


def loudest(x):
    p = (x**2).sum(1)
    n = RATE * 2 // 5
    return max((p[: len(p) // n * n].reshape(-1, n).mean(1)).max(initial=0), 1e-9) / 2


def same_gain(a, b):
    """How much stronger b is all over, in dB. Files are made equally loud, so one click can turn down the whole song: what
    most of the moments have in common is that gain."""
    look, loud = LOOKS[0], loudest(a)
    n = min(len(a), len(b))
    p, q = (look.strengths(x[:n].mean(1)) for x in (a, b))
    there = (p > loud * 1e-5) & (q > loud * 1e-7)
    if not there.any():
        return 0.0
    d = 10 * np.log10(q[there] / p[there])
    d, w = np.clip(d, -24, 24), p[there] ** 0.3
    h, e = np.histogram(d, np.arange(-24, 24.05, 0.05), weights=w)
    h = np.convolve(h, np.hanning(11), "same")
    m = (e[h.argmax()] + e[h.argmax() + 1]) / 2
    close = abs(d - m) < 0.4
    return float(np.average(d[close], weights=w[close])) if close.any() else float(m)


# --- the kinds of difference -------------------------------------------------------------------------------------------

def gather(there, d, look, name, usual=None):
    """Moments that belong together become one finding: (kind, how much in all, words)."""
    t, b = np.nonzero(there)
    if not len(t):
        return []
    out = []
    for lo, hi in WIDE:
        in_it = (HERTZ[look.bands][b] >= lo) & (HERTZ[look.bands][b] < hi)
        if not in_it.any():
            continue
        when = np.unique(t[in_it])
        gap = max(int(0.03 * RATE / look.step), 2)
        parts = np.split(when, np.flatnonzero(np.diff(when) > gap) + 1)
        most = np.array([d[p[0]:p[-1] + 1][:, (HERTZ[look.bands] >= lo) & (HERTZ[look.bands] < hi)].max() for p in parts])
        long = np.array([p[-1] - p[0] + 1 for p in parts]) * look.step / RATE * 1000
        order = np.argsort(-most)[:4]
        at = ", ".join(f"{parts[i][0] * look.step / RATE:.2f}" for i in sorted(order))
        out.append((name, float((most * np.minimum(long, 200) / 20).sum()), f"{name:<6} {lo:>5}-{hi:<5} Hz: {len(parts):>4} times, up to {most.max():.0f} dB, for {np.median(long):.0f} ms; at {at} s"))
    return out


def came_and_went(a, b, loud):
    """Both ways: what b has and a has not within some milliseconds, and what a has and b has not."""
    out = []
    for look, near in zip(LOOKS, (1, 5, 8)):
        for side in (0, 1):
            p, q = (look.heard(look.strengths(x[:, side]), loud) for x in (a, b))
            n = min(len(p), len(q))
            p, q = p[:n], q[:n]
            for name, more in (("more", q - around(p, near)), ("less", p - around(q, near))):
                # The shortest window is there for what the others are too slow for.
                limit = MOMENT * (3.0 if look.window < 100 else 1.0)
                out.append((side, look.window, gather(more > limit, more, look, name)))
    best = {}
    for side, _, found in out:
        for kind, much, words in found:
            key = words.split(" Hz")[0]
            if key not in best or much > best[key][1]:
                best[key] = (kind, much, words)
    return list(best.values())


def leaps(x):
    """Where the wave turns more sharply than all that is around it: the third difference in parts of half a millisecond."""
    d = abs(np.diff(x.mean(1), 3)) ** 2
    s = RATE // 2000
    e = d[: len(d) // s * s].reshape(-1, s).mean(1)
    n = 100
    if len(e) < 2 * n:
        return {}
    usual = np.repeat([np.sort(e[max(0, i - n):i + n])[-n // 10] for i in range(0, len(e), 20)], 20)[: len(e)]
    much = np.sqrt(e / (usual + e.mean() * 0.02 + 1e-14))
    return {int(i): float(much[i]) for i in np.flatnonzero(much > 6)}


def clicks(a, b):
    p, q = leaps(a), leaps(b)
    out = []
    for name, own, other in (("sudden", q, p), ("sudden, gone", p, q)):
        new = [i for i in own if own[i] > 1.6 * max((other.get(i + k, 4.0) for k in range(-6, 7)), default=4.0)]
        apart = [i for k, i in enumerate(new) if not k or i - new[k - 1] > 40]
        if apart:
            worst = sorted(apart, key=lambda i: -own[i])[:4]
            out.append((name, sum(own[i] for i in apart), f"{name}: {len(apart)} leaps, up to {max(own[i] for i in new):.0f} times what is around; at {', '.join('%.2f' % (i / 2000) for i in sorted(worst))} s"))
    return out


def moments(x, loud):
    """In each half of a millisecond, how far the treble stands out of the 15 ms before and after, on the side where it does more. In
    dB, as the middle of the bands of an ear, each with what is hidden in it filled up: hiss rises in some of them all the time,
    but only a click does in all. Before it counts the strongest, for sounds ring on; after it the middle, or two clicks would hide
    each other."""
    look, out = Look(96, 24, 3000, 15000), []
    for side in (0, 1):
        h = look.heard(look.strengths(x[:, side]), loud).mean(1)
        if len(h) < 80:
            return np.zeros(0)
        view = np.lib.stride_tricks.sliding_window_view(np.pad(h, 30, mode="edge"), 61)
        out.append(h - np.maximum(view[:, :25].max(1), np.median(view[:, 36:], 1)))
    return np.maximum(*out)


def ticks(a, b, loud, own_ones=False):
    """What is over in a moment, in one and not in the other. With `own_ones` a has clicks of its own, which are the song's, and b may have
    them stronger: it widens and brightens all there is."""
    out, step = [], 24 / RATE
    A, B = moments(a, loud), moments(b, loud)
    n = min(len(A), len(B))
    for name, own, other in (("click", B[:n], A[:n]), ("click, gone", A[:n], B[:n])):
        near = around(np.maximum(other, 0), 8)
        further = np.where(own_ones & (near > OUT), 3 * FURTHER, FURTHER)
        there = np.flatnonzero((own > OUT) & (own > near + further) & (own >= around(own, 6)))
        there = [i for k, i in enumerate(there) if not k or i - there[k - 1] > 6]
        if there:
            worst = sorted(there, key=lambda i: -own[i])[:6]
            out.append((name, float(sum(own[i] for i in there)) * 3, f"{name}: {len(there)}, up to {own[there].max():.0f} dB over what is around; at {', '.join('%.3f' % (i * step) for i in sorted(worst))} s"))
    return out


def unclean(a, b):
    """For one voice: what lies between the overtones of a note that holds, against all of it. A tone that is bent, folded or played
    beside another gets more there, though it is as strong and as bright as before. Copies of a tone within 30 cents are none."""
    size, step, low, high = 16384, 4096, 60.0, 1500.0
    w, f = np.blackman(size), np.fft.rfftfreq(size, 1 / RATE)
    grid = np.exp(np.arange(np.log(low), np.log(high), np.log(2) / 300))
    bands, rows = ((40, 2000), (2000, 6000), (6000, 18000)), []
    for i in range(0, min(len(a), len(b)) - size, step):
        p, q = (abs(np.fft.rfft(x[i:i + size].T * w, axis=1)) ** 2 for x in (a, b))
        p, q = p.sum(0), q.sum(0)
        if min(p.max(), q.max()) < 1e-2:
            continue
        l = 0.5 * np.log(p / p.max() + 1e-8)
        k = np.arange(1, 9)
        score = np.array([np.interp(k * h, f, l).mean() - np.interp((k - 0.5) * h, f, l).mean() for h in grid])
        hz = grid[score.argmax()]
        off = abs(f - np.maximum(np.round(f / hz), 1) * hz)
        free = (off > 4 * RATE / size + f * 0.0175) & (f > low * 0.7)
        if free[(f > low) & (f < 6000)].mean() < 0.3:
            continue
        both = [[10 * np.log10(v[free & (f >= lo) & (f < hi)].sum() / v.sum() + 1e-12) for lo, hi in bands] for v in (p, q)]
        if both[0][0] < -30:  # one clear note, and no chord
            rows.append((i, *both))
    out = []
    for n, (lo, hi) in enumerate(bands if len(rows) > 3 else ()):
        d = np.array([r[2][n] - r[1][n] for r in rows])
        there = np.array([r[2][n] for r in rows]) > -75
        d = np.where(there, d, 0)
        if np.median(d) > 4 or np.mean(d > 9) > 0.15:
            worst = np.argsort(-d)[:4]
            out.append(("unclean", float(np.maximum(d, 0).sum()), f"unclean {lo}-{hi} Hz: {np.median(d):+.0f} dB between the overtones, up to {d.max():+.0f}; at {', '.join('%.1f' % (rows[j][0] / RATE) for j in sorted(worst))} s"))
    return out


def evenness(a, b, loud):
    """How much the strength of the treble moves within 60 ms, in steps of 1 ms. A tone that ticks has the same strength as
    before, and the same bands."""
    look, out = LOOKS[2], []
    for lo, hi in ((4000, 9000), (9000, 20000)):
        in_it = (HERTZ >= lo) & (HERTZ < hi)
        crest, power, later, ends = [], [], [], []
        for x in (a, b):
            whole = look.strengths(x.mean(1))[:, in_it].sum(1)
            for to, p in ((crest, whole), (later, np.r_[whole[30:], np.zeros(30)])):
                p = p[: len(p) // 60 * 60].reshape(-1, 60)
                # The fourth part of a millisecond in twenty: a click alone is not unevenness.
                to.append(10 * np.log10((np.sort(p, 1)[:, -5] + 1e-13) / (p.mean(1) + 1e-13)))
            p = whole[: len(whole) // 60 * 60].reshape(-1, 60)
            power.append(p.mean(1))
            ends.append(p.argmax(1) > 50)
        n = min(map(len, crest))
        d, both = crest[1][:n] - crest[0][:n], np.minimum(power[0][:n], power[1][:n]) > loud * 10 ** (-65 / 10)
        # A note that begins at the very end of the 60 ms looks uneven there, and is not in the 60 ms that begin in the middle of these.
        half = later[1][:n] - later[0][:n]
        before = np.r_[half[:1], half[:-1]]
        less = np.where(d > 0, np.minimum(d, np.maximum(half, before)), np.maximum(d, np.minimum(half, before)))
        d = np.where(ends[0][:n] | ends[1][:n], less, d)
        for name, there in (("uneven", both & (d > 1.5)), ("evener", both & (d < -1.5))):
            if there.sum() > max(3, 0.02 * both.sum()):
                at = np.flatnonzero(there)[:: max(1, there.sum() // 4)][:4] * 60 * look.step / RATE
                out.append((name, float(abs(d[there]).sum()), f"{name:<6} {lo:>5}-{hi:<5} Hz: {there.sum() / max(both.sum(), 1):.0%} of the time, up to {abs(d[there]).max():.1f} dB; at {', '.join('%.2f' % v for v in at)} s"))
    return out


def tune_and_time(a, b):
    """Pitch: how far the lines of the spectrum have moved. Time: how late the strength is, in parts of 0.7 s."""
    out, n = [], min(len(a), len(b))
    size, x, y = 32768, a[:n].mean(1), b[:n].mean(1)
    grid = 150 * 2 ** (np.arange(0, 1200 * 5, 2) / 1200)  # 2 cents
    f, w, cents, lags, when = np.fft.rfftfreq(size * 2, 1 / RATE), np.hanning(size), [], [], []
    for i in range(0, n - size, size):
        p, q = x[i:i + size], y[i:i + size]
        if min(p.std(), q.std()) < 1e-3:
            continue
        P, Q = (np.interp(grid, f, abs(np.fft.rfft(v * w, size * 2))) ** 0.5 for v in (p, q))
        far = range(-50, 51)
        c = [np.dot(P[60:-60], Q[60 + k:len(Q) - 60 + k]) / np.linalg.norm(Q[60 + k:len(Q) - 60 + k]) for k in far]
        k = int(np.argmax(c))
        cents.append(2 * far[k] if c[k] > c[50] * 1.002 else 0)
        # In steps of a third of a millisecond, rounded over three of them: a drum that falls between two steps is still the same drum.
        P, Q = (np.sqrt((v.reshape(-1, 16) ** 2).mean(1)) for v in (p, q))
        P, Q = (np.convolve(np.diff(v, prepend=v[0]), (0.25, 0.5, 0.25), "same") for v in (P, Q))
        k = np.fft.irfft(np.fft.rfft(Q, 4096) * np.conj(np.fft.rfft(P, 4096)))
        k = np.r_[k[-90:], k[:91]]
        lags.append((int(k.argmax()) - 90) * 16 / RATE * 1000 if k.max() > 1.05 * k[90] and k.max() > 0.5 * np.linalg.norm(P) * np.linalg.norm(Q) else 0)
        when.append(i / RATE)
    for name, v, limit, unit in (("pitch", cents, 4, "cents"), ("late", lags, 1.5, "ms")):
        v = np.array(v)
        there = np.flatnonzero(abs(v) >= limit)
        if len(there) > max(1, 0.04 * len(v)):
            out.append((name, float(abs(v[there]).sum()), f"{name}: in {len(there)} of {len(v)} parts, {np.median(v[there]):+.1f} {unit} in the middle of them, up to {v[abs(v).argmax()]:+.1f}; at {', '.join('%.1f' % when[i] for i in there[:4])} s"))
    return out


def places(a, b, loud):
    """Left against right, and how much of it is the same on both sides, in each wide band and part of 0.2 s."""
    out, look = [], Look(8192, 8192, 30, 20000)
    parts = []
    for x in (a, b):
        n = (len(x) - look.window) // look.step
        at = np.arange(look.window) + look.step * np.arange(max(n, 0))[:, None]
        L, R = (np.fft.rfft(x[at, s] * look.shape, axis=1) for s in (0, 1))
        f = np.fft.rfftfreq(look.window, 1 / RATE)
        part = []
        for lo, hi in WIDE:
            k = (f >= lo) & (f < hi)
            l, r = (abs(L[:, k]) ** 2).sum(1), (abs(R[:, k]) ** 2).sum(1)
            part.append((l, r, (L[:, k] * np.conj(R[:, k])).real.sum(1) / np.sqrt(l * r + 1e-20)))
        parts.append(part)
    scale = 2 / (look.shape**2).sum() / look.window
    for (lo, hi), p, q in zip(WIDE, *parts):
        n = min(len(p[0]), len(q[0]))
        there = np.minimum(p[0] + p[1], q[0] + q[1])[:n] * scale > loud * 1e-5 if n else np.zeros(0, bool)
        if there.sum() < 5:
            continue
        turn = [10 * np.log10((v[0][:n] + 1e-12) / (v[1][:n] + 1e-12))[there] for v in (p, q)]
        d, c = np.clip(turn[1], -24, 24) - np.clip(turn[0], -24, 24), (q[2][:n] - p[2][:n])[there]
        if np.mean(abs(d) > 2) > 0.1 or np.mean(abs(c) > 0.2) > 0.1:
            out.append(("place", float(abs(d).mean() * 5 + abs(c).mean() * 50), f"place  {lo:>5}-{hi:<5} Hz: left against right {np.median(d):+.1f} dB (a tenth of the time {np.quantile(abs(d), .9):.1f} or more); the same on both sides {np.median(p[2][:n][there]):.2f}, now {np.median(q[2][:n][there]):.2f}"))
    return out


def whole(a, b, gain):
    out = []
    P, Q = ((abs(np.fft.rfft(x, axis=0)) ** 2).sum(1) for x in (a, b))
    f, g = np.fft.rfftfreq(len(a), 1 / RATE), np.fft.rfftfreq(len(b), 1 / RATE)
    p, q = (np.array([v[(h >= lo) & (h < hi)].sum() / RATE for lo, hi in WIDE]) for v, h in ((P / len(a), f), (Q / len(b), g)))
    d = 10 * np.log10((q + 1e-12) / (p + 1e-12))
    if (abs(d)[np.maximum(p, q) > 1e-9] > WHOLE).any():
        out.append(("whole", float(abs(d).sum()), "whole song: " + ", ".join(f"{lo}-{hi} {v:+.1f}" for (lo, hi), v in zip(WIDE, d)) + " dB"))
    if abs(len(a) - len(b)) > RATE // 100:
        out.append(("whole", 100.0, f"length: {len(a) / RATE:.2f} s, now {len(b) / RATE:.2f}"))
    m = abs(b.mean(0) - a.mean(0)).max()
    if m > 2e-3:
        out.append(("whole", 1e3 * m, f"the middle of the wave has moved by {m:.4f}"))
    full = [int((abs(x) > 0.9999).sum()) for x in (a, b * 10 ** (gain / 20))]
    if full[1] > full[0] + 5:
        out.append(("whole", 10.0 * full[1], f"cut off at the top: {full[1]} points, before {full[0]}"))
    return out


def in_order(found):
    """Faults first, and each kind the strongest first."""
    return sorted(found, key=lambda v: (v[0] not in FAULTS, -v[1]))


def compare(a, b, alone=False):
    """All that differs, faults first, and how much louder b was made as a whole."""
    n = min(len(a), len(b))
    if len(a) == len(b) and np.array_equal(a, b):
        return None, 0.0
    if not n or a.std() < 1e-6 or b.std() < 1e-6:
        return [("whole", 1e9, f"silence: loudness {a.std():.6f}, now {b.std():.6f}")], 0.0
    gain = same_gain(a, b)
    b = b / 10 ** (gain / 20)
    loud = loudest(a)
    c, d = a[:n], b[:n]
    found = came_and_went(c, d, loud) + ticks(c, d, loud) + clicks(c, d) + evenness(c, d, loud) + tune_and_time(c, d) + places(c, d, loud) + whole(a, b, gain)
    return in_order(found + (unclean(c, d) if alone else [])), gain


def stands_out(clean, own, alone=False):
    """What Enhanced has for a moment, and Clean, or another way to play, has not. More treble all along is what Enhanced is for: only what stands out
    of the usual difference in its band counts."""
    loud, out = loudest(clean), []
    own = own / 10 ** (same_gain(clean, own) / 20)
    for look, near in zip(LOOKS[1:], (8, 16)):
        per = int(0.5 * RATE / look.step)
        for side in (0, 1):
            p, q = (look.heard(look.strengths(x[:, side]), loud) for x in (clean, own))
            n = min(len(p), len(q))
            p, q = around(p[:n], near), q[:n]
            more = q - p
            # The usual: in the upper quarter of the second around it, both of the difference and of the sound itself.
            at = range(0, n, per)
            usual = np.repeat([np.quantile(more[max(0, i - per):i + per], 0.75, axis=0) for i in at], per, 0)[:n]
            level = np.repeat([np.quantile(q[max(0, i - per):i + per], 0.75, axis=0) for i in at], per, 0)[:n]
            there = (more > np.maximum(usual, 0) + 9) & (q > level + 6)
            out += gather(there, more - np.maximum(usual, 0), look, "stroke")
    best = {}
    for v in out:
        key = v[2].split(" Hz")[0]
        if key not in best or v[1] > best[key][1]:
            best[key] = v
    p, q = leaps(clean), leaps(own)
    new = [i for i in q if q[i] > 1.6 * max((p.get(i + k, 4.0) for k in range(-6, 7)), default=4.0)]
    if new:
        best["leap"] = ("sudden", sum(q[i] for i in new), f"sudden: {len(new)} leaps, up to {max(q[i] for i in new):.0f} times what is around; at {', '.join('%.2f' % (i / 2000) for i in sorted(sorted(new, key=lambda i: -q[i])[:4]))} s")
    n = min(len(clean), len(own))
    return in_order([*best.values(), *(v for v in ticks(clean[:n], own[:n], loud, True) if v[0] == "click"), *(unclean(clean[:n], own[:n]) if alone else [])])


# --- does it find what is there? ---------------------------------------------------------------------------------------

def prove(x):
    """Known faults, each as soft as one would just notice, and what must be told of them. Then what must not be told."""
    x = x[: 12 * RATE]  # without the end that fades out: there the sound is so soft that the filters here can be heard
    rng, t = np.random.default_rng(1), np.arange(len(x)) / RATE
    F = np.fft.rfftfreq(len(x), 1 / RATE)
    level = np.sqrt((x**2).mean())
    noise = np.fft.irfft(np.fft.rfft(rng.normal(size=len(x))) * ((F > 5000) & (F < 14000)), len(x))
    noise = noise / noise.std() * level
    bend = lambda y, g: np.fft.irfft(np.fft.rfft(y, axis=0) * g[:, None], len(y), axis=0)
    read = lambda at: np.stack([np.interp(at, np.arange(len(x)), x[:, s]) for s in (0, 1)], 1)
    x = x * np.clip(np.minimum(t, t[-1] - t) * 10, 0, 1)[:, None]  # its ends meet, as the filters here want it
    beat = (t % 0.5 < 0.02) * 1.0
    # As far as the wave is from silence, times this: what a note does that is cut off, or begins, in the middle of its turn.
    after = lambda every, long: np.where(t > every, np.exp(-(t % every) / long), 0.0)
    top = bend(x, 1 / (1 + (2000 / np.maximum(F, 1)) ** 8))
    tick = np.zeros(len(x)); tick[:: RATE // 50] = level * 0.5
    click = np.zeros(len(x)); click[RATE * np.array([2, 5, 7])] = 1.0
    click = np.convolve(click, np.exp(-np.arange(200) / 40.0))[: len(x)] * level * 1.5
    gone = 1.0 - ((t % 3 > 1.0) & (t % 3 < 1.03))
    slow = np.fft.irfft(np.fft.rfft(tick) * ((F > 5000) & (F < 16000)), len(x))
    # Gentle at its edges, over a third of an octave: a sharp one rings, and that would be a fault of its own.
    part = lambda lo, hi: 1 / (1 + (lo / np.maximum(F, 1)) ** 18) / (1 + (F / hi) ** 18)
    faults = {
        "a soft hiss for 20 ms at every note": (x + 0.05 * (noise * beat)[:, None], "more"),
        "three clicks": (x + click[:, None], "sudden more"),
        "a small step in the wave, once in 0.7 s": (x + (0.25 * level * after(0.7, 0.004))[:, None], "click sudden more"),
        "treble that fades in by steps, once a second": (x + top * (np.floor((t % 1.0) / 0.021) % 2 * (t % 1.0 < 0.13))[:, None], "click uneven"),
        "a tick in every turn of a bass, soft": (x + slow[:, None], "more uneven"),
        "3 dB less treble": (bend(x, 10 ** (-3 / 20 * part(6000, 14000))), "less whole"),
        "2 dB more from 150 to 600 Hz": (bend(x, 10 ** (2 / 20 * part(150, 600))), "more whole"),
        "holes of 30 ms": (x * gone[:, None], "less"),
        "5 cents too high": (read(np.minimum(np.arange(len(x)) * 2 ** (5 / 1200), len(x) - 1)), "pitch"),
        "3 ms late": (np.r_[np.zeros((144, 2)), x[:-144]], "late"),
        "left and right changed about": (x[:, ::-1] * 1.0, "place"),
        "all in the middle": (np.repeat(x.mean(1)[:, None], 2, 1), "place"),
        "strength that trembles": (x * (1 + 0.5 * np.sin(2 * np.pi * 7 * t))[:, None], "less more"),
        "cut off at the top": (np.clip(x, -3 * level, 3 * level), "more less"),
        "a middle that has moved": (x + 0.01, "whole"),
        "the last second missing": (x[:-RATE], "whole"),
    }
    bad = 0
    narrow = (x[:, 0] - x[:, 1]).std() < 0.18 * (x[:, 0] + x[:, 1]).std()  # 15 dB
    for name, (y, kinds) in faults.items():
        if narrow and kinds == "place":
            print(f"{'no test':<10}{name:<42}left and right are nearly the same in this song")
            continue
        found = compare(x, y)[0] or []
        of = [v for v in found if v[0].split(",")[0] in kinds.split()]
        bad += not of
        print(f"{'found' if of else 'NOT FOUND':<10}{name:<42}{of[0][2] if of else '; '.join(v[2] for v in found[:2])}")
    round_off = np.round(x * 2**15) / 2**15
    for name, y in {"nothing": x.copy(), "6 dB softer": x * 0.5, "rounded to 16 bits": round_off, "0.2 dB more treble": bend(x, 10 ** (0.2 / 20 * part(5000, 1e6)))}.items():
        found = compare(x, y)[0] or []
        bad += bool(found)
        print(f"{'TOLD OF' if found else 'quiet':<10}{name:<42}{'; '.join(v[2] for v in found[:2])}")
    return bad


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("what", nargs="+")
    p.add_argument("--against", metavar="WAY")
    p.add_argument("--prove", action="store_true")
    p.add_argument("--alone", action="store_true")
    p.add_argument("--voices", help="with --alone: only these")
    p.add_argument("--faults", action="store_true")
    p.add_argument("--ways", default="original,clean,enhanced,all")
    p.add_argument("--seconds", type=int, default=40)
    p.add_argument("--jobs", type=int, default=2)
    p.add_argument("--show", type=int, default=6)
    a = p.parse_args()
    *programs, songs = a.what
    if len(programs) != (1 if a.against or a.prove else 2):
        p.error("which programs?")
    songs = [songs] if a.prove or not songs.endswith(".txt") else [s.strip() for s in open(songs, encoding="utf-8") if s.strip()]
    programs, ways = [os.path.abspath(q) for q in programs], a.ways.split(",")
    for s in {s for w in (*ways, a.against or "all") if w not in MODES for s in w.split("+")} - {"all", "none", *SWITCHES}:
        p.error(f"there is no switch {s}")
    with tempfile.TemporaryDirectory(prefix="compare-builds-") as folder:
        if a.prove:
            sys.exit(bool(prove(play(programs[0], songs[0], "clean", 12, os.path.join(folder, "p.wav"))[0])))

        silent = lambda x: x.std() < 1e-6
        kept = lambda found: [v for v in found if not a.faults or v[0] in FAULTS]

        def one(job):
            n, song, way, voice = job
            out = lambda k: os.path.join(folder, f"{n}-{way}-{voice}-{k}.wav")
            try:
                if a.against:
                    (x, _), (y, w) = play(programs[0], song, a.against, a.seconds, out(0), voice), play(programs[0], song, way, a.seconds, out(1), voice)
                    return job, [] if silent(x) and silent(y) else kept(stands_out(x, y, a.alone)), 0.0, w
                (x, v), (y, w) = (play(q, song, way, a.seconds, out(k), voice) for k, q in enumerate(programs))
                if silent(x) and silent(y):
                    return job, None, 0.0, []
                found, gain = compare(x, y, a.alone)
                return job, found and kept(found), gain, sorted({*v, *w})
            except Exception as e:  # one song that fails must not hide the others
                return job, [("failed", 1e12, f"FAILED: {e}")], 0.0, []

        if a.against:
            ways = [w for w in ways if w not in ("original", "clean", a.against)]
        of = lambda song: [None] if not a.alone else [int(v) for v in a.voices.split(",")] if a.voices else range(1, voices(programs[-1], song) + 1)
        jobs, total, told = [(n, s, w, v) for n, s in enumerate(songs) for v in of(s) for w in ways], [], set()
        with ThreadPoolExecutor(a.jobs) as pool:
            for (n, song, way, voice), found, gain, without in pool.map(one, jobs):
                if without and (way, *without) not in told:
                    told.add((way, *without))
                    print(f"NOTE: one of them does not know {', '.join(without)} and plays without, the other one with it")
                much = sum(v[1] for v in found or [])
                total.append((much, way, os.path.basename(song), found is None))
                words = "the same, bit for bit" if found is None else "nothing" if a.against and not found else f"{'no faults' if a.faults else 'nothing to hear'}, {gain:+.1f} dB as a whole" if not found else f"{len(found)} kinds" + (f", {gain:+.1f} dB as a whole" if abs(gain) >= 0.1 else "")
                print(f"{os.path.basename(song)} [{way}]{f' voice {voice}' if voice else ''}: {words}", flush=True)
                for v in (found or [])[: a.show]:
                    print(("  !! " if v[0] in FAULTS else "     ") + v[2], flush=True)
    print()
    for way in ways:
        of = [t for t in total if t[1] == way]
        print(f"{way}: {len(of)} {'voices' if a.alone else 'songs'}, {sum(t[3] for t in of)} the same, {sum(not t[3] and not t[0] for t in of)} with {'no faults' if a.faults else 'nothing to hear'}, {sum(t[0] > 0 for t in of)} to look at. Most: " + "; ".join(f"{t[2]} {t[0]:.0f}" for t in sorted(of, reverse=True)[:5] if t[0] > 0))
    sys.exit(any(t[0] > 0 for t in total))


if __name__ == "__main__":
    main()
