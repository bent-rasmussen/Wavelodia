"""How close the new top of src/engine/crown.rs comes to the one that an encoder took away.

  measure_crown.py EXE FOLDER SONG...   EXE is the command line program, FOLDER is for passing files

Every song is played, encoded, decoded, and given a new top. The error is how many dB the strength of each third of an
octave is off, moment by moment (10 ms), above where the encoder stopped.
"""
import subprocess, sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import numpy as np
import soundfile as sf

RATE = 44_100
OFF = "--mode enhanced --quality live --stage off --bass 0 --punch 0 --room 0 --balance off".split()


def run(exe, *a):
    r = subprocess.run([exe, *map(str, a)], capture_output=True, text=True)
    if r.returncode:
        raise SystemExit(r.stderr)


def powers(x, bands):
    n, hop = 1024, 441
    w = np.hanning(n)
    f = np.lib.stride_tricks.sliding_window_view(x.mean(1), n)[::hop] * w
    p = np.abs(np.fft.rfft(f)) ** 2
    hz = np.fft.rfftfreq(n, 1 / RATE)
    return np.stack([p[:, (hz >= lo) & (hz < hi)].mean(1) for lo, hi in bands], 1)


def fit(a, b, bands):
    """`b` made as loud as `a` in what both have."""
    pa, pb = powers(a, bands), powers(b, bands)
    return np.sqrt(pa.sum() / pb.sum())


def one(job):
    exe, folder, song, name, options, fmt = job
    stem = folder / f"{Path(song).stem}_{name}".replace(" ", "_").replace("#", "")
    whole = folder / f"{Path(song).stem}.wav".replace(" ", "_").replace("#", "")
    x, _ = sf.read(whole, always_2d=True)
    coded = stem.with_suffix("." + fmt)
    if fmt == "wav":
        # Recorded at half the rate.
        X = np.fft.rfft(x[: len(x) // 2 * 2], axis=0)
        sf.write(coded, np.fft.irfft(X[: len(x) // 4 + 1], len(x) // 2, axis=0) / 2, RATE // 2, subtype="PCM_16")
    else:
        # libsndfile runs out of stack when it gets a whole song at once as Vorbis.
        with sf.SoundFile(coded, "w", RATE, x.shape[1], **options) as f:
            for i in range(0, len(x), 4096):
                f.write(x[i : i + 4096])
    out = {}
    for treble in ("off", "on"):
        run(exe, "render", coded, *OFF, "--treble", treble, "--rate", RATE, "--out", stem.with_suffix(f".{treble}.wav"))
        out[treble], _ = sf.read(stem.with_suffix(f".{treble}.wav"), always_2d=True)
    n = min(len(x), *(len(o) for o in out.values()))
    # Where it stops, seen from what is missing.
    fine = [(hz, hz + 300) for hz in range(4000, 20000, 300)]
    gone = 10 * np.log10(powers(out["off"][:n], fine).mean(0) / powers(x[:n], fine).mean(0) + 1e-12)
    gone -= np.median(gone[:5])
    edge = next((lo for (lo, _), g in zip(fine, gone) if g < -8), None)
    result = None
    if edge and edge < 18_500:
        bands, lo = [], edge + 300
        while lo * 2 ** (1 / 3) < 20_100:
            bands.append((lo, lo * 2 ** (1 / 3)))
            lo *= 2 ** (1 / 3)
        bands = bands or [(edge + 300, 20_000)]
        low = [(500, 4000)]
        a = powers(x[:n], bands)
        floor = a.max() * 1e-7
        heard = a > a.max(0) * 1e-5
        d = lambda y: np.abs(10 * np.log10((powers(y[:n] * fit(x[:n], y[:n], low), bands) + floor) / (a + floor)))[heard].mean()
        mean = lambda y: 10 * np.log10(powers(y[:n] * fit(x[:n], y[:n], low), bands).mean() / a.mean())
        result = d(out["off"]), d(out["on"]), mean(out["on"])
    for f in [coded, *(stem.with_suffix(f".{t}.wav") for t in out)]:
        f.unlink()
    return Path(song).stem, name, edge, result


if __name__ == "__main__":
    exe, folder, songs = Path(sys.argv[1]).resolve(), Path(sys.argv[2]), sys.argv[3:]
    folder.mkdir(parents=True, exist_ok=True)
    kinds = [("mp3 64", dict(format="MP3", bitrate_mode="CONSTANT", compression_level=0.9), "mp3"),
             ("mp3 112", dict(format="MP3", bitrate_mode="CONSTANT", compression_level=0.7), "mp3"),
             ("vorbis low", dict(format="OGG", subtype="VORBIS", compression_level=0.99), "ogg"), ("22 kHz", {}, "wav")]
    def begin(s):
        out = folder / f"{Path(s).stem}.wav".replace(" ", "_").replace("#", "")
        run(exe, "render", s, "--mode", "clean", "--quality", "live", "--rate", RATE, "--seconds", 12, "--out", out)
        return out
    with ThreadPoolExecutor(4) as t:
        wholes = list(t.map(begin, songs))
        for song, name, edge, r in t.map(one, [(exe, folder, s, *k) for s in songs for k in kinds]):
            print(f"{song:26} {name:11} ends at {edge or '-':>6}", "nothing to do" if r is None else f"off by {r[0]:5.1f} dB without, {r[1]:5.1f} with, and {r[2]:+5.1f} on the whole")
    for w in wholes:
        w.unlink()
