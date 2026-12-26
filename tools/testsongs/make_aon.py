"""Writes our own Art of Noise modules: a short tune and random torture tests.

usage: make_aon.py FOLDER
"""
import math, random, struct, sys

def i8(v): return max(-128, min(127, round(v))) & 255
def cyc(n, f): return bytes(i8(127 * f((k + 0.5) / n)) for k in range(n))
def saw(t): return 2 * t - 1
def tri(t): return 1 - 4 * abs(((t + 0.25) % 1) - 0.5)
def sine(t): return math.sin(2 * math.pi * t)

rnd = random.Random(7)
noise = [rnd.uniform(-1, 1) for _ in range(6000)]
kick = bytes(i8(125 * math.exp(-k / 900) * math.sin(2 * math.pi * (55 * k / 8287 + 6 * (1 - math.exp(-k / 220))))) for k in range(3000))
snare = bytes(i8(100 * math.exp(-k / 700) * (0.75 * noise[k] + 0.35 * math.sin(2 * math.pi * 190 * k / 8287))) for k in range(3000))
hat = bytes(i8(80 * math.exp(-k / 180) * (noise[k + 1] - noise[k]) / 1.3) for k in range(1000))
# A plucked string that ends in a loop.
string = [noise[k] for k in range(64)]
for k in range(64, 4064): string.append(0.996 * 0.5 * (string[k - 64] + string[k - 63]))
top = max(map(abs, string))
pluck = bytes(i8(120 * v / top) for v in string)
WAVES = [
    b"".join(cyc(64, lambda t, d=d: 0.8 if t < d else -0.8) for d in [0.5 - 0.45 * k / 15 for k in range(16)]),           # 0 pulse sweep
    b"".join(cyc(64, lambda t, m=m: (1 - m) * saw(t) + m * sine(t)) for m in [k / 7 for k in range(8)]),                  # 1 saw to sine
    b"".join(cyc(32, lambda t, m=m: tri(t) * (1 - m) + m * sine(3 * t) * 0.7) for m in [k / 7 for k in range(8)]),       # 2 bell
    kick, snare, hat, pluck,
]
WAVES = [w + bytes(len(w) % 2) for w in WAVES]

def sample(wave, volume=64, tune=0, start=0, length=None, loop=(0, 0), env=(0, 0, 0, 0)):
    n = len(WAVES[wave]) // 2 if length is None else length
    return struct.pack(">BBBBIIII", 0, volume, tune, wave, start, n, *loop) + bytes(8) + bytes(env)
def synth(wave, words, count, volume=64, tune=0, speed=2, loop=(0, 0), ctrl=0, vib=(0, 0, 3), env=(0, 0, 0, 0)):
    b = bytes([1, volume, tune, wave, words]) + bytes(5) + bytes(vib) + bytes([speed, count, *loop, ctrl])
    return b + bytes(28 - len(b)) + bytes(env)

INST = [
    synth(0, 32, 16, volume=48, speed=2, loop=(0, 16), ctrl=2, vib=(0x43, 20, 0), env=(90, 30, 60, 1)),      # 1 lead
    synth(1, 32, 8, volume=60, speed=1, loop=(4, 1), env=(127, 1, 30, 6)),                                    # 2 bass
    synth(2, 16, 8, volume=40, speed=3, loop=(1, 6), ctrl=2, env=(127, 1, 0, 4)),                             # 3 bell
    sample(3), sample(4, volume=52), sample(5, volume=36),                                                    # 4 5 6 drums
    sample(6, volume=50, loop=(1980, 32)),                                                                    # 7 pluck, looped
    synth(0, 32, 16, volume=30, speed=4, loop=(2, 12), ctrl=1, env=(20, 8, 70, 1)),                           # 8 pad, backwards
    sample(6, volume=44, tune=3, loop=(0, 32), length=32),                                                    # 9 chip loop
]
ARPS = [bytes(4), b"\x30\x47\0\0", b"\x30\x37\0\0", b"\x40\x47\xc0\0", b"\x60\x37\xcf\x70", b"\x20\xc0\0\0"] + [bytes(4)] * 10

def cell(note=0, inst=0, fx=0, arg=0, arp=0):
    return bytes([note, inst | (arp & 3) << 6, fx | (arp >> 2 & 3) << 6, arg])

def module(channels, patterns, order, restart=0, waves=WAVES):
    def chunk(name, data): return name + struct.pack(">I", len(data)) + data
    out = (b"AON8" if channels == 8 else b"AON4") + b"artofnoise by bastian spiegel (twice/lego)"
    out += chunk(b"NAME", b"wavelodia demo\0\0") + chunk(b"AUTH", b"Claude\0\0") + chunk(b"DATE", bytes(4)) + chunk(b"RMRK", b"\0\0")
    out += chunk(b"INFO", bytes([0x34, len(order), restart, 0])) + chunk(b"ARPG", b"".join(ARPS))
    out += chunk(b"PLST", bytes(order) + bytes(len(order) % 2))
    out += chunk(b"PATT", b"".join(c for p in patterns for row in p for c in row))
    out += chunk(b"INST", b"".join(INST)) + chunk(b"INAM", bytes(32 * len(INST)))
    return out + chunk(b"WLEN", b"".join(struct.pack(">I", len(w)) for w in waves)) + chunk(b"WAVE", b"".join(waves))

