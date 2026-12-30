"""Makes the picture on top of README.md, `docs/logo.webp`: the logo with the tagline below it. Needs ImageMagick and numpy.

python tools/logo.py

Each of the three words after "retro music," is drawn as its mode sounds: coarse pixels over a wave in steps for Original, clean
letters over a smooth curve for Clean, and the glow and threads of the logo for Enhanced. From one to the next all changes from the
middle. Each letter goes up in coarse pixels, and the new one gets sharp right behind it. The steps of the wave get finer until they
are a curve, the curve unfolds into threads that cross each other, and the threads go up in pixels until they are steps again. The
wave is the same one all the time, and is where it began when all begins again. The picture is an animated WebP. A
simpler one, `docs/logo.png`, is kept as a backup; `tools/icon.py` and `tools/tagline.py` make that.
"""
import concurrent.futures
import pathlib
import struct
import subprocess

import numpy as np

ROOT = pathlib.Path(__file__).resolve().parent.parent
ART = ROOT / "packaging" / "icon"
FONT, KERN = "C:/Windows/Fonts/bahnschrift.ttf", 0.028
HEAD, WORDS = "retro music,", ["reconstructed", "remade", "reimagined"]
WIDE, LOGO, HIGH = 1280, 640, 728
# The part of the picture that moves: from where to where, in the whole picture.
LEFT, TOP, W, H = 324, 562, 632, 140
# The words and the wave are as long as each other, and shorter than the name above them, which goes from 290 to 990.
FROM, TO, BASE = 340 - LEFT, 940 - LEFT, 614 - TOP
ENDS, MID, SWING = (FROM, TO), 663 - TOP, 15
MIDDLE = (FROM + TO - 1) / 2
CELL = 3
# In the middle the wave goes nearer to the words: how many points higher up it is there, and how much stronger it swings.
LIFT, MORE = 9, 0.35
# From the first height it bends off, so that it never comes to the second, which is a little below the letters.
BENDS, TOP_MOST = 19, 31
PALE, WHITE = np.array([205, 211, 222.0]), np.array([240, 246, 252.0])
# What is shown, for how long, and how many hundredths of a second each picture stands. It begins with the last word, for some show
# only the first picture. All of it lasts a whole number of tenths, for that is how often the steps change.
PLAN = [("rich", 2.7, 9), ("rich to coarse", 1.9, 5), ("coarse", 2.1, 10), ("coarse to clean", 1.8, 5), ("clean", 1.8, 9), ("clean to rich", 1.5, 5)]
# The wave goes so fast that it is where it began when all begins again.
ROUND = 2 * np.pi / sum(p[1] for p in PLAN)
# How the wave gets finer: how wide the steps are, and how far from one height to the next. By turns, as with more samples and more
# bits. After the last one it is a line.
FINER = [(10, 3), (5, 3), (5, 1.5), (2.5, 1.5), (2.5, 0.75)]
# What the wave is made of: how strong each swing is, how long, how many times it goes by before all begins again, and where it begins.
# These were found by trying thousands: with them it is never flat for long, and is never like itself turned round for more than a moment.
SWINGS = [(0.63, 18.9, 5, 3.4), (0.44, 28.1, 4, 5.05), (0.34, 13.9, 6, 4.02), (0.22, 8.2, 8, 0.25)]
# The threads for Enhanced, in bundles: how many, how much later in the swing than the line, how much longer the swings are, how much
# stronger, how much they are twisted, how much smaller for being far away, how much higher up, and how clear.
BUNDLES = [(8, 1.6, 1.12, 1.35, 0.55, 1.0, 1, 0.75), (7, 3.4, 0.8, 1.15, -0.8, 0.84, -4, 0.45)]
X = np.arange(W, dtype=float)


def magick(*a, data=None):
    return subprocess.run(["magick", *map(str, a)], input=data, check=True, stdout=subprocess.PIPE).stdout


def mask(words, x, size):
    raw = magick("-size", f"{W}x{H}", "xc:black", "-font", FONT, "-pointsize", size, "-kerning", size * KERN, "-fill", "white", "-annotate", f"+{x}+{BASE}", words,
                 "-colorspace", "Gray", "-depth", 8, "gray:-")
    return np.frombuffer(raw, np.uint8).reshape(H, W) / 255.0


