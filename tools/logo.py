"""Makes the picture on top of README.md, `docs/logo.webp`: the logo with the tagline below it. Needs ImageMagick and numpy.

python tools/logo.py

"retro music," stands still, and each of the three words is drawn as its mode sounds: coarse pixels over a wave in steps for
Original, clean letters over a smooth curve for Clean, and the glow and threads of the logo for Enhanced. The picture is an
animated WebP. A simpler one, `docs/logo.png`, is kept as a backup; `tools/icon.py` and `tools/tagline.py` make that.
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
LEFT, TOP, W, H = 324, 562, 632, 132
# The words and the wave are as long as each other, and shorter than the name above them, which goes from 290 to 990.
FROM, TO, BASE = 340 - LEFT, 940 - LEFT, 614 - TOP
ENDS, MID, SWING = (FROM, TO), 663 - TOP, 15
CELL = 3
PALE, WHITE = np.array([205, 211, 222.0]), np.array([240, 246, 252.0])
# What is shown, for how long, and how many hundredths of a second each picture stands.
PLAN = [("coarse", 2.1, 12.5), ("coarse to clean", 1.5, 6), ("clean", 1.8, 9), ("clean to rich", 1.5, 6), ("rich", 2.7, 9), ("rich to coarse", 1.56, 6)]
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


def shifted(m, by):
    """Every column moved down by so many lines, also by parts of one."""
    y = np.arange(H)[:, None] - by[None, :]
    i = np.floor(y).astype(int)
    f, c = y - i, np.arange(W)[None, :]
    at = lambda k: np.where((k >= 0) & (k < H), m[np.clip(k, 0, H - 1), c], 0)
    return at(i) * (1 - f) + at(i + 1) * f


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


def cells(m, word, even):
    """The word in pixels: where each of them is. even is for a word that stays like this, and not only comes past."""
    # Each letter by itself is moved a point to the side where that makes its strokes equally thick, and is the same each time.
    seen = np.concatenate([[False], m.max(0) > 0.1, [False]]).astype(int)
    places = list(zip(np.nonzero(np.diff(seen) > 0)[0], np.nonzero(np.diff(seen) < 0)[0]))
    assert len(places) == len(word), "two letters touch"
    best = {}
    for letter, (a, b) in zip(word, places):
        good, at = one_letter(np.where((X >= a) & (X < b), m, 0))
        if letter not in best or good > best[letter][0]:
            best[letter] = good, at - [at[:, 0].min(), 0]
    out = []
    for letter, (a, b) in zip(word, places):
        at = best[letter][1]
        # The middle of it stays where it was, as near as the pixels allow.
        x = round((a + b - at[:, 0].max() - CELL) / 2 / CELL) * CELL
        if even and out:
            x = out[-1][:, 0].max() + CELL * (2 if before == "r" else 3)
        out.append(at + [x, 0])
        before = letter
    out = np.concatenate(out)
    return out[np.lexsort((out[:, 1], out[:, 0]))]


def one_letter(m):
    # The lowest pixels stand on the line.
    down = BASE % CELL
    h, w = (H - down) // CELL, W // CELL
    ways = [np.roll(m, by, 1)[down:down + h * CELL, :w * CELL].reshape(h, CELL, w, CELL).mean((1, 3)) for by in (0, 1, -1)]
    good, full = max(((f > 0.45).sum() - 1.5 * np.minimum(f, 1 - f).sum(), i) for i, f in enumerate(ways))
    y, x = np.nonzero(ways[full] > 0.45)
    return good, np.stack([x * CELL, y * CELL + down], 1).astype(float)


def meet(a, b):
    """Which of these goes where: from left to right in both, and some split or join where there are more of the others."""
    n = max(len(a), len(b))
    return a[np.arange(n) * len(a) // n], b[np.arange(n) * len(b) // n]


def wave(x, t):
    a, b = ENDS
    return (np.sin(x / 21 - 2.6 * t) * 0.72 + np.sin(x / 9.3 - 3.9 * t + 1) * 0.28) * np.sin(np.pi * np.clip((x - a) / (b - a), 0, 1)) ** 0.7


class Strip:
    def __init__(self, ground):
        self.ground = ground
        # The longest one tells how big the letters are.
        a, b = ink(mask(f"{HEAD} {WORDS[0]}", FROM, 25))
        self.size = round(25 * (TO - FROM) / (b - a), 2)
        x = FROM - (ink(mask(HEAD, FROM, self.size))[0] - FROM)
        self.head = mask(HEAD, x, self.size)
        whole = [mask(f"{HEAD} {w}", x, self.size) for w in WORDS]
        gap = ink(self.head)[1] + 4
        self.words = [np.where(X[None] >= gap, m, 0) for m in whole]
        self.start, self.end = ink(self.words[0])[0], [ink(m)[1] for m in self.words]
        self.cells = [cells(m, w, w == WORDS[0]) for m, w in zip(self.words, WORDS)]
        rows = np.nonzero(self.words[0].max(1) > 0.4)[0]
        self.tall = rows[0], rows[-1] + 1

    def word_copper(self, y):
        return copper((np.asarray(y, float) - self.tall[0]) / (self.tall[1] - CELL - self.tall[0]))

    def word_sunset(self, x):
        return sunset((np.asarray(x, float) - self.start) / (self.end[2] - self.start))

    def paint(self, rgb, at, colours, strong=1.0):
        for (x, y), c in zip(np.round(at).astype(int), colours):
            s = rgb[max(y, 0):y + CELL, max(x, 0):x + CELL]
            s += (c - s) * strong

    def draw_wave(self, rgb, t, steps, threads):
        """steps and threads tell for each column how coarse the wave is and how far it is spread, from 0 to 1."""
        lines, hold, (a, b) = np.arange(H, dtype=float)[:, None], 10, ENDS
        smooth = wave(X, t) * SWING
        if steps.max() > 0:
            at = a + np.floor((X - a) / hold) * hold
            y = np.round(np.round(wave(at + hold / 2, np.floor(t * 8) / 8) * 4) / 4 * SWING / CELL) * CELL
            there = ((X - at) < hold - 1.5) & (X >= a) & (at + hold <= b + 2)
            on = (np.abs(lines - MID - y[None]) < 2) & there[None]
            body = (np.sign(y)[None] * (lines - MID) >= 0) & (np.abs(lines - MID) < np.abs(y)[None]) & there[None]
            rgb += (copper((y / SWING + 1) / 2)[None] - rgb) * (on * 0.95 + body * 0.22 * ~on)[..., None] * steps[None, :, None]

        def line(y, wide, colour, strong):
            k = strong * np.exp(-((lines - MID - y[None]) / (wide * np.sqrt(1 + np.gradient(y) ** 2)[None])) ** 2)
            rgb[:] += (colour - rgb) * np.clip(k, 0, 1)[..., None]

        fine = 1 - steps
        if fine.max() > 0:
            ends = np.clip(np.minimum(X - a, b - X) / 45, 0, 1)
            if threads.max() > 0:
                hue, spread = sunset((X - a) / (b - a))[None], 1 + 0.35 * threads
                for k in np.linspace(-1, 1, 7):
                    line(smooth * spread * k + 4 * k * threads * np.sin(X / 37 + t), 0.7, hue, (threads * ends * fine * 0.55)[None])
                line(smooth * spread, 6.0, hue, (threads * ends * fine * 0.28)[None])
                line(smooth * spread, 1.6, hue * 0.8 + 51, (threads * ends * fine)[None])
            line(smooth, 1.3, np.array([226, 236, 246.0]), (fine * (1 - threads) * ends)[None])

    def glowing(self, rgb, m, much=1.0):
        hue = self.word_sunset(X)[None]
        rgb += hue * (blur(m, 6) * 0.62 * much)[..., None]
        # Lighter above than below, so that the letters are round.
        light = np.clip(1.22 - (np.arange(H) - self.tall[0]) / (self.tall[1] - self.tall[0]) * 0.42, 0.75, 1.25)[:, None, None]
        rgb += (np.clip(hue * light + 22 * (light - 0.9), 0, 255) - rgb) * m[..., None]

    def picture(self, part, u, t):
        rgb = self.ground.astype(float)
        rgb += (PALE - rgb) * self.head[..., None]
        none, one = np.zeros(W), np.ones(W)
        front = lerp(-70, W + 70, u)
        past = ease((front - X) / 80 + 0.5)
        start, end, clean, rich = self.start, self.end, self.words[1], self.words[2]
        sway = 2.3 * np.sin(X / 62 - 2.2 * t) * np.clip((X - start) / 50, 0, 1)
        if part == "coarse":
            self.draw_wave(rgb, t, one, none)
            self.paint(rgb, self.cells[0], self.word_copper(self.cells[0][:, 1]))
        elif part == "clean":
            self.draw_wave(rgb, t, none, none)
            rgb += (WHITE - rgb) * clean[..., None]
        elif part == "rich":
            self.draw_wave(rgb, t, none, one)
            self.glowing(rgb, shifted(rich, sway))
        elif part == "coarse to clean":
            self.draw_wave(rgb, t, 1 - past, none)
            a, b = meet(self.cells[0], self.cells[1])
            go = ease((u * 1.55 - (a[:, :1] - start) / (end[0] - start) * 0.55) / 0.75)
            at = lerp(a, b, go)
            at[:, 1:] += np.sin(np.pi * go) * (5 * np.sin(a[:, 1:] * 1.7 + a[:, :1]) - 5)
            done = ease((u - 0.72) / 0.28)
            self.paint(rgb, at, lerp(self.word_copper(a[:, 1]), WHITE, go), 1 - done)
            rgb += (WHITE - rgb) * (clean * done)[..., None]
        elif part == "clean to rich":
            self.draw_wave(rgb, t, none, past)
            d = X - lerp(start - 65, end[2] + 80, u)
            new = ease(-d / 24 + 0.5)
            ripple = 9 * np.exp(-(d / 42) ** 2) * np.sin(d / 10)
            old = shifted(clean, ripple) * (1 - new)[None]
            rgb += (WHITE - rgb) * old[..., None]
            self.glowing(rgb, shifted(rich, ripple + sway * new) * new[None], 1 + 1.3 * np.exp(-(d / 54) ** 2)[None])
        else:
            self.draw_wave(rgb, t, past, one)
            a, b = meet(self.cells[2], self.cells[0])
            gone = ease(u / 0.25)
            go = ease((np.clip(u - 0.18, 0, 1) * 1.7 - (a[:, :1] - start) / (end[2] - start) * 0.45) / 0.85)
            if gone < 1:
                self.glowing(rgb, shifted(rich, sway * (1 - gone)) * (1 - gone))
            at = lerp(a, b, go)
            at[:, 1:] += np.sin(np.pi * go) * (5 * np.sin(a[:, 1:] * 1.7 + a[:, :1]) + 4)
            grid = np.array([0, BASE % CELL])
            # They keep to the grid when they are almost there, as pixels have to.
            at = np.where(go > 0.8, np.round((at - grid) / CELL) * CELL + grid, at)
            self.paint(rgb, at, lerp(self.word_sunset(a[:, 0]), self.word_copper(b[:, 1]), go), gone)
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
    out, t = [], 0.0
    for part, seconds, each in PLAN:
        n = round(seconds * 100 / each)
        for i in range(n):
            out.append((part, (i + 0.5) / n, t, each))
            t += each / 100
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
