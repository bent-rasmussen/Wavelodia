"""Makes the program's icon, the logo in its window and the picture on top of README.md, with ImageMagick:

py tools/icon.py

What it starts from is in packaging/icon: `icon.png`; `mark.png`, the same with threads in the wave; and `logo.png`,
which has the name.
"""
import concurrent.futures
import pathlib
import struct
import subprocess

import tagline

ROOT = pathlib.Path(__file__).resolve().parent.parent
ART = ROOT / "packaging" / "icon"
# Those of the taskbar, of titles and of lists on Windows, at 100, 125, 150, 175, 200, 250 and 300 %.
SIZES = [16, 20, 24, 28, 30, 32, 36, 40, 42, 48, 56, 60, 64, 72, 80, 96, 256]


def magick(*arguments):
    return subprocess.run(["magick", *map(str, arguments)], check=True, stdout=subprocess.PIPE).stdout


def icon(size, form):
    # Without the thin ends of the wave there is room for a bigger clef. What is left of them fades out.
    ends = ["-size", "770x770", "xc:white", "-fill", "black", "-draw", "rectangle 0,0,5,769 rectangle 764,0,769,769", "-blur", "0x5"]
    # Small ones get blurred, and need some of the edges back.
    sharp = ["-unsharp", "0x0.8+0.9+0"] if size < 28 else ["-unsharp", "0x0.7+0.4+0"] if size < 64 else []
    return magick(ART / "icon.png", "-crop", "770x770+127+127", "+repage", "(", "+clone", "-alpha", "extract", "(", *ends, ")", "-compose", "Multiply", "-composite", ")",
                  "-alpha", "off", "-compose", "CopyOpacity", "-composite", "-filter", "Lanczos", "-resize", f"{size}x{size}", *sharp, "-strip", "-depth", 8, form)


def entry(size):
    """A picture as Windows wants it: PNG for the big one, and for the others rows of blue, green, red and alpha from
    the bottom up, with an empty mask after them."""
    if size == 256:
        return icon(size, "PNG32:-")
    pixels = icon(size, "BGRA:-")
    rows = [pixels[i:i + 4 * size] for i in range(0, len(pixels), 4 * size)]
    assert len(rows) == size
    mask = bytes((size + 31) // 32 * 4 * size)
    return struct.pack("<IiiHHIIiiII", 40, size, 2 * size, 1, 32, 0, 0, 0, 0, 0, 0) + b"".join(reversed(rows)) + mask


with concurrent.futures.ThreadPoolExecutor(4) as pool:
    pictures = list(pool.map(entry, SIZES))
at = 6 + 16 * len(SIZES)
head = struct.pack("<HHH", 0, 1, len(SIZES))
for size, picture in zip(SIZES, pictures):
    # 256 is written as 0.
    head += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(picture), at)
    at += len(picture)
(ROOT / "packaging" / "wavelodia.ico").write_bytes(head + b"".join(pictures))
(ROOT / "packaging" / "wavelodia.png").write_bytes(pictures[-1])

# For the window itself, which makes it as small as it needs.
(ROOT / "packaging" / "mark.png").write_bytes(magick(
    ART / "mark.png", "-crop", "960x564+32+232", "+repage", "-filter", "Lanczos", "-resize", "640x376!", "-strip", "-depth", 8, "PNG32:-"))

# All is counted from the middle. The dust around the name is from cutting the picture out.
(ROOT / "docs" / "logo.png").write_bytes(tagline.below(magick(
    "-size", "1280x640", "radial-gradient:#1e2838-#0f151f", "-gravity", "north",
    "(", ART / "mark.png", "-crop", "1024x600+0+216", "+repage", "-resize", "760x", ")", "-geometry", "+0+24", "-compose", "Over", "-composite",
    "(", ART / "logo.png", "-crop", "720x150+51+530", "+repage", "-channel", "A", "-level", "45%,100%", "+channel", "-resize", "675x", ")", "-geometry", "+0+462", "-composite",
    "-strip", "-depth", 8, "PNG24:-")))