def ink(m):
    x = np.nonzero(m.max(0) > 0.4)[0]
    return x[0], x[-1] + 1


def ease(t):
    t = np.clip(t, 0, 1)
    return t * t * (3 - 2 * t)


def lerp(a, b, t):
    return a + (b - a) * t


def blur(m, r):
    # Three boxes are as good as a bell.
    for axis in (0, 1):
        for _ in range(3):
            p = np.pad(m, [(r + 1, r) if a == axis else (0, 0) for a in (0, 1)])
            c = np.cumsum(p, axis)
            m = (np.take(c, range(2 * r + 1, c.shape[axis]), axis) - np.take(c, range(0, c.shape[axis] - 2 * r - 1), axis)) / (2 * r + 1)
    return m


def copper(t):
    """The colours that a copper list would have made: from 0 above to 1 below, and with 16 steps of each colour."""
    t = np.clip(np.asarray(t, float), 0, 1)[..., None]
    above = lerp(np.array([40, 90, 200.0]), np.array([170, 235, 255.0]), t / 0.45)
    under = lerp(np.array([255, 205, 90.0]), np.array([215, 60, 60.0]), (t - 0.55) / 0.45)
    return np.round(np.where(t < 0.45, above, np.where(t < 0.55, 255.0, under)) / 17) * 17


def sunset(t):
    """Those of the logo, from 0 at the left to 1 at the right."""
    t = np.clip(np.asarray(t, float), 0, 1)[..., None]
    return np.where(t < 0.5, lerp(np.array([255, 158, 66.0]), np.array([232, 92, 130.0]), t * 2), lerp(np.array([232, 92, 130.0]), np.array([156, 66, 224.0]), t * 2 - 1))


def cells(m, word):
    """The word in pixels: where each of them is."""
    # Each letter by itself is moved a point to the side where that makes its strokes equally thick, and is the same each time.
    places = letters(m)
    assert len(places) == len(word), "two letters touch"
    best = {}
    for letter, (a, b) in zip(word, places):
        good, at = one_letter(np.where((X >= a) & (X < b), m, 0))
        if letter not in best or good > best[letter][0]:
            best[letter] = good, at - [at[:, 0].min(), 0]
    out, x = [], round((places[0][0] + places[0][1] - best[word[0]][1][:, 0].max() - CELL) / 2 / CELL) * CELL
    for letter in word:
        out.append(best[letter][1] + [x, 0])
        # Two pixels between them, and one after an r, which is open to that side.
        x = out[-1][:, 0].max() + CELL * (2 if letter == "r" else 3)
    return np.concatenate(out).astype(int)


def one_letter(m):
    # The lowest pixels stand on the line.
    down = BASE % CELL
    h, w = (H - down) // CELL, W // CELL
    ways = [np.roll(m, by, 1)[down:down + h * CELL, :w * CELL].reshape(h, CELL, w, CELL).mean((1, 3)) for by in (0, 1, -1)]
    good, full = max(((f > 0.45).sum() - 1.5 * np.minimum(f, 1 - f).sum(), i) for i, f in enumerate(ways))
    y, x = np.nonzero(ways[full] > 0.45)
    return good, np.stack([x * CELL, y * CELL + down], 1).astype(float)


def wave(x, t, late=0, longer=1):
    """Runs from left to right, and is made of swings that never fit each other, so that no piece of it comes again. late is how far
    behind it is, as a part of a swing, and longer makes all of the swings longer."""
    a, b = ENDS
    swings = sum(strong * np.sin((x - MIDDLE) / longer / long + MIDDLE / long - turns * ROUND * t + begins + late) for strong, long, turns, begins in SWINGS)
    # It grows and shrinks along the way, and is still at both ends.
    return swings * (0.85 + 0.25 * np.sin(x / 71 - 2 * ROUND * t + 2.97)) * np.cos(np.pi / 2 * np.clip(np.abs(x - MIDDLE) / (b - a) * 2, 0, 1)) ** 0.7 * (1 + MORE * hill(x))


def hill(x):
    """1 in the middle and 0 at both ends."""
    return np.cos(np.pi / 2 * np.clip(np.abs(x - MIDDLE) / (ENDS[1] - ENDS[0]) * 2, 0, 1)) ** 2


