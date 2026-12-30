"""Makes a page to compare pairs of sounds by ear: two buttons that go from one to the other at the same place, a verdict, and a
field for notes at each pair. One file with the sounds inside, so it can be opened as it is and works without a network.

    listening_page.py PAIRS.json OUT.html

PAIRS.json:
    {"title": "Before and after", "intro": "What to listen for.",
     "names": ["Before", "After"], "verdicts": ["As good", "Better", "Worse"],
     "pairs": [{"no": 1, "name": "Bass", "about": "plays in 121 songs", "a": "01a.wav", "b": "01b.wav"}]}

Files are WAV with 16 bits, beside the JSON or with a whole path. Both of a pair have to be equally loud, for the louder one always
seems better; the page tells if they are not. All words on the page are from the JSON, but for those in WORDS, which can be given
there as well. Verdicts and notes stay in the browser until "Copy" takes them along.

Every page of ours for listening is made with this, so that whoever listens can say more than better or worse. "It is better, but
there is a tone on top of the tone" led to a fault that no verdict would have told of.

Never put a page with the music of others, or recordings of synthesizers, into the repository.
"""
import array, base64, html, json, math, os, sys, wave

WORDS = {"lang": "en", "notes": "Notes", "copy": "Copy my verdict", "copied": "Copied", "select": "Select and copy this:", "unnamed": "Untitled", "hint": "Space goes from one sound to the other while it plays."}
# Some programs open no larger page.
MOST = 20_000_000

PAGE = """<!doctype html><html lang="{lang}"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>{title}</title><style>
:root{{color-scheme:dark;--b:#14161b;--k:#1e2129;--l:#323743;--t:#e9e7e1;--q:#a3a7b3;--a:#e8a33d}}
*{{box-sizing:border-box}}
body{{margin:0;background:var(--b);color:var(--t);font:16px/1.45 system-ui,sans-serif}}
main{{max-width:900px;margin:0 auto;padding:32px 20px 80px}}
h1{{font-size:26px;margin:0 0 8px;text-wrap:balance}}
p{{margin:0 0 20px;color:var(--q);max-width:65ch}}
ol{{list-style:none;margin:0;padding:0}}
li{{display:grid;grid-template-columns:1fr auto auto;gap:10px 20px;align-items:center;padding:16px 0;border-top:1px solid var(--l)}}
.t span{{display:block;color:var(--q);font-size:14px}}
.s,.r{{display:flex}}
button{{font:inherit;color:var(--t);background:var(--k);border:1px solid var(--l);padding:8px 14px;cursor:pointer;margin-left:-1px}}
button:first-child{{border-radius:6px 0 0 6px}}
button:last-child{{border-radius:0 6px 6px 0}}
button:hover{{background:#2a2e39}}
button:active{{transform:translateY(1px)}}
button:focus-visible,textarea:focus-visible{{outline:2px solid var(--a);outline-offset:2px;z-index:1}}
.s .on{{background:var(--a);color:#1b1306;border-color:var(--a)}}
.r button{{font-size:14px;color:var(--q)}}
.r .on{{color:var(--t);background:#3a4050}}
textarea{{grid-column:1/-1;width:100%;font:inherit;font-size:15px;color:var(--t);background:var(--k);border:1px solid var(--l);border-radius:6px;padding:7px 11px;resize:vertical;field-sizing:content;min-height:38px}}
textarea::placeholder{{color:var(--q)}}
#out{{margin-top:28px;display:flex;gap:14px;align-items:center;flex-wrap:wrap}}
#out button{{border-radius:6px}}
#out span{{color:var(--q)}}
#out textarea{{display:none;height:220px}}
@media(max-width:720px){{li{{grid-template-columns:1fr}}}}
</style><main><h1>{title}</h1><p>{intro}</p><p>{hint}</p><ol>{rows}</ol><div id="out"><button>{copy}</button><span role="status"></span><textarea readonly></textarea></div></main>
<script>
const SOUNDS={sounds},WORDS={words},KEY={key};
let playing=null,made={{}},last=null;
const sound=(i,v)=>made[i+v]??=new Audio(URL.createObjectURL(new Blob([Uint8Array.from(atob(SOUNDS[i+v]),c=>c.charCodeAt(0))],{{type:'audio/wav'}})));
const show=()=>document.querySelectorAll('.s button').forEach(b=>{{const on=!!playing&&playing.i===b.closest('li').dataset.i&&playing.v===b.dataset.v;b.classList.toggle('on',on);b.setAttribute('aria-pressed',on)}});
function play(i,v){{
  const old=playing;let at=0;
  if(old){{const a=sound(old.i,old.v);if(old.i===i&&!a.ended)at=a.currentTime;a.pause();if(old.i===i&&old.v===v){{playing=null;show();return}}}}
  const a=sound(i,v);a.currentTime=at;a.onended=()=>{{if(playing&&playing.i===i&&playing.v===v){{playing=null;show()}}}};
  playing=last={{i,v}};a.play();show();
}}
let kept={{}};try{{kept=JSON.parse(localStorage.getItem(KEY))||{{}}}}catch{{}}
const keep=()=>{{try{{localStorage.setItem(KEY,JSON.stringify(kept))}}catch{{}}}};
document.querySelectorAll('li').forEach(li=>{{
  const i=li.dataset.i,mine=kept[i]??={{}},note=li.querySelector('textarea'),verdicts=[...li.querySelectorAll('.r button')];
  const mark=()=>verdicts.forEach(b=>{{const on=b.dataset.r===mine.r;b.classList.toggle('on',on);b.setAttribute('aria-pressed',on)}});
  li.querySelectorAll('.s button').forEach(b=>b.onclick=()=>play(i,b.dataset.v));
  verdicts.forEach(b=>b.onclick=()=>{{mine.r=mine.r===b.dataset.r?undefined:b.dataset.r;mark();keep()}});
  note.value=mine.n||'';note.oninput=()=>{{mine.n=note.value;keep()}};mark();
}});
addEventListener('keydown',e=>{{if(e.code==='Space'&&last&&!e.target.closest('textarea')){{e.preventDefault();const now=playing||last;play(now.i,playing?(now.v==='a'?'b':'a'):now.v)}}}});
document.querySelector('#out button').onclick=async()=>{{
  const text=[...document.querySelectorAll('li')].map(li=>{{const m=kept[li.dataset.i]||{{}},n=(m.n||'').trim().replace(/\\s*\\n\\s*/g,' / ');return m.r||n?li.querySelector('b').textContent+': '+[m.r,n].filter(Boolean).join('. '):''}}).filter(Boolean).join('\\n');
  const said=document.querySelector('#out span'),box=document.querySelector('#out textarea');
  try{{await navigator.clipboard.writeText(text);said.textContent=WORDS.copied}}catch{{box.value=text;box.style.display='block';box.select();said.textContent=WORDS.select}}
}};
</script></html>
"""


