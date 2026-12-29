# The sound, and every knob

## The three modes

**Original** is what the old player and its hardware did, with the machine's filters and hard stereo. Amiga songs can be heard
as on an A1200 or an A500, which have different filters. Aliasing is left out on purpose. Songs from the PC sound as their tracker mixed them, with the aliasing they had: Scream Tracker 3 plays on the card the song
was saved for, a Sound Blaster Pro or a Gravis Ultrasound, with the AdLib chip beside it.

Songs from the Atari ST have its three voices in the middle, as there was only one side.

**Clean** draws the waveforms again with all their harmonics up to 20 kHz. Those of AHX are known from their formula.
For the others it works out the most likely curve behind the 8-bit numbers. Samples are read along their curve. The old
players put false tones above the top of each sample, and those are gone, but they were also most of the treble. In their
place each sample gets a new top that is just as strong and in tune with it. Below that the sample stays as it was. Songs
with 8 voices escape the Amiga's coarse mixer.

**Enhanced** is Clean plus everything below.

## The knobs

| Knob | What it does |
|---|---|
| Width, Depth, Room | How wide, how far away each voice is, and reverb. The bass stays in the middle, and nothing disappears in mono |
| Bass | Lifts weak bass most and strong bass hardly at all, and adds harmonics so that small speakers show it |
| Body | 14 resonances, as in the body of a guitar. On tones only, not drums |
| Strings | Twelve strings tuned to the notes the song uses most, which nobody plays but which ring along. Off until you turn it up. A song without clear notes gets none |
| Punch | Brings out the beginning of each note |
| Stage and Warmth | What the sound passes through, and how hard it is driven |
| Headphones | Places the voices around you with a model of a round head |
| Best live | Calculates at 8 times the rate instead of 2 while you listen. If a song is too much for the computer, it goes back to the usual quality without a gap, and tries again when there is time |
| Normalize | Brings each song to -18 LUFS, measured from beginning to end as EBU R 128 says, and presses no peaks together. Until a song has been measured, its loudness is estimated. Saved files get it too, also with `--equal-loudness on`. Works in all three modes, and is off at first |
| Fuller bass | The ear hears less bass in quiet music. The further you turn down the volume in the window, the more bass is added to make up for it. The program does not know how loud your computer or your loudspeakers are set. Only while you listen, in all three modes, and off at first |

The stages: *Tape* rounds the peaks, the treble first. *Triode* is one 12AX7 tube, which mostly gives the octave.
*Push-pull* is two EL34 with feedback and a transformer, which gives odd harmonics. *Transformer* is the iron core alone, and
colours the deepest bass.

## The enhancements

