"""Writes our own ProTracker modules: a short tune, and random torture tests.

usage: make_mod.py FOLDER
demo.mod is music. torture1 has all commands that change pitch and volume, torture2 those that change when and
where, torture3 the inverted loop, the filter and everything that is odd: notes without a sample, periods between
and beyond the notes. torture4 also has a sample without a sound and one whose loop goes past the end. filter switches the filter on and off.
star is for StarTrekker, with a second file star.mod.nt for the sounds that program makes itself.
"""
import math, os, random, struct, sys

def i8(v): return max(-128, min(127, round(v))) & 255
def cyc(n, f): return bytes(i8(115 * f((k + 0.5) / n)) for k in range(n))
def saw(t): return 2 * t - 1
def tri(t): return 1 - 4 * abs(((t + 0.25) % 1) - 0.5)
def sine(t): return math.sin(2 * math.pi * t)
rnd = random.Random(11)
noise = [rnd.uniform(-1, 1) for _ in range(6000)]
string = noise[:64]
for k in range(64, 6000): string.append(0.4985 * (string[k - 64] + string[k - 63]))
top = max(map(abs, string))

RATE = 8287
KICK = bytes(i8(125 * math.exp(-k / 700) * math.sin(2 * math.pi * (48 * k / RATE + 7 * (1 - math.exp(-k / 180))))) for k in range(2600))
SNARE = bytes(i8(110 * math.exp(-k / 560) * (0.8 * noise[k] + 0.4 * sine(190 * k / RATE))) for k in range(2400))
HAT = bytes(i8(80 * math.exp(-k / 150) * (noise[k + 1] - noise[k]) / 1.3) for k in range(800))
PLUCK = bytes(i8(118 * v / top) for v in string)
# A bright beginning that turns into a loop of 256 bytes.
PAD = bytes(i8(90 * (sine(k / 64) + 0.5 * sine(k / 32 + 0.1) + 0.6 * math.exp(-k / 400) * saw(k / 32 % 1))) for k in range(2048))
SOUNDS = {
    # name: bytes, finetune, volume, loop start, loop length
    "kick": (KICK, 0, 64, 0, 0), "snare": (SNARE, 0, 56, 0, 0), "hat": (HAT, 0, 40, 0, 0), "pluck": (PLUCK, 0, 52, 0, 0),
    "pad": (PAD, 0, 40, 1792, 256), "saw": (cyc(32, saw), 0, 40, 0, 32), "square": (cyc(64, lambda t: 0.8 if t < 0.5 else -0.8), 0, 34, 0, 64), "triangle": (cyc(32, tri), 0, 60, 0, 32),
}
NOTES = [856, 808, 762, 720, 678, 640, 604, 570, 538, 508, 480, 453, 428, 404, 381, 360, 339, 320, 302, 285, 269, 254, 240, 226, 214, 202, 190, 180, 170, 160, 151, 143, 135, 127, 120, 113]
NAMES = {n: k for k, n in enumerate(["C-", "C#", "D-", "D#", "E-", "F-", "F#", "G-", "G#", "A-", "A#", "B-"])}
def pitch(name): return NOTES[NAMES[name[:2]] + 12 * (int(name[2]) - 1)] if name else 0
def cell(note=0, sample=0, command=0, value=0): return struct.pack(">HBB", (sample & 0xf0) << 8 | note, (sample & 15) << 4 | command, value)

