"""Writes our own Scream Tracker 3 modules: two short tunes, and random torture tests.

usage: make_s3m.py FOLDER
demo.s3m is music for the Gravis Ultrasound. fm.s3m is music for the AdLib, with drums on a Sound Blaster Pro.
torture1 has every command, on a Sound Blaster Pro in stereo. torture2 fills all 16 channels of a Gravis that has just
as many voices. torture3 slides like an Amiga, jumps about and has odd samples, with 32 voices. torture4 has nine
channels of random AdLib instruments, and samples in mono.

What st3play makes of the following is a matter of luck, or never comes to an end, so none of our songs has it:
- a loop that is empty once it is cut to the length of its sample, if that is 500 points or less
- a sample with points that has no place in the file; one without points only now and then, for on a Gravis st3play
  reads address 1 if a note ends and an instrument without a note follows
- an order list that is full, or a break into a pattern above 100 at any row but its first
- a channel of type 25, which writes behind the registers, or 47 and more, which are behind the end of all channels
- 0 as the first speed, 255 for the flags, and on a Sound Blaster a first tempo of 32 or less
- slides in half notes (S1x) once a period times the pitch of the sample is less than 8363: that takes a sample below
  8363, a lower fine tuning (S28 to S2F), a note that ended, one above octave 7, or a channel without a sample. One in
  a thousand of the scrambled songs gets there all the same, by an S00, and compare_s3m.py then goes as far as it can
Some of them read behind the end of a pattern: with a break to a row above 63, a pattern that says it is shorter than it
is, or no order at all. The compiled st3play has zeros there, which are empty rows.
"""
import math, os, struct, sys
import make_it as m
from make_it import KICK, SNARE, HAT, PAD, string, noise, saw, square, sine, i8, rnd, cmd

SB, GUS = 1, 0x40  # What a Sound Blaster left in every sample, and something that a Gravis could have.


def sample(name, points, loop=None, c2spd=22050, volume=64, unrolled=0, away=False, looped=True):
    """`away` has no place in the file. Without `looped` the loop is written down, but not switched on."""
    return dict(name=name, kind=1, data=i8(points), loop=loop, c2spd=c2spd, volume=volume, unrolled=unrolled, away=away, looped=looped and loop is not None)


def fm(name, registers, volume=64, c2spd=8400, kind=2):
    """The registers in the order of the file: of the modulator and the carrier in turn. The usual c2spd is for A at 440 Hz."""
    return dict(name=name, kind=kind, registers=bytes(registers).ljust(12, b"\0"), volume=volume, c2spd=c2spd)


def pitch(name): return 254 if name == "off" else m.NAMES[name[:2]] | int(name[2]) << 4


def pack(rows):
    out = b""
    for row in rows + [{}] * (64 - len(rows)):
        for c in sorted(row):
            note, ins, vol, com = row[c]
            what = c | 32 * (note is not None or bool(ins)) | 64 * (vol is not None) | 128 * (com is not None)
            out += bytes([what] + ([255 if note is None else note, ins or 0] if what & 32 else []) + ([vol] if what & 64 else []) + (list(com) if what & 128 else []))
        out += b"\0"
    return struct.pack("<H", len(out) + 2) + out