These need no knob, only a choice. The button **Enhancements** opens a list where each is turned on and off by itself while the
song plays, and the button tells how many are on. The switch at the top is for all of them at once: turn all off and then
one on, and you hear what that one does. The choice is remembered, and files are made with the same. All but Full tails, Flowing loops, Less hiss, Fresh hiss, True tuning and Rebuilt synths are on from the beginning, and none
does anything in Original and Clean, but for Both sides, which Clean always has. The three small steps beside each name tell how much it usually changes the sound, as
[measured](techniques.md#how-much-each-enhancement-changes); what changes little in most songs may still be easy to hear in a few.

| Enhancement | What it does | Command line |
|---|---|---|
| Balance | Measures the song and corrects its tone by 3 dB at most. It never takes bass or treble away | `--balance` |
| Movement | Long notes that stand still slowly change their colour a little, never their pitch. Mostly heard in songs with few and simple sounds; many composers moved their long notes themselves | `--movement` |
| Varied hits | A sample is the same every time, and no stroke on a drum is. A note that is repeated gets a slightly different colour, with habits like those of a player. Its time, pitch and loudness stay as the composer wrote them. Turn it off if you like the machine to be a machine | `--varied-hits` |
| Placed echoes | The first echoes from the walls are worked out for the place of each voice, and not once for all of them | `--placed-echoes` |
| Written echoes | The Amiga had no echo, so composers wrote their own: the same notes again a few rows later, softer. They came from the same spot as the melody and just as clear. With this, the song is looked through first, and those notes stand further back, duller and with more of the room. Notes that are only played softly are left alone, and so are drums | `--written-echoes` |
| Ringing drums | On the Amiga a new note ends the one before it in that voice, and that often cuts the end off a cymbal or a drum. With this, a drum dies away by itself when something else takes its voice. Only drums, and only in songs with up to 8 voices | `--ringing-drums` |
| Full tails | Memory was dear, so many drums were cut off while they could still be heard. With this, such a drum goes on dying away, in its own tone and with its own hiss. How long a drum would have rung nobody can know, so it is a guess, and rather too short than too long. Only for samples that do nothing but fall. About half of all songs have some, and mostly the difference is small. It is off until you turn it on | `--full-tails` |
| Fixed places | On the Amiga a voice has a place and an instrument has not, so a drum and a melody that take turns in a voice stand on the same spot. With this, the song is looked through first, and each instrument gets a place of its own near where the composer had it: bass nearer to the middle, drums and short notes nearer to you. Chords and echoes that the composer spread between left and right stay there. In Impulse Tracker, FastTracker 2 and Scream Tracker 3 songs only the distance changes, and in songs for the Atari ST and for the AdLib card nothing does. It changes the composer's stereo a little; turn it off if you want that as it was | `--fixed-places` |
| Clean loops | Takes out the click where the end of a looped sample does not meet its beginning. Few samples have one | `--clean-loops` |
| Flowing loops | Strings and choirs were often sampled for less than a second, and go round for as long as the note lasts. Where the end does not lead to the beginning, all tones jump at once, and you hear it stutter, even without a click. With this, the sound goes on from the middle of the loop to another place in it that swings the same way, and never over the join. It is made of the same sample and is as loud as before. Only for loops of 0.2 to 2 seconds where the join stands out and the rest is steady; more than half of 274 MODs have one or more. The beat of such a loop goes away with the stutter, and somebody may miss it, so it is off until you turn it on | `--flowing-loops` |
| Less hiss | Many strings and choirs were sampled with hiss in them, and a loop repeats the same second of it for as long as the note lasts. With this, the hiss between the tones is turned down by up to 12 dB. Only in loops with clear tones, and never by so much that the treble goes with it. A flute's breath is hiss too and gets a little softer, so it is off until you turn it on | `--less-hiss` |
| Fresh hiss | Hiss in a looped string or choir comes round again with the loop. With this, it is as strong as before and never the same, so the breath of a flute stays. The tones are not touched. Together with Less hiss, what is left becomes new. Loops only, and the difference is small in most songs. It is off until you turn it on | `--fresh-hiss` |
| True tuning | The Amiga can only play notes nearly right: they are up to 6 cents too high or too low, and chords beat a little. With this they are right. Slides and vibrato stay as they are. For ProTracker, AHX, Art of Noise, Future Composer and TFMX songs. The composer heard the notes as they were, so it is off until you turn it on | `--true-tuning` |
| Rebuilt synths | A synthesizer plays the samples that have a clear tone, each note for its own pitch and strength: low notes keep more of their speed and bite, soft ones are darker, long ones go on without a jolt, and no two in a row are quite the same. The note that an instrument plays most in the song sounds as its sample does. Pitch and loudness stay as the composer wrote them, and drums, noise and speech stay samples. It changes the sound that the composer had, so it is off until you turn it on. [How it works](rebuilt-synths.md) | `--rebuilt-synths` |
| Both sides | A few songs for Impulse Tracker and FastTracker 2 have samples in stereo, which the old trackers did not know. Impulse Tracker played their left side alone. With this, each side comes from its own loudspeaker, as in the programs that made those songs. Bass still comes from the middle. Rebuilt synths, Full tails and Flowing loops leave such samples alone. Clean always plays them so | `--both-sides` |
| New treble | For recordings only; see below | `--treble` |

## The quality of files

The **Export** menu has three. They are the same sound, with less and less left of the errors:

| | Samples are read with | Rate inside | False tones, in Original and Clean / Enhanced | Time |
|---|---|---|---|---|
| Quick | 32-point sinc | 2 times | −100 / −63 dB | Shortest |
| Best | 128-point sinc | 8 times | −118 / −103 dB | As usual |
| Maximum | 512-point sinc | 16 times | −146 / −115 dB | About twice that of Best |

The figures are the worst of six hard test tones. An 8-bit sample hisses at about −50 dB by itself, so nobody can be expected to
hear the difference between Best and Maximum. Maximum is for files only.

## What a file tells

Every file that Wavelodia makes says what it is. The sound is the same with it as without.

| Fields | What is in them |
|---|---|
| `TITLE`, `ARTIST` | As the list shows them. Without a title it is the name of the file. Nobody is named if the song does not say who made it |
| `COMMENT`, `ENCODER` | One line on where it comes from, and the version of Wavelodia |
| `SONG_FILE`, `SONG_FORMAT`, `SONG_LENGTH` | The file of the song, without its folder, what kind of song it is, and how long it is without fading out |
| `SONG_NUMBER` | Which one it is, if the file has several |
| `SONG_MD5` | The fingerprint of the file, by which collections know it. A TFMX song has two files, and this is the first |
| `EXPORT_DATE`, `EXPORT_FORMAT`, `EXPORT_QUALITY`, `EXPORT_FOR` | When, in which format and quality, and for speakers or headphones |
| `EXPORT_LOUDNESS` | Of the whole file, measured as EBU R 128 says |
| `EXPORT_LOOPS`, `EXPORT_VOICES` | Only if it was played several times, or some voices are silent |
| `SOUND_MODE`, `SOUND_PRESET`, `SOUND_KNOBS` | How it sounds. The preset is named only if no knob was moved away from it |
| `SOUND_ENHANCEMENTS` | Those that were on in Enhanced. Those that listen to the song first are left out if they found nothing to do |
| `SOUND_AMIGA` | Which one, in Original |

In a FLAC these are Vorbis comments. A WAV has all of them in an ID3 tag, and the first four also in the older `INFO` list, which is what
Windows shows.

## Presets

| Preset | Sound |
|---|---|
| Neutral | Clean and dry, with only a hint of room. The program begins with it the first time |
| Standard | A little of everything |
| Warm Tape | Full bass, round peaks |
| Valve | Soft and close, with body |
| Power Amp | Tight and forward, for drums and leads |
| Close Up | Dry and direct |
| Wide Room | Large, deep and airy |
| Late Night | Gentle, with bass that holds at low volume |
| Open Strings | Strings ring along with the tune, in a larger room |

**Save** keeps the knobs under a name of your own, as plain text in `%APPDATA%\wavelodia\presets.txt` on Windows and
`~/.config/wavelodia/presets.txt` on Linux. Put an empty file named `wavelodia-presets.txt` beside the program, and they
are kept there instead; good for a memory stick. Headphones, Volume, Best live, Normalize, Fuller bass and the
enhancements are not part of a preset.

The program remembers how the knobs and switches stood, and begins with that the next time.

## A/B: two sounds beside each other

**A/B** keeps the sound as it is under A and lets you change B: mode, preset, knobs and enhancements. The buttons **A** and **B**, or
the B key, go from one to the other. Both are calculated all the time, so one turns into the other within 25 thousandths of a
second, at the same place in the song. What you change belongs to the one that is lit. The cross ends it, and the one you hear stays.

It takes about twice the computing power while it is on. If the computer has no time for both, the program keeps to the one that is
heard, and going to the other takes a moment, as when you turn a knob.

## Songs that go round

Such a song fades out over 5 seconds when it has come all the way round, or after an hour. With **Repeat**, the two arrows beside the play buttons, it goes on.
If a file holds several tunes, they are listed below it.

## Recordings

A WAV, FLAC, MP3 or OGG has no separate voices, so the knobs work on all of it at once. Depth, Body, Strings, Movement,
Varied hits, Placed echoes, Written echoes, Ringing drums, Full tails, Fixed places, Clean loops, Flowing loops, Less hiss, Fresh hiss, True tuning, Both sides and Rebuilt synths are off.

- **Original** is the recording as it is. While you listen, all three modes are brought to the same loudness, so a loud
  recording plays softer than elsewhere, and the sample rate follows the sound card. Exported **unchanged**, nothing is
  touched: mono and stereo with up to 24 bits come out number for number.
- **Clean** is the same, with width and headphones if you like.
- **Enhanced** adds bass, attack, stage, room and balance. If the treble has been cut off, as in most MP3 files, it grows
  a new one from what lies just below, and the display shows where that begins. It is a plausible treble, not the
  lost one. `--treble off` on the command line leaves it out.
