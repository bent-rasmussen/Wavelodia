"""Can the notes tell which of them were cut off for want of a voice?

Songs with many voices are squeezed into four, as somebody would have had to on an Amiga. There the answer is known: a
note was forced to stop if it goes on in the song as it was. Then a rule only gets to see the four
voices, and has to say which notes should ring on. Three ways of squeezing, since nobody knows how a composer did it:
  frugal    a new note takes a free voice if there is one, and otherwise the softest
  tidy      each instrument has a voice of its own, which it shares with others, even when another voice is free
  merged    each channel of the song has one
usage: squeeze.py DUMP_TRACKER SECONDS SONG...    needs numpy"""
import collections, os, re, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
import numpy as np

PATH = r"Path \{ sample: (\d+), around: (\w+), begin: (\d+), end: (\d+) \}"
LINE = re.compile(r"\s*([\d.]+)\s+(\d+) ch\s+(\d+) (start|     )( stop)? " + PATH + r" at\s+([\d.]+)( back)?\s+([\d.]+) Hz, ([\d.]+) x \[([-\d.e]+), ([-\d.e]+)\]")
FADES = 1e9, 1.0, 0.2
SOUNDS, SILENT = 0.1, 0.03  # against the loudest moment of any voice: a note worth keeping, and nothing


class Note:
    def __init__(s, start, sample, path, channel):
        s.start, s.sample, s.path, s.channel, s.level, s.volume, s.at, s.hz = start, sample, path, channel, [], [], [], []

    def now(s, t):
        return s.level[t - s.start] if 0 <= t - s.start < len(s.level) else 0.0

    end = property(lambda s: s.start + len(s.level))


