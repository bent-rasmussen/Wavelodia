"""what_to_test.py : how far a change reaches, and which tests it calls for. Nothing but Python and git is needed.

    python tools/what_to_test.py             what has changed since the tests last passed
    python tools/what_to_test.py --github    the same, and asks GitHub first what has passed there
    python tools/what_to_test.py A..B        what two commits differ in; A alone is from A up to the files as they are
    python tools/what_to_test.py --run       runs those tests too, and remembers it when they pass
    python tools/what_to_test.py --passed    remembers that all tests passed with the files as they are now

It reads which part of the program uses which. A change calls for the tests of the part itself and of those that use it,
and for exact.rs if it can be heard. What most of the program uses calls for all tests. Tests are left out on
purpose: GitHub runs all of them, on three systems, at each push to main. What passed is kept in target/tested.txt.
"""
import json, os, re, shlex, shutil, subprocess, sys, tempfile, time, urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KEPT = ROOT / "target" / "tested.txt"
RUNS = "https://api.github.com/repos/bent-rasmussen/Wavelodia/actions/workflows/test.yml/runs?branch=main&status=success&per_page=5"
WIDE = 9  # so many users, and the change reaches most of the program
ALL = "all"
TEST = re.compile(r"^#\[cfg\(test\)\]\s*\n(?:#\[.*\]\s*\n)*(?:pub(?:\(\w+\))? )?mod (\w+)( \{|;)", re.M)


def git(*args, env=None, ok=False):
    r = subprocess.run(["git", "-c", "core.quotepath=off", *args], cwd=ROOT, capture_output=True, env=env)
    if r.returncode and not ok:
        sys.exit(f"git {' '.join(args)}: {r.stderr.decode('utf-8', 'replace').strip()}")
    return "" if r.returncode else r.stdout.decode("utf-8", "replace")


def as_it_is():
    """The files as they lie here, new ones too, as a tree that git can compare. What is staged is not touched."""
    with tempfile.TemporaryDirectory() as d:
        index, own = Path(d) / "index", ROOT / git("rev-parse", "--git-path", "index").strip()
        if own.exists():
            shutil.copy(own, index)
        env = {**os.environ, "GIT_INDEX_FILE": str(index)}
        git("add", "-A", env=env)
        return git("write-tree", env=env).strip()


def contents(tree, names):
    """What is in these files, all asked for at once: to start git for each takes a minute."""
    asked = "".join(f"{tree}:{n}\n" for n in names).encode()
    got, out, at = {}, subprocess.run(["git", "cat-file", "--batch"], cwd=ROOT, input=asked, capture_output=True, check=True).stdout, 0
    for n in names:
        line = out.index(b"\n", at)
        size = int(out[at:line].split()[-1])
        got[n], at = out[line + 1:line + 1 + size].decode("utf-8", "replace").replace("\r\n", "\n"), line + size + 2
    return got