def placed(y, x):
    """Where the wave goes when it is lifted in the middle, and kept from the letters. Up is less than 0."""
    up, room = LIFT * hill(x) - y, TOP_MOST - BENDS
    return -np.where(up > BENDS, BENDS + room * np.tanh((up - BENDS) / room), up)


def spreads(u):
    """How far a change has come in each column, when it begins in the middle and goes to both sides."""
    a, b = ENDS
    return np.clip(u * 1.5 - 0.5 * np.abs(X - MIDDLE) / (b - a) * 2, 0, 1)


def letters(m):
    """From where to where each of them goes."""
    seen = np.concatenate([[False], m.max(0) > 0.1, [False]]).astype(int)
    return list(zip(np.nonzero(np.diff(seen) > 0)[0], np.nonzero(np.diff(seen) < 0)[0]))


def coarser(m, a, b, size):
    """A letter in pixels of that size, which stand on the line, and with its middle where it was."""
    n = -(-(b - a) // size)
    x0 = max(0, round((a + b - n * size) / 2))
    n = min(n, (W - x0) // size)
    down = BASE % size
    top = (size - down) % size
    h = -(-(H + top) // size)
    all_ = np.zeros((h * size, n * size))
    from_, to = max(a, x0), min(b, x0 + n * size)
    all_[top:top + H, from_ - x0:to - x0] = m[:, from_ - a:to - a]
    small = np.clip(all_.reshape(h, size, n, size).mean((1, 3)) * 1.5, 0, 1)
    return x0, x0 + n * size, np.repeat(np.repeat(small, size, 0), size, 1)[top:top + H]


class Strip:
    def __init__(self, ground):
        self.ground = ground
        # The longest one tells how big the letters are.
        a, b = ink(mask(f"{HEAD} {WORDS[0]}", FROM, 25))
        self.size = round(25 * (TO - FROM) / (b - a), 2)
        x = FROM - (ink(mask(HEAD, FROM, self.size))[0] - FROM)
        self.head = mask(HEAD, x, self.size)
        gap = ink(self.head)[1] + 4
        self.words, self.aside = [], []
        for w in WORDS:
            m = mask(f"{HEAD} {w}", x, self.size)
            # Every line stands in the middle, so the first words move a little when the last one changes.
            a, b = ink(m)
            self.aside.append(round((FROM + TO - a - b) / 2))
            self.words.append(np.roll(np.where(X[None] >= gap, m, 0), self.aside[-1], 1))
        self.places = [ink(m) for m in self.words]
        pixels = np.zeros((H, W))
        for x, y in cells(self.words[0], WORDS[0]):
            pixels[y:y + CELL, x:x + CELL] = 1
        self.words[0] = pixels
        self.lines = [letters(np.maximum(np.roll(self.head, by, 1), m)) for by, m in zip(self.aside, self.words)]
        rows = np.nonzero(self.words[0].max(1) > 0.4)[0]
        self.tall = rows[0], rows[-1] + 1

    def word_copper(self, y):
        return copper((np.asarray(y, float) - self.tall[0]) / (self.tall[1] - CELL - self.tall[0]))

    def word_sunset(self, x):
        a, b = self.places[2]
        return sunset((np.asarray(x, float) - a) / (b - a))

    def draw_wave(self, rgb, t, fine, threads):
        """fine and threads tell for each column how far the wave has come from steps to a line, and from that to threads, from 0
        to 1. It is the same wave all the time."""
        lines, (a, b), white = np.arange(H, dtype=float)[:, None] - MID, ENDS, np.array([226, 236, 246.0])
        smooth, within = wave(X, t) * SWING, (X >= a) & (X < b)
        # The widest steps change as a whole.
        widest = FINER[0][0]
        stage = np.floor(np.interp(a + np.floor((X - a) / widest) * widest + (widest - 1) / 2, X, fine) * (len(FINER) + 0.999)).astype(int)
        for n, (wide, high) in enumerate(FINER):
            here = within & (stage == n)
            if here.any():
                at = a + np.floor((X - a) / wide) * wide
                middle = at + (wide - 1) / 2
                still = -np.round(LIFT * hill(middle) / high) * high
                y = np.round(placed(wave(middle, np.floor(t * 10 + 0.01) / 10 if n == 0 else t) * SWING, middle) / high) * high - still
                # The wide ones have a little room between them.
                room = np.clip(np.minimum(X - at, at + wide - 1 - X) + (0.3 if n == 0 else 0.5), 0, 1) if wide > 4 else 1
                from_still = lines - still
                on = np.clip(2 - np.abs(from_still - y[None]), 0, 1)
                body = (np.sign(y)[None] * from_still >= 0) & (np.abs(from_still) < np.abs(y)[None])
                left = 1 - n / len(FINER)
                colour = lerp(white, copper((y / SWING + 1) / 2), left)[None]
                rgb += (colour - rgb) * (np.maximum(on * 0.95, body * 0.22 * left) * (room * here)[None])[..., None]

        def line(y, wide, colour, strong):
            y = placed(y, X)
            # As thick where it is steep.
            k = strong * np.exp(-((lines - y[None]) / (wide * np.sqrt(1 + np.gradient(y) ** 2)[None])) ** 2)
            rgb[:] += (colour - rgb) * np.clip(k, 0, 1)[..., None]

        ends = np.clip(np.minimum(X - a, b - 1 - X) / 45, 0, 1) * (stage == len(FINER))
        if ends.max() > 0:
            hue, out = sunset((X - a) / (b - a))[None], ease(threads)
            if out.max() > 0:
                self.field(rgb, t, out, ends, hue, line)
            line(smooth * (1 + 0.4 * out), 6.0, hue, (out * ends * 0.28)[None])
            line(smooth * (1 + 0.4 * out), 1.3 + 0.3 * out, lerp(white, hue * 0.8 + 51, out[None, :, None]), ends[None])

    def field(self, rgb, t, out, ends, hue, line):
        """What is behind the line: bundles of threads, as a string that swings and is seen many times. Each bundle swings in its own
        way, so that it is wide where the others are narrow, and all of them cross. out tells for each column how far they have
        unfolded from the line."""
        a, b = ENDS
        for many, late, longer, strong, twist, near, up, clear in reversed(BUNDLES):
            size = lerp(1, near, out)
            x = MIDDLE + (X - MIDDLE) / size
            there = np.clip(np.minimum(x - a, b - 1 - x) / 45, 0, 1) * (ends > 0) * np.minimum(out * 2, 1)
            for k in np.linspace(-1, 1, many):
                # The outer ones are a little clearer.
                line(lerp(wave(X, t), k * strong * near * wave(x, t, late + twist * k, longer), out) * SWING + up * out, 0.75, hue, (there * clear * (0.7 + 0.3 * abs(k)))[None])

    def break_up(self, rgb, t, gone):
        """From the threads straight back to the steps: they go up in coarser and coarser pixels, until these are as wide as the
        steps, and then only the steps are left. gone tells for each column how far."""
        none, one, (a, b) = np.zeros(W), np.ones(W), ENDS
        threads, steps = rgb.copy(), rgb.copy()
        self.draw_wave(threads, t, one, one)
        self.draw_wave(steps, t, none, none)
        widest = FINER[0][0]
        gone = np.interp(a + np.floor((X - a) / widest) * widest + (widest - 1) / 2, X, gone)
        rgb[:] = threads
        for wide, begins in (2, 0.03), (5, 0.22), (widest, 0.45):
            # They lie where the steps do.
            left, top = a % wide, (MID - 1) % CELL
            w, h = (W - left) // wide, (H - top) // CELL
            place = np.s_[top:top + h * CELL, left:left + w * wide]
            # Thin threads get weak when they are spread over a whole pixel, so they are made stronger.
            small = (threads - self.ground)[place].reshape(h, CELL, w, wide, 3).mean((1, 3)) * 1.5
            coarse = threads.copy()
            coarse[place] = self.ground[place] + np.repeat(np.repeat(small, CELL, 0), wide, 1)
            rgb[:] = np.where((gone > begins)[None, :, None], coarse, rgb)
        rgb += (steps - rgb) * ease((gone - 0.4) / 0.6)[None, :, None]

    def glowing(self, rgb, m):
        hue = self.word_sunset(X)[None]
        rgb += hue * (blur(m, 6) * 0.62)[..., None]
        # Lighter above than below, so that the letters are round.
        light = np.clip(1.22 - (np.arange(H) - self.tall[0]) / (self.tall[1] - self.tall[0]) * 0.42, 0.75, 1.25)[:, None, None]
        rgb += (np.clip(hue * light + 22 * (light - 0.9), 0, 255) - rgb) * m[..., None]

    def write(self, rgb, n, gone):
        """One of the three lines. gone tells for each letter how far it is on its way out, from 0 to 1."""
        m, first = np.zeros((H, W)), ink(self.words[n])[0] - 2
        for (a, b), q in zip(self.lines[n], gone):
            if q < 1:
                whole = np.maximum(np.roll(self.head, self.aside[n], 1), self.words[n])[:, a:b]
                size = CELL * (1 + (q > 0.2) + (q > 0.55)) if q > 0 else 0
                # The word in pixels has the smallest ones already.
                x0, x1, piece = (a, b, whole) if size == 0 or size == CELL and n == 0 else coarser(whole, a, b, size)
                m[:, x0:x1] = np.maximum(m[:, x0:x1], piece * (1 - ease((q - 0.2) / 0.8)))
        head, word = np.where(X[None] < first, m, 0), np.where(X[None] >= first, m, 0)
        rgb += (PALE - rgb) * head[..., None]
        if n == 0:
            rows = (np.arange(H) - BASE % CELL) // CELL * CELL + BASE % CELL
            rgb += (self.word_copper(rows)[:, None] - rgb) * word[..., None]
        elif n == 1:
            rgb += (WHITE - rgb) * word[..., None]
        else:
            self.glowing(rgb, word)

    def picture(self, part, u, t):
        rgb = self.ground.astype(float)
        none, one = np.zeros(W), np.ones(W)
        old, new = {"coarse": (0, 0), "clean": (1, 1), "rich": (2, 2), "coarse to clean": (0, 1), "clean to rich": (1, 2), "rich to coarse": (2, 0)}[part]
        if part == "rich to coarse":
            self.break_up(rgb, t, spreads(u))
        else:
            self.draw_wave(rgb, t, spreads(u) if new == 1 != old else none if old == 0 else one, spreads(u) if new == 2 != old else one if old == 2 else none)
        if old == new:
            self.write(rgb, old, [0] * len(self.lines[old]))
        else:
            # The letters change one by one from the middle, as the wave does, and the new ones come right behind the old.
            a, b = ENDS
            begins = lambda n: [0.56 * abs((x + y - 1) / 2 - MIDDLE) / (b - a) * 2 for x, y in self.lines[n]]
            self.write(rgb, old, [np.clip((u - at) / 0.25, 0, 1) for at in begins(old)])
            self.write(rgb, new, [1 - np.clip((u - at - 0.17) / 0.27, 0, 1) for at in begins(new)])
        return np.clip(np.round(rgb), 0, 255).astype(np.uint8)


def chunks(webp):
    """The parts of a still WebP that belong in a picture of an animated one."""
    at, out = 12, b""
    while at < len(webp):
        long = struct.unpack("<I", webp[at + 4:at + 8])[0]
        part = webp[at:at + 8 + long + long % 2]
        if part[:4] in (b"VP8 ", b"VP8L", b"ALPH"):
            out += part
        at += len(part)
    return out


def still(p, quality, drawn=False):
    """As a photo, or as a drawing, where nothing is lost."""
    h, w, colours = p.shape
    way = ["-define", "webp:lossless=true"] if drawn else ["-quality", quality, "-define", "webp:use-sharp-yuv=true"]
    return chunks(magick("-size", f"{w}x{h}", "-depth", 8, "rgba:-" if colours == 4 else "rgb:-", *way, "-define", "webp:method=6", "webp:-", data=p.tobytes()))


def changed(p, last, ground):
    """What is not as it was, in blocks of 8 points, and the place of it. The rest is left out, so that it takes no room."""
    if last is None:
        return 0, 0, p
    d = (p != last).any(2)
    h, w = -(-H // 8), -(-W // 8)
    blocks = np.pad(d, ((0, h * 8 - H), (0, w * 8 - W))).reshape(h, 8, w, 8).any((1, 3))
    if not blocks.any():
        blocks[0, 0] = True
    ys, xs = np.nonzero(blocks.any(1))[0], np.nonzero(blocks.any(0))[0]
    # Blocks of 16 are what the format works with, so it begins at one of them.
    y0, y1, x0, x1 = ys[0] * 8, min(ys[-1] * 8 + 8, H), xs[0] * 8, min(xs[-1] * 8 + 8, W)
    seen = np.repeat(np.repeat(blocks, 8, 0), 8, 1)[:H, :W]
    out = np.dstack([np.where(seen[..., None], p, ground), seen * np.uint8(255)]).astype(np.uint8)
    return x0, y0, out[y0:y1, x0:x1]


def webp(first, pictures, kinds, times, ground, quality):
    three = lambda n: struct.pack("<I", int(n))[:3]
    part = lambda name, data: name + struct.pack("<I", len(data)) + data + bytes(len(data) % 2)
    jobs = [(-LEFT, -TOP, first, 88, False)]
    for before, kind, last, p in zip(kinds, kinds[1:], pictures, pictures[1:]):
        # When a word has come, the whole strip is sent anew, or a faint shadow of the one before it would stay.
        anew = kind != before and " to " not in kind
        jobs.append((*changed(p, None if anew else last, ground), 92 if anew else quality, kind == "coarse"))
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        packed = list(pool.map(lambda j: still(*j[2:]), jobs))
    out = part(b"VP8X", bytes([18, 0, 0, 0]) + three(WIDE - 1) + three(HIGH - 1)) + part(b"ANIM", bytes(4) + struct.pack("<H", 0))
    for (x, y, p, *_), data, t in zip(jobs, packed, times):
        out += part(b"ANMF", three((LEFT + x) // 2) + three((TOP + y) // 2) + three(p.shape[1] - 1) + three(p.shape[0] - 1) + three(round(t * 10)) + bytes(1) + data)
    return b"RIFF" + struct.pack("<I", len(out) + 4) + b"WEBP" + out


def still_logo():
    """The mark, and below it the name, which is as wide as the wave. All is counted from the middle."""
    # The dust around the name is from cutting the picture out.
    logo = magick("-size", f"{WIDE}x{LOGO}", "radial-gradient:#1e2838-#0f151f", "-gravity", "north",
                  "(", ART / "mark.png", "-crop", "1024x600+0+216", "+repage", "-resize", "760x", ")", "-geometry", "+0+24", "-compose", "Over", "-composite",
                  "(", ART / "logo.png", "-crop", "720x84+51+530", "+repage", "-channel", "A", "-level", "45%,100%", "+channel", "-resize", "737x", ")", "-geometry", "+0+462", "-composite",
                  "-strip", "-depth", 8, "PNG24:-")
    # The ground goes on as it is in the lowest lines, but softened, or each point of them would become a stripe.
    raw = magick("-", "-alpha", "off", "(", "+clone", "-crop", f"{WIDE}x8+0+{LOGO - 8}", "+repage", "-scale", f"{WIDE}x1!", "-virtual-pixel", "Edge", "-blur", "0x24",
                 "-scale", f"{WIDE}x{HIGH - LOGO}!", ")", "-append", "-depth", 8, "rgb:-", data=logo)
    return np.frombuffer(raw, np.uint8).reshape(HIGH, WIDE, 3)


def moments():
    out, t = [], 0
    for part, seconds, each in PLAN:
        n = round(seconds * 100 / each)
        for i in range(n):
            out.append((part, (i + 0.5) / n, t / 100, each))
            t += each
    return out


def main():
    first = still_logo().copy()
    place = np.s_[TOP:TOP + H, LEFT:LEFT + W]
    strip, all_ = Strip(first[place].copy()), moments()
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        pictures = list(pool.map(lambda m: strip.picture(*m[:3]), all_))
    first[place] = pictures[0]
    (ROOT / "docs" / "logo.webp").write_bytes(webp(first, pictures, [m[0] for m in all_], [m[3] for m in all_], strip.ground, 62))


if __name__ == "__main__":
    main()
