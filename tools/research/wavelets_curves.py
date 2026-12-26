# Guess the curve behind a short 8-bit cycle: today's redraw against the smoothest curve that fits.
import numpy as np
FINE = 2048
def edges(x):
    s = np.roll(x, -1) - x; a = np.abs(s); r = lambda k: np.roll(a, -k)
    around = np.maximum(np.maximum(r(-1), r(1)), np.minimum(r(-2), r(2)))
    return (a > .12) & (a > 3 * around)
def draw(x, e):
    n = len(x); t = (np.arange(FINE) + .5) / FINE * n - .5; i = np.floor(t).astype(int); f = t - i
    nx, pv = np.roll(x, -1), np.roll(x, 1); pe = np.roll(e, 1)
    tan = np.where(~pe & ~e, (nx - pv) / 2, np.where(pe & ~e, nx - x, np.where(~pe & e, x - pv, 0)))
    i %= n; j = (i + 1) % n; a, b, ta, tb = x[i], x[j], tan[i], tan[j]
    c = a*(2*f**3-3*f*f+1) + ta*(f**3-2*f*f+f) + b*(3*f*f-2*f**3) + tb*(f**3-f*f)
    return np.where(e[i], np.where(f < .5, a + ta*f, b - tb*(1-f)), c)
def smooth(q, e, order, it=1500, box=1/256):
    # least sum of squared differences of this order, never across an edge, within the rounding
    n = len(q); D = np.eye(n)
    for _ in range(order): D = np.roll(D, -1, 0) - D
    ok = np.array([not any(e[(i + k) % n] for k in range(order)) for i in range(n)])
    A = D[ok].T @ D[ok]
    if not ok.any(): return q
    # accelerated projected gradient
    L = np.linalg.eigvalsh(A)[-1]; x = z = q; t = 1
    for _ in range(it):
        y = np.clip(z - A @ z / L, q - box, q + box); u = (1 + np.sqrt(1 + 4*t*t)) / 2
        z = y + (t - 1) / u * (y - x); x, t = y, u
    return x
def band(x, n):  # band-limited drawing (sinc)
    X = np.fft.rfft(x); k = np.arange(len(X)); X = X * np.exp(-1j*np.pi*k/n); X[-1] = 0 if n % 2 == 0 else X[-1]
    Y = np.zeros(FINE//2+1, complex); Y[:len(X)] = X * np.exp(1j*np.pi*k/FINE); return np.fft.irfft(Y, FINE) * FINE / n
ph = lambda m: (np.arange(m) + .5) / m
def reso(p, h, r): 
    k = np.arange(1, 200); g = 1 / np.sqrt((1 - (k/h)**2)**2 + (k/h/r)**2); a = np.arctan2(-k/h/r, 1-(k/h)**2)
    return sum(g[i]/k[i]*np.sin(2*np.pi*k[i]*p + a[i]) for i in range(199)) * .4
W = {'sine': lambda p: np.sin(2*np.pi*p), 'triangle': lambda p: 1-4*np.abs(p-.5), 'saw': lambda p: 2*p-1, 'square': lambda p: np.where(p < .5, 1., -1.),
 'fm': lambda p: np.sin(2*np.pi*p + 1.5*np.sin(4*np.pi*p)), 'organ': lambda p: .5*np.sin(2*np.pi*p)+.3*np.sin(4*np.pi*p)+.2*np.sin(6*np.pi*p),
 'soft saw': lambda p: reso(p, 3, .7), 'resonant': lambda p: reso(p, 5, 3), 'half sine': lambda p: np.maximum(np.sin(2*np.pi*p), 0)*2-1}
def err(t, y, n):  # error in dB under the tone: heard harmonics below the table's own top, and above it
    T, Y = np.abs(np.fft.rfft(t))[1:], np.abs(np.fft.rfft(y))[1:]; s = np.sum(T**2); d = (T - Y)**2; c = n // 2
    return [10*np.log10(np.sum(v)/s + 1e-12) for v in (d[:c-1], d[c-1:])]
rng = np.random.default_rng(1); sizes = (32, 64, 128); meth = ['now', 'sinc', 'smooth2', 'smooth3', 'smooth4']
sumt = {m: [] for m in meth}
for name, f in W.items():
    for n in sizes:
        E = {m: [] for m in meth}
        for amp in (.93, .71, .33):
            t = f(ph(FINE)) * amp; q = np.clip(np.round(f(ph(n)) * amp * 128), -128, 127) / 128; e = edges(q)
            Y = {'now': draw(q, e), 'sinc': band(q, n)}
            for o in (2, 3, 4): Y[f'smooth{o}'] = draw(smooth(q, e, o), e)
            for m in meth: E[m].append(err(t, Y[m], n))
        print(f'{name:10}{n:4}', '  '.join('%s %6.1f %6.1f' % ((m,) + tuple(np.mean(E[m], 0))) for m in meth))
        for m in meth: sumt[m].append(np.mean(E[m], 0))
print('mean', '  '.join('%s %6.1f %6.1f' % ((m,) + tuple(np.mean(sumt[m], 0))) for m in meth))