def module(name, sounds, patterns, order, sign=b"M.K."):
    head = name.encode().ljust(20, b"\0")
    for k in range(31):
        label, (data, fine, vol, at, n) = sounds[k] if k < len(sounds) else ("", (b"", 0, 0, 0, 0))
        head += label.encode().ljust(22, b"\0") + struct.pack(">HBBHH", len(data) // 2, fine, vol, at // 2, max(n // 2, 1))
    head += bytes([len(order), 127]) + bytes(order).ljust(128, b"\0") + sign
    for p in patterns:
        assert len(p) == 256; head += b"".join(p)
    return head + b"".join(s[1][0] for s in sounds)

def demo():
    names = list(SOUNDS); of = {n: k + 1 for k, n in enumerate(names)}
    chords = [("A-", "minor", "A-1"), ("F-", "major", "F-1"), ("C-", "major", "C-2"), ("G-", "major", "G-1")]
    def pattern(lead, drums, fade=False):
        rows = [[cell()] * 4 for _ in range(64)]
        for r in range(64):
            root, kind, bass = chords[r // 16]; s = r % 16
            if s % 4 == 0 or s in (6, 14): rows[r][0] = cell(pitch(bass), of["triangle"], 0xa, 3)
            if s == 0: rows[r][1] = cell(pitch(root + "2"), of["saw"], 0, 0x37 if kind == "minor" else 0x47)
            elif s < 14: rows[r][1] = cell(0, 0, 0, 0x37 if kind == "minor" else 0x47)
            else: rows[r][1] = cell(0, 0, 0xa, 6)
            if drums and s % 8 == 0: rows[r][2] = cell(pitch("C-2"), of["kick"])
            elif drums and s % 8 == 4: rows[r][2] = cell(pitch("C-2"), of["snare"])
            elif s % 2 == 0: rows[r][2] = cell(pitch("C-3"), of["hat"], 0xc, 0x28 if s % 4 else 0x14)
        for r, note, sample, c, v in lead: rows[r][3] = cell(pitch(note), of[sample] if sample else 0, c, v)
        if fade: rows[63][0] = cell(0, 0, 0xf, 0)
        return [c for r in rows for c in r]
    a = [(0, "A-2", "pluck", 0, 0), (4, "C-3", "pluck", 0, 0), (8, "E-3", "pluck", 0, 0), (12, "D-3", "pluck", 0, 0), (16, "C-3", "pluck", 0, 0), (22, "A-2", "pluck", 0, 0), (28, "G-2", "pluck", 0xe, 0x93), (32, "G-2", "pluck", 0, 0), (36, "C-3", "pluck", 0, 0), (40, "E-3", "pluck", 0, 0), (48, "D-3", "pluck", 0, 0), (52, "B-2", "pluck", 0, 0), (56, "G-2", "pluck", 0, 0), (60, "D-3", "pluck", 0xe, 0xd3)]
    b = [(0, "A-2", "pad", 0, 0)] + [(r, "", "", 4, 0x64) for r in range(4, 15)] + [(16, "C-3", "", 3, 0x0a)] + [(r, "", "", 3, 0) for r in range(17, 24)] + [(r, "", "", 4, 0) for r in range(24, 31)] + [(32, "E-3", "", 3, 0x14)] + [(r, "", "", 3, 0) for r in range(33, 40)] + [(r, "", "", 7, 0x48) for r in range(40, 47)] + [(48, "D-3", "", 3, 0x14)] + [(r, "", "", 3, 0) for r in range(49, 54)] + [(r, "", "", 0xa, 1) for r in range(54, 64)]
    return module("wavelodia demo", [(n, SOUNDS[n]) for n in names], [pattern(a, False), pattern(a, True), pattern(b, True)], [0, 1, 2, 1, 2])

def torture(seed, commands, odd=False, empty=False, patterns=6):
    r = random.Random(seed)
    sounds = []
    for k in range(10):
        n = r.choice([64, 256, 1000, 3000]); f = r.choice([saw, tri, sine]); m = r.choice([16, 32, 50])
        data = bytes(i8(r.uniform(60, 120) * f(j % m / m) * (1 if k % 2 else math.exp(-j / n * 2))) for j in range(n))
        at, size = r.choice([(0, 0), (0, n), (0, 32), (n // 4 * 2, n // 4 * 2), (n - 32, 32)])
        sounds.append((f"sound {k}", (data, r.randrange(16), r.randrange(20, 65), at, size)))
    if odd:
        if empty:
            sounds[3] = ("empty", (b"", 0, 64, 0, 0))
            sounds[5] = ("past the end", (sounds[5][1][0], 3, 50, 32, len(sounds[5][1][0]) + 200))
    out = []
    for p in range(patterns):
        cells = []
        for row in range(64):
            for v in range(4):
                note = r.choice(NOTES) if r.random() < 0.4 else 0
                if odd and note and r.random() < 0.3: note = r.choice([r.randrange(100, 1100), 1, 4095, 2000])
                sample = r.randrange(1, 11) if note and r.random() < 0.8 or r.random() < 0.06 else 0
                command, value = r.choice(commands)(r) if r.random() < 0.7 else (0, 0)
                # Loops in more than one voice, and jumps to where it has been, would keep it in one place for ever.
                if command == 0xe and value >> 4 == 6 and v != p % 4: command, value = 0, 0
                if command == 0xb: value = (p + r.choice([1, 2])) % patterns
                cells.append(cell(note, sample, command, value))
        # Every voice has a sound from the start.
        if p == 0 and not odd:
            for v in range(4): cells[v] = cell(NOTES[12 + v], v + 1)
        out.append(cells)
    return module(f"torture {seed}", sounds, out, [k % patterns for k in range(patterns)])

def switches():
    """The filter on and off at the same times as in filter4.ml."""
    cells = [cell()] * 256
    cells[0] = cell(pitch("A-2"), 1)
    for row, value in (4, 0), (8, 1), (12, 0), (20, 1), (28, 0): cells[4 * row] = cell(0, 0, 0xe, value)
    return module("filter", [("saw", SOUNDS["saw"])], [cells], [0])

any8 = lambda c: lambda r: (c, r.randrange(256))
some = lambda c, *v: lambda r: (c, r.choice(v))
low = lambda c, hi, n=16: lambda r: (c, hi << 4 | r.randrange(n))
sounds = [any8(0), some(1, 1, 2, 5, 20), some(2, 1, 2, 5, 20), some(3, 0, 3, 8, 40), any8(4), some(4, 0), some(5, 1, 0x20, 0), some(6, 2, 0x10, 0), any8(7), any8(9), some(9, 0, 1, 4), some(0xa, 1, 3, 0x10, 0x40), some(0xc, 0, 20, 40, 64, 99),
    low(0xe, 1), low(0xe, 2), low(0xe, 3, 2), low(0xe, 4, 8), low(0xe, 5), low(0xe, 7, 8), low(0xe, 0xa), low(0xe, 0xb), low(0xe, 0xc, 8)]
places = [low(0xe, 6, 3), low(0xe, 9, 7), low(0xe, 0xd, 7), lambda r: (0xe, 0xe0 | r.randrange(1, 4)), some(0xf, 2, 3, 4, 5, 6, 7, 9), some(0xf, 32, 60, 99, 125, 150, 200, 255), some(0xc, 10, 30, 60), some(1, 4), some(3, 9), any8(0), lambda r: (0xd, r.choice([0, 0x16, 0x32, 0x63, 0x70])) if r.random() < 0.15 else (0, 0), lambda r: (0xb, r.randrange(6)) if r.random() < 0.08 else (0, 0)]
odd = [low(0xe, 0xf), some(0xe, 0, 1), any8(1), any8(2), any8(3), some(0xe, 0x31), low(0xe, 5), any8(8), any8(0), any8(9), some(0xe, 0x90, 0xd0, 0xc0), any8(5), low(0xe, 9, 6)]

def star():
    """StarTrekker: random notes and commands, for samples and for sounds of all four waves."""
    r = random.Random(21); synths = {}
    for k in range(10):
        # Where the volume begins, three times where it goes and how fast, how long it stays, and how fast it dies.
        shape = [r.choice([0, 60, 200, 255])] + [v for _ in range(3) for v in (r.randrange(0, 257), r.choice([1, 3, 9, 40]))] + [r.randrange(12), -1, r.choice([0, 2, 9, 60])]
        synths[11 + k] = shape + [k % 4, r.choice([0, 0, 0, 1, 4, -3]), r.choice([0, 0, 2, 6, 40]), r.randrange(60), r.choice([0, 0, 1, 2, 3])]
    sounds = [(f"sound {k}", (bytes(i8(r.uniform(60, 120) * saw(j % 32 / 32)) for j in range(n)), 5 * k, r.randrange(20, 65), at, size)) for k, (n, at, size) in enumerate([(64, 0, 64), (1000, 0, 0), (600, 200, 400), (256, 0, 0)])]
    sounds += [("", (b"", 0, 0, 0, 0))] * 6 + [(f"made {k}", (b"", 0, r.randrange(20, 65), 0, 0)) for k in range(10)]
    commands = [any8(0), some(1, 1, 5, 20), some(2, 1, 5, 20), some(3, 0, 3, 40), any8(4), some(4, 0), some(5, 1, 0x20, 0), some(6, 2, 0x10, 0), some(0xa, 1, 3, 0x10, 0x40), some(0xc, 0, 20, 40, 64, 99), any8(9), any8(7),
        some(0xf, 0, 2, 3, 5, 6, 7), lambda r: (0xd, r.randrange(256)) if r.random() < 0.1 else (0, 0), lambda r: (0xb, r.randrange(1, 4)) if r.random() < 0.05 else (0, 0)]
    out = []
    for p in range(4):
        cells = []
        for row in range(64):
            for v in range(4):
                note = r.choice(NOTES) if r.random() < 0.3 else 0
                sample = r.choice([1, 2, 3, 4] + list(synths) * 2) if note and r.random() < 0.85 or r.random() < 0.04 else 0
                cells.append(cell(note, sample, *(r.choice(commands)(r) if r.random() < 0.6 else (0, 0))))
        if p == 0: cells[:4] = [cell(NOTES[12 + 3 * v], 11 + v) for v in range(4)]
        out.append(cells)
    song = bytearray(module("star", sounds, out, [0, 1, 2, 3], b"FLT4")); song[951] = 1
    second = b"ST1.3 ModuleINFO".ljust(144, b"\0")
    for k in range(1, 32):
        second += (struct.pack(">2sHH15h", b"AM", 0, 0, *synths[k]) if k in synths else b"").ljust(120, b"\0")
    return bytes(song), second

folder = sys.argv[1]; os.makedirs(folder, exist_ok=True)
for name, data in {"demo": demo(), "filter": switches(), "torture1": torture(1, sounds), "torture2": torture(2, places), "torture3": torture(3, odd, True), "torture4": torture(4, odd + sounds, True, True)}.items():
    open(os.path.join(folder, name + ".mod"), "wb").write(data)
for name, data in zip(("star.mod", "star.mod.nt"), star()):
    open(os.path.join(folder, name), "wb").write(data)
