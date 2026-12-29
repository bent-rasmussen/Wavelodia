"""Writes our own Impulse Tracker modules: a short tune, and random torture tests.

usage: make_it.py FOLDER
demo.it is music, with filters, envelopes and notes that sound on. torture1 has every command and everything an
instrument can do. torture2 has no instruments, slides like an Amiga, does things in the old way and jumps about.
torture3 has more notes at once than there are voices for, so that some have to give way. torture4 is mono, has old
effects with instruments, and messages of its own for the filters. torture5 has tiny loops, samples without a sound,
and pitches at the very ends.
"""
import math, os, random, struct, sys

rnd = random.Random(23)
def saw(t): return 2 * (t % 1) - 1
def square(t): return 1.0 if t % 1 < 0.5 else -1.0
def sine(t): return math.sin(2 * math.pi * t)
def i8(vs): return b"".join(struct.pack("<b", max(-128, min(127, round(v * 127)))) for v in vs)
def i16(vs): return b"".join(struct.pack("<h", max(-32768, min(32767, round(v * 32767)))) for v in vs)
noise = [rnd.uniform(-1, 1) for _ in range(4000)]
string = noise[:100]
for k in range(100, 4000): string.append(0.499 * (string[k - 100] + string[k - 99]))
RATE = 22050
KICK = [math.exp(-k / 1400) * math.sin(2 * math.pi * (45 * k / RATE + 5 * (1 - math.exp(-k / 400)))) for k in range(3500)]
SNARE = [math.exp(-k / 900) * (0.7 * noise[k] + 0.3 * sine(185 * k / RATE)) for k in range(3500)]
HAT = [math.exp(-k / 260) * (noise[k + 1] - noise[k]) / 2 for k in range(1200)]
# A bright beginning that turns into a loop.
PAD = [0.45 * sine(k / 84) + 0.25 * sine(k / 42 + 0.2) + 0.5 * math.exp(-k / 500) * saw(k / 42) for k in range(2520)]

STEREO, LOOP, SUSTAIN, PINGPONG, SUSTAIN_PINGPONG = 4, 16, 32, 64, 128
def sample(name, points, wide=False, flags=0, loop=(0, 0), held=(0, 0), c5=RATE, volume=64, whole=64, pan=32, vibrato=(0, 0, 0, 0)):
    return dict(name=name, data=i16(points) if wide else i8(points), n=len(points), flags=1 + 2 * wide + flags, loop=loop, held=held, c5=c5, volume=volume, whole=whole, pan=pan, vibrato=vibrato)

def envelope(points=(), on=False, loop=None, held=None, carry=False, filter=False):
    flags = on + 2 * (loop is not None) + 4 * (held is not None) + 8 * carry + 128 * filter
    b = bytes([flags, len(points), *(loop or (0, 0)), *(held or (0, 0))])
    return (b + b"".join(struct.pack("<bH", v, t) for v, t in points)).ljust(82, b"\0")

def instrument(name, smp, nna=0, dct=0, dca=0, fade=64, spread=0, centre=60, volume=128, pan=160, rv=0, rp=0, cutoff=0, resonance=0, midi=(0, 0, 0), envelopes=(), keys=None):
    b = b"IMPI" + bytes(13) + struct.pack("<BBBHbBBBBBHBB", nna, dct, dca, fade, spread, centre, volume, pan, rv, rp, 0x214, 1, 0)
    b += name.encode().ljust(26, b"\0") + struct.pack("<BBBBH", cutoff, resonance, *midi)
    b += b"".join(bytes(keys[k] if keys else (k, smp)) for k in range(120))
    for e in list(envelopes) + [envelope()] * (3 - len(envelopes)): b += e
    return b.ljust(554, b"\0")

NAMES = {n: k for k, n in enumerate(["C-", "C#", "D-", "D#", "E-", "F-", "F#", "G-", "G#", "A-", "A#", "B-"])}
def pitch(name): return NAMES[name[:2]] + 12 * int(name[2])
def cmd(text): return (ord(text[0]) - 64, int(text[1:], 16))
def cell(note=None, ins=None, vol=None, command=None): return (pitch(note) if isinstance(note, str) else note, ins, vol, cmd(command) if isinstance(command, str) else command)

