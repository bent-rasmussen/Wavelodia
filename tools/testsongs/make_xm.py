"""Writes our own FastTracker 2 modules: a short tune, and random torture tests.

usage: make_xm.py FOLDER
demo.xm is music, with envelopes, both kinds of loops and instruments that sway of their own. torture1 has every
command and everything an instrument can do. torture2 slides like an Amiga and jumps about. torture3 has the pitches at
the very ends, tiny loops and samples without a sound. torture4 has 32 channels and one tick to a row. eight.mod is a
module for the Amiga with eight voices.
"""
import os, struct, sys
import make_it as m
from make_it import KICK, SNARE, HAT, PAD, string, noise, saw, square, i8, i16, rnd

FORWARD, PINGPONG, WIDE = 1, 2, 16


def sample(name, points, wide=False, loop=None, both=False, kind=FORWARD, volume=64, fine=0, pan=128, relative=17):
    """The usual `relative` is for sounds made at 22050 points per second."""
    size = 1 + wide
    begin, end = loop or (0, 0)
    flags = (kind | both * PINGPONG if loop else 0) | WIDE * wide
    whole = i16(points) if wide else i8(points)
    code = "<%dh" % len(points) if wide else "<%db" % len(points)
    values = struct.unpack(code, whole)
    top = 65536 if wide else 256
    steps = [(b - a) % top for a, b in zip((0,) + values, values)]
    data = b"".join((v if v < top // 2 else v - top).to_bytes(size, "little", signed=True) for v in steps)
    head = struct.pack("<iiiBbBBbB22s", len(data), begin * size, (end - begin) * size, volume, fine, flags, pan, relative, 0, name.encode())
    return head, data


def envelope(points=(), on=False, loop=None, held=None):
    return points, len(points), held or 0, *(loop or (0, 0)), on + 2 * (held is not None) + 4 * (loop is not None)


def instrument(name, samples, keys=None, volume=None, pan=None, vibrato=(0, 0, 0, 0), fade=0):
    if not samples:
        return struct.pack("<i22sBH", 29, name.encode(), 0, 0)
    v, p = volume or envelope(), pan or envelope()
    b = bytes(keys or [0] * 96)
    for e in (v, p):
        b += b"".join(struct.pack("<hh", *x) for x in e[0]).ljust(48, b"\0")
    b += bytes([v[1], p[1], *v[2:5], *p[2:5], v[5], p[5], *vibrato]) + struct.pack("<H", fade) + bytes(22)
    head = struct.pack("<i22sBHi", 263, name.encode(), 0, len(samples), 40) + b
    return head.ljust(263, b"\0") + b"".join(s[0] for s in samples) + b"".join(s[1] for s in samples)


OFF = 97
def pitch(name): return OFF if name == "off" else m.NAMES[name[:2]] + 12 * int(name[2]) + 1
def cmd(text): return ("0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ".index(text[0]), int(text[1:], 16))
def cell(note=0, ins=0, column=0, command=(0, 0)):
    return (pitch(note) if isinstance(note, str) else note, ins, column, *(cmd(command) if isinstance(command, str) else command))


def pack(rows, channels):
    out = b""
    for row in rows:
        for c in range(channels):
            now = row.get(c, (0,) * 5)
            if all(now): out += bytes(now)
            else: out += bytes([128 | sum(1 << k for k in range(5) if now[k])]) + bytes(v for v in now if v)
    return struct.pack("<iBHH", 9, 0, len(rows), len(out)) + out


def module(name, instruments, patterns, order, channels, linear=True, speed=6, tempo=125, restart=0):
    head = b"Extended Module: " + name.encode().ljust(20) + b"\x1a" + b"wavelodia".ljust(20) + struct.pack("<Hi", 0x104, 276)
    head += struct.pack("<8H", len(order), restart, channels, len(patterns), len(instruments), int(linear), speed, tempo) + bytes(order).ljust(256, b"\0")
    return head + b"".join(pack(p, channels) if p else struct.pack("<iBHH", 9, 0, 64, 0) for p in patterns) + b"".join(instruments)


def sounds():
    cycle = 12 + 17 - 5  # One turn of 64 points at its note.
    return [
        sample("kick", KICK, wide=True), sample("snare", SNARE, volume=52, pan=140), sample("hat", HAT, volume=34, pan=100),
        sample("pluck", [v * 0.95 for v in string], wide=True, volume=50), sample("pad", PAD, loop=(1680, 2520), volume=40),
        sample("saw", [saw(k / 64) * 0.9 for k in range(64)], loop=(0, 64), relative=cycle, volume=36),
        sample("square", [square(k / 64) * 0.7 for k in range(64)], wide=True, loop=(0, 64), relative=cycle, volume=30, fine=20),
        sample("to and fro", PAD + PAD[::-1], wide=True, loop=(2520, 4200), kind=PINGPONG, volume=44),
        sample("both at once", string[:3000], loop=(1000, 3000), both=True, fine=-90), sample("panned", PAD, loop=(0, 840), pan=230, volume=55),
    ]


def odd():
    return [
        sample("nothing", []), sample("one point", [0.5]), sample("tiny", [0.9, -0.9], loop=(0, 2)), sample("three", [0.9, 0, -0.9], wide=True, loop=(0, 3), kind=PINGPONG),
        sample("fast", noise[:900], loop=(3, 7), kind=PINGPONG, relative=60, fine=127), sample("slow", noise[:40], wide=True, relative=-70, fine=-128), sample("a loop of one", [0.3, 0.8, -0.4], loop=(1, 2)),
        sample("a loop of one, wide", [0.3, 0.8, -0.4], wide=True, loop=(1, 2), kind=PINGPONG),
    ]


def demo():
    s = sounds()
    fall = envelope([(0, 64), (8, 40), (40, 28), (120, 0)], on=True)
    hold = envelope([(0, 0), (6, 64), (30, 48), (90, 0)], on=True, held=2)
    bass = envelope([(0, 64), (10, 50), (30, 0)], on=True, held=1)
    sway = envelope([(0, 12), (48, 52), (96, 12)], on=True, loop=(0, 2))
    i = [instrument("kick", [s[0]]), instrument("snare", [s[1]]), instrument("hat", [s[2]]), instrument("pluck", [s[3]], volume=fall, fade=400),
         instrument("pad", [s[4]], volume=hold, pan=sway, fade=500), instrument("bass", [s[5]], volume=bass, fade=900), instrument("lead", [s[6]], volume=hold, fade=1200, vibrato=(0, 40, 6, 36))]
    chords = [(("A-3", "C-4", "E-4"), "A-1"), (("F-3", "A-3", "C-4"), "F-1"), (("G-3", "C-4", "E-4"), "C-2"), (("G-3", "B-3", "D-4"), "G-1")]
    tune = ["E-4", None, "D-4", "C-4", None, "A-3", None, "C-4", "D-4", None, None, "E-4", None, None, "C-4", None]
    def pattern(drums, lead):
        rows = [{} for _ in range(64)]
        for r in range(64):
            tones, low = chords[r // 16]; k = r % 16
            if k % 2 == 0: rows[r][0] = cell(low, 6, 0x10 + (64 if k % 4 == 0 else 44))
            elif k % 4 == 3: rows[r][0] = cell(pitch(low) + 12, 6, 0x10 + 40)
            if k == 0:
                for c, t in enumerate(tones): rows[r][1 + c] = cell(t, 5)
            if k == 15:
                for c in range(3): rows[r][1 + c] = cell(OFF)
            # Two channels take turns, so that every note can sound on.
            rows[r][4 + k % 2] = cell(pitch(tones[k % 3]) + 12 * (k % 4 == 3), 4, 0x10 + 30 + 8 * (k % 4 == 0), (8, 90 if k % 2 else 166))
            if lead: rows[r][6] = cell(tune[k], 7, 0, "300" if k == 3 else (0, 0)) if tune[k] else cell(command="445")
            if drums:
                if k % 8 == 0 or k == 10: rows[r][7] = cell("C-4", 1)
                if k % 8 == 4: rows[r][8] = cell("C-4", 2)
                rows[r][9] = cell("C-4", 3, 0x10 + (34 if k % 4 == 2 else 20))
        return rows
    return module("Four chords, XM", i, [pattern(False, False), pattern(True, False), pattern(True, True)], [0, 1, 2], 10, tempo=118)


# Commands that keep to their row, and those that jump. The song does not stop.
STILL = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 14, 16, 17, 20, 21, 25, 27, 29, 33] + [27, 21, 20, 4, 9]
MOVING = STILL + [11, 13, 15, 15]
def value(c, moving):
    if c == 11: return rnd.randint(0, 4)
    # Not to a row that a pattern may not have: what is behind its end is anybody's guess.
    if c == 13: return rnd.choice([0, 0, 0x99, 0x64])
    if c == 15: return rnd.choice([1, 2, 3, 6, 9, 31, 32, 60, 125, 200, 255])
    if c == 14:
        kind = rnd.choice([1, 2, 3, 4, 5, 7, 9, 10, 11, 12, 13, 13, 9] + [6, 14] * 2 * moving)
        # A tremolo that is to go on stops FastTracker 2 for good, but not ft2play and not us.
        return kind << 4 | rnd.randint(0, 3 if kind == 6 else 15)
    if c == 33: return rnd.choice([0x10, 0x20, 0x30]) | rnd.randint(0, 15)
    return rnd.choice([0, rnd.randint(0, 255), rnd.randint(0, 15), rnd.randint(0, 15) << 4])


def scribble(instruments, channels, rows, moving=False, notes=(13, 84), chance=0.35):
    out = []
    for _ in range(rows):
        row = {}
        for c in range(channels):
            if rnd.random() > chance: continue
            note = ins = column = 0; com = (0, 0)
            if rnd.random() < 0.6:
                note = rnd.randint(*notes) if rnd.random() > 0.12 else OFF
                if rnd.random() < 0.85: ins = rnd.randint(1, instruments)
            elif rnd.random() < 0.2: ins = rnd.choice([rnd.randint(1, instruments), instruments + 3, 200])
            if rnd.random() < 0.4: column = rnd.choice([rnd.randint(0x10, 0x50), rnd.randint(0x51, 0xff), rnd.randint(0x60, 0xff)])
            if rnd.random() < 0.6: k = rnd.choice(MOVING if moving else STILL); com = (k, value(k, moving))
            row[c] = (note, ins, column, *com)
        out.append(row)
    return out


def random_envelope():
    n = rnd.randint(1, 8); at = [0]
    for _ in range(n - 1): at.append(at[-1] + rnd.choice([0, 1, 2, 5, 12, 30]))
    a, b = sorted((rnd.randrange(n), rnd.randrange(n)))
    return envelope([(t, rnd.randint(0, 64)) for t in at], on=rnd.random() < 0.8, loop=(a, b) if rnd.random() < 0.4 else None, held=rnd.randrange(n) if rnd.random() < 0.5 else None)


def random_instruments(n, samples, more=(0, 0, 1, 2)):
    out = []
    for k in range(n):
        own = [samples[k % len(samples)]] + [rnd.choice(samples) for _ in range(rnd.choice(more))]
        keys = [rnd.randrange(len(own)) if rnd.random() < 0.5 else 0 for _ in range(96)]
        vibrato = (rnd.randint(0, 3), rnd.choice([0, 1, 30, 200]), rnd.choice([1, 5, 15, 60]), rnd.choice([1, 20, 63, 200])) if rnd.random() < 0.4 else (0, 0, 0, 0)
        out.append(instrument(f"random {k}", own if rnd.random() > 0.05 else [], keys, random_envelope(), random_envelope(), vibrato, rnd.choice([0, 1, 100, 1000, 4095, 40000])))
    return out


def eight():
    """Names, lengths and values as the Amiga writes them."""
    raw = [i8(p) for p in (KICK, SNARE, HAT, string, PAD, [saw(k / 64) * 0.9 for k in range(64)] * 2, [square(k / 32) * 0.7 for k in range(128)])]
    raw += [b""] * (31 - len(raw))
    loops = {4: (1680, 840), 5: (0, 64), 6: (32, 96)}
    head = b"Eight voices".ljust(20, b"\0")
    for k, r in enumerate(raw):
        begin, around = loops.get(k, (0, 2))
        head += f"sound {k}".encode().ljust(22, b"\0") + struct.pack(">HBBHH", len(r) // 2, rnd.randint(0, 15), rnd.choice([64, 40, 90]), begin // 2, around // 2)
    head += bytes([3, 0]) + bytes([0, 1, 2]).ljust(128, b"\0") + b"8CHN"
    periods = [856, 808, 762, 720, 678, 640, 604, 570, 538, 508, 480, 453, 428, 404, 381, 360, 339, 320, 302, 285, 269, 254, 240, 226, 214, 202, 190, 180, 170, 160, 151, 143, 135, 127, 120, 113]
    for _ in range(3):
        for _ in range(64 * 8):
            p = i = c = v = 0
            if rnd.random() < 0.25: p = rnd.choice(periods); i = rnd.randint(1, 8)
            if rnd.random() < 0.3:
                c = rnd.choice([0, 1, 2, 3, 4, 5, 6, 7, 9, 10, 12, 14, 15])
                v = rnd.choice([3, 6, 125]) if c == 15 else rnd.choice([0x91, 0xc2, 0xa1, 0xb1, 0x52, 0xd1]) if c == 14 else rnd.randint(0, 255)
            head += bytes([i & 0xf0 | p >> 8, p & 255, (i & 15) << 4 | c, v])
    return head + b"".join(r[:len(r) // 2 * 2] for r in raw)


def torture1(): return module("Torture 1", random_instruments(10, sounds()), [scribble(10, 16, n) for n in (64, 40, 96)], [0, 1, 2, 1], 16)
def torture2(): return module("Torture 2", random_instruments(10, sounds()), [scribble(10, 12, 64, True) for _ in range(4)] + [None], [0, 1, 2, 4, 3, 1], 12, linear=False, speed=4, restart=2)
def torture3(): return module("Torture 3", random_instruments(14, odd() + sounds()[3:9]), [scribble(14, 12, 64, True, (1, 96)) for _ in range(3)], [2, 0, 1], 12, linear=False, speed=5)
def torture4(): return module("Torture 4", random_instruments(12, sounds()[5:] + odd()), [scribble(12, 32, 128, notes=(1, 96), chance=0.2) for _ in range(2)], [0, 1], 32, speed=1, tempo=60)


def scramble(seed):
    rnd.seed(seed)
    s = sounds() + (odd() if rnd.random() < 0.5 else [])
    n, channels, moving = 24, rnd.choice([2, 8, 14, 32]), rnd.random() < 0.6
    p = [scribble(n, channels, rnd.choice([1, 16, 64, 200]), moving, rnd.choice([(1, 96), (30, 70)]), rnd.choice([0.1, 0.35, 0.8])) for _ in range(4)]
    return module("many", random_instruments(n, s, (0, 0, 3, 15)), p, [0, 1, 7, 2, 3, 1], channels, linear=rnd.random() < 0.6, speed=rnd.choice([1, 3, 6, 9, 20]), tempo=rnd.choice([40, 80, 125, 220]), restart=rnd.choice([0, 0, 3, 99]))


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    for name, song in {"demo.xm": demo, "torture1.xm": torture1, "torture2.xm": torture2, "torture3.xm": torture3, "torture4.xm": torture4, "eight.mod": eight}.items():
        open(os.path.join(sys.argv[1], name), "wb").write(song())
        print(name)