def module(name, instruments, patterns, order, channels, card=GUS, flags=0, cwtv=0x1320, ffi=2, speed=6, tempo=125, whole=64, master=0x30, stereo=True, voices=16, pans=None, far=False, lost=None, short=0):
    """`channels` has the type of each: 0 to 7 is left on a Gravis and right on a Sound Blaster, 8 to 15 the other way, 16 to 24 is AdLib.
    A None in `pans` is a place that is not switched on. `far` puts all samples behind the first million bytes, the header of
    instrument `lost` is said to lie behind the end of the file, and patterns say they are `short` of so many bytes."""
    order = bytes(order) + b"\xff"
    order += b"\xff" * (len(order) % 2)
    head = name.encode().ljust(28, b"\0") + struct.pack("<BBHHHHHHH4sBBBBBB10x", 26, 16, 0, len(order), len(instruments), len(patterns), flags, cwtv, ffi, b"SCRM", whole, speed, tempo, master | 128 * stereo, voices, 252 if pans else 0)
    head += bytes(channels).ljust(32, b"\xff") + order
    # As Scream Tracker does it: instruments of 80 bytes, patterns, samples.
    first = (len(head) + 2 * (len(instruments) + len(patterns)) + 32 * bool(pans) + 15) // 16
    at, blocks = first * 16 + 80 * len(instruments), b""
    def add(b):
        nonlocal blocks
        blocks += bytes(-len(blocks) % 16)
        blocks += b
        return (at + len(blocks) - len(b)) // 16
    packed = [add(struct.pack("<H", len(b) - short) + b[2:]) if (b := p and pack(p)) else 0 for p in patterns]
    if far: blocks += bytes(1 << 20)
    smp = [add(i["data"] if ffi == 1 else bytes(v ^ 128 for v in i["data"])) if i["kind"] == 1 and not i["away"] else 0 for i in instruments]
    heads = b""
    for k, i in enumerate(instruments):
        heads += bytes([i["kind"]]) + b"SOUND.SMP".ljust(12, b"\0")
        if i["kind"] == 1:
            heads += struct.pack("<BHIIIBBBBI4xHHI", smp[k] >> 16, smp[k] & 65535, len(i["data"]), *(i["loop"] or (0, 0)), i["volume"], 0, 0, i["looped"], i["c2spd"], card and card * (k + 1 if card != SB else 1), i["unrolled"], 0)
        else:
            heads += bytes(3) + i["registers"] + struct.pack("<BBHI12x", i["volume"], 0, 0, i["c2spd"])
        heads += i["name"].encode().ljust(28, b"\0") + (b"SCRS" if i["kind"] == 1 else b"SCRI")
    places = [0xffff if k == lost else first + 5 * k for k in range(len(instruments))]
    head += struct.pack(f"<{len(places) + len(packed)}H", *places, *packed)
    if pans: head += bytes(5 if p is None else 32 + p for p in pans).ljust(32, b"\0")
    return head.ljust(first * 16, b"\0") + heads + blocks


# ---- music
C4 = 261.63
def hard(points, by):
    """Louder without going higher."""
    return [math.tanh(by * v) for v in points]


def wave(points, partials): return [sum(v * sine(n * k / points) for n, v in enumerate(partials, 1)) for k in range(points)]


def put(rows, r, c, note=None, ins=None, vol=None, com=None):
    """Adds to what is there. What is behind the end is left out."""
    if r < len(rows):
        old = rows[r].get(c, (None,) * 4)
        new = (pitch(note) if isinstance(note, str) else note, ins, None if vol is None else round(vol), cmd(com) if com else None)
        rows[r][c] = tuple(b if a is None else a for a, b in zip(new, old))


def tune(rows, c, ins, text, vol, at=0, sway=None, late=3, fade=None, tail=0, soft=1.0):
    """Notes with their lengths in rows. `~` glides there from the note before, `=` is a rest. `sway` comes `late`, `fade` in the `tail` rows of a note."""
    for word in text.split():
        name, n = word.split("*")
        n = int(n)
        if name == "=":
            put(rows, at, c, "off")
        elif name[0] == "~":
            put(rows, at, c, name[1:], None, None, "G08")
            for k in range(1, min(n, 3)): put(rows, at + k, c, com="G00")
        else:
            put(rows, at, c, name, ins, vol * (soft if at % 4 else 1))
        for k in range(late, n - tail):
            if sway: put(rows, at + k, c, com=sway)
        for k in range(max(1, n - tail), n):
            if fade: put(rows, at + k, c, com=fade)
        at += n


def beat(rows, c, ins, bars, loud, note="C-4", at=0):
    """One letter to a row: X loud, x less so, o hardly."""
    for r, v in enumerate(bars.replace(" ", ""), at):
        if v != ".": put(rows, r, c, note, ins, loud * {"X": 1, "x": 0.72, "o": 0.42}[v])


