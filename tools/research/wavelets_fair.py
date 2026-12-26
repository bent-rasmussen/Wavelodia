# The same model of the odds, with different building blocks for what is not smooth.
# usage: wavelets_fair.py wavelets_curves.py [32 64]
import os, sys, numpy as np
os.environ['OMP_NUM_THREADS'] = '1'
src = open(sys.argv[1]).read().split("rng = ")[0]; exec(src)
G = (np.arange(FINE) + .5) / FINE; KM = 1024; kk = np.arange(1, KM + 1); LSB2 = (1/128)**2 / 12
PR = [p / p.sum() for p in [kk ** (-2. * m) for m in (1, 1.5, 2, 2.5, 3, 4, 6)] + [np.exp(-2*a*kk) / kk**2 for a in (.1, .2, .4, .8)]]
FILT = {'haar': [1, 1], 'd4': [.6830127, 1.1830127, .3169873, -.1830127], 'd8': [.32580343,1.01094572,.8922014,-.03957503,-.26450717,.0436163,.0465036,-.01498699]}
def mother(name, per):  # one wavelet, `per` of them to the cycle, on the fine grid
    h = np.array(FILT[name]); h = h / np.sqrt(2) / np.linalg.norm(h / np.sqrt(2)); g = h[::-1] * (-1.) ** np.arange(len(h))
    a = np.zeros(per); a[0] = 1; up = lambda a, f: sum(np.roll(np.kron(a, [1, 0]), i) * v for i, v in enumerate(f))
    a = up(a, g)
    while len(a) < FINE: a = up(a, h)
    return a / np.abs(a).max()
def saw(kink): return 8*(G*(1-G)/2 - 1/12) if kink else .5 - G
def blocks(kind, n):  # fine-grid shapes, all shifts; grid shapes sit half a slot in, so whole-slot shifts are exact
    st = FINE // n; out = []
    if kind == 'breaks': out = [np.roll(saw(False), i*st) for i in range(n)] + [np.roll(saw(True), i*st//2) for i in range(2*n)]
    else:
        for nm in kind.split('+'):
            for j in range(int(np.log2(n)) + 1):
                m = mother(nm, 2**j); out += [np.roll(m, i*st//2) for i in range(2*n)] if nm != 'haar' else [np.roll(m, i*st) for i in range(n)]
    return np.array(out).T
def at(F, n): st = FINE // n; i = np.arange(n)*st + st//2; return (F[i] + F[i - 1]) / 2 
def edgeat(F, n): return at(F, n)
def solve(q, F, base, most=12, doubt=3.):
    n = len(q); B = at(F, n); chosen = []; var = q.var() + 1e-12; t = ph(n); lagc = np.cos(2*np.pi*np.outer(np.arange(n)/n, kk)); idx = (np.arange(n)[:, None] - np.arange(n)) % n
    K0s = [(lagc @ p)[idx] for p in PR]; one = np.ones((n, 1)); W = 4.
    def fit(ch, near=None):
        U = np.hstack([B[:, ch], one]); J = U @ U.T * W + np.eye(n) * LSB2; best = None
        for i, K0 in enumerate(K0s if base else K0s[:1]):
            for s in ((var * 10. ** np.arange(-5, 1.01, .5) if near is None else near * 10. ** np.arange(-1.5, .51, .5)) if base else [1e-9]):
                try: L = np.linalg.cholesky(K0 * s + J)
                except np.linalg.LinAlgError: continue
                a = np.linalg.solve(L, q); ev = -.5*a@a - np.log(np.diag(L)).sum()
                if best is None or ev > best[0]: best = (ev, i, s, L)
        return best
    f = fit(chosen)
    while len(chosen) < most:
        L = f[3]; Z = np.linalg.solve(L, B); a = np.linalg.solve(L, q); g = (Z*Z).sum(0); r = Z.T @ a
        gain = .5 * (r*r / (1/W + g) - np.log1p(W*g)); gain[chosen] = -1e9; c = chosen + [int(np.argmax(gain))]
        new = fit(c, f[2])
        if new[0] < f[0] + doubt + np.log(F.shape[1]): break
        chosen, f = c, new
    ev, i, s, L = f; a = np.linalg.solve(L.T, np.linalg.solve(L, q)); Y = np.zeros(FINE//2+1, complex)
    Y[1:] = (np.exp(-2j*np.pi*np.outer(kk, t)) @ a * PR[i] * s)[:FINE//2] * np.exp(2j*np.pi*kk[:FINE//2]*G[0]) * FINE / 2
    U = np.hstack([B[:, chosen], one]); return np.fft.irfft(Y, FINE) + np.hstack([F[:, chosen], np.ones((FINE, 1))]) @ (U.T @ a) * W, len(chosen)
M = {'fft + breaks (ours)': ('breaks', 1), 'fft alone': ('breaks', 1, 0), 'haar alone': ('haar', 0, 32), 'd4 alone': ('d4', 0, 32), 'd8 alone': ('d8', 0, 32), 'fft + haar': ('haar', 1), 'fft + d4': ('d4', 1), 'fft + haar+d8': ('haar+d8', 1)}
only = sys.argv[2:]; W10 = dict(W); W10['pulse'] = lambda p: np.where(p < .13, 1., -.4)
for n in (32, 64):
    for name, m in M.items():
        if only and str(n) not in only: continue
        F = blocks(m[0], n); E = []; row = []
        for f in W10.values():
            e = []
            for amp in (.8,):
                t = f(ph(FINE)) * amp; q = np.clip(np.round(f(ph(n)) * amp * 128), -128, 127) / 128
                y, c = solve(q, F, m[1], *(m[2:3])); e.append(err(t, y, n))
            row.append(np.mean(e, 0)); 
        print(f'{n:3} {name:22} mean {np.mean(row,0)[0]:6.1f} {np.mean(row,0)[1]:6.1f} |', ' '.join(f'{v[0]:.0f}/{v[1]:.0f}' for v in row), flush=True)
print(' '.join(W10))
