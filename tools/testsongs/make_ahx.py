"""Writes our own AHX modules: a short tune, and a random torture test.

usage: make_ahx.py FOLDER
demo.ahx is music, with all four waveforms, the filter and the moving pulse width. torture1 has every command in the
tracks and in the instruments' own lists, with numbers from anywhere. jumps and waves have what is rare.
"""
import os, random, struct, sys

NAMES = ["C-", "C#", "D-", "D#", "E-", "F-", "F#", "G-", "G#", "A-", "A#", "B-"]
TRIANGLE, SAW, SQUARE, NOISE = 1, 2, 3, 4
def pitch(name): return 1 + NAMES.index(name[:2]) + 12 * (int(name[2]) - 1)

def step(note=0, instrument=0, command=0, value=0):
    return bytes([note << 2 | instrument >> 4, (instrument & 15) << 4 | command, value])

def entry(wave=0, note=0, fixed=False, first=(0, 0), second=(0, 0)):
    """One line of an instrument's list: a waveform, a note above the played one or a fixed one, and two commands."""
    return bytes([second[0] << 5 | first[0] << 2 | wave >> 1, (wave & 1) << 7 | fixed << 6 | note, first[1], second[1]])

def instrument(entries, volume=64, wavelength=3, attack=(1, 64), decay=(1, 64), sustain=1, release=(1, 0), square=(32, 63, 1), filter=(1, 31, 0), vibrato=(0, 0, 0), speed=1, cut=0):
    """Times are in ticks, 50 a second. `cut` is how many ticks before the next note it is let go."""
    low, high, quick = filter
    b = bytearray(22)
    b[0], b[1] = volume, (quick & 31) << 3 | wavelength
    b[2:9] = attack[0], attack[1], decay[0], decay[1], sustain, release[0], release[1]
    b[12], b[19] = low | (quick & 32) << 2, high | (quick & 64) << 1 & 0x80
    b[13], b[14], b[15] = vibrato[0], cut << 4 | vibrato[1], vibrato[2]
    b[16], b[17], b[18] = square
    b[20], b[21] = speed, len(entries)
    return bytes(b) + b"".join(entries)

def module(name, positions, tracks, instruments, restart=0, speed=0, revision=1, subsongs=()):
    """Positions are four pairs of a track and how far it is moved up. The first track is always empty."""
    rows = len(tracks[0])
    body = b"".join(struct.pack(">H", s) for s in subsongs)
    body += b"".join(bytes([track, up & 255]) for p in positions for track, up in p)
    body += b"".join(b"".join(t) for t in tracks) + b"".join(i for _, i in instruments)
    head = b"THX" + bytes([revision]) + struct.pack(">HHH", 14 + len(body), 0x8000 | speed << 13 | len(positions), restart)
    return head + bytes([rows, len(tracks), len(instruments), len(subsongs)]) + body + b"".join(s.encode() + b"\0" for s in [name, *(n for n, _ in instruments)])