def demo():
    ins = [
        sample("kick", KICK[:2700], volume=60), sample("snare", hard(SNARE[:3400], 2.4)), sample("hat", hard(HAT[:1000], 1.6)),
        # Two turns of the string go round at the end, and slides of the volume let it die away.
        sample("pluck", [v * 0.95 for v in string[:2999]], loop=(2800, 2999), c2spd=round(C4 * 99.5)),
        sample("pad", PAD, loop=(1680, 2520), c2spd=round(C4 * 84)),
        sample("bass", wave(128, [0.5, 0.36, 0.24, 0.17, 0.12, 0.09, 0.06, 0.04]), loop=(0, 128), c2spd=round(C4 * 128)),
        sample("reed", wave(32, [0.42, 0.2, 0.3, 0.12, 0.2, 0.07, 0.12, 0.04, 0.06]), loop=(0, 32), c2spd=round(C4 * 32)),
        sample("made for wavelodia", []),
    ]
    kick, snare, hat, pluck, pad, bass, reed = range(1, 8)
    # The pad, what the string picks, and the bass: its note, the one it goes up to, and the way to the next chord.
    calm = [("C-4 E-4 G-4", "A-3 E-4 B-4 C-5", "A-1 E-2 G-1"), ("C-4 E-4 G-4", "F-3 C-4 G-4 A-4", "F-1 C-2 G-1"), ("B-3 E-4 G-4", "G-3 D-4 E-4 B-4", "C-2 G-2 D-2"), ("B-3 D-4 G#4", "E-3 B-3 G#4 D-5", "E-1 B-1 G#1")]
    open_ = [("A-3 C-4 F-4", "D-4 A-4 C-5 E-5", "D-2 A-2 E-2"), ("A-3 B-3 F-4", "G-3 F-4 A-4 B-4", "G-1 D-2 B-1"), ("G-3 B-3 E-4", "C-4 G-4 B-4 D-5", "C-2 G-2 D-2"), ("G#3 B-3 D-4", "E-3 B-3 F-4 G#4", "E-1 B-1 G#1")]
    home = calm[:2] + [("A-3 D-4 F-4", "D-4 A-4 C-5 E-5", "D-2 A-1 B-1"), ("C-4 E-4 G-4", "A-3 E-4 B-4 C-5", "A-1 E-2 A-1")]
    first = "A-4*3 C-5*3 E-5*6 D-5*2 C-5*2 | E-5*3 C-5*3 A-4*10 | G-4*3 B-4*3 D-5*6 C-5*2 B-4*2 | B-4*4 G#4*4 B-4*4 ~D-5*4"
    lifted = "F-5*3 E-5*3 D-5*6 A-4*4 | E-5*3 D-5*3 B-4*6 G-4*4 | E-5*3 D-5*3 C-5*2 ~G-5*8 | F-5*4 E-5*4 D-5*4 B-4*4"
    under = "D-5*3 C-5*3 A-4*6 F-4*4 | B-4*3 A-4*3 G-4*6 D-4*4 | C-5*3 B-4*3 G-4*2 ~E-5*8 | D-5*4 B-4*4 G#4*4 ~E-4*4"
    last = "A-4*3 C-5*3 E-5*6 D-5*2 C-5*2 | G-5*3 E-5*3 C-5*8 A-4*2 | F-5*3 E-5*3 D-5*4 C-5*2 B-4*4 | ~A-4*16"
    order = [0, 2, 1, 3, 2, 1, 3, 2]

    def pattern(chords, melody=None, drums=0, low=True, ends=False, below=None):
        rows = [{} for _ in range(64)]
        for b, (soft, picked, deep) in enumerate(chords):
            at, still = 16 * b, ends and b == 3
            for c, t in enumerate(soft.split(), 1):
                # Swells in two rows, and gives way a little before the next.
                put(rows, at, c, t, pad, 10, "D10")
                put(rows, at + 1, c, com="D10")
                for k in range(8, 16) if still else (14, 15): put(rows, at + k, c, com="D01")
            tones = picked.split()
            for k in range(4) if still else range(8):
                r, loud = at + 2 * k * (1 + still), (60, 42, 52, 42)[k % 4]
                put(rows, r, 4, tones[k] if still else tones[order[k]], pluck, loud, "D02")
                put(rows, r + 3, 5, tones[k] if still else tones[order[k]], pluck, loud * 0.42, "D01")
            if low:
                root, up, on = deep.split()
                tune(rows, 0, bass, f"{root}*16" if still else f"{root}*6 {root}*4 {up}*4 {on}*2", 42, at, fade="D01", tail=9 if still else 2, soft=0.88)
        if melody:
            text = melody.replace("|", "")
            tune(rows, 6, reed, text, 36, sway="U47", fade="D02", tail=1, soft=0.9)
            tune(rows, 7, reed, text, 12, at=3, sway="U47")
        if below: tune(rows, 11, reed, below.replace("|", ""), 21, sway="U47", fade="D02", tail=1)
        if drums == 1:
            beat(rows, 8, kick, "X.........x..... X.........x..... X.........x..... X.........x.x...", 62)
            beat(rows, 10, hat, "..x...x...x...x. ..x...x...x...xo ..x...x...x...x. ..x...x...x.o.xo", 60)
        if drums == 2:
            beat(rows, 8, kick, "X.....x...X..... X.....x...X..... X.....x...X..... X.....x...X..x..", 63)
            beat(rows, 9, snare, "....X.......X... ....X.......X..o ....X.......X... ....X.......X.xx", 63)
            beat(rows, 10, hat, "x.Xox.Xox.Xox.Xo x.Xox.Xox.Xox.Xo x.Xox.Xox.Xox.Xo x.Xox.Xox.Xox...", 60)
            put(rows, 62, 10, "C-4", hat, 34, "Q93")
        return rows

    p = [pattern(calm, low=False), pattern(calm, drums=1), pattern(calm, first, 1), pattern(open_, lifted, 2), pattern(home[:2] + calm[2:], first, 2), pattern(home, last, 2, ends=True), pattern(open_, lifted, 2, below=under)]
    # At the very end only the strings and the pad are left.
    for r in range(49, 64):
        for c in (8, 9, 10): p[5][r].pop(c, None)
    return module("Lanterns on the water", ins, p, [0, 1, 2, 3, 4, 6, 5], range(12), tempo=116, pans=[7, 3, 8, 12, 4, 11, 8, 5, 7, 8, 10, 10])


