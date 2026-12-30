"""The songs in docs/problem-songs.md once more: do Clean and Enhanced still sound right where they once did not?

Each song is played in all three modes. A burst is a sound above 5 kHz that is over in a moment, stands out from what is
around it, and is five times as strong as anything Original has within 30 ms. Bands are in dB against Original, when all
of it is equally loud below 1 kHz.
The songs are not ours to give away, so they are looked for by name in a folder. Those that are not there are skipped.
Needs numpy. It takes about a minute, and says 1 to whoever started it if something is out of bounds.

    compare_known.py PROGRAM FOLDER [PART_OF_A_NAME...]
"""
import os, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
import numpy as np

SECONDS = 15
RATE = 48000
# File name, and the most bursts there may be in Clean and in Enhanced. They are a little above what they were when the song
# was mended, for a burst that is just at the limit comes and goes.
SONGS = {
    "feng shui schematics.xm": (2, 3),
    "bookworm.it": (2, 3),
    "a tribute to kootie.xm": (4, 20),
    "inspiration.s3m": (2, 3),
    "broken heart.xm": (2, 3),
    "into the shadow.xm": (2, 8),
    "nyc streets.it": (2, 3),
    "the alchemist.it": (2, 3),
    "beyond the network.it": (2, 5),
    "data jack.s3m": (5, 15),
    "when the heavens fall.s3m": (2, 16),
    "shared dig.s3m": (2, 3),
    "enlighten vector.mod": (2, 3),
    "testlast.mod": (2, 3),
    "checknobankh.mod": (2, 3),
    "first encounters.xm": (2, 3),
}
# From 3 to 8 and from 8 to 16 kHz: how far below Original Clean may be, how far below Clean Enhanced may be, and how far above.
DULLER, BELOW, ABOVE = 1.5, 2.5, 4.5
# Here the treble is far below the bass, and mostly false tones that Clean leaves out.
MOSTLY_FALSE = {"inspiration.s3m": 4.0}
F = np.fft.rfftfreq(256, 1 / RATE)


def play(program, song, mode, folder):
    out = os.path.join(folder, f"{mode}-{os.path.basename(song)}.wav")
    subprocess.run([program, "render", song, "--mode", mode, "--seconds", str(SECONDS), "--quality", "live", "--preset", "neutral", "--out", out], check=True, capture_output=True)
    with open(out, "rb") as f:
        b = f.read()
    os.remove(out)
    at = b.index(b"data")  # after the sound come title and time, which are no sound
    b = np.frombuffer(b[at + 8:at + 8 + int.from_bytes(b[at + 4:at + 8], "little")], np.uint8)
    b = b[:len(b) // 6 * 6].reshape(-1, 3).astype(np.int32)
    return ((b[:, 0] << 8 | b[:, 1] << 16 | b[:, 2] << 24) >> 8).reshape(-1, 2) / 2.0**23


def levels(x):
    p = (np.abs(np.fft.rfft(x, axis=0)) ** 2).sum(1)
    f = np.fft.rfftfreq(len(x), 1 / RATE)
    return np.array([p[(f >= a) & (f < b)].sum() for a, b in ((60, 1000), (3000, 8000), (8000, 16000))])


def moments(x, low):
    """What there is between `low` and 20 kHz in each millisecond."""
    window, out = np.hanning(256), []
    count = (len(x) - 256) // 48
    for first in range(0, count, 4000):
        at = np.arange(256) + 48 * np.arange(first, min(count, first + 4000))[:, None]
        out.append(sum((np.abs(np.fft.rfft(x[at, side] * window, axis=1)) ** 2)[:, (F >= low) & (F < 20000)].sum(1) for side in (0, 1)))
    return np.concatenate(out)


def bursts(x, gain, original):
    now, usual = moments(x, 5000) * gain, (moments(x, 100) * gain).mean()
    near = np.maximum.reduce([np.roll(original, by) for by in range(-30, 31)])
    n = min(len(now), len(near))
    now, near = now[:n], near[:n]
    around = np.repeat([np.median(now[max(0, i - 60):i + 60]) for i in range(0, n, 20)], 20)[:n]
    there, last, count = np.flatnonzero((now > 5 * near) & (now > 6 * around) & (now > usual * 2e-4)), -100, 0
    for i in there:
        count += i - last > 40
        last = i if i - last > 40 else last
    return int(count)


def judge(program, song, most, duller, folder):
    made = {mode: play(program, song, mode, folder) for mode in ("original", "clean", "enhanced")}
    n = min(map(len, made.values()))
    made = {mode: x[:n] for mode, x in made.items()}
    was, first = levels(made["original"]), moments(made["original"], 5000)
    found, apart = [], []
    for mode in ("clean", "enhanced"):
        l = levels(made[mode])
        gain = was[0] / l[0]
        found.append(bursts(made[mode], gain, first))
        apart.append(10 * np.log10(l[1:] * gain / was[1:]))
    clean, enhanced = apart
    wrong = [f"{found[i]} bursts in {mode}, and {most[i]} at most" for i, mode in enumerate(("Clean", "Enhanced")) if found[i] > most[i]]
    wrong += ["Clean is duller than Original"] * bool((clean < -duller).any())
    wrong += ["Enhanced is duller than Clean"] * bool((enhanced < clean - BELOW).any())
    wrong += ["Enhanced has much more treble than Clean"] * bool((enhanced > clean + ABOVE).any())
    return found, clean, enhanced, wrong


def main():
    program, folder, *parts = sys.argv[1:]
    program = os.path.abspath(program)
    files = {f.lower(): os.path.join(d, f) for d, _, names in os.walk(folder) for f in names}
    songs = {}
    for name, most in SONGS.items():
        if not parts or any(p.lower() in name for p in parts):
            songs[name] = next((p for f, p in files.items() if f.endswith(name)), None), most
    bad = 0
    print(f"{'':28} bursts   3-8 and 8-16 kHz: Clean      Enhanced")
    with tempfile.TemporaryDirectory(dir=os.path.dirname(program)) as made, ThreadPoolExecutor(4) as pool:
        waiting = {name: pool.submit(judge, program, path, most, MOSTLY_FALSE.get(name, DULLER), made) for name, (path, most) in songs.items() if path}
        for name in songs:
            if name not in waiting:
                print(f"{name:28} is not there")
                continue
            (a, b), clean, enhanced, wrong = waiting[name].result()
            bad += bool(wrong)
            print(f"{name:28} {a:3} {b:3}   {clean[0]:+13.1f} {clean[1]:+5.1f}   {enhanced[0]:+5.1f} {enhanced[1]:+5.1f}   {'; '.join(wrong) or 'fine'}", flush=True)
    print(f"{len(waiting)} of {len(songs)} songs played, {bad} out of bounds")
    sys.exit(bad > 0 or not waiting)


if __name__ == "__main__":
    main()