def tune(channels):
    chords = [(0, 1), (8, 0), (3, 1), (10, 1)]  # Am F C G as (root above A, arpeggio kind)
    chords = [(9, 2), (5, 1), (12, 1), (7, 1)]
    melody = [[(0, 45), (6, 48), (12, 52), (20, 50), (26, 48)], [(0, 48), (6, 45), (12, 41), (20, 43), (26, 45)],
              [(0, 52), (6, 55), (12, 52), (20, 50), (26, 48)], [(0, 50), (6, 47), (12, 43), (20, 47), (28, 50)]]
    pats = []
    for part in range(4):
        rows = [[cell() for _ in range(channels)] for _ in range(64)]
        for half in range(2):
            bar = (part * 2 + half) % 4
            root, kind = chords[bar]
            for r in range(32):
                row = rows[half * 32 + r]
                if r % 4 == 0 or r % 8 == 6: row[0] = cell(root + 1 + (12 if r % 8 == 6 else 0), 2)
                if r == 0: row[1] = cell(root + 25, 8 if part % 2 else 1, arp=kind)
                elif r % 8 == 0: row[1] = cell(root + 25, 3, arp=kind)
                if r % 8 == 0: row[2] = cell(25, 4)
                elif r % 8 == 4: row[2] = cell(25, 5)
                elif r % 2 == 0: row[2] = cell(25, 6)
                for at, n in melody[bar]:
                    if r == at and part: row[3] = cell(n - 12, 7 if part == 1 else 1) if at != 20 else cell(n - 12, 0, 3, 24)
                    if channels == 8 and r == at + 3 and part: row[6] = cell(n - 12, 7 if part == 1 else 1, 0x0c, 20)
                if channels == 8 and r % 16 == 0: row[4 + r // 16] = cell(root + (13 if r else 20), 8)
        rows[0][0] = rows[0][0][:2] + bytes([rows[0][0][2] & 0xc0 | 0x0f, 5])
        pats.append(rows)
    return module(channels, pats, [0, 1, 2, 3, 2, 3], 1)

def torture(seed, channels=4, waves=WAVES):
    r = random.Random(seed)
    fx = [0, 0, 0, 1, 2, 3, 4, 5, 6, 9, 0x0a, 0x0c, 0x0e, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x19, 0x1a, 0x1b, 0x1c, 0x1d, 0x1e]
    extra = [0x10, 0x20, 0x40, 0x90, 0xa0, 0xb0, 0xc0, 0xd0, 0xe0]
    def one():
        f, a = r.choice(fx), r.randrange(256)
        if f == 0x0e: a = r.choice(extra) | r.randrange(1, 5)
        if f == 0x09: a = r.randrange(6)
        if f == 0x11: a = r.choice([0, 1, 0x10, 0x11])
        if f in (0x0c, 0x14, 0x1b, 0x1d): a = r.randrange(65)
        if f == 0x1e: a = r.choice([0, 0, 1])
        if f in (1, 2, 3): a = r.randrange(24)
        return cell(r.choice([0, 0, r.randrange(8, 56)]), r.choice([0, 0, r.randrange(1, 10)]), f, a, r.choice([0, 0, r.randrange(6)]))
    pats = [[[one() for _ in range(channels)] for _ in range(64)] for _ in range(4)]
    pats[1][40][0] = cell(fx=0x0d, arg=0x12)
    pats[2][10][1] = cell(fx=0x0f, arg=150)
    pats[2][30][2] = cell(fx=0x0f, arg=4)
    pats[3][5][3] = cell(fx=0x0e, arg=0x50)
    pats[3][9][3] = cell(fx=0x0e, arg=0x62)
    return module(channels, pats, [0, 1, 2, 3], waves=waves)

def switching(channels):
    """Switches the Amiga's filter on and off."""
    rows = [[cell() for _ in range(channels)] for _ in range(64)]
    rows[0][0] = cell(24, 1)
    for r, a in ((4, 1), (8, 0), (12, 1), (20, 0), (28, 1)): rows[r][1] = cell(fx=0x0e, arg=a)
    return module(channels, [rows], [0])

def jumps():
    """Jumps back into itself instead of coming to its end."""
    pats = [[[cell(24 + p if r % 8 == 0 else 0, 1) if c == 0 else cell() for c in range(4)] for r in range(64)] for p in range(3)]
    pats[2][63][1] = cell(fx=0x0b, arg=1)
    return module(4, pats, [0, 1, 2, 0])

if __name__ == "__main__":
    out = sys.argv[1]
    for name, data in [("demo4.aon", tune(4)), ("demo8.aon", tune(8))] + [(f"torture{s}.aon", torture(s)) for s in (1, 2, 3)] + [("torture8.aon", torture(4, 8)), ("filter4.aon", switching(4)), ("filter8.aon", switching(8)), ("jumps.aon", jumps()), ("odd.aon", torture(5, waves=[WAVES[0] + b"\x40"] + WAVES[1:]))]:
        open(f"{out}/{name}", "wb").write(data)
        print(name, len(data))