def fm_():
    kick, snare, hat, bass, piano, bell, strings, lead, tine = range(1, 10)
    ins = [
        sample("kick", KICK[:2700]), sample("snare", SNARE[:2800]), sample("hat", HAT[:1000]),
        #             multiple    level       attack+decay  sustain+release  wave  feedback
        fm("bass",    [0x21, 0x21, 0x13, 0x00, 0xf4, 0xf3, 0x57, 0x37, 0, 0, 0x0c]),
        fm("piano",   [0x01, 0x01, 0x1b, 0x00, 0xf3, 0xf2, 0xf4, 0xf5, 0, 0, 0x04]),
        fm("bell",    [0x07, 0x02, 0x1a, 0x00, 0xf3, 0xf3, 0xf3, 0xf3, 0, 0, 0x00]),
        fm("strings", [0x61, 0x61, 0x1b, 0x00, 0x62, 0x52, 0x14, 0x15, 0, 0, 0x0a]),
        fm("lead",    [0x22, 0x21, 0x1d, 0x00, 0xa3, 0x92, 0x26, 0x17, 0, 0, 0x06]),
        fm("tine",    [0x0e, 0x01, 0x26, 0x00, 0xf6, 0xf3, 0xf6, 0xf5, 0, 0, 0x00]),
    ]
    # The piano, two strings, what the bell says, and the bass: its note, the one it goes up to, and the way on.
    a = [("B-3 D-4 F#4", "A-4 D-5", "D-5 F#5 A-5", "G-1 D-2 G#1"), ("C#4 E-4 G-4", "A-4 C#5", "C#5 E-5 G-5", "A-1 E-2 G-1"), ("A-3 C#4 E-4", "G#4 C#5", "C#5 E-5 G#5", "F#1 C#2 A#1"), ("A-3 D-4 F#4", "A-4 D-5", "D-5 F#5 A-5", "B-1 F#2 A-1")]
    # Under the melody, which stays on the A here: a G# would rub against it.
    sung = a[:2] + [("A-3 C#4 E-4", "A-4 C#5", "C#5 E-5 C#6", "F#1 C#2 A#1")] + a[3:]
    b = [("G-3 B-3 F#4", "B-4 D-5", "B-4 D-5 F#5", "E-1 B-1 G-1"), ("G-3 C#4 F#4", "A-4 C#5", "C#5 F#5 A-5", "A-1 E-2 C#2"), ("F#3 C#4 E-4", "F#4 C#5", "D-5 E-5 A-5", "D-2 A-2 C#2"), ("A-3 D#4 F#4", "A-4 D#5", "D#5 F#5 A-5", "B-1 F#2 A-1")]
    end = a[:2] + [("F#3 C#4 E-4", "A-4 C#5", "F#5 A-5 C#6", "D-2 A-2 D-2")] * 2
    first = "F#5*3 E-5*3 D-5*6 B-4*4 | C#5*3 D-5*3 ~E-5*6 C#5*4 | A-4*3 C#5*3 E-5*4 ~A-5*6 | F#5*6 E-5*2 D-5*8"
    lifted = "G-5*3 F#5*3 E-5*6 B-4*4 | F#5*3 E-5*3 C#5*6 A-4*4 | E-5*3 F#5*3 ~A-5*10 | C-6*4 B-5*4 A-5*4 F#5*4"
    under = "E-5*3 D-5*3 B-4*6 G-4*4 | C#5*3 B-4*3 A-4*6 E-4*4 | C#5*3 D-5*3 ~F#5*10 | A-5*4 F#5*4 D#5*4 B-4*4"
    last = "F#5*3 E-5*3 D-5*6 B-4*4 | C#5*3 E-5*3 ~A-5*6 G-5*4 | F#5*16 | ~E-5*8 =*8"

    def pattern(chords, melody=None, drums=0, bells=False, low=True, ends=False, below=None):
        rows = [{} for _ in range(64)]
        for n, (keys, high, rung, deep) in enumerate(chords):
            at, still = 16 * n, ends and n == 3
            for c, t in enumerate(keys.split()):
                for r, long, v in [(0, 14, 58)] if still or not low else [(0, 5, 59), (6, 3, 51), (10, 5, 56)]:
                    # The top note has the sound of the hammer in it.
                    put(rows, at + r, c, t, tine if c == 2 else piano, v)
                    if not still: put(rows, at + r + long, c, "off")
            if not (still and n == 3):
                for c, t in enumerate(high.split(), 3):
                    put(rows, at, c, t, strings, 55 if melody else 57)
                    if ends and n == 2: put(rows, at + 28, c, "off")
                    elif not ends or n < 2: put(rows, at + 15, c, "off")
            if low:
                root, up, on = deep.split()
                if still: put(rows, at, 5, root, bass, 60)
                else: tune(rows, 5, bass, f"{root}*3 {root}*2 =*1 {up}*3 =*1 {root}*3 =*1 {on}*2", 63, at, soft=0.95)
            if bells:
                one, two, three = rung.split()
                for r, t, v in [(2, one, 54), (5, two, 56), (8, three, 58), (14, two, 52)] if not still else [(0, one, 56), (3, two, 54), (6, three, 52)]:
                    put(rows, at + r, 6, t, bell, v)
                    put(rows, at + r + 3, 7, t, bell, v - 13)
        if melody: tune(rows, 8, lead, melody.replace("|", ""), 60, sway="U66", late=3, soft=0.96)
        if below: tune(rows, 6, lead, below.replace("|", ""), 53, sway="U66", late=3, soft=0.96)
        if drums == 1:
            beat(rows, 9, kick, "X.........X..... X.........X..... X.........X..... X.........X..x..", 50)
            # From one ear to the other.
            beat(rows, 11, hat, "x...x...x...x... x...x...x...x... x...x...x...x... x...x...x...x...", 54)
            beat(rows, 14, hat, "..x...x...x...x. ..x...x...x...xo ..x...x...x...x. ..x...x...x...xo", 54)
        if drums == 2:
            beat(rows, 9, kick, "X..x......X..... X..x......X..... X..x......X..... X..x......X..x..", 51)
            beat(rows, 10, snare, "....X.......X... ....X.......X..o ....X.......X... ....X..o....X.xx", 56)
            beat(rows, 11, hat, "x.X.x.X.x.X.x.X. x.X.x.X.x.X.x.X. x.X.x.X.x.X.x.X. x.X.x.X.x.X.x.X.", 54)
            beat(rows, 14, hat, ".o.x.o.x.o.x.o.x .o.x.o.x.o.x.o.x .o.x.o.x.o.x.o.x .o.x.o.x.o.x.o.x", 44)
        if ends:
            for r in range(33, 64):
                for c in (9, 10, 11, 14): rows[r].pop(c, None)
        return rows

    p = [pattern(a, bells=True, low=False), pattern(a, drums=1, bells=True), pattern(sung, first, 2), pattern(b, lifted, 2), pattern(sung, first, 2, True), pattern(end, last, 2, True, ends=True), pattern(b, lifted, 2, below=under)]
    # Before 3.03 a slide to a note still worked on the AdLib. Kick and snare are in the middle, for they are on both sides.
    for q in p:
        for r in q:
            for c in (9, 10):
                if c in r: r[c + 3] = r[c]
    return module("Neon after rain", ins, p, [0, 1, 2, 3, 4, 6, 5], [16, 17, 18, 19, 20, 21, 22, 23, 24, 0, 1, 2, 8, 9, 10], SB, cwtv=0x1301, tempo=108, master=0x30)


