"""Fetches whole formats from Modland, for checking the players against real songs.

usage: fetch_modland.py LIST OUT FORMAT...
  LIST: allmods.txt from https://ftp.modland.com/allmods.zip
  OUT:  a folder outside this repository. The songs belong to their authors and are not ours to pass on.

Can be stopped and started again: files that are there with the right size are skipped.
"""
import http.client
import os
import re
import sys
import threading
import time
from urllib.parse import quote

HOST, THREADS = "ftp.modland.com", 3
listing, out, formats = sys.argv[1], os.path.abspath(sys.argv[2]), sys.argv[3:]

def local(path):
    # Windows does not allow these, nor names that end in a dot or a space.
    parts = [re.sub(r'[<>:"|?*\\\x00-\x1f]', "_", p) for p in path.split("/")]
    parts = [p[:-1] + "_" if p[-1:] in (".", " ") else p for p in parts]
    return ("\\\\?\\" if os.name == "nt" else "") + os.path.join(out, *parts)

files = {}
for line in open(listing, encoding="utf8", errors="surrogateescape"):
    size, _, path = line.rstrip("\n").partition("\t")
    files.setdefault(path.split("/")[0], []).append((int(size), path))
todo, taken = [], {}
for f in formats:
    if f not in files: sys.exit(f"no format called {f!r}")
    for size, path in files[f]:
        to = local(path)
        # Names that differ only in case would overwrite each other.
        n = taken[to.lower()] = taken.get(to.lower(), 0) + 1
        if n > 1: to += f"~{n}"
        if not (os.path.exists(to) and os.path.getsize(to) == size): todo.append((size, path, to))
print(f"{len(todo)} files, {sum(t[0] for t in todo) / 1e6:.1f} MB to fetch", flush=True)
lock, bad, done, start = threading.Lock(), [], [0, 0], time.time()

def work():
    link = None
    while True:
        with lock:
            if not todo: return
            size, path, to = todo.pop(0)
        for attempt in range(4):
            try:
                link = link or http.client.HTTPSConnection(HOST, timeout=60)
                link.request("GET", "/pub/modules/" + quote(path.encode("utf8", "surrogateescape")), headers={"User-Agent": "modland-fetch/1.0"})
                r = link.getresponse(); data = r.read()
                if r.status != 200: raise OSError(f"status {r.status}")
                os.makedirs(os.path.dirname(to), exist_ok=True)
                with open(to, "wb") as f: f.write(data)
                note = None if len(data) == size else f"{len(data)} bytes, listed as {size}"
                break
            except (OSError, http.client.HTTPException) as e:
                note = str(e) or type(e).__name__
                if link: link.close()
                link = None
                if "404" in note: break
                time.sleep(2 ** attempt)
        with lock:
            if note: bad.append(f"{path}: {note}")
            done[0] += 1; done[1] += size
            if done[0] % 250 == 0: print(f"{done[0]} files, {done[1] / 1e6:.0f} MB, {time.time() - start:.0f} s, {len(bad)} bad", flush=True)

threads = [threading.Thread(target=work) for _ in range(THREADS)]
for t in threads: t.start()
for t in threads: t.join()
print(f"done: {done[0]} files, {done[1] / 1e6:.1f} MB in {time.time() - start:.0f} s")
print("\n".join(bad))
