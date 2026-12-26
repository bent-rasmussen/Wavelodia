"""Writes our own MusicLine modules: a short tune and random torture tests.

usage: make_ml.py FOLDER
"""
import math, os, random, struct, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from make_aon import cyc, hat, kick, pluck, saw, sine, snare, tri

def pad(b): return b + bytes(len(b) % 2)
# Waveforms are 256 bytes; the player makes the octaves itself.
WAVES = {
    "saw": cyc(256, lambda t: 0.95 * saw(t)),
    "square": cyc(256, lambda t: 0.9 if t < 0.5 else -0.9),
    "sine": cyc(256, sine),
    "triangle": cyc(256, tri),
    "organ": cyc(256, lambda t: 0.5 * sine(t) + 0.3 * sine(2 * t) + 0.2 * sine(4 * t)),
    "formant": cyc(256, lambda t: math.exp(-5 * t) * sine(7 * t)),
}
NAMES = list(WAVES)
SAMPLES = [WAVES[n] for n in NAMES] + [pad(s) for s in (kick, snare, hat, pluck)]
KICK, SNARE, HAT, PLUCK = 7, 8, 9, 10

def chunk(name, data, size=None): return name + struct.pack(">I", len(data) if size is None else size) + data

def smpl(n, data, loop=(0, 0), tune=(0, 0)):
    head = (b"s%d" % n).ljust(32, b"\0") + bytes([0, 5 if len(data) == 256 else 0])
    words = len(data) // 2
    head += struct.pack(">IHIHhh", 0x1000, words, 0x1000 + loop[0] * 2, 128 if len(data) == 256 else loop[1], *tune)
    # The size leaves out the first six bytes.
    return chunk(b"SMPL", struct.pack(">IBB", len(data), 0, 0) + head + data, 50 + len(data))

E1 = dict(envelope=1, vibrato=2, tremolo=4, arp=8, loop=16, loop_stop=32, looped=128)
E2 = dict(transform=1, phase=2, mix=4, resonance=8, filter=16)

def inst(sample, kind=0, volume=64, words=None, loop=(0, 0), tune=(0, 0), transposes=1, slide=0, e1=(), e2=(), env=None, vib=None, trem=None,
         arp=(0, 6, 0), f1=0, waves=(), transform=(0,) * 6, phase=(0,) * 6, phase_kind=0, f2=0, mix_wave=0, mix=(0,) * 6, res=(0,) * 6,
         boost=0, amp=0, filt=(0,) * 6, sharp=0, window=(0,) * 8):
    words = len(SAMPLES[sample - 1]) // 2 if words is None else words
    if kind: words, loop = 128, (0, 128)
    b = (b"i%d" % sample).ljust(32, b"\0") + bytes([sample, kind]) + struct.pack(">IHIHhh", 0, words, 0, loop[1], *tune)
    b += struct.pack(">HHHHHBB", 0, words, loop[0], loop[1], volume, transposes, slide)
    b += bytes([sum(E1[e] for e in e1), sum(E2[e] for e in e2)]) + struct.pack(">12H", *(env or (0,) * 12))
    for s in (vib, trem): b += struct.pack(">BBHHHHH", *(s or (1, 0, 0, 0, 0, 0, 0)))
    b += struct.pack(">HBB", *arp) + bytes([f1]) + bytes(waves) + bytes(5 - len(waves))
    b += struct.pack(">6H", *transform) + struct.pack(">6HH", *phase, phase_kind) + bytes([f2, mix_wave])
    b += struct.pack(">6H", *mix) + struct.pack(">6H", *res) + bytes([boost, amp]) + struct.pack(">6HBB", *filt, 0, sharp)
    b += struct.pack(">8H", *window)
    assert len(b) == 206, len(b)
    return chunk(b"INST", b)

