"""Our copy of Art of Noise's mixer for eight voices against the original on an emulated Amiga.

usage: compare_aon_mix.py OURS UADE [SHOW]
  OURS: tools/src/bin/mix.rs SONG OURS SECONDS $(seq 0 100 31900), one file for each start
  UADE: a dump of four channels with a value for every 80 clocks

The mixer fills buffers of 128 samples whenever the chip asks, and songs move on in between, so where the
first buffer lies decides which samples a tick reaches. That is chance on an Amiga, and differs between
channels. The best start is found, and then every buffer has to be the same.
"""
import glob
import sys
import numpy as np

SIZE = 128
ours = {int(f.split(".")[-2]): np.fromfile(f, "i1").reshape(-1, 4).astype(np.int16) for f in glob.glob(glob.escape(sys.argv[1]) + ".*.mix")}
show = int(sys.argv[3]) if len(sys.argv) > 3 else 0
dump = np.fromfile(sys.argv[2] + ".f32", "<f4").reshape(-1, 4)
k = np.arange(len(dump) * 80 // 250 - 1)
amiga = np.round(dump[-(-(k * 250) // 80)] * 256).astype(np.int16)
for c in range(4):
    rows = []
    windows = np.lib.stride_tricks.sliding_window_view(amiga[:60000, c], SIZE)
    for start, a in sorted(ours.items()):
        a = a[:len(a) // SIZE * SIZE, c].reshape(-1, SIZE)
        busy = np.argsort([-len(set(v.tolist())) for v in a[:300]], kind="stable")[:4]
        for i in busy:
            for at in np.flatnonzero((windows[:, ::9] == a[i][::9]).all(1))[:4]:
                off = at - i * SIZE
                if off < 0: continue
                n = min(len(a), (len(amiga) - off) // SIZE)
                e = a[:n] == amiga[off:off + n * SIZE, c].reshape(-1, SIZE)
                rows.append((e.all(1).mean(), e.mean(), start, off))
    if not rows:
        print(f"channel {c}: nothing alike"); continue
    _, _, start, off = max(rows)
    a = ours[start]; n = min(len(a), len(amiga) - off) // SIZE
    y = amiga[off:off + n * SIZE, c].reshape(-1, SIZE)
    # What our mixer makes if ticks fall a little earlier or later.
    near = [ours[s][:len(a) // SIZE * SIZE, c].reshape(-1, SIZE) for s in sorted(ours, key=lambda s: abs(s - start)) if abs(s - start) <= 8000]
    m = min(map(len, near)); x = near[0]
    kinds, slip, slips = {}, 0, 0
    for i in range(n):
        if i and (y[i] == y[i - 1]).all() and not (i + slip < m and (x[i + slip] == y[i]).all()):
            # The chip played it once more, and the buffer after it was filled in the meantime, or was not.
            kinds.setdefault("the old buffer again", []).append(i); continue
        def same(v, d): return 0 <= i + slip + d < m and (v[i + slip + d] == y[i]).all()
        if same(x, 0): kinds.setdefault("", []).append(i); continue
        d = next((d for d in (-1, 1, -2, 2) if same(x, d) and len(set(y[i].tolist())) > 1), None)
        if d is not None:
            slip += d; slips += 1; kinds.setdefault("", []).append(i); continue
        if any(same(v, d) for v in near for d in (0, -1, 1)): why = "a tick fell on the other side of the buffer"
        elif i > 1 and 0 <= i + slip < m and all(p == q or p == r for p, q, r in zip(y[i], x[i + slip], y[i - 2])): why = "still being filled when played"
        else: why = "different"
        kinds.setdefault(why, []).append(i)
    good = len(kinds.pop("", []))
    print(f"channel {c}: start {start}, {n} buffers, {good / n:.2%} the same, {slips} slips; " + ", ".join(f"{k}: {len(v)}" for k, v in kinds.items()))
    for i in kinds.get("different", [])[:show]:
        if i + slip < m:
            best = min(near, key=lambda v: (v[i + slip] != y[i]).sum())[i + slip]
            d = np.flatnonzero(best != y[i]); print(f"    buffer {i}: {len(d)} samples from {d[0]}, ours {best[d[0]:d[0] + 12].tolist()} amiga {y[i][d[0]:d[0] + 12].tolist()}")
