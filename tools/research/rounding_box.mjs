// Two cheap ideas for the rounding noise of 8-bit samples, held against the truth (docs/research-noise.md and
// docs/research-dequantization.md). A sound of 16 bits is made into an 8-bit sample at a quarter of its rate and cleaned:
//   1. other lengths of window than the 512 points of src/engine/restore.rs, and the mean of three of them
//   2. "the box": what comes out is put back within half a step of the number that the sample had
// The cleaning is written after `enhance` in src/engine/restore.rs, without the new treble. If that changes, this must too.
// usage: deno run --allow-read tools/research/rounding_box.mjs [DIR]     (also runs with node; DIR has 16-bit WAVs at 44.1 kHz
//        or more, and is C:/Windows/Media if left out)
import fs from "node:fs";

const { PI, sin, cos, max, min } = Math;
const STEP = 1 / 128;

function wav(path) {
  const b = fs.readFileSync(path);
  let channels, rate, bits;
  for (let at = 12; at + 8 <= b.length;) {
    const id = b.toString("latin1", at, at + 4), len = b.readUInt32LE(at + 4);
    if (id === "fmt ") [channels, rate, bits] = [b.readUInt16LE(at + 10), b.readUInt32LE(at + 12), b.readUInt16LE(at + 22)];
    if (id === "data") {
      if (bits !== 16 || rate < 44100) return null;
      const x = new Float64Array(Math.floor(min(len, b.length - at - 8) / 2 / channels));
      for (let i = 0; i < x.length; i++) for (let c = 0; c < channels; c++) x[i] += b.readInt16LE(at + 8 + 2 * (i * channels + c)) / channels / 32768;
      return x;
    }
    at += 8 + len + (len & 1);
  }
  return null;
}

function quarter(x) {
  const reach = 128, h = [];
  for (let i = -reach; i <= reach; i++) h.push((i ? sin(PI * 0.225 * i) / (PI * i) : 0.225) * (0.5 + 0.5 * cos(PI * i / reach)));
  const sum = h.reduce((a, v) => a + v);
  return Float64Array.from({ length: Math.floor(x.length / 4) }, (_, k) => h.reduce((a, v, i) => a + v * (x[k * 4 + i - reach] ?? 0), 0) / sum);
}

function fft(re, im, back) {
  const n = re.length;
  for (let i = 1, j = 0; i < n; i++) {
    let bit = n >> 1;
    for (; j & bit; bit >>= 1) j ^= bit;
    j ^= bit;
    if (i < j) [re[i], re[j], im[i], im[j]] = [re[j], re[i], im[j], im[i]];
  }
  for (let len = 2; len <= n; len <<= 1) {
    for (let k = 0; k < len / 2; k++) {
      const a = 2 * PI * k / len * (back ? 1 : -1), c = cos(a), s = sin(a);
      for (let i = k; i < n; i += len) {
        const j = i + len / 2, r = re[j] * c - im[j] * s, m = re[j] * s + im[j] * c;
        [re[j], im[j], re[i], im[i]] = [re[i] - r, im[i] - m, re[i] + r, im[i] + m];
      }
    }
  }
}