class Code:
    """The sources of one state: which modules there are, and which of them each one uses."""

    def __init__(self, tree):
        names = [n for n in git("ls-tree", "-r", "--name-only", tree, "src").split("\n") if n]
        self.text = contents(tree, [n for n in names if n.endswith(".rs")])
        self.only_tests = set()
        for n, t in self.text.items():
            folder = n[: -len("mod.rs")] if n.endswith("/mod.rs") else "src/" if n in ("src/lib.rs", "src/main.rs") else "src/gui/" if n == "src/gui/main.rs" else n[:-3] + "/"
            self.only_tests |= {f for m, end in TEST.findall(t) if end == ";" for f in (f"{folder}{m}.rs", f"{folder}{m}/mod.rs") if f in self.text}
        self.library = {n: t for n, t in self.text.items() if not n.startswith("src/gui/") and n != "src/main.rs"}
        self.at = {self.module(n): n for n in self.library}
        self.taken_in = {os.path.normpath(os.path.join(os.path.dirname(n), f)).replace("\\", "/"): n
                         for n, t in self.text.items() for f in re.findall(r"include(?:_str|_bytes)?!\(\"([^\"]+)\"\)", t)}
        self.in_window = {self.part(u) for n, t in self.text.items() if n.startswith("src/gui/") for u in self.uses(n, t) | self.uses(n, t, True)}
        self.users, self.testers = {}, {}
        for n, t in self.library.items():
            for who, tests in ((self.users, False), (self.testers, True)):
                for used in self.uses(n, t, tests):
                    if self.part(used) != self.part(n):
                        who.setdefault(self.part(used), set()).add(self.part(n))

    @staticmethod
    def module(name):
        m = name[len("src/"):-len(".rs")].split("/")
        return tuple([] if m == ["lib"] else m[:-1] if m[-1] == "mod" else m)

    @staticmethod
    def part(name):
        """What belongs together: a kind of file with all its sources, otherwise one source."""
        m = Code.module(name)
        return m[:2] if m[:1] == ("formats",) else m

    def uses(self, name, text, tests=False):
        """The sources that this one names, or those that its tests name."""
        outside, start = name.startswith("src/gui/"), self.tests_from(name, text)
        here = self.module(name) + (("tests",) if tests and start else ())
        text = re.sub(r"//.*|\"(?:\\.|[^\"\\])*\"", "", text[start:] if tests else text[:start])
        text = re.sub(r"\s*(::|[{},;])\s*", r"\1", text)
        found = set()

        def put(path):
            at = list(here)
            if path[0] == "wavelodia" or path[0] == "crate" and not outside:
                at, path = [], path[1:]
            elif outside:
                return
            elif path[0] in ("super", "self"):
                while path and path[0] in ("super", "self"):
                    at, path = (at[:-1] if path[0] == "super" else at), path[1:]
            elif tuple(at + path[:1]) not in self.at:
                return
            while path and tuple(at + path[:1]) in self.at:
                at, path = at + path[:1], path[1:]
            if tuple(at) in self.at:
                found.add(self.at[tuple(at)])

        def spread(before, rest):
            """use a::{b, c::{d, e}} names a::b, a::c::d and a::c::e."""
            i = word = 0
            while i < len(rest) and rest[i] != "}":
                m = re.compile(r"(?:\w+::)*(?:\w+|\*)?").match(rest, i)
                word, i = [w for w in m[0].split("::") if w and w != "*"], m.end()
                if i < len(rest) and rest[i] == "{":
                    i += 1 + spread(before + word, rest[i + 1:])
                elif before + word:
                    put(before + word)
                nearest = re.compile(r"[,}]").search(rest, i)
                i = nearest.start() if nearest else len(rest)
                if rest[i:i + 1] == ",":
                    i += 1
            return i + 1

        for m in re.finditer(r"\b(?:\w+::)+", text):
            path = m[0].split("::")[:-1]
            if text[m.end():m.end() + 1] == "{":
                spread(path, text[m.end() + 1:])
            else:
                after = re.match(r"\w+", text[m.end():])
                put(path + ([after[0]] if after else []))
        return found - {name}

    def tests_from(self, name, text):
        """Where the tests begin in a source."""
        if name in self.only_tests:
            return 0
        return next((m.start() for m in TEST.finditer(text) if m[2] == " {"), len(text))

    def first_test_line(self, name):
        text = self.text.get(name, "")
        return text.count("\n", 0, self.tests_from(name, text)) + 1

    def filter(self, part):
        """What to ask the tests for to get those of a part."""
        name = self.at.get(part, "")
        return "::".join(part) + ("::tests::" if name.endswith("/mod.rs") and part[0] != "formats" else "::")


def lines(base, tree, name):
    """The changed lines of a file: where they were and where they are, and what they say."""
    old, new, said = [], [], []
    for l in git("diff", "-U0", "--no-color", "--no-renames", "--no-ext-diff", base, tree, "--", name).split("\n"):
        if m := re.match(r"@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@", l):
            a, n, b, k = int(m[1]), int(m[2] or 1), int(m[3]), int(m[4] or 1)
            old, new = old + list(range(a, a + n)), new + list(range(b, b + k))
        elif new + old and l[:1] in "+-" and l:
            said.append(l[1:].strip())
    return old, new, said


