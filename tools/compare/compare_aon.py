"""Compares Art of Noise registers with a UADE dump, tick by tick.

usage: compare_aon.py OURS UADE   (path stems; see tools/src/bin/dump_aon.rs)
"""
import sys
import numpy as np

t = np.fromfile(sys.argv[1] + ".aticks", "<u4").reshape(-1, 9).astype(np.int64)
regs = np.fromfile(sys.argv[2] + ".regs", "<u2").reshape(-1, 4, 2).astype(int)
clock, ours = t[:, 0] / 80, t[:, 1:].reshape(-1, 4, 2)
span = np.append(np.diff(clock), np.diff(clock)[-1])
scores = []
for off in np.arange(-2700, 4500, 40):
    at = (clock + span / 2 + off).astype(int)[:400]
    ok = (at >= 0) & (at < len(regs))
    scores.append(((regs[at[ok]] == ours[:400][ok]).mean(), off))
# Many offsets fit equally well; the middle one is the true start.
top = [off for score, off in scores if score == max(scores)[0]]
off = top[len(top) // 2]
at = (clock + span / 2 + off).astype(int)
ok = (at >= 0) & (at < len(regs))
r, o = regs[at[ok]], ours[ok]
# A silent voice's period does not matter.
same_p = (r[:, :, 0] == o[:, :, 0]) | ((r[:, :, 1] == 0) & (o[:, :, 1] == 0))
same_v = r[:, :, 1] == o[:, :, 1]
print(f"{len(r)} ticks, offset {off:.0f} frames; period equal {same_p.mean():.2%}, volume equal {same_v.mean():.2%}")
for k, c in np.argwhere(~(same_p & same_v))[:int(sys.argv[3]) if len(sys.argv) > 3 else 4]:
    print(f"  tick {k} voice {c}: uade {r[k, c]} ours {o[k, c]}")