function clean(x, n) {
  const half = n / 2, near = Math.round(14 * n / 512);
  const w = Float64Array.from({ length: n }, (_, i) => sin(PI * (i + 0.5) / n) ** 2);
  const noise = STEP ** 2 / 12 * w.reduce((a, v) => a + v * v, 0);
  const out = new Float64Array(x.length + 2 * n), before = new Float64Array(half + 1), region = new Float64Array(half + 1);
  for (let at = 0; at < x.length + n; at += n / 4) {
    const re = Float64Array.from({ length: n }, (_, i) => (x[at + i - n] ?? 0) * w[i]), im = new Float64Array(n);
    fft(re, im, false);
    const power = Float64Array.from({ length: half + 1 }, (_, k) => (re[k] ** 2 + im[k] ** 2) / noise);
    const sums = new Float64Array(half + 2);
    power.forEach((p, k) => sums[k + 1] = sums[k] + p);
    const mean = (k, reach) => {
      const lo = max(0, k - reach), hi = min(half + 1, k + reach + 1);
      return (sums[hi] - sums[lo]) / (hi - lo);
    };
    for (let k = 0; k <= half; k++) {
      const now = mean(k, near);
      region[k] = max(now, region[k] * 0.6 + now * 0.4);
      const music = max(0.94 * before[k] + 0.06 * (power[k] - 1), mean(k, 2) - 2.5, 0);
      const gain = max(music / (1 + music) * min(1, max(0, (region[k] - 1.3) / 1.7)), 0.02);
      before[k] = gain * gain * power[k];
      re[k] *= gain;
      im[k] *= gain;
      if (k && k < half) [re[n - k], im[n - k]] = [re[k], -im[k]];
    }
    fft(re, im, true);
    for (let i = 0; i < n; i++) out[at + i] += re[i] / n * w[i] / 1.5;
  }
  return out.subarray(n, n + x.length);
}

const box = (y, sample) => y.map((v, i) => min(sample[i] + STEP / 2, max(sample[i] - STEP / 2, v)));
const snr = (truth, y) => {
  let sound = 0, error = 0;
  truth.forEach((v, i) => { sound += v * v; error += (v - y[i]) ** 2; });
  return 10 * Math.log10(sound / error);
};

const dir = process.argv[2] ?? "C:/Windows/Media";
const all = {};
const seen = new Set();
for (const file of fs.readdirSync(dir).filter((f) => /\.wav$/i.test(f)).sort()) {
  const x = wav(`${dir}/${file}`);
  if (!x) continue;
  let truth = quarter(x).subarray(0, 60000);
  const peak = truth.reduce((a, v) => max(a, Math.abs(v)), 0);
  if (truth.length < 4000 || peak < 0.01) continue;
  truth = truth.map((v) => v / peak * 0.95);
  const rounded = truth.map((v) => Math.round(v / STEP) * STEP);
  const [a, b, c] = [256, 512, 1024].map((n) => clean(rounded, n));
  const mean = a.map((v, i) => (v + b[i] + c[i]) / 3);
  // A sample whose maker cut the bits off instead of rounding: the box is then half a step wrong.
  const cut = truth.map((v) => Math.floor(v / STEP) * STEP), cutClean = clean(cut, 512);
  const row = {
    "as it is": snr(truth, rounded), "128": snr(truth, clean(rounded, 128)), "256": snr(truth, a), "512 (today)": snr(truth, b), "1024": snr(truth, c),
    "2048": snr(truth, clean(rounded, 2048)), "mean of 256, 512, 1024": snr(truth, mean), "512 + box": snr(truth, box(b, rounded)), "mean + box": snr(truth, box(mean, rounded)),
    "1024 + box": snr(truth, box(c, rounded)), "cut off: 512": snr(truth, cutClean), "cut off: 512 + wrong box": snr(truth, box(cutClean, cut)),
  };
  const key = Object.values(row).join();
  if (seen.has(key)) continue; // the same sound under two names
  seen.add(key);
  for (const [name, v] of Object.entries(row)) (all[name] ??= []).push(v);
}
const count = seen.size, today = all["512 (today)"];
console.log(`${count} sounds. Signal to noise in dB: the mean; then against today: the worst, the middle one, the best`);
for (const [name, v] of Object.entries(all)) {
  const against = name.startsWith("cut") ? all["cut off: 512"] : today;
  const d = v.map((s, i) => s - against[i]).sort((a, b) => a - b);
  console.log(name.padEnd(26), (v.reduce((a, b) => a + b) / count).toFixed(2).padStart(6), "  ", [d[0], d[count >> 1], d[count - 1]].map((v) => v.toFixed(2).padStart(6)).join(" "));
}