class Plan:
    """What a change calls for."""

    def __init__(self, base, tree):
        self.rows, self.library, self.window, self.program, self.tools, self.hands = [], set(), False, False, False, []
        self.tree, self.base, self.code, self.before = tree, base, None, None
        for name in git("diff", "--name-only", "--no-renames", base, tree).split("\n"):
            if name:
                self.code = self.code or Code(tree)
                self.look(name)
        if ALL in self.library:
            self.library = {ALL}

    def by_hand(self, what):
        if what not in self.hands:
            self.hands.append(what)

    def everything(self, name, why):
        self.library.add(ALL)
        self.window = self.tools = True
        self.rows.append((name, why + ": all tests"))

    def look(self, name):
        code, row = self.code, lambda what: self.rows.append((name, what))
        # Some files are taken into a source when it is built, and count as that source.
        asked = name if name.startswith("testdata/") else code.taken_in.get(name, name)
        if name.startswith("src/") and name.endswith(".rs"):
            old, new, said = lines(self.base, self.tree, name)
            if said and all(not s or s.startswith("//") for s in said):
                return row("comments only: nothing")
            self.before = self.before or Code(self.base)
            only_tests = all(n >= c.first_test_line(name) for c, at in ((code, new), (self.before, old)) for n in at) and name in code.text
        if asked.startswith("src/gui/"):
            self.window = True
            if name.startswith("src/") and only_tests:
                return row("only tests of the window")
            self.by_hand("look at a picture of the window (--shot, see AGENTS.md)")
            row("the window: its tests, and a picture")
        elif asked == "src/main.rs":
            self.program = True
            self.by_hand("try what was changed on the command line")
            row("the program without a window: build it and try it")
        elif asked in ("src/lib.rs", "src/song.rs") or name in ("Cargo.toml", "Cargo.lock", "build.rs"):
            self.everything(name, "the whole program rests on it")
        elif asked.startswith("src/"):
            part = Code.part(asked)
            own = (code if part in code.at else self.before).filter(part)
            if only_tests:
                self.library.add(own)
                return row(f"only tests: {own}")
            self.tools |= any(re.match(r"pub (?!\()", s) for s in said)
            self.window |= part in code.in_window
            users = code.users.get(part, set()) | self.before.users.get(part, set())
            testers = code.testers.get(part, set())
            heard = part[0] in ("engine", "chips", "formats")
            if heard:
                self.by_hand("it may be heard: see \"A change to the sound\" in AGENTS.md")
            if len(users) >= WIDE:
                return self.everything(name, f"{len(users)} parts use it")
            self.library |= {own} | {code.filter(u) for u in users | testers if u in code.at} | ({"engine::exact::"} if heard else set())
            names = ["::".join(u) or "lib" for u in sorted(users | testers)] + ["the window"] * (part in code.in_window)
            row("its tests, and those of " + ", ".join(names) if names else "its tests")
        elif name.startswith("testdata/"):
            file = name.split("/")[-1]
            named = {code.filter(Code.part(n)) for n, t in code.library.items() if file in t}
            self.library |= named
            self.window |= any(file in t for n, t in code.text.items() if n.startswith("src/gui/"))
            row("the tests that name it" if named else "no test names it; those that go through the whole folder are left to GitHub")
        elif name.startswith("tools/") and name.endswith((".rs", "Cargo.toml")):
            self.tools = True
            self.by_hand("run the measuring program that was changed")
            row("a measuring program: build it, and run it")
        elif name.startswith("tools/") and not name.endswith((".md", ".txt")):
            self.by_hand("run the script that was changed")
            row("a script: run it")
        elif name.startswith((".github/", "scripts/", "packaging/", "native/")):
            row("building and packing: GitHub shows it")
        else:
            row("words: nothing")

    def commands(self):
        cargo = shlex.split(os.environ.get("CARGO", "cargo"))
        test = [*cargo, "test", "--release", "--locked"]
        if ALL in self.library:
            yield test
        else:
            if self.library:
                yield [*test, "--lib", "--", *sorted(self.library)]
            if self.window:
                yield [*test, "--bin", "wavelodia-gui"]
        if self.program:
            yield [*cargo, "build", "--release", "--locked", "--bin", "wavelodia"]
        if self.tools:
            yield [*cargo, "check", "--locked", "--workspace", "--all-targets"]