def demo():
    instruments = [
        ("bass", instrument([entry(SAW, 1), entry()], attack=(1, 64), decay=(12, 40), sustain=8, release=(6, 0), filter=(8, 40, 3), wavelength=5, speed=4)),
        ("chords", instrument([entry(SQUARE, 1), entry(0, 4), entry(0, 8), entry(0, 0, first=(5, 1))], volume=30, attack=(2, 64), decay=(30, 30), sustain=30, release=(20, 0), square=(24, 58, 2), wavelength=4, speed=1)),
        ("minor", instrument([entry(SQUARE, 1), entry(0, 5 - 1), entry(0, 8), entry(0, 0, first=(5, 1))], volume=30, attack=(2, 64), decay=(30, 30), sustain=30, release=(20, 0), square=(24, 58, 2), wavelength=4, speed=1)),
        ("lead", instrument([entry(SQUARE, 13), entry(SAW, 1)], volume=44, attack=(1, 64), decay=(20, 36), sustain=60, release=(20, 0), square=(20, 50, 3), vibrato=(12, 3, 24), wavelength=4, speed=3)),
        ("kick", instrument([entry(NOISE, 37, True), entry(TRIANGLE, 25, True, first=(2, 40)), entry()], attack=(1, 64), decay=(8, 0), sustain=1, speed=1)),
        ("snare", instrument([entry(TRIANGLE, 30, True), entry(NOISE, 44, True), entry(NOISE, 48, True)], volume=54, attack=(1, 64), decay=(9, 0), sustain=1, speed=1)),
        ("hat", instrument([entry(NOISE, 58, True)], volume=26, attack=(1, 64), decay=(3, 0), sustain=1, speed=1)),
        ("bell", instrument([entry(TRIANGLE, 25), entry(TRIANGLE, 13)], volume=40, attack=(1, 64), decay=(40, 0), sustain=1, wavelength=3, speed=2)),
    ]
    of = {name: k + 1 for k, (name, _) in enumerate(instruments)}
    roots = [("A-", "minor"), ("F-", "chords"), ("C-", "chords"), ("G-", "chords")]
    def track(at):
        t = [step()] * 64
        for row, s in at.items(): t[row] = s
        return t
    bass, chords, drums, lead, echo = {}, {}, {}, {}, {}
    for bar, (root, kind) in enumerate(roots):
        for k, up in ((0, 1), (3, 1), (6, 2), (8, 1), (11, 1), (14, 2)): bass[bar * 16 + k] = step(pitch(f"{root}{up}"), of["bass"])
        chords[bar * 16] = step(pitch(root + "2"), of[kind]); chords[bar * 16 + 14] = step(0, 0, 0xa, 4)
        for k in range(0, 16, 2): drums[bar * 16 + k] = step(pitch("C-3"), of[{0: "kick", 4: "snare", 6: "kick" if bar % 2 else "hat"}.get(k % 8, "hat")])
    for row, note in {0: "E-3", 6: "D-3", 8: "C-3", 12: "D-3", 16: "C-3", 22: "A-2", 24: "C-3", 32: "G-3", 38: "E-3", 40: "G-3", 48: "D-3", 54: "B-2", 56: "D-3"}.items():
        lead[row] = step(pitch(note), of["lead"], *((3, 40) if row in (6, 38) else (0, 0)))
        echo[row + 3] = step(pitch(note) + 12, of["bell"], 0xc, 24)
    bass[0] = step(pitch("A-1"), of["bass"], 0xf, 5)
    tracks = [track(t) for t in (bass, chords, drums, lead, echo)]
    order = [(1, 2, 0, 5), (1, 2, 3, 5), (1, 2, 3, 4), (1, 2, 3, 4)]
    return module("Four chords, AHX", [[(t, 0) for t in p] for p in order], tracks, instruments, restart=1)

def torture(seed):
    """Notes stay within the ones there are. Outside them AHX takes its own program for pitches, and each version is another."""
    r = random.Random(seed)
    def anything():
        command = r.choice([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0xa, 0xc, 0xc, 0xe, 0xe, 0xf])
        value = r.randrange(1, 9) if command == 0xf else r.randrange(256)
        # That would be the hundreds of the jump at the end.
        if command == 0: value = r.randrange(16) << 4 | r.randrange(10, 16)
        # A filter for the playlist. Those put in at once are in `waves`, for a sweep that is under way may run off with them.
        if command == 4: value &= 63
        if r.random() < 0.004: command, value = 0xd, r.randrange(0x40)
        note = r.randrange(14, 40) if r.random() < 0.4 else 0
        # An instrument before the first note would have no pitch.
        return step(note, r.randrange(26) if note and r.random() < 0.7 else 0, *((command, value) if r.random() < 0.6 else (0, 0)))
    def line(lines, sweeps):
        # The last command sets the speed and the one before it jumps; not too often, or nothing is heard.
        def command():
            c, value = r.choice([0, 1, 2, 3, 4, 6, 7, 0, 1, 2, 3, 4, 5]), r.choice([1, 2, r.randrange(256)])
            # Filters go from 1 to 63. Outside them AHX reads what lies beside its waves.
            if c == 0: value = 0 if sweeps else r.randrange(1, 64)
            # Past the last line it would read on in the next instrument.
            return c, r.randrange(1, lines + 1) if c == 5 else value
        fixed = r.random() < 0.3
        return entry(r.randrange(5), r.choice([0, r.randrange(1, 61 if fixed else 14)]), fixed, command(), command())
    def sound():
        b = lambda top: r.randrange(1, top)
        lines, sweeps = r.randrange(12), r.random() < 0.5
        return instrument([line(lines, sweeps) for _ in range(lines)], r.randrange(65), r.randrange(6), (b(20), r.randrange(65)), (b(40), r.randrange(65)), b(60), (b(40), r.randrange(65)),
            (r.randrange(256), r.randrange(256), b(8)), (b(64), b(64), r.randrange(128)) if sweeps else (1, 63, r.randrange(128)), (r.randrange(30), r.randrange(8), r.randrange(64)), b(6), r.randrange(4))
    # A note first, for sliding from none at all takes its pitch from the program too.
    tracks = [[step(r.randrange(14, 40), r.randrange(1, 25))] + [anything() for _ in range(47)] for _ in range(14)]
    tracks[-1][40] = step(0, 0, 0xb, 2)
    # Not track 0: a voice with that undoes jumps by what happens to lie 64 kB further on in the memory.
    positions = [[(r.randrange(1, 14), r.randrange(-6, 7)) for _ in range(4)] for _ in range(12)]
    positions[-1][0] = (14, 0)
    return module(f"Torture {seed}", positions, tracks, [(f"i{k}", sound()) for k in range(24)], restart=2, speed=seed % 4, subsongs=(3, 7))

