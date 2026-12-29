"""Puts the tagline below the logo: "retro music, re" stands still, and what comes after it is typed anew for each of the three
modes, in its colour. The picture is an animated PNG, which keeps all the colours of the logo. A browser that can't play it shows
the first word. `tools/icon.py` calls this, and ImageMagick draws the letters.
"""
import concurrent.futures
import struct
import subprocess
import zlib

FONT, SIZE, KERN = "C:/Windows/Fonts/bahnschrift.ttf", 40.5, 1.25
# With the colours that Original, Clean and Enhanced have in the window, a little lighter.
HEAD, TAILS = "retro music, re", [("constructed", "#8088E6"), ("made", "#2BB5A8"), ("imagined", "#FFAB40")]
# It begins where the line above it does, and the longest word ends where that ends.
PALE, LEFT, BASE = "#D9DEE7", 383, 661
WIDE, LOGO, HIGH = 1280, 640, 716


def magick(*a, data=None):
    return subprocess.run(["magick", *map(str, a)], check=True, input=data, stdout=subprocess.PIPE).stdout


def long(words):
    # The room a word takes is that of it with a stroke after it, less the stroke: spaces and edges count then.
    w = [int(magick("-font", FONT, "-pointsize", SIZE * 8, "-kerning", KERN * 8, f"label:{t}", "-format", "%w", "info:")) for t in (words + "|", "|")]
    return (w[0] - w[1]) / 8


def frames():
    """What is written, in which colour, whether the cursor is there, and for how many hundredths of a second."""
    out = []
    for word, ink in TAILS:
        out += [(word[:n], ink, True, 7) for n in range(1, len(word) + 1)] + [(word, ink, False, 240)]
        out += [(word[:n], ink, True, 3) for n in range(len(word) - 1, 0, -1)] + [("", ink, True, 22)]
    # It begins with a whole word, for some show only the first picture.
    first = next(i for i, f in enumerate(out) if f[3] == 240)
    return out[first:] + out[:first]


def draw(ground, size, base, left, head, frame):
    tail, ink, cursor, _ = frame
    a = ["-size", f"{size[0]}x{size[1]}", "-depth", 8, "rgb:-", "-font", FONT, "-pointsize", SIZE, "-kerning", KERN, "-fill", PALE, "-annotate", f"+{left}+{base}", HEAD]
    x = left + head
    if tail:
        a += ["-fill", ink, "-annotate", f"+{x}+{base}", tail]
    if cursor:
        c = x + (long(tail) if tail else 0) + 2
        a += ["-fill", ink, "-draw", f"rectangle {c:.1f},{base - 27} {c + 2:.1f},{base + 5}"]
    return magick(*a, "-depth", 8, "rgb:-", data=ground)


def box(a, b, w, h):
    rows = [y for y in range(h) if a[y * w * 3:(y + 1) * w * 3] != b[y * w * 3:(y + 1) * w * 3]]
    if not rows: return 0, 0, 1, 1
    cols = [x for y in rows for x in range(w) if a[(y * w + x) * 3:(y * w + x) * 3 + 3] != b[(y * w + x) * 3:(y * w + x) * 3 + 3]]
    return min(cols), rows[0], max(cols) - min(cols) + 1, rows[-1] - rows[0] + 1


def packed(px, w, box):
    x, y, bw, bh = box
    raw = bytearray()
    for r in range(y, y + bh):
        line, up = px[(r * w + x) * 3:(r * w + x + bw) * 3], px[((r - 1) * w + x) * 3:((r - 1) * w + x + bw) * 3] if r > y else bytes(bw * 3)
        sub = bytes((v - (line[i - 3] if i > 2 else 0)) & 255 for i, v in enumerate(line)); upd = bytes((v - u) & 255 for v, u in zip(line, up))
        cost = lambda s: sum(min(v, 256 - v) for v in s)
        raw += (b"\1" + sub) if cost(sub) < cost(upd) else (b"\2" + upd)
    return zlib.compress(bytes(raw), 9)


def apng(pics, times, w, h):
    chunk = lambda k, d: struct.pack(">I", len(d)) + k + d + struct.pack(">I", zlib.crc32(k + d))
    out, n = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + chunk(b"acTL", struct.pack(">II", len(pics), 0)), 0
    for i, (px, t) in enumerate(zip(pics, times)):
        b = (0, 0, w, h) if i == 0 else box(pics[i - 1], px, w, h)
        out += chunk(b"fcTL", struct.pack(">IIIIIHHBB", n, b[2], b[3], b[0], b[1], t, 100, 0, 0)); n += 1
        if i == 0: out += chunk(b"IDAT", packed(px, w, b))
        else: out += chunk(b"fdAT", struct.pack(">I", n) + packed(px, w, b)); n += 1
    return out + chunk(b"IEND", b"")


def animate(ground, size, base):
    head = long(HEAD)
    all_ = frames(); kinds = list(dict.fromkeys(f[:3] + (0,) for f in all_))
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        drawn = dict(zip(kinds, pool.map(lambda f: draw(ground, size, base, LEFT, head, f), kinds)))
    return [drawn[f[:3] + (0,)] for f in all_], [f[3] for f in all_]


def below(logo):
    """The logo, as the bytes of a picture, with the tagline below it."""
    # The ground goes on as it is in the lowest lines, but softened, or each point of them would become a stripe.
    ground = magick("-", "-alpha", "off", "(", "+clone", "-crop", f"{WIDE}x8+0+{LOGO - 8}", "+repage", "-scale", f"{WIDE}x1!", "-virtual-pixel", "Edge", "-blur", "0x24",
                    "-scale", f"{WIDE}x{HIGH - LOGO}!", ")", "-append", "-depth", 8, "rgb:-", data=logo)
    assert len(ground) == WIDE * HIGH * 3
    pics, times = animate(ground, (WIDE, HIGH), BASE)
    return apng(pics, times, WIDE, HIGH)
