"""Writes our own Future Composer songs: a short tune and random torture tests for 1.4 and 1.3.

usage: make_fc.py FOLDER
"""
import math, random, struct, sys

def i8(v): return max(-128, min(127, round(v))) & 255
def cyc(n, f): return bytes(i8(120 * f((k + 0.5) / n)) for k in range(n))
def saw(t): return 2 * t - 1
def tri(t): return 1 - 4 * abs(((t + 0.25) % 1) - 0.5)
def sine(t): return math.sin(2 * math.pi * t)

rnd = random.Random(11)
noise = [rnd.uniform(-1, 1) for _ in range(4200)]
snare = bytes(i8(110 * math.exp(-k / 620) * (0.8 * noise[k] + 0.4 * math.sin(2 * math.pi * 185 * k / 8287))) for k in range(2600))
hat = bytes(i8(90 * math.exp(-k / 170) * (noise[k + 1] - noise[k]) / 1.3) for k in range(900))
kick = bytes(i8(125 * math.exp(-k / 800) * math.sin(2 * math.pi * (52 * k / 8287 + 6 * (1 - math.exp(-k / 200))))) for k in range(2800))
string = noise[:64]
for k in range(64, 4096): string.append(0.997 * 0.5 * (string[k - 64] + string[k - 63]))
top = max(map(abs, string))
pluck = bytes(i8(118 * v / top) for v in string)

# Name, contents, loop start in bytes, loop length in words.
SAMPLES = [(snare, 0, 1), (hat, 0, 1), (kick, 0, 1), (pluck, 4032, 32)]
WAVES = [cyc(32, lambda t, d=d: 0.8 if t < d else -0.8) for d in [0.5 - 0.44 * k / 11 for k in range(12)]]    # 0 to 11 narrowing pulse
WAVES += [cyc(64, lambda t, m=m: (1 - m) * saw(t) + m * sine(t)) for m in [k / 7 for k in range(8)]]           # 12 to 19 saw to sine
WAVES += [cyc(32, lambda t, m=m: tri(t) * (1 - m) + m * 0.7 * sine(3 * t)) for m in [k / 3 for k in range(4)]]  # 20 to 23 bell
WAVE = 10  # Waves are numbered after the samples.

def listing(values):
    assert len(values) <= 64, len(values)
    return bytes(v & 255 for v in values) + b"\xe1" * (64 - len(values))

def volumes(speed, pitches, vib=(0, 0, 0), values=(64, 0xe1)): return listing([speed, pitches, *vib, *values])

def pattern(cells, end=None):
    """Cells by row: note, sound and flags, or just an info byte."""
    rows = [bytes(cells.get(k, (0, 0))) for k in range(32)]
    if end is not None: rows[end] = b"\x49\0"
    return b"".join(rows)

