"""How far our Original is from the emulated Amiga, voice by voice, as sound.

usage: compare_sound.py OURS UADE [SECONDS]   (from tools/src/bin/voices.rs, and a UADE dump of four channels)

The middle of each tick is laid over the Amiga's at the best place, to a fraction of a sample, and
what is left after taking one from the other is the error. Below 16 kHz, both before the filters of the output.
"""
import sys
import numpy as np

HZ, CLOCK, STEP = 48000, 3546895, 8
seconds = float(sys.argv[3]) if len(sys.argv) > 3 else 8
a = np.fromfile(sys.argv[1] + ".f32", "<f4").reshape(-1, 4).astype(float)[:int(seconds * HZ)]
b = np.fromfile(sys.argv[2] + ".f32", "<f4", count=4 * int((seconds + 1) * CLOCK / STEP)).reshape(-1, 4).astype(float)
# The dump has a value for every 8 clocks, so what lies above our hearing is kept apart. Bring it to our rate.
def spectrum(x, hz, n):
    size = int(round(n * hz / HZ)); x = np.pad(x, (0, max(0, size - len(x))))[:size]
    f = np.fft.rfft(x); at = np.arange(len(f)) * (hz / size)
    shape = np.clip((18000 - at) / 2000, 0, 1)
    return f * shape, at, size
n = len(a) + HZ // 2
out = np.zeros((n, 4)); ours = np.zeros((n, 4))
for c in range(4):
    f, at, size = spectrum(b[:, c], CLOCK / STEP, n)
    f = f / np.sinc(at / (CLOCK / STEP)) * np.exp(1j * np.pi * at / (CLOCK / STEP))
    g = np.zeros(n // 2 + 1, complex); g[:min(len(f), len(g))] = f[:len(g)]
    out[:, c] = np.fft.irfft(g, n) * n / size
    f, at, size = spectrum(a[:, c], HZ, n); ours[:, c] = np.fft.irfft(f, n)
FINE, N = 16, 512
# Inside the ticks: what a tick changes comes a little later or earlier on the Amiga, and Art of Noise
# starts its notes a third of the way in.
starts = np.r_[0, np.cumsum(np.fromfile(sys.argv[1] + ".ticks", "<u4").astype(int))]
for c in range(4):
    f = np.fft.rfft(out[:, c]); fine = np.fft.irfft(np.r_[f, np.zeros(n * FINE // 2 + 1 - len(f))], n * FINE) * FINE
    rows = []
    # A slow wave can be far away: periods change a little later on the Amiga, and the phase goes with them.
    for i in starts[(starts > 4000) & (starts < len(a) - 4000)] + 420:
        x = ours[i:i + N, c]
        if x.std() < 2e-3: continue
        lo = i - 3000 if i > 3000 else 0
        y = out[lo:i + N + 3000, c]
        if len(y) < N + 100: continue
        r = np.fft.irfft(np.fft.rfft(y, 8192) * np.conj(np.fft.rfft(x, 8192)), 8192)[:len(y) - N + 1]
        e = np.r_[0, np.cumsum(y ** 2)]; e = e[N:] - e[:-N]
        best = None
        # The dump is half as loud as we are. The level may not be fitted: it has to be right.
        for k in np.argsort(-4 * r + 4 * e)[:4]:
            for q in range(-FINE, FINE + 1):
                at = (lo + int(k)) * FINE + q
                if at < 0: continue
                d = ((x - 2 * fine[at:at + N * FINE:FINE]) ** 2).sum()
                if best is None or d < best[0]: best = (d, at / FINE - i)
        rows.append((10 * np.log10(best[0] / (x ** 2).sum() + 1e-12), best[1], i))
    if not rows: continue
    r = np.array(rows)
    q = np.quantile(r[:, 0], [.1, .25, .5, .75, .9])
    print(f"voice {c}: {len(r)} stretches, error dB at 10/25/50/75/90 %: {' '.join(f'{v:.1f}' for v in q)}; late {np.median(r[:, 1]):.1f}")
    for q in sorted(rows)[::-1][:int(sys.argv[4]) if len(sys.argv) > 4 else 0]: print("    %.1f dB, late %.1f at %.3f s" % (q[0], q[1], q[2] / HZ))
