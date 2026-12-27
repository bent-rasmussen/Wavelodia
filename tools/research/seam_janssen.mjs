// Janssen's method on the seam of a loop, held against the truth (docs/research-clicks-and-gaps.md). A made-up loop of 2000
// points, six overtones and a little hiss, goes round three times; the points around the middle seam are taken away and guessed.
// usage: deno run tools/research/seam_janssen.mjs     (also runs with node)
const LOOP = 2000;
let seed = 1;
const random = () => (seed = seed * 16807 % 2147483647) / 2147483647 - 0.5;
const hiss = Array.from({ length: LOOP }, () => random() * 0.01);
const sound = Array.from({ length: 3 * LOOP }, (_, n) =>
  hiss[n % LOOP] + 0.3 * [3, 6, 9, 17, 34, 51].reduce((s, h, i) => s + Math.sin(2 * Math.PI * h * n / LOOP + i) / (i + 1), 0));

/** How each point follows from the `p` before it (Levinson and Durbin). */
function model(x, p) {
  const r = Array.from({ length: p + 1 }, (_, l) => { let s = 0; for (let i = l; i < x.length; i++) s += x[i] * x[i - l]; return s; });
  r[0] *= 1 + 1e-9;
  let a = [1], left = r[0];
  for (let m = 1; m <= p; m++) {
    const k = -a.reduce((s, v, i) => s + v * r[m - i], 0) / left;
    const longer = [...a, 0];
    a = longer.map((v, i) => v + k * longer[m - i]);
    left *= 1 - k * k;
  }
  return a;
}

function solve(a, b) {
  const n = b.length, m = a.map((row, i) => [...row, b[i]]);
  for (let i = 0; i < n; i++) {
    let best = i;
    for (let j = i; j < n; j++) if (Math.abs(m[j][i]) > Math.abs(m[best][i])) best = j;
    [m[i], m[best]] = [m[best], m[i]];
    for (let j = i + 1; j < n; j++) { const f = m[j][i] / m[i][i]; for (let k = i; k <= n; k++) m[j][k] -= f * m[i][k]; }
  }
  const x = Array(n);
  for (let i = n - 1; i >= 0; i--) { let s = m[i][n]; for (let k = i + 1; k < n; k++) s -= m[i][k] * x[k]; x[i] = s / m[i][i]; }
  return x;
}

console.log("signal to noise in the gap, dB, after five rounds");
for (const gap of [16, 32, 48]) for (const p of [32, 64, 128]) {
  const x = [...sound], at = 2 * LOOP - gap / 2;
  x.fill(0, at, at + gap);
  for (let round = 0; round < 5; round++) {
    const a = model(x, p);
    const b = a.map((_, l) => { let s = 0; for (let i = 0; i + l <= p; i++) s += a[i] * a[i + l]; return s; });
    const places = Array.from({ length: gap }, (_, i) => at + i);
    const known = places.map((i) => { let s = 0; for (let l = -p; l <= p; l++) if (i + l < at || i + l >= at + gap) s -= b[Math.abs(l)] * x[i + l]; return s; });
    solve(places.map((i) => places.map((j) => b[Math.abs(i - j)] ?? 0)), known).forEach((v, i) => x[at + i] = v);
  }
  let whole = 0, error = 0;
  for (let i = at; i < at + gap; i++) { whole += sound[i] ** 2; error += (x[i] - sound[i]) ** 2; }
  console.log(`gap ${gap}, p = ${String(p).padEnd(3)}  ${(10 * Math.log10(whole / error)).toFixed(1)}`);
}
