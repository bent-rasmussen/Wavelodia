# Working on it

Agents, and anybody who is new, find in [AGENTS.md](AGENTS.md) what one trips over.

Bug reports are most useful with the song, or where to find it, and what the original player does with it.

## The code

| Folder | What is in it |
|---|---|
| `src/formats/` | One folder for each format: reading the file, and what the original player did. `audio.rs` reads recordings |
| `src/chips/` | The Amiga's sound chip clock by clock, and the AdLib's OPL2 |
| `src/engine/` | The sound. `exact.rs` holds the tests that keep Original as it is; `modern.rs` is Clean and Enhanced; `recording.rs`, `polish.rs` and `crown.rs` are for recordings |
| `src/gui/` | The window. All words are in `text.rs`, `logo.rs` draws the name and the mark, and `last.rs` keeps what was played last |
| `src/main.rs`, `src/live.rs`, `src/file.rs`, `src/flac.rs`, `src/preset.rs` | The command line, the sound card, exported files, the FLAC encoder, presets |
| `src/listed.rs`, `src/score.rs` | What a song has in its file, for the window about it: the samples, and the notes as the tracker shows them |
| `testdata/` | Songs and recordings for the tests, all made by scripts in `tools/` |
| `tools/` | Programs and scripts that measure and compare. Not needed to build |
| `packaging/`, `scripts/` | What goes into a release, and how to make one |

The library part has no stable interface; it is there for the two programs and the tools.

## Testing

On Windows without Visual Studio, run `rustup override set stable-x86_64-pc-windows-gnu` once in this folder first.

```
cargo test --release -- --skip damaged     the quick ones
cargo test --release                       all, with thousands of damaged songs
```

`python tools/what_to_test.py` tells which of them a change calls for. GitHub runs all of them at each push.

Original must not change by accident: the tests hold a digest of every number it sends to the sound chip. If a
change is meant, compare with the original player first ([tools/README.md](tools/README.md)) and write the new digest down
afterwards. A song may never stop the program, however damaged it is.

After a change to how Clean or Enhanced sound, play the songs in [docs/problem-songs.md](docs/problem-songs.md) again if you have
them. A script measures them.

[docs/techniques.md](docs/techniques.md) tells what has been tried, what it gave, and what was dropped.

## The libraries

Rust's GNU toolchain for Windows lacks `dlltool` and one import library. So that nobody needs more than Rust:

- `Cargo.lock` holds back arboard 3.5.0, parking_lot 0.12.3, parking_lot_core 0.9.10, webbrowser 1.0.2 and
  libloading 0.8.6. Do not run a plain `cargo update`.
- cpal stays at 0.15.
- `native/` has the import library.
- There is no resource compiler either, so `build.rs` puts the icon into the Windows program itself.

The icon is `packaging/wavelodia.ico` for Windows, `packaging/wavelodia.png` for Linux and `packaging/mac/icon.png` for macOS. The window also shows
`packaging/mark.png`. `python tools/icon.py` makes all three from the pictures in `packaging/icon/`.

## A release

1. Set the version in `Cargo.toml`, run `cargo check`, and write what is new in `CHANGELOG.md`.
2. If a library has changed: `python tools/notices.py`.
3. Commit, and push a tag such as `v0.5.0`. GitHub tests and packs for both systems and makes a draft.
4. Try the files, and press Publish.