# ---- torture
def sounds():
    cycle = round(C4 * 64)
    return [
        sample("kick", KICK), sample("snare", SNARE, volume=52), sample("hat", HAT, volume=34), sample("pluck", [v * 0.95 for v in string], c2spd=26032, volume=50),
        sample("pad", PAD, loop=(1680, 2520), volume=40), sample("saw", [saw(k / 64) * 0.9 for k in range(64)], loop=(0, 64), c2spd=cycle, volume=36),
        sample("square", [square(k / 64) * 0.7 for k in range(64)], loop=(0, 64), c2spd=cycle, volume=30), sample("goes on behind its loop", PAD, loop=(0, 840), volume=55),
    ]


def odd(card=GUS, away=False):
    n = noise
    return [
        sample("nothing", [], volume=200), sample("nothing at all", [], away=card == SB or away), sample("one point", [0.5]), sample("tiny", [0.9, -0.9], loop=(0, 2)), sample("a loop of one", [0.3, 0.8, -0.4], loop=(1, 2)),
        sample("three", n[:40], loop=(10, 13), c2spd=8363), sample("backwards", n[:900], loop=(300, 20)), sample("no loop", n[:900], loop=(200, 200)), sample("cut", PAD, loop=(1680, 9000)),
        sample("499", n[:499], loop=(3, 499)), sample("500", n[:700], loop=(490, 500)), sample("501", n[:700], loop=(0, 501)), sample("fast", n[:900], loop=(3, 7), c2spd=400000),
        sample("slow", n[:300], loop=(0, 300), c2spd=60), sample("no pitch", n[:300], c2spd=0), sample("loud", n[:300], volume=90), sample("unrolled", string[:3000], loop=(1000, 2000), unrolled=2000),
        sample("was unrolled", string[:3000], unrolled=1500), sample("not switched on", string[:3000], loop=(1000, 2000), looped=False), sample("loop behind, off", n[:900], loop=(2000, 3000), looped=False),
        sample("loop behind", n[:900], loop=(1200, 1300)), sample("low", PAD, loop=(1680, 2520), c2spd=2900),
    ]


