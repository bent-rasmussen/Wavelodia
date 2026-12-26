"""Writes recordings of every kind with libsndfile, and compares what we play of them with what it reads.

  compare_audio.py make FOLDER       writes the files
  compare_audio.py tone              writes testdata/tone.*
  compare_audio.py check FOLDER EXE  plays them through tools/src/bin/dump_audio.rs and compares

libsndfile uses libFLAC, libvorbis and mpg123, so nothing in it is shared with us.
"""
import subprocess, sys
from pathlib import Path
import numpy as np
import soundfile as sf


def music(rate, seconds, channels=2, seed=1):
    """Notes, noise and silence: enough to make every encoder work."""
    r = np.random.default_rng(seed)
    n = int(rate * seconds)
    t = np.arange(n) / rate
    x = np.zeros((n, channels))
    for k in range(int(seconds * 6)):
        at, hz, pan = r.integers(0, n), 80 * 2 ** (r.random() * 5), r.random(channels)
        d = np.maximum(t - t[at], 0) * (t >= t[at])
        note = sum(np.sin(2 * np.pi * hz * h * d) / h for h in range(1, 12) if hz * h < rate * 0.45)
        x += (note * np.exp(-4 * d) * (t >= t[at]))[:, None] * pan * 0.12
    hits = np.zeros(n)
    for at in range(0, n, int(rate * 0.4)):
        e = np.exp(-np.arange(n - at) / rate * 40)
        hits[at:] += e * r.normal(size=n - at) * 0.2
    return np.clip(x + hits[:, None], -0.99, 0.99)


def make(folder):
    folder.mkdir(parents=True, exist_ok=True)
    x = {r: music(r, 4.3) for r in (44100, 48000, 96000, 22050)}
    def w(name, data, rate, **k):
        sf.write(folder / name, data, rate, **k)
    for kind in ("PCM_U8", "PCM_16", "PCM_24", "PCM_32", "FLOAT", "DOUBLE", "ULAW", "ALAW", "IMA_ADPCM", "MS_ADPCM"):
        w(f"{kind.lower()}.wav", x[44100], 44100, subtype=kind)
    w("ext.wav", x[96000], 96000, subtype="PCM_24", format="WAVEX")
    w("mono.wav", x[22050][:, :1], 22050, subtype="PCM_16")
    w("six.wav", music(48000, 2, 6), 48000, subtype="PCM_16", format="WAVEX")
    for r in x:
        w(f"16_{r}.flac", x[r], r, subtype="PCM_16")
        w(f"24_{r}.flac", x[r], r, subtype="PCM_24")
    w("mono.flac", x[44100][:, :1], 44100, subtype="PCM_16")
    for r in (22050, 44100, 48000):
        for level, mode in ((0.0, "CONSTANT"), (0.7, "CONSTANT"), (0.5, "VARIABLE"), (0.5, "AVERAGE")):
            w(f"{mode.lower()}_{level}_{r}.mp3", x[r], r, format="MP3", compression_level=level, bitrate_mode=mode)
        w(f"{r}.ogg", x[r], r, format="OGG", subtype="VORBIS", compression_level=0.4)
    w("mono.mp3", x[44100][:, :1], 44100, format="MP3")
    w("mono.ogg", x[44100][:, :1], 44100, format="OGG", subtype="VORBIS")
    print(len(list(folder.iterdir())), "files")


def tone():
    """The small files that the tests in src/formats/audio.rs know the contents of."""
    t = np.arange(60_000) / 44_100
    x = np.stack([0.4 * np.sin(2 * np.pi * (300 * t + 900 * t * t)), 0.3 * np.sin(2 * np.pi * 3000 * t)], 1)
    for name, k in (("tone.mp3", dict(format="MP3", bitrate_mode="VARIABLE", compression_level=0.6)), ("tone.ogg", dict(format="OGG", subtype="VORBIS", compression_level=0.3)), ("tone.flac", dict(subtype="PCM_16"))):
        with sf.SoundFile(Path(__file__).parents[2] / "testdata" / name, "w", 44_100, 2, **k) as f:
            f.title, f.artist = "A tone", "Nobody"
            f.write(x)


def check(folder, exe):
    bad = 0
    for f in sorted(folder.iterdir()):
        if f.suffix not in (".wav", ".flac", ".mp3", ".ogg"):
            continue
        right, rate = sf.read(f, dtype="float64", always_2d=True)
        r = subprocess.run([exe, f, "whole"], capture_output=True)
        ours = np.frombuffer(r.stdout, "<f4").reshape(-1, 2).astype(float)
        if right.shape[1] == 1:
            right = np.repeat(right, 2, 1)
        if right.shape[1] == 6:
            h = 0.5 ** 0.5
            right = np.stack([right[:, 0] + h * right[:, 2] + h * right[:, 4], right[:, 1] + h * right[:, 2] + h * right[:, 5]], 1)
        n = min(len(right), len(ours))
        off = 20 * np.log10(np.abs(right[:n] - ours[:n]).max() + 1e-12) if n else 0
        limit = -90 if f.suffix in (".mp3", ".ogg") else -138
        seeks = subprocess.run([exe, f, "seeks"], capture_output=True, text=True)
        ok = off < limit and len(right) == len(ours) and seeks.returncode == 0
        bad += not ok
        print(f"{'  ' if ok else '! '}{f.name:28} {len(right):7} {len(ours) - len(right):+5} frames, off by {off:7.1f} dB, {(seeks.stdout or seeks.stderr or r.stderr.decode()).strip()}")
    print("all the same" if not bad else f"{bad} differ")
    return bad


if __name__ == "__main__":
    if sys.argv[1] == "make":
        make(Path(sys.argv[2]))
    elif sys.argv[1] == "tone":
        tone()
    else:
        sys.exit(bool(check(Path(sys.argv[2]), Path(sys.argv[3]).resolve())))
