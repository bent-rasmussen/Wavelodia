"""Writes our own TFMX songs: a short tune for Pro, one for seven voices, one for the Atari ST, and random torture
tests for all of the players.

usage: make_tfmx.py FOLDER [pairs]
Each song becomes one file, NAME.tfx. With "pairs" also the two files that Amiga players want: mdat.NAME and smpl.NAME.
"""
import math, os, random, struct, sys

def i8(v): return max(-128, min(127, round(v))) & 255
def cyc(n, f): return bytes(i8(120 * f((k + 0.5) / n)) for k in range(n))
def saw(t): return 2 * t - 1
def tri(t): return 1 - 4 * abs(((t + 0.25) % 1) - 0.5)
def sine(t): return math.sin(2 * math.pi * t)

rnd = random.Random(23)
noise = [rnd.uniform(-1, 1) for _ in range(4200)]
SOUNDS = {
    "snare": bytes(i8(110 * math.exp(-k / 620) * (0.8 * noise[k] + 0.4 * math.sin(2 * math.pi * 185 * k / 8287))) for k in range(2600)),
    "hat": bytes(i8(90 * math.exp(-k / 170) * (noise[k + 1] - noise[k]) / 1.3) for k in range(900)),
    "kick": bytes(i8(125 * math.exp(-k / 800) * math.sin(2 * math.pi * (52 * k / 8287 + 6 * (1 - math.exp(-k / 200))))) for k in range(2800)),
    "saw": cyc(64, saw), "square": cyc(64, lambda t: 0.8 if t < 0.5 else -0.8), "tri": cyc(32, tri),
    "bell": cyc(128, lambda t: 0.6 * sine(t) + 0.3 * sine(3 * t) * 0.8 + 0.2 * sine(7 * t)),
    # From saw to sine in eight waves, for moving through.
    "sweep": b"".join(cyc(64, lambda t, m=m: (1 - m) * saw(t) + m * sine(t)) for m in [k / 7 for k in range(8)]),
}
string = noise[:64]
for k in range(64, 4096): string.append(0.997 * 0.5 * (string[k - 64] + string[k - 63]))
top = max(map(abs, string)); SOUNDS["pluck"] = bytes(i8(118 * v / top) for v in string)

# Four silent bytes, and room for the waveforms that players make themselves.
SMPL, AT = bytes(4 + 2304), {}
for name, data in SOUNDS.items(): AT[name] = (len(SMPL), len(data)); SMPL += data