def pack(rows):
    """Rows of {channel: cell}, made small in the way the tracker does."""
    out, mask, last = b"", {}, {}
    for row in rows:
        for c in sorted(row):
            now = row[c]; b = b""; m = 0; old = last.setdefault(c, [None] * 4)
            for k, v in enumerate(now):
                if v is None: continue
                if v == old[k]: m |= 16 << k
                else: m |= 1 << k; old[k] = v; b += bytes(v) if k == 3 else bytes([v])
            if mask.get(c) == m: out += bytes([c + 1]) + b
            else: out += bytes([c + 1 | 128, m]) + b; mask[c] = m
        out += b"\0"
    return struct.pack("<HHI", len(out), len(rows), 0) + out

def module(name, instruments, samples, patterns, order, flags=1 + 8, speed=6, tempo=125, whole=128, mix=48, apart=128, pans=None, volumes=None, macros=None):
    if instruments: flags |= 4
    order = bytes(order) + b"\xff"; special = 0
    if macros: special |= 10
    head = struct.pack("<4s26sHHHHHHHHHBBBBBBHII", b"IMPM", name.encode(), 0x1004, len(order), len(instruments), len(samples), len(patterns), 0x214, 0x214, flags, special, whole, mix, speed, tempo, apart, 0, 0, 0, 0)
    head += bytes(pans or [32] * 64) + bytes(volumes or [64] * 64) + order
    at = len(head) + 4 * (len(instruments) + len(samples) + len(patterns))
    extra = macros or b""; at += len(extra); offsets = []; body = b""
    for i in instruments: offsets.append(at + len(body)); body += i
    heads = len(body); body += bytes(80 * len(samples))
    smp = [at + heads + 80 * k for k in range(len(samples))]
    pat = []
    for p in patterns:
        if p is None: pat.append(0); continue
        pat.append(at + len(body)); body += pack(p)
    for k, s in enumerate(samples):
        h = b"IMPS" + bytes(13) + bytes([s["whole"], s["flags"], s["volume"]]) + s["name"].encode().ljust(26, b"\0") + bytes([1, s["pan"]])
        h += struct.pack("<IIIIIII", s["n"], *s["loop"], s["c5"], *s["held"], at + len(body)) + bytes(s["vibrato"])
        body = body[:heads + 80 * k] + h + body[heads + 80 * (k + 1):] + s["data"]
    return head + struct.pack(f"<{len(offsets) + len(smp) + len(pat)}I", *offsets, *smp, *pat) + extra + body

def sounds():
    return [
        sample("kick", KICK, wide=True), sample("snare", SNARE, volume=52), sample("hat", HAT, volume=34),
        sample("pluck", [v * 0.95 for v in string], wide=True, volume=50),
        sample("pad", PAD, flags=LOOP, loop=(1680, 2520), volume=40),
        sample("saw", [saw(k / 64) * 0.9 for k in range(64)], flags=LOOP, loop=(0, 64), c5=16744, volume=36),
        sample("square", [square(k / 64) * 0.7 for k in range(64)], wide=True, flags=LOOP, loop=(0, 64), c5=16744, volume=30),
        # Held in one loop as long as the key is down, and then to and fro in another.
        sample("held", PAD + PAD[::-1], wide=True, flags=LOOP | SUSTAIN | PINGPONG, loop=(2520, 4200), held=(840, 1680), volume=44),
        sample("both ways", string[:3000], flags=LOOP | SUSTAIN | SUSTAIN_PINGPONG, loop=(1000, 3000), held=(500, 900), vibrato=(20, 24, 30, 0)),
        sample("panned", PAD, flags=LOOP, loop=(0, 840), pan=128 + 50, whole=40, vibrato=(60, 40, 255, 2)),
    ]

