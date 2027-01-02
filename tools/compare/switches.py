"""The switches of Enhanced as they are called on the command line, for the tools that hold one build against another.

Six of them had other names before 2 January 2027. A new program takes both. For an older one `known` says them as it knows them, or it
would play without them, and that would look like a change to the sound.
"""
import functools, hashlib, re, subprocess

SWITCHES = "balance movement varied-hits early-reflections distant-echoes ringing-drums full-tails full-peaks fixed-places click-free-loops flowing-loops less-hiss steady-hiss true-tuning rebuilt-synths fuller-synths stereo-synths stereo-samples treble".split()
BEFORE = {"early-reflections": "placed-echoes", "distant-echoes": "written-echoes", "click-free-loops": "clean-loops", "steady-hiss": "fresh-hiss", "stereo-synths": "separate-voices", "stereo-samples": "both-sides"}


@functools.lru_cache(None)
def knows(program):
    """The options that it knows, and who it is."""
    r = subprocess.run([program, "--help"], capture_output=True, text=True, encoding="utf-8", errors="replace")
    return set(re.findall(r"--[a-z-]+", r.stdout + r.stderr)), hashlib.sha256(open(program, "rb").read()).hexdigest()


def known(program, flags):
    """`flags`, which are options each with its value, in the words of that program."""
    options = knows(program)[0]
    before = lambda f: "--" + BEFORE.get(f[2:], "")
    return [before(f) if i % 2 == 0 and f not in options and before(f) in options else f for i, f in enumerate(flags)]