def kept():
    rows = [l.split("\t") for l in KEPT.read_text("utf-8").splitlines()] if KEPT.exists() else []
    return [r for r in rows if len(r) == 3 and git("rev-parse", "-q", "--verify", r[0] + "^{tree}", ok=True)]


def keep(tree, when, what):
    rows = [r for r in kept() if r[0] != tree][-11:] + [[tree, when, what]]
    KEPT.parent.mkdir(exist_ok=True)
    KEPT.write_text("".join("\t".join(r) + "\n" for r in rows), "utf-8")


def ask_github():
    """What has passed there. The trees are the same as here, also where the commits are not."""
    try:
        with urllib.request.urlopen(urllib.request.Request(RUNS, headers={"User-Agent": "what_to_test"}), timeout=10) as r:
            runs = json.load(r)["workflow_runs"]
    except (OSError, ValueError, KeyError) as e:
        return print(f"GitHub did not answer ({e}).")
    here = {r[0] for r in kept()}
    for r in reversed(runs):
        tree = r["head_commit"]["tree_id"]
        if re.fullmatch("[0-9a-f]{40}", tree) and tree not in here and git("cat-file", "-e", tree + "^{tree}", ok=True) is not None and git("rev-parse", "-q", "--verify", tree + "^{tree}", ok=True):
            keep(tree, r["updated_at"][:16].replace("T", " "), "all on GitHub")


def main():
    flags, rest = {a for a in sys.argv[1:] if a.startswith("--")}, [a for a in sys.argv[1:] if not a.startswith("--")]
    if flags - {"--github", "--run", "--passed"} or len(rest) > 1:
        sys.exit(__doc__)
    now = time.strftime("%Y-%m-%d %H:%M")
    if "--passed" in flags:
        keep(as_it_is(), now, "all")
        return print("Noted: all tests passed with the files as they are now.")
    if "--github" in flags:
        ask_github()
    passed = [] if rest else kept()
    if rest:
        base, dots, end = rest[0].partition("..")
        tree, since = (git("rev-parse", "--verify", (end or "HEAD") + "^{tree}").strip() if dots else as_it_is()), f"since {base}"
        plan = Plan(git("rev-parse", "--verify", base + "^{tree}").strip(), tree)
    elif passed:
        tree = as_it_is()
        # The one that is nearest, by how much of the code is another.
        near = lambda r: (len([n for n in git("diff", "--name-only", r[0], tree).split("\n") if n.startswith(("src/", "Cargo", "testdata/"))]), -passed.index(r))
        last = min(passed, key=near)
        plan, since = Plan(last[0], tree), f"since the tests passed, {last[1]} ({last[2]})"
    else:
        tree, head = as_it_is(), git("rev-parse", "HEAD^{tree}").strip()
        plan, since = (Plan(head, tree), "since the last commit") if head != tree else (Plan("HEAD~1", tree), "in the last commit")
        since += " (no run that passed is known here; try --github)"
    print(f"Changed {since}: {len(plan.rows)} file{'s' * (len(plan.rows) != 1)}")
    same = {}
    for name, what in plan.rows:
        same.setdefault(what, []).append(name)
    for what, names in same.items():
        print(f"  {names[0] if len(names) == 1 else ', '.join(names[:3]) + (f' and {len(names) - 3} more' if len(names) > 3 else '')}\n      {what}")
    todo = list(plan.commands())
    print("\nRun:" if todo else "\nNo tests are called for.")
    for c in todo:
        print("  " + shlex.join(c))
    if plan.hands:
        print("By hand:")
        for h in plan.hands:
            print("  " + h)
    if todo and ALL not in plan.library:
        print("GitHub runs all tests at the next push to main.")
    if "--run" in flags:
        for c in todo:
            print(f"\n{shlex.join(c)}", flush=True)
            if subprocess.run(c, cwd=ROOT).returncode:
                sys.exit("It failed.")
        if passed or ALL in plan.library:
            keep(tree, now, "all" if ALL in plan.library else "what the change called for")


if __name__ == "__main__":
    main()