def demo():
    s = sounds()
    fall = envelope([(64, 0), (40, 8), (28, 40), (0, 120)], on=True)
    hold = envelope([(0, 0), (64, 6), (48, 30), (48, 31), (0, 90)], on=True, held=(3, 3))
    open_ = envelope([(-20, 0), (30, 12), (-10, 60), (-24, 120)], on=True, filter=True)
    sway = envelope([(-24, 0), (24, 48), (-24, 96)], on=True, loop=(0, 2))
    i = [
        instrument("kick", 1), instrument("snare", 2), instrument("hat", 3, rv=20, rp=16),
        instrument("pluck", 4, nna=1, fade=40, spread=16, envelopes=(fall,)),
        instrument("pad", 5, nna=2, fade=20, envelopes=(hold, sway)),
        instrument("bass", 6, cutoff=128 + 70, resonance=128 + 50, envelopes=(envelope([(64, 0), (50, 10), (50, 11), (0, 30)], on=True, held=(2, 2)), envelope(), open_)),
        instrument("lead", 7, nna=2, fade=60, envelopes=(hold,)),
    ]
    chords = [("A-", ("A-4", "C-5", "E-5"), "A-2"), ("F-", ("F-4", "A-4", "C-5"), "F-2"), ("C-", ("G-4", "C-5", "E-5"), "C-3"), ("G-", ("G-4", "B-4", "D-5"), "G-2")]
    tune = ["E-5", None, "D-5", "C-5", None, "A-4", None, "C-5", "D-5", None, None, "E-5", None, None, "C-5", None]
    def pattern(drums, lead):
        rows = [{} for _ in range(64)]
        for r in range(64):
            _, tones, bass = chords[r // 16]; k = r % 16
            if k % 2 == 0: rows[r][0] = cell(bass, 6, 64 if k % 4 == 0 else 44)
            elif k % 4 == 3: rows[r][0] = cell(pitch(bass) + 12, 6, 40, "Z7F" if k == 15 else None)
            if k == 0:
                for c, t in enumerate(tones): rows[r][1 + c] = cell(t, 5)
            rows[r][4] = cell(pitch(tones[k % 3]) + 12 * (k % 4 == 3), 4, 30 + 8 * (k % 4 == 0))
            if lead and tune[k]: rows[r][5] = cell(tune[k], 7, None, "H48")
            if drums:
                if k % 8 == 0 or k == 10: rows[r][6] = cell("C-5", 1)
                if k % 8 == 4: rows[r][7] = cell("C-5", 2)
                rows[r][8] = cell("C-5", 3, 34 if k % 4 == 2 else 20)
        return rows
    return module("Four chords, IT", i, s, [pattern(False, False), pattern(True, False), pattern(True, True)], [0, 1, 2], tempo=118, mix=36, pans=[32, 20, 32, 44, 32, 36, 32, 30, 40] + [32] * 55)

# What the commands may be given: anything at all, or only these.
SAFE = {1: [2, 3, 4, 6, 9], 20: [0, 1, 2, 17, 20, 60, 100, 125, 160, 255], 15: None}
def scribble(samples, instruments, channels, rows, commands, notes=(24, 96), chance=0.35, odd=0.06):
    out = []
    for r in range(rows):
        row = {}
        for c in range(channels):
            if rnd.random() > chance: continue
            note = ins = vol = com = None
            if rnd.random() < 0.6:
                note = rnd.randint(*notes) if rnd.random() > odd * 2 else rnd.choice([255, 255, 254, 246])
                if rnd.random() < 0.85: ins = rnd.randint(1, instruments or samples)
            elif rnd.random() < 0.2: ins = rnd.randint(1, instruments or samples)
            if rnd.random() < 0.4: vol = rnd.choice([rnd.randint(0, 64), rnd.randint(65, 124), rnd.randint(128, 192), rnd.randint(193, 212)])
            if rnd.random() < 0.6:
                k = rnd.choice(commands)
                if isinstance(k, tuple): com = (k[0], k[1] << 4 | rnd.randint(0, 15))
                else: com = (k, rnd.choice(SAFE[k]) if SAFE.get(k) else rnd.choice([rnd.randint(0, 255), rnd.randint(0, 15), rnd.randint(0, 15) << 4, rnd.randint(1, 15) << 4 | 15, 240 + rnd.randint(0, 15)]))
            row[c] = (note, ins, vol, com)
        out.append(row)
    return out
STILL = [1] + list(range(4, 19)) + list(range(20, 27)) + [(19, k) for k in (3, 4, 5, 7, 8, 9, 10, 12, 13, 15)] * 2
MOVING = STILL + [2, 3] + [(19, 11)] * 6 + [(19, 14)] * 3 + [(19, 6)] * 3

def random_envelope(low, high, filter=False):
    n = rnd.randint(2, 7); at = [0]
    for _ in range(n - 1): at.append(at[-1] + rnd.choice([1, 2, 5, 12, 30]))
    a, b = sorted((rnd.randrange(n), rnd.randrange(n))); c, d = sorted((rnd.randrange(n), rnd.randrange(n)))
    return envelope([(rnd.randint(low, high), t) for t in at], on=rnd.random() < 0.8, loop=(a, b) if rnd.random() < 0.4 else None, held=(c, d) if rnd.random() < 0.5 else None, carry=rnd.random() < 0.25, filter=filter)

def random_instruments(n, samples, filters=True, nna=None, midi=False):
    out = []
    for k in range(n):
        keys = [(min(119, max(0, t + rnd.choice([0, 0, 0, 12, -12]))), rnd.randint(1, samples) if rnd.random() < 0.3 else k % samples + 1) for t in range(120)]
        out.append(instrument(f"random {k}", 0, nna=rnd.randint(0, 3) if nna is None else nna, dct=rnd.randint(0, 3), dca=rnd.randint(0, 2), fade=rnd.choice([0, 1, 8, 60, 128, 1024]), spread=rnd.choice([0, 0, 32, -32, 8]), centre=rnd.randint(40, 80),
            volume=rnd.randint(40, 128), pan=rnd.choice([160, 0, 64, 20, 100]), rv=rnd.choice([0, 0, 100]), rp=rnd.choice([0, 0, 64]), cutoff=128 + rnd.randint(20, 127) if filters and rnd.random() < 0.5 else 0, resonance=128 + rnd.randint(0, 127) if filters and rnd.random() < 0.5 else 0,
            midi=(rnd.randint(1, 17), 5, 0x0302) if midi and rnd.random() < 0.3 else (0, 0, 0), envelopes=(random_envelope(0, 64), random_envelope(-32, 32), random_envelope(-32, 32, filters and rnd.random() < 0.5)), keys=keys))
    return out

def macros():
    """Slot 0 sets the cutoff to what is on the row, slot 1 the resonance, slot 2 both from the volume and panning."""
    b = [b""] * (9 + 16 + 128)
    b[0] = b"FF"; b[1] = b"FC"
    b[9] = b"F0F000z"; b[10] = b"F0F001z"; b[11] = b"F0F000v F0F001x"; b[12] = b"F0F0 00 n"; b[13] = b"9c n v"; b[14] = b"F0F000uF0F001 h"
    for k in range(128): b[25 + k] = b"F0F001%02X" % k if k % 2 else b"F0F000%02X" % (127 - k // 2)
    return struct.pack("<H", 0) + b"".join(v.ljust(32, b"\0") for v in b)

def torture1():
    s = sounds()
    return module("Torture 1", random_instruments(16, len(s)), s, [scribble(len(s), 16, 16, n, STILL) for n in (64, 40, 96)], [0, 1, 254, 2, 1], pans=[rnd.randint(0, 64) if k % 7 else 100 for k in range(64)], volumes=[rnd.randint(30, 64) for _ in range(64)])
def torture2():
    s = sounds()
    return module("Torture 2", [], s, [scribble(len(s), 0, 12, 64, MOVING) for _ in range(4)] + [None], [0, 1, 2, 4, 3, 254, 1], flags=1 + 16 + 32, speed=4, apart=90, pans=[(16, 48, 100, 32)[k % 4] for k in range(63)] + [160])
def torture3():
    s = sounds()
    return module("Torture 3", random_instruments(24, len(s), nna=1), s, [scribble(len(s), 24, 64, 48, STILL, chance=0.25) for _ in range(2)], [0, 1], speed=3, mix=20)
def torture4():
    s = sounds()
    return module("Torture 4", random_instruments(12, len(s)), s, [scribble(len(s), 12, 10, 64, STILL + [26] * 14 + [(19, 15)] * 6) for _ in range(3)], [0, 1, 2], flags=8 + 16, tempo=200, macros=macros())
def torture5():
    s = sounds()[:4] + [
        sample("nothing", []), sample("one point", [0.5]), sample("tiny", [0.9, -0.9], flags=LOOP, loop=(0, 2)),
        sample("three", [0.9, 0, -0.9], wide=True, flags=LOOP | PINGPONG, loop=(0, 3)), sample("fast", noise[:900], flags=LOOP | PINGPONG, loop=(3, 7), c5=400000), sample("slow", noise[:40], wide=True, c5=60),
        sample("held", noise[:500], flags=SUSTAIN | SUSTAIN_PINGPONG, held=(20, 23)),
        # The last, for it2play forgets to make the samples after one like this ready.
        sample("a loop of one", [0.3, 0.8, -0.4], flags=LOOP, loop=(1, 2)),
    ]
    return module("Torture 5", random_instruments(16, len(s)), s, [scribble(len(s), 16, 12, 64, MOVING, notes=(0, 119)) for _ in range(3)], [2, 0, 1], flags=1, speed=5)

def outside():
    """Instruments that belong to a synthesizer. it2play does not do those in full, so this is only to be survived."""
    s = sounds()
    return module("Outside", random_instruments(16, len(s), midi=True), s, [scribble(len(s), 16, 12, 64, MOVING) for _ in range(2)], [0, 1])

def stereo():
    """Samples in stereo, as other programs wrote them: a tone on each side that the other does not have. One is held in a loop and
    goes on to another, one goes through a filter, and one is a drum that comes again and again."""
    def both(name, left, right, **more):
        s = sample(name, left, **more); s["data"] += sample(name, right, **more)["data"]; s["flags"] |= STEREO; return s
    def tones(turns, n): return [0.3 * sine(turns * k / 1000) + 0.2 * sine(turns * 5 * k / 1000 + 0.3) + 0.1 * sine(turns * 13 * k / 1000) for k in range(n)]
    def drum(turns): return [math.exp(-k / 900) * v for k, v in enumerate(tones(turns, 5000))]
    s = [both("held", tones(10, 6000), tones(16, 6000), wide=True, flags=LOOP | SUSTAIN, loop=(3000, 5000), held=(1000, 3000)), both("drum", drum(22), drum(9)), sample("one side", tones(12, 6000))]
    i = [instrument("held", 1), instrument("filter", 1, cutoff=128 + 70, resonance=128 + 40, envelopes=(envelope(), envelope(), envelope([(-30, 0), (20, 60), (-20, 120)], on=True, filter=True))), instrument("drum", 2), instrument("one side", 3)]
    first = [{} for _ in range(64)]
    first[0][0] = cell("C-5", 1); first[24][0] = cell(255); first[40][0] = cell("C-5", 2); first[60][0] = cell(254)
    second = [{} for _ in range(64)]
    for r in range(0, 64, 8): second[r][1] = cell("C-5", 3)
    second[32][2] = cell("E-5", 4)
    return module("Both sides", i, s, [first, second], [0, 1], pans=[32] * 64)

if __name__ == "__main__":
    os.makedirs(sys.argv[1], exist_ok=True)
    for f in (demo, torture1, torture2, torture3, torture4, torture5, outside, stereo):
        b = f(); open(os.path.join(sys.argv[1], f.__name__ + ".it"), "wb").write(b); print(f.__name__, len(b))
