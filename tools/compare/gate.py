"""What every new build has to pass before anybody hears it. It runs the same comparisons on the same songs each time, in the same order.

Each fault that a listener found had been missed for a reason of the same kind: the right tool was there and nobody ran it, or not on
such a song, or not at the beginning of it, or not with everything on. So nothing here is left to choose.

    gate.py NEW --old OLD --music FOLDER [--songs tools/compare/gate-songs.tsv] [--reasons tools/compare/gate-reasons.tsv]
            [--keep FOLDER] [--out FOLDER] [--seconds 30] [--jobs 2] [--changed clean] [--headphones]

NEW and OLD are the command line programs, built here with the same compiler. OLD is the last one that was good. FOLDER is where the
music is. The songs are found in it by their fingerprints, for they are not in the repository (a few of our own are, in testdata), and those
that are missing are told of.

    1  the measures find faults that are known to be there, and nothing where nothing is
    2  Original and Clean are the same as before, bit for bit
    3  each voice by itself, with every switch on and the knobs up: nothing missing against Clean and against OLD, over the whole piece
       and in its first 6 seconds, and nothing far too strong
    4  the whole song as it is at first and with everything on, against OLD: no clicks, ticks, leaps, false tones, wrong pitch or time

What is found has to stand in gate-reasons.tsv, or the build has not passed. A line there says for one song, voice and band how many dB it
may be at most, and why. It is no list of what to overlook: "why" has to tell what takes it and what it is good for. What has become
better than its line says is told too, so that the line can be mended. It says 1 to whoever started it if anything is left.

A fault that somebody hears is a hole in this. So the song goes into gate-songs.tsv, and it is seen that the gate finds the fault in the
build that had it, before it is mended.
Needs numpy. Everything that was measured with an older build is kept in --keep, so that only NEW has to be played.
"""
import argparse, csv, hashlib, os, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
HERE = os.path.dirname(os.path.abspath(__file__))