# More than can be played, a loop that goes further than a signed number, and one that is cut.
LONG = [dict(name="long"), dict(name="long loop", loop=(500, 41000)), dict(name="loop cut", loop=(30000, 66000)), dict(name="loop behind all", loop=(65000, 66000))]


def random_fm(n):
    out = []
    for k in range(n):
        r = [rnd.randrange(256) for _ in range(12)]
        r[3] = rnd.randrange(24) | rnd.choice([0, 0, 64, 128, 192])  # So that it can be heard.
        r[4], r[5] = (rnd.choice([15, 15, 12, 8, 5]) << 4 | rnd.randrange(16) for _ in range(2))
        # Loud and even, both of its waves to be heard: a few of them are more than the chip can give.
        if k == 0: r = [0x21, 0x21, 0, 0, 0xf0, 0xf0, 0, 0, rnd.randrange(4), 0, 1]
        out.append(fm(f"random {k}", r, rnd.choice([64, 63, 40]), rnd.choice([8363, 8363, 8400, 22050, 4000, 500, 60000, 70000])))
    return out


L = {c: ord(c) - 64 for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ"}
STILL = [L[c] for c in "ADDEEFFGGHHIIJKKLLMNOOPQQRRTUUVWXYZSSSSSS"] + [0, 27, 60, 255]
MOVING = STILL + [L[c] for c in "BCCSSSS"]


def value(c, moving, orders, half):
    any_ = rnd.choice([0, rnd.randint(0, 255), rnd.randint(0, 15), rnd.randint(0, 15) << 4, rnd.randint(1, 15) << 4 | 15, 240 + rnd.randint(0, 15)])
    if c == L["A"]: return rnd.choice([0, 1, 2, 3, 4, 6, 9, 14])
    if c == L["B"]: return rnd.choice([rnd.randrange(orders), rnd.randrange(orders), rnd.randrange(orders), 255, 200])
    if c == L["C"]: return rnd.choice([0, 0, rnd.randint(0, 5) << 4 | rnd.randint(0, 9), rnd.randint(0, 5) << 4 | rnd.randint(0, 9), 0x63 if rnd.random() < 0.9 else rnd.randint(0x64, 0x69), rnd.randint(0, 15) << 4 | rnd.randint(10, 15), 0xa0])
    if c == L["T"]: return rnd.choice([0, 1, 31, 32, 33, 47, 50, 80, 125, 200, 255])
    if c == L["V"]: return rnd.choice([rnd.randint(20, 64), rnd.randint(20, 64), 64, 65, 200, 3])
    if c == L["S"]:
        kind = rnd.choice([0, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 13, 13, 15] + [1, 1] * half + [11, 11, 14, 14] * moving)
        # S00 does the last one again, whatever it was.
        if not half and rnd.random() < 0.05: return 0
        return max(int(half), kind << 4 | rnd.randint(0, 7 if kind == 2 and half else 3 if kind in (11, 14) else 15))
    return any_


def scribble(instruments, channels, moving=False, orders=1, notes=(1, 7), chance=0.35, half=False, there=None, on=False):
    """`on` is little but notes that never end, and all begin anew every 16 rows. `half` lets notes slide in half notes: then nothing may be there that such a slide never comes out of. `there` are the instruments a channel is given on the first row."""
    out = []
    for r in range(64):
        row = {}
        for c in range(channels):
            if on and r % 16 == 8:
                row[c] = (254, None, None, None)
                continue
            if there and (r == 0 or on and r % 16 == 10):
                row[c] = (rnd.randint(2, 5) << 4 | rnd.randrange(12), there(c), None, None)
                continue
            if rnd.random() > chance: continue
            note = ins = vol = com = None
            if rnd.random() < 0.6:
                note = rnd.randint(*notes) << 4 | rnd.randrange(12)
                if rnd.random() < 0.12: note = rnd.choice([255] if half or on else [254, 254, 254, 255, 0x4d, 0x9f])
                if rnd.random() < 0.85: ins = rnd.randint(1, instruments)
            elif rnd.random() < 0.2: ins = rnd.randint(1, instruments) if half else rnd.choice([rnd.randint(1, instruments), 98, 99, 100, 101, 200])
            if rnd.random() < 0.4: vol = rnd.choice([rnd.randint(0, 64), rnd.randint(0, 64), 255, 100])
            if rnd.random() < (0.1 if on else 0.6): k = rnd.choice(MOVING if moving else STILL); com = (k, value(k, moving, orders, half))
            row[c] = (note, ins, vol, com)
        out.append(row)
    return out


def moves(rows, channels, out):
    """Loops, rows that last longer, and a way out. Too many of these at random, and a song never leaves its first pattern."""
    c, d = rnd.sample(range(channels), 2)
    at = rnd.randint(2, 12)
    # The second loop begins behind the first, for that is where the end of a loop sets the mark. SE counts within one as well.
    for r, com in [(at, "SB0"), (at + 4, "SE2"), (at + 7, "SB3"), (at + 11, "SB2"), (at + 20, "SE3"), (rnd.randint(48, 60), out)]: put(rows, r, c, com=com)
    # Both on one row: the first of the channels counts.
    put(rows, at + 20, d, com="SE1")
    # Within the way of the second, and all loops count with one counter. Two that end on the same row would go round for good.
    if rnd.random() < 0.5: put(rows, at + 9, d, com="SB1")
    return rows


def corners(rows, c, find):
    """What chance alone does not find: slides at the lowest pitch there is, and slides in half notes that end in a number too big to be divided."""
    slow, fast, low = find("slow"), find("fast"), find("low")
    r = rnd.randrange(40)
    def row(note=None, ins=None, com=None):
        nonlocal r
        rows[r][c] = (note and pitch(note), ins, None, com and cmd(com))
        r += 1
    if slow:
        for com in (None, "EE7", "EF7", "E20", "EE1"): row(None if com else "C-3", None if com else slow, com)
    if fast:
        for com in ("FEF", "FFF"): row("B-7", fast, com)
    if slow and fast:
        for a in (("C-3", slow, "S11"), (None, fast, None), ("C-5", None, "G20"), (None, None, "S10")): row(*a)
    if low:
        for a in (("C-7", low, "S11"), ("off", None, None), (None, None, "GFF"), (None, None, "S10")): row(*a)


def torture1():
    s = sounds()
    p = [moves(scribble(len(s), 16, chance=0.3, half=True, there=lambda c: c % 8 + 1), 16, out) for out in ("C17", "C00", "B05", "C40")]
    return module("Torture 1", s, p, [0, 1, 254, 2, 3, 1, 3], range(16), SB, flags=1, cwtv=0x1303)
def torture2():
    s = sounds()
    return module("Torture 2", s, [scribble(len(s), 16, chance=0.65) for _ in range(3)], [0, 1, 2], range(16), flags=8, speed=3, master=0x20, pans=[(k * 5) % 16 for k in range(16)])
def torture3():
    s = odd() + sounds()[3:]
    p = [moves(scribble(len(s), 12, notes=(0, 9)), 12, out) for out in ("C08", "B04", "BFF", "C1B")]
    return module("Torture 3", s, p + [None], [2, 0, 1, 254, 4, 3, 1], range(2, 14), flags=16 + 64, speed=5, voices=32)
def torture4():
    s = sounds()[:4] + random_fm(16)
    # An AdLib instrument for each of its channels, and a sample for the others.
    return module("Torture 4", s, [scribble(20, 14, chance=0.3) for _ in range(4)], [0, 1, 2, 3], [*range(16, 25), 0, 9, 3, 11, 5], SB, cwtv=0x1301, stereo=False, ffi=1)


def scramble(seed):
    rnd.seed(seed)
    r = rnd
    some = lambda p: r.random() < p
    half, moving, card = some(0.2), some(0.6), r.choice([SB, SB, GUS, GUS, 0])
    kinds = r.choice(["pcm", "pcm", "both", "both", "fm", "full"])
    s = sounds()
    if not half:
        if some(0.5): s += odd(card, some(0.2))
        if some(0.15): s.append(sample(**r.choice(LONG), points=noise * 17, c2spd=44100))
        if some(0.3): s.append(fm("a drum", [r.randrange(256) for _ in range(12)], kind=3))
        r.shuffle(s)
    # Every voice of the Gravis goes on for good, and there is a fight for them.
    if kinds == "full": card, s = r.choice([SB, GUS, GUS, GUS]), [i for i in s if i["kind"] == 1 and i["loop"] and i["loop"][1] - i["loop"][0] >= 64 and i["looped"]]
    # Without two samples there is no telling what the card was, and st3play takes it for a Gravis.
    if kinds == "fm" and some(0.5): s = s[:r.randint(0, 1)]
    if kinds in ("both", "fm"):
        s = s[:r.randint(min(2, len(s)), len(s))] + [dict(i, c2spd=max(8363, i["c2spd"] % 65536)) if half else i for i in random_fm(12)]
    chips, samples = [k for k, i in enumerate(s, 1) if i["kind"] == 2], [k for k, i in enumerate(s, 1) if i["kind"] == 1]
    # In any order, some of them silent, and now and then two on the same. From 26 on they only have effects.
    channels = {"fm": list(range(16, 25)), "both": list(range(25))}.get(kinds, list(range(16)))
    if some(0.5): r.shuffle(channels)
    channels = channels[:16 if kinds == "full" else r.choice([3, 8, 16, 25])]
    if not half and some(0.3): channels += [128 + 5, 255, channels[0], r.randint(26, 46)]
    there = lambda c: r.choice((chips if 16 <= channels[c] < 128 else samples) or chips or samples)
    if kinds == "fm" and some(0.4): there = lambda c: chips[0]
    order = [0, 1, 254, 2, 3, 1] + [90] * some(0.2)
    # A pattern that nobody has is empty, as long as nothing breaks into it. Without any order there is only the first pattern.
    if not moving and some(0.2): order.insert(r.randint(0, 6), r.randint(101, 253))
    if some(0.05): order = r.choice([[254], [254, 254, 254], [255, 1, 2], [255]])
    chance, notes = r.choice([0.1, 0.35, 0.8] if kinds != "full" else [0.2, 0.2, 0.9]), r.choice([(1, 7), (3, 5)] + [(0, 9)] * (not half))
    p = [scribble(len(s), len(channels), moving, len(order), notes, chance, half, there if half or kinds == "full" or some(0.7) else None, kinds == "full") for _ in range(4)]
    find = lambda name: next((k for k, i in enumerate(s, 1) if i["name"] == name), None)
    heard = [c for c, k in enumerate(channels) if k < 16 and channels.count(k) == 1]
    if heard and not half and not moving and kinds != "full":
        for q in p: corners(q, r.choice(heard), find)
    if some(0.2): p[2] = None
    if half and moving: p = [q or [{}] for q in p]
    cwtv = r.choice([0x1300, 0x1301, 0x1303, 0x1310, 0x1320] if card == SB else [0x1300, 0x1301, 0x1303, 0x1310, 0x1310, 0x1320, 0x1320, 0x1320, 0x3216, 0x5130, 0x5131])
    # The first version of the format had eight steps of loudness.
    ffi = r.choice([1, 2, 2])
    old = ffi == 1 and some(0.7)
    master = r.randrange(8) if old else r.choice([0x30, 0x30, 0x20, 0x7f, 5, 2, 18, 0])
    b = module("many", s, p, order, channels, card, r.choice([0, 1]) | r.choice([0, 8]) | r.choice([0, 0, 16]) | r.choice([0, 64]), cwtv, ffi, r.choice([1, 2, 3, 6, 9, 255] if kinds != "full" else [1, 1, 2]),
        r.choice([40, 80, 125, 220, 0] + [10] * (card == GUS)), r.choice([64, 64, 40, 255, 90]), master, not old and some(0.7),
        16 if kinds == "full" else r.choice([16, 24, 32, 32, 0, 20]), [r.choice([None, r.randrange(16)]) for _ in range(32)] if some(0.5) else None, some(0.03), r.randrange(len(s)) if some(0.05) else None, r.choice([0, 0, 0, 0, 0, 0, 0, 0, 0, 2]))
    # The file has been cut off, somewhere in its last sample. A loop that is behind the end needs more than 500 points.
    tail = len(s[-1]["data"]) if s[-1]["kind"] == 1 and not s[-1]["away"] else 0
    return b[:-r.randint(1, tail - 501)] if tail > 600 and some(0.3) else b


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    os.makedirs(sys.argv[1], exist_ok=True)
    for name, song in {"demo": demo, "fm": fm_, "torture1": torture1, "torture2": torture2, "torture3": torture3, "torture4": torture4}.items():
        b = song()
        open(os.path.join(sys.argv[1], name + ".s3m"), "wb").write(b)
        print(name, len(b))
