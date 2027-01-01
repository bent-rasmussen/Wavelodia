"""Many songs against the original players, several at once and only when nobody else wants the processor.

usage: compare_many.py KIND SOURCE SECONDS WORKERS SONGS OUT
KIND is it, xm or s3m, with SOURCE the folder of it2play, ft2play or st3play, or mod, with SOURCE the program that dumps
what UADE plays (see tools/README.md). MODs with more than four voices are played by FastTracker 2: take xm for them.
SONGS is a file with a path in each line. OUT gets a line for each song, and a run that was stopped goes on where it ends.
Do not stop it with a time limit: songs that are being played then look as if the original had crashed.
"""
import ctypes, multiprocessing as mp, os, subprocess, sys, tempfile, time
import numpy as np
from ours import program

RATE, TICK, STEP = 44336, 70940 / 80, 10

def idle():
    if os.name == "nt": ctypes.windll.kernel32.SetPriorityClass(ctypes.c_void_p(-1), 0x40)
    else: os.nice(19)

def amiga(dumper, seconds, song, folder):
    """Pitch and volume of each voice, every ten frames. UADE and we may be a third of a tick apart."""
    u, x = os.path.join(folder, "u"), os.path.join(folder, "x")
    # Without this it picks the player that fits; with one that is forced, tempo and pitch may be wrong.
    env = {k: v for k, v in os.environ.items() if k != "PLAYER"}
    r = subprocess.run([dumper, song, u, str((seconds + 2) * RATE), "mod.a"], capture_output=True, text=True, errors="replace", env=env, timeout=300)
    if r.returncode: return "the original refuses it: " + r.stderr.strip()[-120:].replace("\n", " ")
    r = subprocess.run([program("dump_chip"), song, x, str(seconds * RATE)], capture_output=True, text=True, errors="replace", timeout=300)
    if r.returncode: return "WE FAILED: " + r.stderr.strip()[-120:].replace("\n", " ")
    theirs, ours = (np.fromfile(p + ".regs", "<u2").reshape(-1, 4, 2).astype(np.int32) for p in (u, x))
    # We count the periods of songs from a PC in quarters. One beside is then allowed, for they are rounded.
    pc = r.stderr.startswith("MOD,")
    if pc: ours[:, :, 0] = (ours[:, :, 0] + 2) // 4
    for a in (ours, theirs): a[:, :, 0] = np.maximum(a[:, :, 0], 113)
    sounds = lambda a: int(np.argmax((a[:, :, 1] > 0).any(axis=1)))
    def alike(k):
        a = ours[:12 * RATE:101]; at = k + np.arange(len(a)) * 101; ok = (at >= 0) & (at < len(theirs))
        return (a[ok] == theirs[at[ok]]).mean() if ok.sum() > 200 else 0
    start = max((sounds(theirs) - sounds(ours) + t * 222 for t in range(-32, 33)), key=alike)
    start = max(range(start - 300, start + 301, 20), key=alike)
    n = min(len(ours), len(theirs) - start - 400); a = ours[:n:STEP]; at = start + np.arange(len(a)) * STEP
    same = np.zeros(a.shape, bool); there = lambda j: theirs[np.clip(at + j, 0, len(theirs) - 1)]
    for j in range(-300, 301, 20): same |= abs(a - there(j)) <= [pc, 0]
    # The pitch of what nobody hears does not matter.
    same[:, :, 0] |= (a[:, :, 1] == 0) & (there(0)[:, :, 1] == 0)
    out = f"pitch {same[:, :, 0].mean():.3%} volume {same[:, :, 1].mean():.3%}"; last, show = {}, 3
    for f, v, k in np.argwhere(~same) * [STEP, 1, 1]:
        if show and f > last.get((v, k), -9000) + 2 * TICK:
            out += f" | {f / RATE:.2f}s voice {v + 1} {('period', 'volume')[k]} {ours[f, v, k]} for {theirs[min(start + f, len(theirs) - 1), v, k]}"; show -= 1
        last[v, k] = f
    return out

def judge(kind, source, seconds):
    from functools import partial
    import importlib
    if kind == "mod": return partial(amiga, source, seconds)
    if kind == "s3m":
        import compare_s3m as c
        o = partial(c.Played, c.build(source), card=-1, mend=31)
        return lambda song, folder: c.compare(o, song, seconds, folder)
    from compare_it import compare
    c = importlib.import_module("compare_" + kind); u = c.build(source)
    return lambda song, folder: compare(partial(c.original, u), song, seconds, folder)

def work(kind, source, seconds, ask, tell):
    idle(); f = judge(kind, source, seconds)
    while (song := ask.get()) is not None:
        tell.put((None, song))
        # A folder for each song, so that nothing is left of the one before.
        with tempfile.TemporaryDirectory() as folder:
            try: r = f(song, folder)
            except Exception as e: r = "ERROR " + repr(e)[:200]
        tell.put((song, r))

def main():
    if len(sys.argv) != 7: sys.exit(__doc__)
    kind, source, seconds, n, songs, out = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4]), sys.argv[5], sys.argv[6]
    done = {l.split("\t")[0] for l in open(out, encoding="utf-8")} if os.path.exists(out) else set()
    todo = [s for s in open(songs, encoding="utf-8").read().splitlines() if s and s not in done]
    o = open(out, "a", encoding="utf-8")
    def write(song, r): o.write(f"{song}\t{r}\n"); o.flush()
    def start():
        a, b = mp.Queue(), mp.Queue(); p = mp.Process(target=work, args=(kind, source, seconds, a, b), daemon=True); p.start()
        return [p, a, b, None, 0.0]
    all = [start() for _ in range(n)]
    while todo or any(w[3] for w in all):
        for i, w in enumerate(all):
            if w[3] is None and todo: w[3], w[4] = todo.pop(0), time.time(); w[1].put(w[3])
            while not w[2].empty():
                s, r = w[2].get()
                if s is None: w[4] = time.time()
                else: write(s, r); w[3] = None
            # The original players read wherever a damaged song tells them to.
            if w[3] and (not w[0].is_alive() or time.time() - w[4] > 300):
                write(w[3], "TOO LONG" if w[0].is_alive() else "THE ORIGINAL CRASHES"); w[0].kill(); all[i] = start()
        time.sleep(0.05)
    for w in all: w[1].put(None)

if __name__ == "__main__": main()