def fingerprint(path):
    with open(path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()[:16]


def rows(path):
    with open(path, encoding="utf-8", newline="") as f:
        return list(csv.DictReader((l for l in f if l.strip() and not l.startswith("#")), delimiter="\t"))


def found_in(folder, songs):
    """Where each of the songs is, by what is in the file. Names are looked at first, for that is quick."""
    wanted, sizes = {s["fingerprint"]: s for s in songs}, {int(s["bytes"]) for s in songs}
    there = {}
    for d, _, files in os.walk(folder):
        for f in files:
            path = os.path.join(d, f)
            if os.path.getsize(path) in sizes:
                mark = fingerprint(path)
                if mark in wanted:
                    there.setdefault(mark, path)
    return there


def sound(path):
    with open(path, "rb") as f:
        b = f.read()
    i = b.index(b"data") + 4
    return hashlib.sha256(b[i + 4:i + 4 + int.from_bytes(b[i:i + 4], "little")]).hexdigest()


def same(programs, song, mode, seconds):
    with tempfile.TemporaryDirectory() as d:
        marks = []
        for n, p in enumerate(programs):
            out = os.path.join(d, f"{n}.wav")
            r = subprocess.run([p, "render", song, "--mode", mode, "--quality", "live", "--seconds", str(seconds), "--out", out], capture_output=True, text=True, encoding="utf-8", errors="replace")
            marks.append(sound(out) if r.returncode == 0 else r.stderr.strip()[:200])
        return marks[0] == marks[1]


def run(name, *args):
    r = subprocess.run([sys.executable, os.path.join(HERE, name), *map(str, args)], capture_output=True, text=True, encoding="utf-8", errors="replace")
    return r.returncode, r.stdout + r.stderr


def main():
    for s in (sys.stdout, sys.stderr):
        s.reconfigure(encoding="utf-8", errors="replace")
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("new")
    p.add_argument("--old", required=True)
    p.add_argument("--music", required=True)
    p.add_argument("--songs", default=os.path.join(HERE, "gate-songs.tsv"))
    p.add_argument("--reasons", default=os.path.join(HERE, "gate-reasons.tsv"))
    p.add_argument("--keep", default=os.path.join(tempfile.gettempdir(), "wavelodia-gate"))
    p.add_argument("--out", default=os.path.join(tempfile.gettempdir(), "wavelodia-gate"), help="where the reports of the tools are left")
    p.add_argument("--seconds", type=int, default=30)
    p.add_argument("--jobs", type=int, default=2)
    p.add_argument("--changed", default="", help="modes that were meant to change, such as clean")
    p.add_argument("--headphones", action="store_true")
    a = p.parse_args()
    a.new, a.old = os.path.abspath(a.new), os.path.abspath(a.old)
    os.makedirs(a.out, exist_ok=True)
    songs = rows(a.songs)
    there = {**found_in(os.path.join(HERE, "../../testdata"), songs), **found_in(a.music, songs)}
    missing = [s["title"] for s in songs if s["fingerprint"] not in there]
    paths = {there[s["fingerprint"]]: s for s in songs if s["fingerprint"] in there}
    print(f"{len(paths)} of {len(songs)} songs" + (f"; missing: {', '.join(missing)}" if missing else ""), flush=True)
    faults = []

    def told(step, good, text):
        print(f"{'passed' if good else 'FAILED'}  {step}: {text}", flush=True)
        if not good:
            faults.append(step)

    proven = [run("each_voice.py", "--prove"), run("compare_builds.py", "--prove", a.new, os.path.join(HERE, "../../testdata/stereo.it"))]
    told("the measures", not any(c for c, _ in proven), "find what is known to be there" if not any(c for c, _ in proven) else "\n".join(t for c, t in proven if c))

    modes = [m for m in ("original", "clean") if m not in a.changed]
    with ThreadPoolExecutor(a.jobs * 2) as pool:
        jobs = [(s, m, pool.submit(same, (a.old, a.new), s, m, a.seconds)) for s in paths for m in modes]
        other = [f"{paths[s]['title']} in {m}" for s, m, j in jobs if not j.result()]
    told("Original and Clean", not other, ", ".join(other) + " changed" if other else f"{' and '.join(modes)} are the same bit for bit")

    listed = os.path.join(a.out, "songs.txt")
    with open(listed, "w", encoding="utf-8") as f:
        f.write("\n".join(paths))
    reasons = {(r["fingerprint"], r["voice"], r["against"], r["band"], r["kind"]): r for r in rows(a.reasons)}
    findings = os.path.join(a.out, "findings.tsv")
    c, text = run("each_voice.py", a.new, listed, "--against", a.old, "--seconds", a.seconds, "--jobs", a.jobs, "--keep", a.keep, "--findings", findings, "--table", os.path.join(a.out, "voices.tsv"), *(["--headphones"] if a.headphones else []))
    with open(os.path.join(a.out, "each_voice.txt"), "w", encoding="utf-8") as f:
        f.write(text)
    new, better, used = [], [], set()
    with open(findings, encoding="utf-8") as f:
        for song, voice, against, band, kind, much, heard in csv.reader(f, delimiter="\t"):
            key = (paths[song]["fingerprint"], voice, against, band, kind)
            # What is said of a band holds for the beginning too.
            r = reasons.get(key) or (reasons.get((*key[:4], "less")) if kind == "start" else None)
            used.add(key)
            if r is None or abs(float(much)) > abs(float(r["dB"])) + 0.3:
                new.append((min(0.0, -abs(float(much))) * 10 ** (float(heard) / 20), f"{paths[song]['title']}, voice {voice}: {float(much):+.1f} dB {kind} from {band} Hz against {against}, {heard} dB in the song" + (f"; allowed are {r['dB']}" if r else "")))
            elif abs(float(much)) < abs(float(r["dB"])) - 1:
                better.append(f"{paths[song]['title']}, voice {voice}, {band} Hz: {much}, and {r['dB']} are allowed")
    better += [f"{r['title']}, voice {r['voice']}, {r['band']} Hz: nothing is left of {r['dB']}" for k, r in reasons.items() if k not in used and k[0] in there and r["against"] == "Clean"]
    failed = re.findall(r"^.+: failed, .+$", text, re.M) + ([text[-800:]] if "Traceback" in text else [])
    told("each voice", not new and not failed, "\n    ".join([f"{len(new)} findings without a reason", *(t for _, t in sorted(new)[:60]), *failed]) if new or failed else "nothing that has no reason")
    if better:
        print("  better than before, so these lines can be mended:\n    " + "\n    ".join(better[:30]))

    c, text = run("compare_builds.py", a.old, a.new, listed, "--ways", "enhanced,all", "--seconds", a.seconds, "--jobs", a.jobs, "--faults", "--show", 12)
    with open(os.path.join(a.out, "compare_builds.txt"), "w", encoding="utf-8") as f:
        f.write(text)
    told("clicks, ticks and false tones", not c, "see compare_builds.txt" if c else "none that was not there before")
    print(f"The reports are in {a.out}. " + (f"It has not passed: {', '.join(faults)}." if faults else "It has passed."))
    sys.exit(bool(faults))


if __name__ == "__main__":
    main()