def jumps():
    """Past position 99, and into the middle of a track."""
    tracks = [[step(1 + r, 1) for r in range(8)], [step(13, 1)] + [step()] * 7]
    orders = [{1: (0, 1), 2: (0xb, 0x05)}, {5: (0xd, 0x03)}, {}, {6: (0, 0x31), 7: (0xb, 0x02)}, {0: (0xe, 0xc0), 4: (0xe, 0xc3)}]
    # A cut comes with a note, so that it can be heard.
    tracks += [[step(*((20, 1) if o.get(r, (0,))[0] == 0xe else (0, 0)), *o.get(r, (0, 0))) for r in range(8)] for o in orders]
    # Goes 0, 105, 106 from row 3, 107, 102, and 103 and on to the end.
    which = {0: 3, 105: 4, 107: 6, 103: 7}
    positions = [[(1, k % 40), (2, k // 10), (which.get(k, 5), 0), (5, 0)] for k in range(110)]
    return module("Jumps", positions, tracks, [("i", instrument([entry(SQUARE, 1)], attack=(1, 64), decay=(20, 20), sustain=30, release=(9, 0)))], restart=100)

def waves():
    """Widths and filters where AHX counts with a sign in one place and without in another. No sweep of the filter here."""
    def track(note, instrument, *commands):
        return [step(note, instrument)] + [step(0, 0, *commands[k // 3 - 1]) if k % 3 == 0 and k // 3 <= len(commands) else step() for k in range(1, 32)]
    wide = track(25, 1, *[(9, v) for v in (0x80, 0x20, 0x40, 0x7f, 0x81, 0xc0, 0xff, 0x10)])
    short = track(25, 2, *[(9, v) for v in (0x80, 0x90, 0x9f, 0xa0, 0x20, 0x3f, 0xe0, 0x10)])
    filters = track(30, 3, *[(4, v) for v in (0x45, 0xc0, 0x60, 0x80, 0x7f, 0xff, 0x41, 0x50)])
    kept = [step(25 + k % 5, 4) if k % 8 == 0 else step(0, 0, 4, 9 + k) if k % 8 == 1 else step() for k in range(32)]
    noise = track(37, 5, (4, 0x48), (4, 0x70), (4, 0x5f))
    swept = [step(25, 6 + k // 8 % 2) if k % 8 == 0 else step() for k in range(32)]
    long = dict(attack=(1, 64), decay=(250, 40), sustain=255, release=(1, 0))
    instruments = [
        ("wide", instrument([entry(SQUARE, 1)], wavelength=5, **long)),
        ("short", instrument([entry(SQUARE, 1)], wavelength=1, **long)),
        ("filters", instrument([entry(SAW, 1)], wavelength=4, **long)),
        # The filter comes long after the wave, and nothing else makes the wave new.
        ("kept", instrument([entry(TRIANGLE, 1), entry(), entry(0, 0, first=(0, 50))], wavelength=3, speed=9, **long)),
        ("noise", instrument([entry(NOISE, 1)], **long)),
        ("swept", instrument([entry(SQUARE, 1, first=(3, 0x70), second=(4, 1))], wavelength=5, square=(0x60, 0xa0, 1), **long)),
        ("from outside", instrument([entry(SQUARE, 1, first=(3, 0xf0), second=(4, 0xf))], wavelength=5, square=(0x90, 0x20, 1), **long)),
    ]
    return module("Waves", [[(1, 0), (3, 0), (4, 0), (5, 0)], [(2, 0), (6, 0), (4, 5), (3, 7)]], [[step()] * 32, wide, short, filters, kept, noise, swept], instruments, speed=0)

if __name__ == "__main__":
    folder = sys.argv[1]
    for name, data in {"demo": demo(), "jumps": jumps(), "waves": waves(), **{f"torture{n}": torture(n) for n in (1, 2, 3)}}.items():
        with open(os.path.join(folder, name + ".ahx"), "wb") as f: f.write(data)
