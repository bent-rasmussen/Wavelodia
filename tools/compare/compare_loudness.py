"""Clean against Original, song by song: where one is silent and the other is not.

usage: compare_loudness.py PROGRAM SECONDS WORKERS SONGS OUT
Made for the player tests of OpenMPT, many of which are silent if all is right. Clean gets the same notes as Original, but makes
the sound itself, so what it was not told shows here. OUT gets for each song how many pieces of 50 ms are more than 8 dB apart at
equal loudness, and the loudness and peak of both as they were before the files were made louder. What is left of two voices that
cancel each other differs, for Clean reads the samples better; and a sound that only stands still is not heard, and not in Clean.
"""
import os, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
import numpy as np
from compare_many import idle

PIECE = 2400

def read(path):
    b = open(path, "rb").read(); i = b.index(b"data") + 8
    a = np.frombuffer(b, np.uint8, (len(b) - i) // 6 * 6, i).reshape(-1, 2, 3).astype(np.int32)
    return ((a[:, :, 0] << 8 | a[:, :, 1] << 16 | a[:, :, 2] << 24) >> 8) / 8388608

def one(program, song, seconds):
    strong, told = [], []
    with tempfile.TemporaryDirectory() as folder:
        for mode in ("original", "clean"):
            out = os.path.join(folder, mode + ".wav")
            r = subprocess.run([program, "render", song, "--mode", mode, "--seconds", str(seconds), "--width", "1", "--out", out], capture_output=True, text=True, errors="replace")
            if r.returncode: return "fails: " + r.stderr.strip()[-100:]
            m = re.search(r"loudness (\S+) LUFS, peak (\S+) dBTP", r.stdout); told.append(f"{m[1]} LUFS {m[2]} dBTP" if m else "silent")
            x = read(out); n = len(x) // PIECE
            strong.append(np.sqrt((x[:n * PIECE].reshape(n, PIECE, 2) ** 2).mean(axis=1).sum(axis=1)))
    n = min(map(len, strong)); a, b = strong[0][:n], strong[1][:n]
    if not n or max(a.max(), b.max()) < 1e-5: return "both silent"
    both = (a > a.max() * 0.05) & (b > b.max() * 0.05)
    a = a * (np.median(b[both] / a[both]) if both.sum() > 3 else 1)
    least = max(a.max(), b.max()) * 0.01; d = 20 * np.log10(np.maximum(b, least) / np.maximum(a, least)); bad = np.flatnonzero(abs(d) > 8)
    where = f", first at {bad[0] * PIECE / 48000:.2f} s by {d[bad[0]]:+.0f} dB, at most {d[bad][np.argmax(abs(d[bad]))]:+.0f}" if len(bad) else ""
    return f"{len(bad)} of {n} beside{where}\t{told[0]}\t{told[1]}"

if __name__ == "__main__":
    if len(sys.argv) != 6: sys.exit(__doc__)
    idle(); program, seconds, workers, songs = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), [s for s in open(sys.argv[4], encoding="utf-8").read().splitlines() if s]
    with open(sys.argv[5], "w", encoding="utf-8") as o, ThreadPoolExecutor(workers) as pool:
        for s, r in zip(songs, pool.map(lambda s: one(program, s, seconds), songs)): o.write(f"{s}\t{r}\n"); o.flush()
