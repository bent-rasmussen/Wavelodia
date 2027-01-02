# The sound in detail

- [The three modes](#the-three-modes)
- [The knobs](#the-knobs)
- [The enhancements](#the-enhancements)
- [Export quality](#export-quality)
- [What a file tells](#what-a-file-tells)
- [Presets](#presets)
- [A/B: comparing two sounds](#ab-comparing-two-sounds)
- [Songs that loop](#songs-that-loop)
- [Recordings](#recordings)

[Playing music](manual.md) is the shorter guide to the window.

## The three modes

**Original** plays a song the way the old player and its hardware did, with the machine's filters and hard stereo. You can hear Amiga
songs as on an A1200 or an A500, which have different filters. The Amiga's aliasing is left out on purpose. PC songs sound the way their tracker mixed them, aliasing included. Scream Tracker 3 songs play on the card they were
saved for, a Sound Blaster Pro or a Gravis Ultrasound, together with the AdLib chip.

Songs from the Atari ST have all three voices in the middle, because the machine was mono.

**Clean** redraws the waveforms with all their harmonics up to 20 kHz. For AHX, we know the formula behind them. For the other formats,
Wavelodia works out the most likely curve behind the 8-bit numbers, and plays the samples along that curve.

The old players added false tones above the top of each sample. Clean removes them, but they were also most of the treble. So
each sample gets new treble instead, just as strong and in tune with it. Below that point the sample is unchanged.
Songs with 8 voices also get around the Amiga's rough mixing.

**Enhanced** is Clean plus everything below.

## The knobs

| Knob | What it does |
|---|---|
| Width, Depth, Room | How wide the sound is, how far away each voice is, and how much reverb there is. The bass stays in the middle, and nothing disappears in mono |
| Bass | Lifts weak bass a lot and strong bass hardly at all. It also adds harmonics, so you can hear the bass on small speakers |
| Body | 14 resonances, like the body of a guitar. Only on tones, not on drums |
| Strings | Twelve strings that ring along with the song, tuned to the notes it uses most. Off until you turn it up. Songs without clear notes don't get any |
| Punch | Brings out the start of each note |
| Stage and Warmth | What the sound runs through, and how hard |
| Headphones | Places the voices around you, using a model of a round head |
| Best live | Works at 8 times the sample rate instead of 2 while you listen. If that's too much for the computer, it drops back to normal quality without a gap, and tries again later |
| Normalize | Plays each song at -18 LUFS, measured over the whole song (EBU R 128), without compressing the peaks. Until a song has been measured, Wavelodia estimates its loudness. Exported files get it too, and so do files made with `--equal-loudness on`. Works in all three modes. Off at first |
| Fuller bass | You hear less bass in quiet music, so this adds more bass the further you turn down the volume in the window. It doesn't know how loud your computer or your speakers are. It only works while you listen, in all three modes. Off at first |

The stages:

- *Tape* rounds the peaks, starting with the treble.
- *Triode* is a single 12AX7 tube, which mostly adds the octave.
- *Push-pull* is two EL34 tubes with feedback and a transformer, which adds odd harmonics.
- *Transformer* is just the iron core, and colours the deepest bass.

## The enhancements

The **Enhancements** button opens a list where you can turn each one on or off while the song plays. The button shows how many are
on. The switch at the top controls all of them, so you can turn everything off and then try one at a time. Wavelodia remembers your
choice and uses it for exported files too.

Nine of them are off at first: Full tails, Flowing loops, Less hiss, Steady hiss, True tuning, Full peaks, Rebuilt synths, Fuller synths
and Stereo synths. None of them do anything in Original or Clean, except Stereo samples, which is always on in Clean.

The three small steps next to each name show how much it usually changes the sound, [based on
measurements](techniques.md#how-much-each-enhancement-changes). One that changes little in most songs can still be easy to hear in a few.

| Enhancement | What it does | Command line |
|---|---|---|
| Balance | Measures the song and corrects its tone by up to 3 dB. It never removes bass or treble | `--balance` |
| Movement | Long, static notes slowly change in tone, but never in pitch. You'll mostly hear it in songs with few and simple sounds. Many composers already moved their long notes themselves | `--movement` |
| Varied hits | A sample is identical every time, but no drummer hits a drum the same way twice. Repeated notes get a slightly different tone, with habits like a real player's. Timing, pitch and loudness stay as the composer wrote them. Turn it off if you like the machine feel | `--varied-hits` |
| Early reflections | Works out the first echoes from the walls for each voice's own position, instead of once for all of them | `--early-reflections` |
| Distant echoes | The Amiga had no echo, so composers wrote their own by repeating the notes a few rows later, more quietly. Those echoes came from the same spot as the melody and were just as clear. This finds them before the song starts, and makes them duller, further away and with more of the room. It leaves drums and notes that are simply quiet alone | `--distant-echoes` |
| Ringing drums | On the Amiga, a new note cuts off the one before it in the same voice, which often chops the end off a cymbal or a drum. This lets the drum ring out. Only for drums, and only in songs with up to 8 voices | `--ringing-drums` |
| Full tails | Memory was tight, so many drums were cut off while you could still hear them. This lets them fade out, with their own tone and their own hiss. Nobody knows how long the real drum rang, so it's a guess, and rather too short than too long. Only for samples that do nothing but fade. About half of all songs have some, and the difference is mostly small. Off at first | `--full-tails` |
| Fixed places | On the Amiga, a voice has a position but an instrument doesn't, so a drum and a melody that share a voice come from the same spot. This gives each instrument its own place, close to where the composer had it. Bass goes nearer the middle, and drums and short notes come nearer to you. Chords and echoes that the composer spread between left and right stay there. In Impulse Tracker, FastTracker 2 and Scream Tracker 3 songs, only the distance changes. In songs for the Atari ST and the AdLib card, nothing does. It changes the composer's stereo a little, so turn it off if you want the original | `--fixed-places` |
| Click-free loops | Removes the click you get when the end of a looped sample doesn't match its start. Few samples have one | `--click-free-loops` |
| Flowing loops | Strings and choirs were often less than a second long, and loop for as long as the note lasts. If the end doesn't lead into the start, all the tones jump at once and you hear a stutter, even without a click. This jumps from the middle of the loop to another place in it that swings the same way, and never plays the join. It uses the same sample, at the same loudness. Only for loops of 0.2 to 2 seconds where the join stands out and the rest is steady. More than half of 274 MODs have at least one. The beat of the loop disappears along with the stutter, and you may miss it, so it's off at first | `--flowing-loops` |
| Less hiss | Many strings and choirs were sampled with hiss, and the loop repeats that same second of hiss for as long as the note lasts. This turns down the hiss between the tones by up to 12 dB and turns the tones up a little in return, so the sound stays as bright as it was. Only in loops with clear tones. Where there is nothing but hiss, it stays. Off at first | `--less-hiss` |
| Steady hiss | The hiss in a looped string or choir repeats with the loop. This keeps it just as strong, but never the same twice, so a flute keeps its breath. It doesn't touch the tones. If Less hiss is on too, the hiss that's left is the part that changes. Only for loops, and the difference is small in most songs. Off at first | `--steady-hiss` |
| True tuning | The Amiga's notes are up to 6 cents too high or too low, which makes chords beat a little. This corrects them. Slides and vibrato don't change. For ProTracker, AHX, Art of Noise, Future Composer and TFMX songs. The composer heard the notes out of tune, so it's off at first | `--true-tuning` |
| Rebuilt synths | Plays samples that have a clear tone on a synthesizer, which makes each note for its own pitch and volume. Low notes keep more of their speed and bite, loud ones are a little brighter, long notes don't jump, and no two in a row are quite the same. The note an instrument plays most sounds like its sample. Pitch and loudness stay as the composer wrote them. Drums, noise and speech are still samples. It changes the sound the composer had, so it's off at first. [How it works](rebuilt-synths.md) | `--rebuilt-synths` |
| Fuller synths | Belongs to Rebuilt synths and does nothing without it. A thin synth gets four soft copies, slightly out of tune and out to the sides, like a synthesizer that plays with several oscillators, and a few more overtones. The note itself stays in the middle, at its own pitch and loudness. Drums, chords, the bottom of a bass and sounds that already have several voices are left alone. It changes the sound the composer had, so it's off at first. [How it works](rebuilt-synths.md#fuller-synths) | `--fuller-synths` |
| Stereo synths | Belongs to Rebuilt synths and does nothing without it. Many samples are of synths that play a note with several voices, slightly out of tune, mixed to mono. This plays each voice by itself, spread between left and right, as the synth did. The beginning of a note, its breath and the bottom of a bass stay in the middle. Synths with one voice, chords and drums are left alone. It changes the sound the composer had, so it's off at first. [How it works](rebuilt-synths.md#stereo-synths) | `--stereo-synths` |
| Full peaks | Some samples were recorded too loud, so their peaks were cut off flat, and that crackles. This works out how the peak went on from the sound around it. It tries that first on peaks in the same sample that weren't cut, and leaves the sample alone if it gets those wrong. Off at first | `--full-peaks` |
| Stereo samples | A few Impulse Tracker and FastTracker 2 songs have stereo samples, which the old trackers couldn't handle. Impulse Tracker only played the left side. This plays both, like the programs those songs were made with. The bass still comes from the middle. Rebuilt synths, Full tails and Flowing loops leave these samples alone. Always on in Clean | `--stereo-samples` |
| New treble | Only for [recordings](#recordings) | `--treble` |

## Export quality

You can choose between three in the **Export** menu. They sound the same, but have fewer and fewer errors left:

| | Samples are read with | Internal rate | False tones in Original and Clean / Enhanced | Time |
|---|---|---|---|---|
| Quick | 32-point sinc | 2 times | −100 / −63 dB | Fastest |
| Best | 128-point sinc | 8 times | −118 / −103 dB | Normal |
| Maximum | 512-point sinc | 16 times | −146 / −115 dB | About twice as long as Best |

The figures are the worst of six difficult test tones. An 8-bit sample has a hiss of its own at about −50 dB, so we don't expect anyone to
hear the difference between Best and Maximum. Maximum is only for files.

## What a file tells

Every file you export says what it is. This doesn't affect the sound.

| Fields | What they say |
|---|---|
| `TITLE`, `ARTIST` | The same as in the list. If the song has no title, it's the file name. If the song doesn't say who made it, there's no artist |
| `COMMENT`, `ENCODER` | One line about where it comes from, and the version of Wavelodia |
| `SONG_FILE`, `SONG_FORMAT`, `SONG_LENGTH` | The song's file name without its folder, its format, and how long it is without the fade-out |
| `SONG_NUMBER` | Which song it is, if the file has several |
| `SONG_MD5` | The file's fingerprint, which music collections use to identify it. A TFMX song has two files, and this is for the first |
| `EXPORT_DATE`, `EXPORT_FORMAT`, `EXPORT_QUALITY`, `EXPORT_FOR` | When you made it, the format and quality, and whether it's for speakers or headphones |
| `EXPORT_LOUDNESS` | The loudness of the whole file (EBU R 128) |
| `EXPORT_LOOPS`, `EXPORT_VOICES` | Only there if the song played more than once, or if some voices are muted |
| `SOUND_MODE`, `SOUND_PRESET`, `SOUND_KNOBS` | The mode and the settings. The preset is only named if you haven't moved any of its knobs |
| `SOUND_ENHANCEMENTS` | The ones that were on in Enhanced. The ones that listen to the song first are left out if they had nothing to do |
| `SOUND_AMIGA` | Which Amiga, in Original |

In a FLAC, these are Vorbis comments. In a WAV, they're in an ID3 tag, and the first four are also in the older `INFO` list, which is
the one Windows shows.

## Presets

| Preset | Sound |
|---|---|
| Neutral | Clean and dry, with just a hint of room. Wavelodia starts with this one the first time |
| Standard | A little of everything |
| Warm Tape | Full bass, round peaks |
| Valve | Soft and close, with body |
| Power Amp | Tight and forward, for drums and leads |
| Close Up | Dry and direct |
| Wide Room | Large, deep and airy |
| Late Night | Gentle, with bass that holds at low volume |
| Open Strings | Strings ring along with the tune, in a larger room |

**Save** stores the knobs under a name you choose. Your presets are plain text, in `%APPDATA%\wavelodia\presets.txt` on Windows,
`~/Library/Application Support/wavelodia/presets.txt` on macOS and `~/.config/wavelodia/presets.txt` on Linux. If you'd
rather keep them next to the program, for example on a memory stick, put an empty file called `wavelodia-presets.txt` there.
Headphones, Volume, Best live, Normalize, Fuller bass and the enhancements aren't part of a preset.

Wavelodia remembers your knobs and switches until next time.

## A/B: comparing two sounds

**A/B** keeps the current sound as A and lets you change B: the mode, the preset, the knobs and the enhancements. Switch between them with
the **A** and **B** buttons or the B key. Wavelodia calculates both all the time, so one fades into the other within 25 thousandths of a
second, at the same place in the song. Your changes go to the one that's lit. The cross stops comparing, and the one
you're listening to stays.

It takes about twice the computing power while it's on. If the computer can't manage both, Wavelodia sticks to the one you're
listening to, and switching takes a moment, like when you turn a knob.

## Songs that loop

A looping song fades out over 5 seconds after it has played through once, or after an hour. With **Repeat**, the two arrows next to the play
buttons, it keeps going. If a file has several tunes, they're listed below it.

## Recordings

A WAV, FLAC, MP3 or OGG doesn't have separate voices, so the knobs work on the whole recording. Depth, Body, Strings, Movement,
Varied hits, Early reflections, Distant echoes, Ringing drums, Full tails, Fixed places, Click-free loops, Flowing loops, Less hiss,
Steady hiss, True tuning, Full peaks, Stereo samples, Rebuilt synths, Fuller synths and Stereo synths don't apply.

- **Original** is the recording as it is. While you listen, all three modes play at the same loudness, so a loud recording is
  quieter than in other players, and the sample rate follows your sound card. If you export it **unchanged**, nothing is touched:
  mono and stereo files with up to 24 bits come out identical.
- **Clean** is the same, with width and headphones if you want them.
- **Enhanced** adds bass, punch, stage, room and balance. If the treble was cut off, as in most MP3s, it builds new
  treble from what's just below, and the display shows where that starts. It's a good guess, not the treble that was
  lost. `--treble off` on the command line turns it off.