def read(path):
    """A sound for the page, with one channel if both sides are the same, and how strong it is in dB."""
    with wave.open(path) as w:
        channels, wide, rate, n = w.getnchannels(), w.getsampwidth(), w.getframerate(), w.getnframes()
        if wide != 2:
            sys.exit(f"{path}: has {8 * wide} bits, and must have 16")
        x = array.array("h", w.readframes(n))
    if sys.byteorder == "big":
        x.byteswap()
    if channels == 2 and x[::2] == x[1::2]:
        x, channels = x[::2], 1
    strong = 10 * math.log10(sum(v * v for v in x) / max(len(x), 1) / 2**30 + 1e-12)
    if sys.byteorder == "big":
        x.byteswap()
    data = x.tobytes()
    head = b"RIFF" + (36 + len(data)).to_bytes(4, "little") + b"WAVEfmt " + (16).to_bytes(4, "little") + b"".join(v.to_bytes(k, "little") for v, k in ((1, 2), (channels, 2), (rate, 4), (rate * 2 * channels, 4), (2 * channels, 2), (16, 2)))
    return base64.b64encode(head + b"data" + len(data).to_bytes(4, "little") + data).decode(), strong


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    with open(sys.argv[1], encoding="utf-8") as f:
        what = json.load(f)
    folder, words, say = os.path.dirname(os.path.abspath(sys.argv[1])), {**WORDS, **what.get("words", {})}, html.escape
    names, verdicts, sounds, rows = what.get("names", ["A", "B"]), what.get("verdicts", ["As good", "Better", "Worse"]), {}, []
    for n, pair in enumerate(what["pairs"], 1):
        no, strong = str(pair.get("no", n)), []
        if no + "a" in sounds:
            sys.exit(f"two pairs have the number {no}")
        for v in "ab":
            sounds[no + v], s = read(os.path.join(folder, pair[v]))
            strong.append(s)
        if abs(strong[0] - strong[1]) > 1.5:
            print(f"NOTE: {no} {pair.get('name', '')}: the second is {strong[1] - strong[0]:+.1f} dB against the first")
        name = f"{no}. {pair.get('name') or words['unnamed']}"
        choose = lambda kind, mark, of: f'<div class="{kind}" role="group">' + "".join(f'<button data-{mark}="{say(k)}">{say(t)}</button>' for k, t in of) + "</div>"
        rows.append(f'<li data-i="{say(no)}"><div class="t"><b>{say(name)}</b><span>{say(pair.get("about", ""))}</span></div>' + choose("s", "v", zip("ab", names)) + choose("r", "r", ((v, v) for v in verdicts)) + f'<textarea rows="1" placeholder="{say(words["notes"])}" aria-label="{say(words["notes"])}: {say(name)}"></textarea></li>')
    script = lambda v: json.dumps(v, ensure_ascii=False).replace("<", "\\u003c")
    # What was written about another page, or about these numbers when they had other sounds, does not come back.
    key = "listening:" + format(sum(int.from_bytes(s[-60:].encode(), "big") for s in sounds.values()) % 2**64, "x")
    page = PAGE.format(title=say(what.get("title", "Two sounds")), intro=say(what.get("intro", "")), rows="".join(rows), sounds=script(sounds), words=script(words), key=script(key), **{k: say(words[k]) for k in ("lang", "copy", "hint")})
    with open(sys.argv[2], "w", encoding="utf-8", newline="\n") as f:
        f.write(page)
    size = len(page.encode())
    print(f"{len(rows)} pairs, {size / 1e6:.1f} MB" + (": some programs open no more than 20" if size > MOST else ""))


if __name__ == "__main__":
    main()
