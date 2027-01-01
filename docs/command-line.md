# Command line

`wavelodia` plays, saves and compares songs without the window:

```
wavelodia play    song.it
wavelodia play    song.ahx --preset warm-tape
wavelodia render  song.aon --out song.flac --rate 96000
wavelodia render  song.ml  --mode original --amiga a500 --out song.wav
wavelodia compare song.xm  --out folder        all three modes, equally loud
wavelodia voices  song.xm  --out folder        every voice by itself, each as loud as in the song
```

Run `wavelodia` on its own to see every option.

## Opening the window with a song or a folder

```
wavelodia-gui  D:\music  best.m3u8           both, side by side
wavelodia-gui  best.m3u8  --song 12          song number 12 in the list
wavelodia-gui  D:\music  --song "space deb"  by name, or part of it
wavelodia-gui  song.ahx  --tune 2            the second tune in a song
wavelodia-gui  best.m3u8  --no-play          opens it without playing
wavelodia-gui  --play                        carries on where you stopped
```

If you don't give it a folder or a playlist, it opens the ones you had last time.