def envelope(a, d, s, r, top=64, mid=48, low=30):
    speed = lambda frm, to, n: ((to - frm) * 256 // max(n, 1)) & 0xffff
    return (a, d, s, r, speed(0, top, a), speed(top, mid, d), speed(mid, low, s), speed(low, 0, r), top, mid, low, 0)

def row(note=0, instrument=0, *fx):
    flags, out = 0, b""
    if note or instrument: flags, out = 1, bytes([note, instrument])
    for i, (c, a) in enumerate(fx):
        if c: flags |= 2 << i; out += bytes([c, a])
    return bytes([flags]) + out

def part(n, rows):
    b = struct.pack(">H", n) + b"".join(rows) + b"\xff"
    return chunk(b"PART", pad(b))

def arp(n, steps):
    return chunk(b"ARPG", struct.pack(">H", n) + b"".join(struct.pack(">bBBBBB", *s) for s in steps))

def step(p, transpose=0): return p >> 2 & 0xc0 | (p & 255) << 8 | transpose + 16
def jump(to, times=0): return to << 8 | 0x80 | 0x20 | times
END = 0x60

def tune_chunk(tracks, tempo=125, speed=6, groove=0, eight=False):
    b = b"wavelodia demo" + bytes(18) + struct.pack(">HBBHBB", tempo, speed, groove, 64, int(eight), len(tracks))
    data = [struct.pack(f">{len(t)}H", *t) for t in tracks]
    return chunk(b"TUNE", b + b"".join(struct.pack(">I", len(d)) for d in data) + b"".join(data))

def module(tunes, parts, arps, insts, samples=None):
    out = b"MLEDMODL" + chunk(b"VERS", b"\0\1\0\0") + b"".join(tunes + parts + arps + insts)
    out += b"".join(samples or [smpl(i + 1, s, (1984, 32) if i + 1 == PLUCK else (0, 0)) for i, s in enumerate(SAMPLES)])
    return out + chunk(b"INFO", b"wavelodia demo\0Claude\0\0\0\0\0\0\0\0\0")

INSTS = [
    # 1 bass: saw through a closing resonant filter
    inst(1, 4, 60, e1=["envelope", "looped"], e2=["filter"], filt=(40, 40, 380, 24, 1, 0), sharp=1, env=envelope(1, 6, 60, 10)),
    # 2 lead: saw against itself, like a slowly swept pulse, with vibrato
    inst(1, 4, 50, e1=["envelope", "vibrato", "looped"], e2=["mix"], mix=(40, 40, 470, 3, 0, 0), vib=(1, 0, 22, 14, 64, 12, 0x0500), env=envelope(2, 12, 90, 20)),
    # 3 pad: morphs from triangle over organ to saw
    inst(4, 4, 40, e1=["envelope", "looped"], e2=["transform", "filter"], waves=(5, 1), transform=(0, 0, 1024, 7, 0, 0), filt=(60, 60, 200, 2, 0, 0), env=envelope(16, 20, 200, 30)),
    # 4 formant: the phase effect squeezes a sine
    inst(3, 5, 44, e1=["envelope", "looped"], e2=["phase"], phase=(512, 120, 512, 9, 0, 0), f1=32, env=envelope(1, 14, 60, 12)),
    # 5 to 8 recordings
    inst(KICK, volume=64), inst(SNARE, volume=52), inst(HAT, volume=36),
    inst(PLUCK, volume=50, loop=(1984, 32), e1=["looped"]),
    # 9 arpeggio on a resonant square
    inst(2, 3, 40, e1=["arp", "envelope", "looped"], e2=["resonance"], res=(300, 120, 420, 5, 0, 0), amp=200, boost=2, arp=(1, 1, 0), env=envelope(1, 10, 40, 10)),
]
ARPS = [arp(1, [(-61, 0, 0, 0, 0, 0), (-57, 0, 0, 0, 0, 0), (-54, 0, 0, 0, 0, 0), (-49, 0, 0, 0, 0, 0), (62, 0, 0, 0, 0, 0)]),
        arp(2, [(-61, 0, 0, 0, 0, 0), (-58, 0, 0, 0, 0, 0), (-54, 0, 0, 0, 0, 0), (-49, 0, 0, 0, 0, 0), (62, 0, 0, 0, 0, 0)])]

def tune(channels):
    roots, minor = [21, 17, 24, 19], [1, 0, 0, 0]
    melody = [[(0, 45), (6, 48), (12, 52), (20, 50), (26, 48)], [(0, 48), (6, 45), (12, 41), (20, 43), (26, 45)],
              [(0, 52), (6, 55), (12, 52), (20, 50), (26, 48)], [(0, 50), (6, 47), (12, 43), (20, 47), (28, 50)]]
    bass, chords, drums, lead, echo, pads = ([[row()] * 64 for _ in range(2)] for _ in range(6))
    pads = [[row()] * 64 for _ in range(4)]
    for half in range(4):
        p, at = divmod(half * 32, 64)
        root = roots[half] + 1
        for r in range(32):
            if r % 4 == 0 or r % 8 == 6: bass[p][at + r] = row(root - 12 + (12 if r % 8 == 6 else 0), 1)
            if r % 8 == 0: chords[p][at + r] = row(root + 12, 9, (0x44, 2 - minor[half] if False else (2 if minor[half] else 1)))
            if r % 8 == 0: drums[p][at + r] = row(25, 5)
            elif r % 8 == 4: drums[p][at + r] = row(25, 6)
            elif r % 2 == 0: drums[p][at + r] = row(25, 7)
            for k, (when, n) in enumerate(melody[half]):
                if r == when: lead[p][at + r] = row(n + 1, 2) if when != 20 else row(n + 1, 0, (3, 12))
                if r == when + 3: echo[p][at + r] = row(n + 1, 8 if half % 2 else 4, (0x10, 20))
            if r == 0:
                pads[0][at + 0 if p == 0 else at] = pads[0][at]
        third = 3 if minor[half] else 4
        for v, k in enumerate((0, third, 7)): pads[v][half * 16 % 64] = pads[v][half * 16 % 64]
        for v, k in enumerate((0, third, 7)):
            if p == 0: pads[v][at] = row(root + 12 + k, 3)
            else: pads[v][at] = pads[v][at] if pads[v][at] != row() else row(root + 12 + k, 3)
    end = [row(61)]
    parts = []
    def add(rows): parts.append(part(len(parts) + 1, rows + end)); return len(parts)
    b, c, d, l, e = ([add(x[0]), add(x[1])] for x in (bass, chords, drums, lead, echo))
    # The pads need both halves, with their own chords.
    chord = [[(roots[h] + 1 + 12 + k) for k in (0, 3 if minor[h] else 4, 7)] for h in range(4)]
    pd = [[add([row(chord[h][v], 3) if r == 0 else row() for h in (q * 2, q * 2 + 1) for r in range(32)]) for q in range(2)] for v in range(3)]
    def track(pair, first=True): return [step(pair[0]) if first else step(1023), step(pair[1]) if first else step(1023)] + [step(pair[0]), step(pair[1])] * 2 + [jump(2)]
    silent = [step(add([row()] * 64)) for _ in range(1)][0]
    tracks = [track(b), track(c), track(d), [silent, silent] + track(l)[2:]]
    if channels == 8:
        tracks += [[silent, silent] + track(e)[2:]] + [track(pd[v]) for v in range(3)]
    return module([tune_chunk(tracks, eight=channels == 8)], parts, ARPS, INSTS)

def torture(seed, channels=4, only=None):
    r = random.Random(seed)
    sweep = lambda hi: (r.randrange(hi), r.randrange(hi), r.randrange(hi), r.randrange(1, 40), r.choice([0, 0, 1, 2, 5]), r.choice([0, 0, 9]))
    def synth():
        e2 = [e for e in E2 if r.random() < 0.45] if only is None else [only]
        env = envelope(r.randrange(1, 9), r.randrange(1, 20), r.randrange(1, 40), r.randrange(1, 30), 64, r.randrange(20, 64), r.randrange(10, 50))
        swing = lambda: (r.randrange(2), r.randrange(4), r.randrange(1, 60), r.randrange(20), r.randrange(200), r.randrange(20), r.randrange(0x900))
        return inst(r.randrange(1, 7), r.randrange(1, 6), r.randrange(30, 65), e1=[e for e in ("envelope", "vibrato", "tremolo", "arp") if r.random() < 0.4] + ["looped"] * (channels == 8 and r.random() < 0.8), e2=e2,
                    env=env, vib=swing(), trem=swing(), arp=(r.randrange(1, 4), r.randrange(1, 6), r.randrange(5)), transposes=r.randrange(2),
                    f1=r.randrange(256), waves=[r.randrange(1, 7) for _ in range(5)], transform=sweep(2560), phase=sweep(512), phase_kind=r.randrange(4),
                    f2=r.randrange(64), mix_wave=r.randrange(7), mix=sweep(510), res=sweep(510), boost=r.choice([0, 0, r.randrange(8)]), amp=r.randrange(256),
                    filt=sweep(510), sharp=r.randrange(2), slide=r.choice([0, 0, 0, 9]))
    insts = [synth() for _ in range(9)] + INSTS[4:8]
    insts.append(inst(PLUCK, volume=60, e1=["loop"] + ["loop_stop"] * (seed > 9), window=(0, 0, 1600, 32, 8, 0, 0, 0)))
    insts.append(inst(SNARE, volume=60, e1=["loop", "looped"], f2=r.choice([0, 64, 128, 192]), window=(100, 50, 900, 200, 30, 2, 5, 3)))
    plain = [(c, 48) for c in (1, 2, 3)] + [(5, 9), (6, 9), (7, 60), (8, 9), (9, 9), (0x0a, 4), (0x0b, 256), (0x10, 65), (0x11, 40), (0x12, 40), (0x13, 65),
            (0x14, 40), (0x15, 30), (0x16, 30), (0x17, 60), (0x18, 9), (0x19, 9), (0x1a, 4), (0x20, 65), (0x21, 30), (0x22, 30), (0x23, 65), (0x24, 30), (0x25, 20), (0x26, 9),
            (0x31, 20), (0x33, 65), (0x34, 30), (0x35, 20), (0x40, 9), (0x41, 9), (0x44, 4), (0x45, 4), (0x46, 2), (0x48, 12), (0x49, 1), (0x4a, 11), (0x4b, 1), (4, 1),
            (0xe1, 20), (0xe2, 20), (0xe3, 30), (0xe4, 16), (0xe5, 16), (0xe6, 40), (0xe7, 40), (0xe8, 256), (0xe9, 3), (0xea, 256), (0xeb, 3)]
    def one():
        fx = [(c, r.randrange(hi)) for c, hi in (r.choice(plain) for _ in range(r.choice([0, 0, 1, 1, 2, 5])))]
        return row(r.choice([0, 0, r.randrange(8, 56)]), r.choice([0, 0, r.randrange(1, len(insts) + 1)]), *fx)
    parts = [part(n, [one() for _ in range(40)] + [row(61)]) for n in range(1, channels + 5)]
    if only is None:
        parts[channels] = part(channels + 1, [one() for _ in range(20)] + [row(0, 0, (0x42, 150)), row(0, 0, (0x42, 4)), row(0, 0, (0x43, 3)), row(0x80 | 9, 2)] + [one() for _ in range(9)] + [row(61)])
    arps = [arp(n, [(r.choice([-61 + r.randrange(-12, 13), -61, 0, r.randrange(10, 50)]), r.choice([0, 0, 0, r.randrange(1, 7)]), r.randrange(7), r.randrange(50), r.choice([0, 0, r.randrange(7)]), r.randrange(50))
                    for _ in range(r.randrange(3, 9))] + [r.choice([(62, r.randrange(3), 0, 0, 0, 0), (61, 0, 0, 0, 0, 0)])]) for n in (1, 2, 3)]
    order = lambda v: [step(v + 1, r.randrange(-7, 8)), step(r.randrange(channels, channels + 4) + 1), 0x100 * 5 | 0xe0 | r.choice([0, 3]), step(v + 1), jump(1, 1), step(r.randrange(channels + 4) + 1, 3), jump(0)]
    return module([tune_chunk([order(v) for v in range(channels)], eight=channels == 8, speed=5, groove=r.choice([0, 7]))], parts, arps, insts)

def switching(channels):
    """Switches the Amiga's filter on and off."""
    rows = [row()] * 64
    rows[0] = row(25, 5)
    for r, a in ((4, 1), (8, 0), (12, 1), (20, 0), (28, 1)): rows[r] = row(0, 0, (0x47, a))
    tracks = [[step(1), jump(0)]] + [[step(2), jump(0)]] * (channels - 1)
    return module([tune_chunk(tracks, eight=channels == 8)], [part(1, rows + [row(61)]), part(2, [row()] * 64 + [row(61)])], ARPS, INSTS)

def mixed():
    """One tune with four voices and one with eight."""
    rows = [row(25 + r % 12, 2) if r % 4 == 0 else row() for r in range(64)]
    tunes = [tune_chunk([[step(1), jump(0)]] * n, eight=n == 8) for n in (4, 8)]
    return module(tunes, [part(1, rows + [row(61)])], ARPS, INSTS)

def modules():
    yield "demo4.ml", tune(4)
    yield "demo8.ml", tune(8)
    for s in (1, 2, 3): yield f"torture{s}.ml", torture(s)
    yield "torture8.ml", torture(4, 8)
    yield "filter4.ml", switching(4)
    yield "filter8.ml", switching(8)
    yield "mixed.ml", mixed()

if __name__ == "__main__":
    out = sys.argv[1]
    for name, data in modules():
        open(f"{out}/{name}", "wb").write(data)
        print(name, len(data))
    if len(sys.argv) > 2:
        # One effect each, for finding out which one is wrong.
        for e in E2: open(f"{out}/only_{e}.ml", "wb").write(torture(7, 4, e))