def c4(a, b=0, c=0, d=0): return bytes([a & 255, b & 255, c & 255, d & 255])
def wx(a, b, x): return c4(a, b, x >> 8 & 255, x)
def at24(a, v): return c4(a, v >> 16, v >> 8, v)
def begin(name, by=0): return at24(2, AT[name][0] + by)
def words(name, n=None): return wx(3, 0, (AT[name][1] if n is None else n) // 2)

def song(steps, patterns, sounds, tunes, old=False, text="", mute=(), flags=0):
    """Tunes are (first, last, speed). Old songs have their tables at fixed places."""
    head = bytearray(0x200); head[0:10] = b"TFMX-SONG "; head[10:12] = struct.pack(">H", flags); head[16:256] = b"".join(l.ljust(40)[:40].encode() for l in (["(Empty)", text] if old else [text, "Made for testing"]) + [""] * 4)
    for k in range(32):
        a, b, s = tunes[k] if k < len(tunes) else (0, 0, 0)
        struct.pack_into(">H", head, 0x100 + 2 * k, a); struct.pack_into(">H", head, 0x140 + 2 * k, b); struct.pack_into(">H", head, 0x180 + 2 * k, s)
    steps = b"".join(steps); body = bytearray(); base = 0x800 + len(steps) if old else 0x200
    where = []
    for block in patterns + sounds: where.append(base + len(body)); body += block
    pats, macs = where[:len(patterns)], where[len(patterns):]
    if old:
        # The song's text and tables end where the steps begin; the last pattern address says where it all ends.
        out = head + bytearray(0x600) + steps + body
        for k in range(128): struct.pack_into(">I", out, 0x400 + 4 * k, pats[min(k, len(pats) - 1)]); struct.pack_into(">I", out, 0x600 + 4 * k, macs[min(k, len(macs) - 1)])
        return bytes(out)
    at = base + len(body); struct.pack_into(">III", head, 464, at + 4 * (len(pats) + len(macs)), at, at + 4 * len(pats))
    return bytes(head + body + b"".join(struct.pack(">I", v) for v in pats + macs) + steps)

def step(*tracks):
    t = [(0xff, 0)] * 8
    for k, v in enumerate(tracks): t[k] = v if isinstance(v, tuple) else (v, 0) if v is not None else (0xff, 0)
    return bytes(v & 255 for p in t for v in p)
def order(n, x=0, y=0): return struct.pack(">HHHHHHHH", 0xeffe, n, x & 0xffff, y & 0xffff, 0, 0, 0, 0)

def write(folder, name, mdat, pairs, SMPL=SMPL):
    head = b"TFHD" + struct.pack(">IHII", 18, 0, len(mdat), len(SMPL))
    open(os.path.join(folder, name + ".tfx"), "wb").write(head + mdat + SMPL)
    if pairs:
        open(os.path.join(folder, "mdat." + name), "wb").write(mdat); open(os.path.join(folder, "smpl." + name), "wb").write(SMPL)

# The tunes. Notes count from C, 24 is the C whose period is 428.
OFF, ON, END = c4(0), c4(1), c4(7)
def pitch(n=0): return c4(8, n)
def fixed(n): return c4(9, n)
def loud(n): return c4(0xd, 0, 0, n)
def full(n): return c4(0xe, 0, 0, n)
def wait(n): return wx(4, 0, n)
ONCE = [wait(0), c4(0x19), END]
def drum(name, n, volume): return b"".join([OFF, begin(name), words(name), full(volume), fixed(n), ON] + ONCE)
def key(*rest): return b"".join(rest)
BASS = key(OFF, begin("square"), words("square"), loud(28), pitch(), ON, c4(0xf, 1, 2, 24), c4(0x14, 0, 0, 0), c4(0xf, 4, 1, 0), wait(12), END)
LEAD = key(OFF, begin("sweep"), wx(3, 0, 32), loud(24), pitch(), ON, wx(0x11, 7, 64), c4(0xf, 1, 1, 40), wait(14), c4(0xc, 8, 0, 6), c4(0x14, 0, 0, 0), c4(0xf, 2, 1, 0), wait(20), END)
PLUCK = key(OFF, begin("pluck"), words("pluck"), loud(30), pitch(), ON, wait(1), begin("pluck", 4032), wx(3, 0, 32), c4(0x14, 0, 0, 0), c4(0xf, 6, 0x1, 0), wait(9), END)
CHORD = key(OFF, begin("saw"), words("saw"), loud(12), pitch(), ON, c4(0x1b, 8, 2, 0), c4(0xf, 1, 3, 10), c4(0x14, 0, 0, 0), c4(0xf, 3, 1, 0), wait(12), END)
FIGURES = [bytes([3, 7, 12, 15, 12, 7, 0, 0]), bytes([4, 7, 12, 16, 12, 7, 0, 0])]
MADE = key(OFF, at24(0x22, AT["saw"][0]), wx(0x23, 0x80, 0x3f), at24(0x24, 0x80), wx(0x25, 40, 0x180), wx(0x26, 0, 0), c4(0x28, 9, 1, 20), loud(20), pitch(), ON, c4(0xf, 1, 1, 34), c4(0x14, 0, 0, 0), c4(0xf, 2, 1, 0), wait(18), END)
SOUND_LIST = [drum("kick", 18, 60), drum("snare", 26, 48), drum("hat", 31, 26), BASS, LEAD, PLUCK, CHORD, MADE] + FIGURES

def line(cells, voice, sound, rows=16, volume=15):
    """Notes by row, each held until the next: a note, or None for a pause."""
    out, marks = [], sorted(cells) + [rows]
    if marks[0] > 0: out.append(c4(0xf3, marks[0] - 1))
    for a, b in zip(marks, marks[1:]):
        note, s = cells[a] if isinstance(cells[a], tuple) else (cells[a], sound)
        out.append(c4(0xf5, 0, voice, 0) + c4(0xf3, b - a - 1) if note is None else c4(0x80 | note, s, volume << 4 | voice, b - a - 1))
    return b"".join(out) + c4(0xf0)
def beat(voice): return line({0: (18, 0), 4: (31, 2), 6: (31, 2), 8: (26, 1), 11: (18, 0), 12: (31, 2), 14: (31, 2)}, voice, 0)
def demo(seven):
    bass = lambda n: line({0: n, 3: n, 6: n + 12, 8: n, 10: n + 7, 12: None, 14: n + 12}, 1, 3)
    chords = lambda v, s: line({0: (12 + 9, s), 10: None}, v, s)
    tune = [line({0: 36, 4: 40, 6: 41, 10: 40, 14: 36}, 2, 4), line({0: 38, 6: 36, 8: 33, 15: None}, 2, 4), line({0: 33, 4: 36, 8: 40, 12: 43}, 2, 5), line({0: 45, 8: 43, 12: 40}, 2, 7)]
    patterns = [beat(0), bass(9), bass(5), bass(12), bass(7)] + tune
    if not seven:
        patterns += [chords(3, 6), line({0: (21, 5), 2: 24, 4: 28, 6: 33, 8: 28, 10: 24, 12: 28, 14: 33}, 3, 5)]
        # The first track drags the others along; every one ends on its own row.
        body = [step(0, 1 + k % 4, None if k < 4 else 5 + k % 4, (9, (0, -4, 3, -2)[k % 4]) if k % 8 < 6 else (10, 0)) for k in range(16)]
        return song([order(2, 5, 0)] + body, patterns, SOUND_LIST, [(0, 16, 5)], text="Testing, testing")
    patterns += [line({0: (n, 5), 3: (n + 12, 5), 6: (n + 3, 5), 10: None}, v, 5) for v, n in ((4, 21), (5, 24), (6, 28))] + [line({0: (33, 4), 8: (36, 4), 12: None}, 7, 4)]
    body = [step(0, 1 + k % 4, None if k < 4 else 5 + k % 4, *[(9 + j, (0, -4, 3, -2)[k % 4]) for j in range(4)]) for k in range(12)]
    return song([order(3, -256, 6)] + body, patterns, SOUND_LIST, [(0, 12, 4)], text="Seven voices")

# Torture: random programs and patterns that use everything, but always come to an end.
def torture(seed, kind):
    r = random.Random(seed); old, seven = kind == "old", kind == "seven"; names = list(AT)
    def program(n):
        name = r.choice(names); size = AT[name][1]; out = [c4(0, r.choice((0, 0, 1)) if seven else 0, 0, 0)]
        makes = not old and not seven and r.random() < 0.35
        if makes:
            out += [at24(0x22, AT[r.choice(("saw", "square", "sweep"))][0]), wx(0x23, r.choice((16, 32, 64, 128, 0)), r.choice((31, 63, 127))), at24(0x24, r.randrange(64, 700)), wx(0x25, r.randrange(1, 40), r.randrange(-900, 900)), wx(0x26, 0, r.choice((0, 0, r.randrange(-90, 90)))), wx(0x27, r.randrange(1, 30), r.randrange(-3, 4))]
            if r.random() < 0.6: out.append(c4(0x28, r.randrange(1, 30), r.randrange(-6, 7), r.choice((0, r.randrange(4, 60)))))
        else: out += [begin(name), words(name, r.choice((size, size, min(size, 128), 64 if size >= 64 else size)))]
        def level(): return r.choice((loud(r.randrange(0, 20)), full(r.randrange(20, 64)), c4(0xd, r.randrange(-5, 12), 0xfe, r.randrange(30))))
        def tone(): return r.choice((pitch(r.choice((0, 0, 0, 12, -5, 7))), fixed(r.randrange(8, 44)), wx(8, 0, r.randrange(-6, 7)), c4(0x1f, r.choice((0, 3))) if r.random() < 0.3 else pitch()))
        out += [level(), tone()] if r.random() < 0.7 else [tone(), level()]
        if not old and r.random() < 0.2: out.append(wx(0x17, 0, r.randrange(150, 900)))
        out.append(ON)
        if not makes and size > 600 and r.random() < 0.7: out += [wait(r.randrange(0, 3)), begin(name, size - 64), wx(3, 0, 32)]
        for _ in range(r.randrange(2, 9)):
            k = len(out); pick = r.randrange(19)
            if pick == 0: out.append(wx(0xb, r.randrange(1, 4), r.randrange(1, 40)))
            elif pick == 1: out.append(c4(0xc, 2 * r.randrange(1, 9), 0, r.randrange(-12, 13)))
            elif pick == 2: out.append(c4(0xf, r.randrange(1, 9), r.randrange(1, 5), r.randrange(0, 64)))
            elif pick == 3 and not makes: out.append(wx(0x11, r.choice((0, r.randrange(1, 9))) if not old else 0, 2 * r.randrange(-8, 9)))
            elif pick == 4 and not makes: out.append(wx(0x12, 0, r.randrange(0, 5)))
            elif pick == 5: out.append(c4(0x14, 0, 0, r.randrange(0, 30)))
            elif pick == 6: out += [wx(0x1c, r.randrange(12, 40), k + 2), tone()]
            elif pick == 7: out += [wx(0x1d, r.randrange(10, 60), k + 2), level()]
            elif pick == 8: out += [tone(), wait(r.randrange(0, 5)), wx(5, r.randrange(1, 6), k)]
            elif pick == 9: out += [tone(), wait(r.randrange(0, 4)), wx(0x10, r.randrange(1, 8), k)]
            elif pick == 10 and not makes: out.append(at24(0x18, 2 * r.randrange(0, 6)))
            elif pick == 11: out.append(c4(0x0a))
            elif pick == 12 and not old and not seven: out += [c4(0x1b, N + r.randrange(2), r.randrange(1, 8), r.choice((0, 0, 2))), c4(4, 1, 0, 0)]
            elif pick == 13: out += [c4(0x15, SUB, 0, 0)]
            elif pick == 14 and not old: out += [wx(0x30, 0, k + 2), level()]
            elif pick == 15 and not old and not seven: out.append(c4(0x21, r.randrange(N), r.randrange(4) if r.random() < 0.8 else 3, r.randrange(-3, 4)) if n + 1 == N else level())
            elif pick == 16 and not old and not seven: out += [wx(0x1a, 0, r.randrange(0, 4)), wait(1)]
            elif pick == 17 and not old: out.append(c4(0x1e, r.choice((7, 3, 15))))
            else: out.append(level())
            out.append(wait(r.randrange(0, 9)))
        return b"".join(out + [r.choice((END, END, c4(0x19) + END, c4(0x13) + END, wx(6, 0, 0) if n else END))])
    N = 14; SUB = N + 2
    sounds = [program(n) for n in range(N)] + FIGURES + [wait(1) + pitch(3) + wait(2) + c4(0x16) + END]  # The Amiga looks for an end after the last one.
    channels = (0, 1, 2, 4, 5, 6, 7) if seven else (0, 1, 2, 3)
    def pattern(n):
        out, rows, here = [], 0, 0; voice = r.choice(channels)
        while rows < 32:
            pick = r.random(); gap = r.randrange(0, 7)
            if r.random() < 0.15: voice = r.choice(channels)
            if pick < 0.5: out.append(c4(0x80 | r.randrange(10, 44), r.randrange(N), r.randrange(4, 16) << 4 | voice, gap)); rows += gap + 1
            elif pick < 0.6: out += [c4(r.randrange(10, 44), r.randrange(N), r.randrange(4, 16) << 4 | voice, r.randrange(-4, 5)), c4(0xf3, gap)]; rows += gap + 1
            elif pick < 0.68: out += [c4(0xc0 | r.randrange(10, 44), r.randrange(1, 4), voice, r.randrange(1, 40)), c4(0xf3, gap)]; rows += gap + 1
            elif pick < 0.76: out.append(c4(0xf5, 0, voice, 0))
            elif pick < 0.82: out.append(c4(0xf6, 2 * r.randrange(1, 9), voice, r.randrange(-9, 10)))
            elif pick < 0.88: out.append(c4(0xf7, r.randrange(1, 9), (0 if old else r.randrange(4)) << 4 | voice, r.randrange(0, 64)))
            elif pick < 0.91 and not old: out.append(c4(0xfc, 1, voice, r.randrange(1, 20)))
            elif pick < 0.93: out.append(c4(0xfa, r.randrange(1, 4), 0, r.choice((64, 30, 50))))
            elif pick < 0.96 and rows > here: out.append(wx(0xf1, r.randrange(1, 3), len(out) - 1) if out[-1][0] == 0xf3 or 0x7f < out[-1][0] < 0xc0 else c4(0xf3, 0)); rows += gap + 2; here = rows
            else: out.append(c4(0xf3, gap)); rows += gap + 1
        return b"".join(out) + c4(0xf0 if n < 4 else 0xf4)
    patterns = [pattern(n) for n in range(12)]
    steps = [order(3, -256, r.randrange(-12, 13))] if seven else [order(2, r.randrange(2, 7), 0 if r.random() < 0.5 else r.choice((-1, r.randrange(100, 180))))]
    known = set()
    for k in range(10):
        # 0x80 goes on with the pattern before. Where there was none, the Amiga plays its own memory.
        row = [r.randrange(4)] + [r.choice((r.randrange(4, 12), r.randrange(4, 12), 0x80 if j in known else 0xff, 0xff)) for j in range(1, len(channels) + 1)]
        known |= {j for j, n in enumerate(row) if n < 0x80}
        steps.append(step(*[(n, r.choice((0, 0, 0, 12, 5, 0xf9)) if n < 0x80 else 0) for n in row]))
        if r.random() < 0.25: steps.append(order(4, r.randrange(1, 4), r.choice((64, 40, 64))))
        if r.random() < 0.25: steps.append(order(2, r.randrange(2, 7), 0))
        if k == 5 and not old: steps.append(order(1, 2, 2))
    return song(steps, patterns, sounds, [(0, len(steps) - 1, r.randrange(2, 6))], old=old, text="Torture")

# The Atari ST. Its chip has volumes in steps of 3 dB, and recordings are made of those.
def volumes(data): return bytes(max(1, min(15, round(15 + 20 * math.log10(max(1e-3, (1 + v) / 2)) / 3))) for v in data)
SPOKEN = [volumes([0.9 * math.exp(-k / 700) * math.sin(2 * math.pi * (60 * k / 8210 + 7 * (1 - math.exp(-k / 200)))) for k in range(2400)]),
          volumes([0.9 * math.exp(-k / 500) * noise[k] for k in range(2000)])]
VOICES = b"".join(SPOKEN)
def through(tone, hiss=0): return c4(0x41, tone, 0, hiss)
def shaped(shape, period): return wx(0x42, shape, period)
def rush(n): return c4(0x44, n)
STILL = c4(0x40)
def spoken(k, period=432): return at24(0x48, k * len(SPOKEN[0])) + wx(0x49, 0, period) + wait(len(SPOKEN[k]) * period // 70938) + c4(0x4a) + full(0) + END

def atari():
    snare = key(STILL, rush(40), through(1, 1), full(60), fixed(30), wait(0), through(0, 1), c4(0xf, 5, 1, 0), fixed(24), wait(12), END)
    hat = key(STILL, rush(4), through(0, 1), full(36), c4(0xf, 9, 1, 0), wait(6), END)
    bass = key(STILL, through(1), loud(16), pitch(), c4(0xf, 1, 2, 30), c4(0x14, 0, 0, 0), c4(0xf, 6, 1, 0), wait(8), END)
    # The envelope goes round once while the tone goes round four times, or nearly.
    buzz = key(STILL, through(1), full(60), shaped(8, 0), pitch(24), wait(0), c4(0x43, 0xf4), c4(0x14, 0, 0, 0), STILL, full(0), wait(1), END)
    lead = key(STILL, through(1), loud(14), pitch(12), wait(0), pitch(), c4(0xf, 1, 2, 44), wait(8), c4(0xc, 6, 0, 5), c4(0x14, 0, 0, 0), c4(0xf, 3, 1, 0), wait(18), END)
    # A chord, one note a tick.
    chord = lambda a, b: key(STILL, through(1), loud(0), pitch(), pitch(a), pitch(b), wx(0x10, 0, 3), c4(0xf, 5, 1, 0), pitch(), pitch(a), pitch(b), wx(5, 7, 8), END)
    bell = key(STILL, through(1), shaped(0, 3000), pitch(12), wait(30), END)
    sounds = [spoken(0), snare, hat, bass, buzz, lead, chord(3, 7), chord(4, 7), bell]
    drums = line({0: (24, 0), 4: (24, 2), 6: (24, 2), 8: (24, 1), 11: (24, 0), 14: (24, 2)}, 0, 0)
    low = lambda n, s: line({0: n, 3: n, 6: n + 12, 8: n, 10: n + 7, 12: None, 14: n + 12}, 1, s)
    tune = [line({0: 36, 4: 40, 6: 41, 10: 40, 14: 36}, 2, 5), line({0: 38, 6: 36, 8: 33, 15: None}, 2, 5), line({0: (21, 6), 8: (24, 6), 14: None}, 2, 6), line({0: (17, 7), 8: (19, 7), 14: (31, 8)}, 2, 7)]
    patterns = [drums, low(9, 3), low(5, 3), low(9, 4), low(7, 4)] + tune
    body = [step(0, 1 + k % 4, 5 + (k + 2 * (k // 4)) % 4) for k in range(8)]
    return song([order(2, 5, 0)] + body, patterns, sounds, [(0, 8, 5)], text="Three voices")

def torture_atari(seed):
    r = random.Random(seed); N = 14
    def program(n):
        out = [STILL, through(r.randrange(2), r.randrange(2))]
        def level(): return r.choice((loud(r.randrange(20)), full(r.randrange(65)), c4(0xd, r.randrange(-5, 12), 0xfe, r.randrange(30)), rush(r.randrange(64)), rush(r.randrange(64))))
        def tone(): return r.choice((pitch(r.choice((0, 0, 0, 12, -5, 7))), fixed(r.randrange(8, 56)), wx(8, 0, r.randrange(-6, 7)), c4(0x1f, r.choice((0, 3))), wx(0x45, 0, r.randrange(4096))))
        for _ in range(r.randrange(3, 10)):
            k = len(out); pick = r.randrange(20)
            if pick == 0: out.append(wx(0xb, r.randrange(1, 4), r.randrange(1, 40)))
            elif pick == 1: out.append(c4(0xc, 2 * r.randrange(1, 9), 0, r.randrange(-12, 13)))
            elif pick == 2: out.append(c4(0xf, r.randrange(1, 9), r.randrange(1, 5), r.randrange(0, 64)))
            elif pick == 3: out.append(shaped(r.randrange(16), r.choice((r.randrange(20, 400), r.randrange(65536)))))
            elif pick == 4: out += [shaped(r.choice((8, 10, 12, 14)), 0), c4(0x43, r.choice((0, -12, -24)))]
            elif pick == 5: out.append(c4(0x14, 0, 0, r.randrange(0, 30)))
            elif pick == 6: out += [wx(0x1c, r.randrange(12, 40), k + 2), tone()]
            elif pick == 7: out += [wx(0x1d, r.randrange(10, 60), k + 2), level()]
            elif pick == 8: out += [tone(), wait(r.randrange(0, 5)), wx(5, r.randrange(1, 6), k)]
            elif pick == 9: out += [tone(), wait(r.randrange(0, 4)), wx(0x10, r.randrange(1, 8), k)]
            elif pick == 10: out.append(c4(0x0a))
            elif pick == 11: out.append(c4(0x15, N, 0, 0))
            elif pick == 12: out += [wx(0x30, 0, k + 2), level()]
            elif pick == 13: out.append(c4(0x21, r.randrange(N), r.randrange(4), r.randrange(-3, 4)) if n + 1 == N else level())
            elif pick == 14: out.append(wx(0x17, 0, r.randrange(150, 2000)))
            elif pick == 15: out.append(c4(0x47, r.choice((255, 0xdb, 0xe4)), 0, r.randrange(64)))
            elif pick == 16 and n % 4 == 0: out += [at24(0x48, r.choice((0, len(SPOKEN[0])))), wx(0x49, 0, r.randrange(200, 700)), wait(r.randrange(20)), c4(0x4a)]
            else: out += [through(r.randrange(2), r.randrange(2)), level(), tone()]
            out.append(wait(r.randrange(0, 9)))
        return b"".join(out + [r.choice((END, END, STILL + END, wx(6, 0, 0) if n else END, END))])
    sounds = [program(n) for n in range(N)] + [wait(1) + pitch(3) + wait(2) + c4(0x16) + END, STILL + END]
    def pattern(n):
        out, rows, voice = [], 0, r.randrange(3)
        while rows < 32:
            pick = r.random(); gap = r.randrange(0, 7)
            if r.random() < 0.2: voice = r.randrange(4)
            if pick < 0.55: out.append(c4(0x80 | r.randrange(10, 56), r.randrange(N), r.randrange(4, 16) << 4 | voice, gap)); rows += gap + 1
            elif pick < 0.63: out += [c4(r.randrange(10, 56), r.randrange(N), r.randrange(4, 16) << 4 | voice, r.randrange(-4, 5)), c4(0xf3, gap)]; rows += gap + 1
            elif pick < 0.7: out += [c4(0xc0 | r.randrange(10, 44), r.randrange(1, 4), voice, r.randrange(1, 40)), c4(0xf3, gap)]; rows += gap + 1
            elif pick < 0.76: out.append(c4(0xf5, 0, voice, 0))
            elif pick < 0.82: out.append(c4(0xf6, 2 * r.randrange(1, 9), voice, r.randrange(-9, 10)))
            elif pick < 0.88: out.append(c4(0xf7, r.randrange(1, 9), r.randrange(4) << 4 | voice, r.randrange(0, 64)))
            elif pick < 0.9: out.append(c4(0xfa, r.randrange(1, 4), 0, r.choice((64, 30, 50))))
            else: out.append(c4(0xf3, gap)); rows += gap + 1
        return b"".join(out) + c4(0xf0 if n < 4 else 0xf4)
    patterns = [pattern(n) for n in range(10)]
    steps = [step(r.randrange(4), *[(r.randrange(4, 10), r.choice((0, 0, 12, 5, 0xf9))) for _ in range(2)], (0xfe, r.randrange(8)) if k % 3 == 2 else (0xff, 0)) for k in range(10)]
    return song([order(2, 4, 0)] + steps[:5] + [order(1, 2, 2), order(4, 2, 64)] + steps[5:], patterns, sounds, [(0, 12, 3)], text="Torture")

if __name__ == "__main__":
    folder, pairs = sys.argv[1], "pairs" in sys.argv[2:]
    write(folder, "demo", demo(False), pairs); write(folder, "seven", demo(True), pairs)
    write(folder, "atari", atari(), pairs, VOICES); write(folder, "torture9", torture_atari(9), pairs, VOICES)
    for name, seed, kind in (("torture1", 1, "pro"), ("torture2", 2, "pro"), ("torture3", 3, "pro"), ("torture4", 4, "old"), ("torture5", 5, "old"), ("torture7", 7, "seven"), ("torture8", 8, "seven")): write(folder, name, torture(seed, kind), pairs)