def song14(sequence, patterns, pitches, vols, samples=SAMPLES, waves=WAVES):
    seq = b"".join(sequence); seq += bytes(len(seq) % 2)
    pat, frq, vol = (b"".join(x) for x in (patterns, pitches, vols))
    at = 0xb4; head = b"FC14" + struct.pack(">I", 13 * len(sequence))
    for block in (pat, frq, vol):
        at += len(seq) if block is pat else len(last)
        head += struct.pack(">II", at, len(block)); last = block
    at += len(vol)
    data = b"".join(s + bytes(2) for s, _, _ in samples) + bytes(2 * (10 - len(samples)))
    head += struct.pack(">II", at, at + len(data))
    for s, a, n in samples + [(b"", 0, 1)] * (10 - len(samples)): head += struct.pack(">HHH", len(s) // 2, a, n)
    head += bytes([len(w) // 2 for w in waves] + [0] * (80 - len(waves)))
    assert len(head) == 0xb4
    return head + seq + pat + frq + vol + data + b"".join(waves)

def song13(sequence, patterns, pitches, vols, samples=SAMPLES):
    seq = b"".join(sequence); seq += bytes(len(seq) % 2)
    at = 0x64; head = b"SMOD" + struct.pack(">I", 13 * len(sequence)); last = seq
    for x in (patterns, pitches, vols):
        at += len(last); last = b"".join(x); head += struct.pack(">II", at, len(last))
    at += len(last); data = b"".join(s for s, _, _ in samples)
    head += struct.pack(">II", at, len(data))
    for s, a, n in samples + [(b"", 0, 1)] * (10 - len(samples)): head += struct.pack(">HHH", len(s) // 2, a, n)
    assert len(head) == 0x64
    return head + seq + b"".join(b"".join(x) for x in (patterns, pitches, vols)) + data

def demo():
    W = WAVE
    pitches = [
        listing([0xe2, W + 0] + sum([[0, 0xe4, W + k] for k in range(1, 12)], [0]) + sum([[0, 0, 0xe4, W + k] for k in range(10, 4, -1)], []) + [0, 0xe1]),  # 0 lead: a pulse that narrows
        listing([0xe2, W + 12, 0, 0xe4, W + 13, 0, 0xe4, W + 14, 0, 0, 0xe4, W + 15, 0, 0, 0xe4, W + 16, 0, 0, 0, 0xe4, W + 17, 0, 0xe1]),                      # 1 bass: a saw that closes
        listing([0xe2, W + 3, 0, 3, 7, 12, 7, 3, 0xe0, 2]),                                                                                                       # 2 minor chord
        listing([0xe2, W + 3, 0, 4, 7, 12, 7, 4, 0xe0, 2]),                                                                                                       # 3 major chord
        listing([0xe2, 2, 0x98, 0xe1]),                                                                                                                           # 4 kick
        listing([0xe2, 0, 0x98, 0xe1]),                                                                                                                           # 5 snare
        listing([0xe2, 1, 0xa0, 0xe1]),                                                                                                                           # 6 hat
        listing([0xe2, W + 23, 0, 0xe4, W + 22, 0, 0xe4, W + 21, 0, 0, 0xe4, W + 20, 0, 0xe1]),                                                                   # 7 bell
        listing([0xe2, 3, 0, 0xe1]),                                                                                                                              # 8 pluck
    ]
    fade = lambda a, n: [max(0, round(a * (1 - k / n) ** 1.5)) for k in range(n + 1)]
    vols = [
        volumes(2, 0, (4, 5, 14), [40, 56, 60, 58, 54, 50, 0xe8, 6] + fade(48, 24)),
        volumes(2, 1, values=[64, 62, 58, 54, 50, 46, 42, 38, 34, 30, 26, 0xe1]),
        volumes(1, 2, values=[34, 32, 30, 28, 26, 25, 24, 23, 22, 21, 20, 19, 18, 0xe1]),
        volumes(1, 3, values=[34, 32, 30, 28, 26, 25, 24, 23, 22, 21, 20, 19, 18, 0xe1]),
        volumes(1, 4), volumes(1, 5, values=[52, 0xe1]), volumes(1, 6, values=[30, 0xe1]),
        volumes(2, 7, (3, 2, 8), [44] + fade(44, 30)),
        volumes(3, 8, values=[52, 50, 48] + fade(46, 20)),
    ]
    LEAD, BASS, MINOR, MAJOR, KICK, SNARE, HAT, BELL, PLUCK = range(9)
    def line(sound, notes): return pattern({k: (n, sound) for k, n in notes})
    drums = pattern({0: (1, KICK), 4: (1, HAT), 8: (1, SNARE), 12: (1, HAT), 14: (1, HAT), 16: (1, KICK), 20: (1, KICK), 22: (1, HAT), 24: (1, SNARE), 28: (1, HAT), 30: (1, SNARE)})
    # Bass notes sound an octave lower: their waves are twice as long.
    bass = line(BASS, [(0, 21), (6, 21), (8, 33), (12, 21), (16, 21), (20, 24), (22, 33), (28, 19)])
    chord = lambda sound: line(sound, [(0, 21), (8, 21), (12, 21), (20, 21), (28, 21)])
    a = line(LEAD, [(0, 33), (6, 36), (12, 40), (20, 38), (24, 36)])
    b = line(LEAD, [(0, 33), (8, 29), (12, 33), (16, 36), (24, 38)])
    c = line(LEAD, [(0, 40), (8, 43), (14, 40), (16, 36), (26, 38)])
    # Slides: the last note is pulled up, and a bell answers.
    d = bytearray(line(LEAD, [(0, 38), (12, 35), (16, 31)])); d[2 * 16 + 1] |= 0x80; d[2 * 17 + 1] = 0x23
    bells = line(BELL, [(2, 33), (6, 40), (10, 45), (18, 43), (22, 40), (26, 36)])
    plucks = line(PLUCK, [(0, 21), (4, 28), (8, 33), (12, 36), (16, 40), (20, 36), (24, 33), (28, 28)])
    patterns = [pattern({}), drums, bass, chord(MINOR), chord(MAJOR), a, b, c, bytes(d), bells, plucks]
    P = lambda bass, chords, x, y, speed=0: bytes([bass[0], bass[1] & 255, 0, chords[0], chords[1] & 255, 0, x[0], x[1] & 255, 0, y[0], y[1] & 255, 0, speed])
    Am, F, C, G = (0, 3), (-4, 4), (3, 4), (-2, 4)
    bars = [Am, F, C, G]
    seq = [P((2, t), (10, 0 if t == 0 else t), (0, 0), (0, 0), 3) for t, _ in bars]
    seq += [P((2, t), (k, t), (m, 0), (1, 0)) for (t, k), m in zip(bars, (5, 6, 7, 8))]
    seq += [P((2, t), (k, t), (9, t), (1, 0)) for t, k in bars]
    seq += [P((2, t), (k, t), (m, 0), (1, 0)) for (t, k), m in zip(bars, (5, 6, 7, 8))]
    return song14(seq, patterns, pitches, vols)

def torture(seed, old):
    r = random.Random(seed)
    sounds = 10 + (47 if old else len(WAVES)); usable = [0, 1, 2, 3] + ([] if old else [4]) + list(range(10, sounds))
    # Four recordings behind one number, for command e9.
    pack = b"SSMP"; body = b""
    for k in range(20):
        part = (snare, hat, kick, pluck)[k % 4][: 2 * r.randrange(100, 500)]
        n = len(part) // 2; loop = r.randrange(0, n - 20) * 2
        pack += struct.pack(">IHHHIH", len(body), n, *((0, 1) if k % 3 else (loop, r.randrange(2, 20))), 0, 0); body += part
    samples = SAMPLES + ([] if old else [(pack + body, 0, 1)])
    pitch = lambda: r.choice([0, 0, 0, 3, 7, 12, 5, 0xf4, 0x80 | r.randrange(12, 48)])
    def pitches(number, count):
        out = [0xe2, r.choice(usable[:4] + usable[-30:]), pitch()] if r.random() < 0.9 else [0xe8, r.randrange(1, 9), 0xe2, r.choice(usable), pitch()]
        loop = len(out)
        while len(out) < 54:
            k = r.random()
            if k < 0.45: out.append(pitch())
            elif k < 0.7: out += [0xe4, r.choice(usable), pitch()]
            elif k < 0.75: out += [0xe2, r.choice(usable), pitch()]
            elif k < 0.8: out += [0xe3, r.randrange(1, 9), r.randrange(1, 20), pitch()]
            elif k < 0.88: out += [0xe8, r.randrange(0, 6)]
            elif k < 0.91 and not old: out += [0xea, r.choice([2, 5, 20, 0xf0, 0xfd]), r.randrange(0, 12), pitch()]
            elif k < 0.95 and not old: out += [0xe9, 4, r.randrange(20), pitch()]
            elif k < 0.97: loop = len(out); out.append(pitch())
        k = r.random()
        # Going to an earlier list only, so that none go round for ever without a pitch.
        if k < 0.5: out += [0xe0, loop, pitch()]
        elif k < 0.7: out += [0xe7, r.randrange(count)]
        return listing(out)
    def vols(count):
        speed = r.randrange(1, 5)
        out = [speed, r.randrange(count), r.randrange(0, 8), r.choice([0, 3, 8, 20, 60]), r.randrange(0, 12)]
        loop = 5
        while len(out) < 56:
            k = r.random()
            if k < 0.8: out.append(r.choice([64, 50, 40, 30, 20, 10, 5, 0]))
            elif k < 0.88: out += [0xe8, r.randrange(0, 8)]
            elif k < 0.93 and not old: out += [0xea, r.choice([1, 3, 0xff, 0xfb]), r.randrange(0, 20)]
            elif k < 0.95: loop = len(out); out.append(33)
        if r.random() < 0.5: out += [0xe0, loop]
        return listing(out)
    count = 24
    def pat():
        rows = {}
        for k in range(32):
            if r.random() < 0.3: rows[k] = (r.randrange(1, 60) | r.choice([0, 0, 0, 0x80]), r.randrange(count) | r.choice([0, 0, 0x40, 0x80]))
            elif r.random() < 0.1: rows[k] = (0, r.choice([0x80, 0x40]))
            elif k in rows or r.random() < 0.05: rows[k] = (0, r.randrange(0x40))
            # What comes after a slide's flag is its speed.
            if k and rows.get(k - 1, (0, 0))[1] & 0x80 and k not in rows: rows[k] = (0, r.randrange(1, 0x3f))
        rows = {k: v for k, v in rows.items() if v[0] != 0x49}
        return pattern(rows, r.randrange(8, 32) if not old and r.random() < 0.15 else None)
    seq = [b"".join(bytes([r.randrange(16), r.choice([0, 0, 0, 12, 0xf4, 5]), r.choice([0, 0, 0, 1, 2])]) for _ in range(4)) + bytes([r.choice([0, 0, 2, 3, 4, 6])]) for _ in range(20)]
    # Transposed sounds must exist as well.
    parts = seq, [pat() for _ in range(16)], [pitches(k, count) for k in range(count)], [vols(count) for _ in range(count + 2)]
    return song13(*parts, samples) if old else song14(*parts, samples)

folder = sys.argv[1]
for name, data in [("demo.fc", demo())] + [(f"torture{n}.fc", torture(40 + n, False)) for n in (1, 2, 3)] + [(f"torture{n}.smod", torture(50 + n, True)) for n in (1, 2, 3)]:
    open(f"{folder}/{name}", "wb").write(data)
    print(name, len(data))
