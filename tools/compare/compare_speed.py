"""Two builds of the player side by side: how much work is it to begin a song and to play it, and is the sound the same?

    compare_speed.py OLD NEW SONGS [--seconds 40] [--times 3] [--ways "live,all,clean"]

OLD and NEW are the command line programs, built with the same compiler. SONGS is a file with one path in each line, or one
song. What counts is the time of the processor, all its cores together, in the quickest of a few tries that take turns.

    begin    one second of the song: nearly all of that is what has to be known of it before it can be heard
    play     what the rest takes for each second of the song: 0.25 is a quarter of one core

"live" is Enhanced as it comes, "best" the same in the best quality for playing and "all" with Rebuilt and Fuller synths. The
last column says "same" if the sound is the same to the last bit, or how strong the most is that differs, against the loudest
that a file can hold. It says nothing about whether one hears that: for this there is compare_builds.py. Numbers count only if
nothing else was running. Needs numpy.
"""
import argparse, os, subprocess, tempfile
import numpy as np

SYNTHS = ["--rebuilt-synths", "on", "--fuller-synths", "on"]
WAYS = {"live": [], "best": ["--quality", "best"], "all": SYNTHS, "clean": ["--mode", "clean"], "original": ["--mode", "original"]}


def run(program, song, seconds, flags, out):
    """Seconds of the processor."""
    if "--quality" not in flags:
        flags = ["--quality", "live", *flags]
    p = subprocess.Popen([program, "render", song, "--out", out, "--seconds", str(seconds), *flags], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    if os.name == "nt":
        import ctypes
        from ctypes import wintypes
        code, times = p.wait(), [wintypes.FILETIME() for _ in range(4)]
        ctypes.windll.kernel32.GetProcessTimes(wintypes.HANDLE(int(p._handle)), *map(ctypes.byref, times))
        took = sum(t.dwHighDateTime << 32 | t.dwLowDateTime for t in times[2:]) / 1e7
    else:
        _, status, used = os.wait4(p.pid, 0)
        code, took = os.waitstatus_to_exitcode(status), used.ru_utime + used.ru_stime
        p.returncode = code
    if code:
        raise SystemExit(f"{program} ended with {code} at {song}")
    return took


def sound(path):
    """24 bits, as the program writes them."""
    with open(path, "rb") as f:
        b = f.read()
    at = b.index(b"data")
    x = np.frombuffer(b[at + 8:at + 8 + int.from_bytes(b[at + 4:at + 8], "little")], np.uint8).reshape(-1, 3).astype(np.int32)
    return (x[:, 0] | x[:, 1] << 8 | x[:, 2] << 16) << 8 >> 8


def same(a, b):
    if len(a) != len(b):
        return "another length"
    most = np.abs(a - b).max(initial=0)
    return "same" if most == 0 else f"{20 * np.log10(most / 2 ** 23):.0f} dB"


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("old")
    a.add_argument("new")
    a.add_argument("songs")
    a.add_argument("--seconds", type=int, default=40)
    a.add_argument("--times", type=int, default=3)
    a.add_argument("--ways", default="live,all,clean")
    a = a.parse_args()
    songs = [a.songs]
    if a.songs.lower().endswith(".txt"):
        with open(a.songs, encoding="utf-8") as f:
            songs = [line.strip() for line in f if line.strip()]
    print(f"{'':42}{'begin':>20}{'play':>22}")
    shares = {w: [] for w in a.ways.split(",")}
    with tempfile.TemporaryDirectory() as there:
        out = [os.path.join(there, n) for n in ("old.wav", "new.wav")]
        for song in songs:
            for way in shares:
                least = np.full((2, 2), np.inf)
                for _ in range(a.times):
                    for k, seconds in enumerate((1, a.seconds)):
                        for i, program in enumerate((a.old, a.new)):
                            least[k, i] = min(least[k, i], run(program, song, seconds, WAYS[way], out[i]))
                begin, play = least[0], np.maximum(least[1] - least[0], 1e-3) / (a.seconds - 1)
                shares[way].append((begin[1] / max(begin[0], 1e-3), play[1] / play[0]))
                print(f"{os.path.basename(song)[:32]:33}{way:9}{begin[0]:6.2f} ->{begin[1]:6.2f} s  {play[0]:8.3f} ->{play[1]:7.3f}   {same(*map(sound, out))}", flush=True)
    for way, all_ in shares.items():
        begin, play = np.exp(np.log(all_).mean(0))
        print(f"{way}: beginning takes {100 * begin:.0f} % of what it did and playing {100 * play:.0f} %, the mean of {len(all_)}")


if __name__ == "__main__":
    main()