def read(tool, song, seconds):
    out = subprocess.run([tool, song, str(seconds), "voices", "0", "loud"], capture_output=True, text=True, encoding="utf-8", errors="replace", check=True).stdout
    loud, notes, slots, times = {}, [], {}, []
    for line in out.splitlines()[1:]:
        if line.startswith("Path"):
            head, tail = line.split("}: ")
            loud[re.match(PATH, head + "}").groups()] = np.array(tail.split(), float)
            continue
        m = LINE.match(line)
        if not m:
            continue
        time, slot, channel, start, _, *path, at, _, hz, volume, left, right = m.groups()
        if not times or time != times[-1]:
            times.append(time)
        t, path = len(times) - 1, tuple(path)
        n = slots.get(slot)
        if n is None or start == "start" or n.end != t or n.sample != path[0]:
            n = slots[slot] = Note(t, path[0], path, int(channel))
            notes.append(n)
        curve = loud[path]
        v = float(volume) * np.hypot(float(left), float(right)) / 2**0.5
        n.level.append(v * curve[min(int(float(at)) // 256, len(curve) - 1)])
        n.volume.append(v), n.at.append(float(at)), n.hz.append(float(hz))
    top = max(max(n.level) for n in notes)
    for n in notes:
        n.level = [v / top for v in n.level]
    times = np.array(times, float)
    return [n for n in notes if max(n.level[:8]) > SILENT], loud, top, float(np.median(np.diff(times)))


def homes(notes, key):
    """Which of four voices everybody with the same key shares, so that they are in each other's way as little as can be."""
    sounds = collections.defaultdict(set)
    for n in notes:
        sounds[key(n)].update(n.start + i for i, v in enumerate(n.level) if v > SILENT)
    voices, home = [collections.Counter() for _ in range(4)], {}
    for k in sorted(sounds, key=lambda k: -len(sounds[k])):
        home[k] = min(range(4), key=lambda v: (sum(voices[v][t] for t in sounds[k]), sum(voices[v].values())))
        voices[home[k]].update(sounds[k])
    return home


def squeeze(notes, way):
    """Every cut: the old note, the new one, when, and whether another voice was free."""
    key = (lambda n: n.sample) if way == "tidy" else (lambda n: n.channel)
    home = homes(notes, key) if way != "frugal" else None
    voice, kept, cuts, at = [None] * 4, [], [], collections.defaultdict(list)
    for n in notes:
        at[n.start].append(n)
    for t in sorted(at):
        taken, found = set(), []
        before = [v.now(t - 1) if v else 0.0 for v in voice]
        now = [v.now(t) if v else 0.0 for v in voice]
        for n in sorted(at[t], key=lambda n: -max(n.level[:8])):
            left = [k for k in range(4) if k not in taken]
            if not left:
                continue
            # The note that this one ended in the song itself is where it goes first.
            own = [k for k in left if voice[k] and voice[k].channel == n.channel and voice[k].end == t]
            if home:
                k = home[key(n)]
                if k in taken:
                    continue
            elif own:
                k = own[0]
            else:
                k = min(left, key=lambda k: (now[k] > SILENT, now[k] if now[k] > SILENT else 0, not (voice[k] and voice[k].sample == n.sample)))
            if now[k] > 2 * max(n.level[:8]):
                continue  # too soft to be worth it
            taken.add(k)
            if voice[k] and before[k] > SOUNDS:
                found.append((voice[k], n))
            voice[k] = n
            kept.append((n, k))
        free = any((voice[k].now(t) if voice[k] else 0.0) < SILENT for k in range(4))
        cuts += [(old, new, t, free) for old, new in found]
    return kept, cuts


def judge(song, tool, seconds):
    notes, loud, top, tick = read(tool, song, seconds)
    rows = {}
    for way in ("frugal", "tidy", "merged"):
        kept, cuts = squeeze(notes, way)
        # How far each note got in the four voices, which is all that the rule may know.
        last, far, reached = {}, collections.Counter(), collections.defaultdict(list)
        for n, k in kept:
            if k in last:
                o = last[k]
                reached[o.sample].append(o.at[min(n.start, o.end) - 1 - o.start] - o.at[0])
            last[k] = n
        for o in last.values():
            reached[o.sample].append(o.at[-1] - o.at[0])
        far = {k: max(v) for k, v in reached.items()}
        rows[way] = []
        for old, new, t, free in cuts:
            i = t - old.start
            real = sum(v > SILENT for v in old.level[i:]) * tick
            # What it would be if it rang on by itself, as far as the sample goes.
            i = min(i, len(old.level)) - 1
            curve, volume = loud[old.path], old.volume[i] / top
            ring = [volume * curve[p] for p in ((old.at[i] + np.arange(1, int(1.5 / tick)) * old.hz[i] * tick) // 256).astype(int) if p < len(curve)]
            # Fading by itself as well, 20 dB in so many seconds: how much of the sound is right, and how much is not.
            part = [[sum((v * 10 ** (-a * tick / f)) ** 2 for a, v in enumerate(ring) if (old.now(t + a) > SILENT) == is_right) for is_right in (True, False)] for f in FADES]
            plays, gone = reached[old.sample], old.at[i] - old.at[0]
            down = min(old.volume[:i + 1]) < 0.9 * max(old.volume[:i + 1]) and old.volume[i] < 0.9 * max(old.volume[:i + 1])
            rows[way].append(dict(forced=real > 0.06, real=real, other=old.sample != new.sample, free=free, looped=old.path[1] != "Not", down=down,
                                  far=far[old.sample] > 1.5 * (old.at[i] - old.at[0]), ring=sum(v > SILENT for v in ring) * tick, part=part,
                                  further=np.mean([p > 1.2 * gone + 64 for p in plays]), level=old.level[i], new=max(new.level[:8])))
    return os.path.basename(song), len(notes), rows


def other(c):
    return not c["down"] and not c["looped"] and c["other"]


RULES = {
    "every cut": lambda c: True,
    "another instrument, not looped": other,
    "+ rang longer, no free voice": lambda c: other(c) and c["far"] and not c["free"],
    "or + 0.1 s left to hear": lambda c: other(c) and c["ring"] > 0.1,
    "   + a third of its plays longer": lambda c: other(c) and c["ring"] > 0.1 and c["further"] > 0.33,
    "   + the new note is softer": lambda c: other(c) and c["ring"] > 0.1 and c["further"] > 0.33 and c["new"] < c["level"],
}

if __name__ == "__main__":
    tool, seconds, songs = os.path.abspath(sys.argv[1]), float(sys.argv[2]), sys.argv[3:]
    with ThreadPoolExecutor(3) as pool:
        done = list(pool.map(lambda s: judge(s, tool, seconds), songs))
    for name, n, rows in done:
        print(f"{name[:36]:38}{n:5} notes" + "".join(f"   {w}: {len(r):4} cuts, {100 * np.mean([c['forced'] for c in r]) if r else 0:3.0f} % forced" for w, r in rows.items()))
    pct = lambda v: f"{100 * np.nanmedian(v):4.0f} %"
    for way in ("frugal", "tidy", "merged"):
        some = [r[way] for _, _, r in done if len(r[way]) >= 20]
        print(f"\n{way}, middle of {len(some)} songs             chosen are forced   forced are found   of those not looped   wrong sound, if it fades in: never, 1 s, 0.2 s")
        for name, rule in RULES.items():
            hit, got, got2, sound = [], [], [], []
            for r in some:
                chosen, forced = [c for c in r if rule(c)], [c for c in r if c["forced"]]
                hit.append(np.mean([c["forced"] for c in chosen]) if len(chosen) >= 5 else np.nan)
                got.append(np.mean([rule(c) for c in forced]) if len(forced) >= 5 else np.nan)
                short = [c for c in forced if not c["looped"]]
                got2.append(np.mean([rule(c) for c in short]) if len(short) >= 5 else np.nan)
                a = np.sum([c["part"] for c in chosen], 0) if chosen else np.zeros((len(FADES), 2))
                sound.append([w / (r + w) if r + w else np.nan for r, w in a])
            print(f"  {name:32}{pct(hit):>14}{pct(got):>19}{pct(got2):>20}" + "".join(f"{pct([s[f] for s in sound]):>12}" for f in range(len(FADES))))
