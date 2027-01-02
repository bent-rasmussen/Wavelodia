# Playing music

- [Original, Clean and Enhanced](#original-clean-and-enhanced)
- [Presets and knobs](#presets-and-knobs)
- [Enhancements](#enhancements)
- [Comparing two sounds](#comparing-two-sounds)
- [Soloing and muting voices](#soloing-and-muting-voices)
- [What's on the screen](#whats-on-the-screen)
- [Themes](#themes)
- [The small player](#the-small-player)
- [Song info](#song-info)
- [Headphones and other settings](#headphones-and-other-settings)
- [New versions](#new-versions)
- [If the sound stutters](#if-the-sound-stutters)
- [Exporting](#exporting)
- [Keyboard and mouse](#keyboard-and-mouse)

See [Your songs](songs.md) for folders, playlists, stars and history, and [The sound in detail](sound.md) for what each knob
and enhancement does to the sound.

## Original, Clean and Enhanced

Pick a mode whenever you like, also while a song plays. All three are equally loud, so they're easy to compare.

| Mode | |
|---|---|
| Original | How it sounded back then. Most knobs are dimmed. For Amiga songs, you can choose between an A1200 and an A500 |
| Clean | The same notes in full quality, with nothing added |
| Enhanced | All the knobs, plus the enhancements below |

<img src="original.png" width="800" alt="Original mode, with the Amiga's hard stereo and most knobs dimmed">

## Presets and knobs

Pick a preset, then turn the knobs if you want to change it. Drag a knob up or down, or use the mouse wheel. **Save** stores
the knobs as a preset of your own. It is dimmed as long as the knobs are as in the preset you picked. In the list, the pencil beside
a preset of your own gives it another name, and the cross deletes it.

<img src="presets.png" width="400" alt="The nine presets">

| Knob | |
|---|---|
| Width, Depth, Room | How wide the sound is, how near or far away the voices are, and how much reverb there is |
| Bass, Body | Deeper bass, and the resonance of an instrument's body |
| Strings | Adds strings, tuned to the song, that ring along with it |
| Punch | Makes the start of each note stand out |
| Tape and Warmth | Runs the sound through tape, tubes, a transformer or nothing, and sets how hard |

## Enhancements

The **Enhancements** button lists everything else that Enhanced does, and shows how many are on. Turn off the ones you don't
like. *Fixed places*, for example, moves the instruments a little from where the composer put them.

The small steps next to each name show how much it usually changes the sound, based on measurements of 41 songs. On the right you can see
if it does anything in the song that's playing, and to how many of its samples.

<img src="enhancements.png" width="820" alt="The list of enhancements, each with a switch and steps that show how much it changes">

*Rebuilt synths* is off until you turn it on. It plays samples that have a clear tone on a synthesizer, which makes a fresh note
for each pitch and volume instead of playing one recording faster or slower. In our own collection, nine out of ten songs
have samples like that. [Rebuilt synths](rebuilt-synths.md) explains how it works and what it can't do. *Fuller synths* gives the thin ones among them several
voices, slightly out of tune. *Stereo synths* takes those that were sampled with several voices, and plays each one by itself in stereo.
Both need Rebuilt synths to be on.

## Comparing two sounds

Press **A/B**, next to the modes. What you hear now becomes A. Everything you change from then on becomes B, whether it's a knob,
an enhancement, the preset or the mode. Switch between them with the two buttons or the B key. Both play at the same time, so
you can switch without a break.

Press the cross to stop comparing. The sound you're listening to stays.

## Soloing and muting voices

Each voice has an **S** and an **M** next to its name. S plays it alone, and M mutes it. You can pick as many as you like. Hold
Shift while you click S to hear that voice alone: S goes off on all others. That way you can go from one voice to the next and
compare each in Clean and Enhanced. Shift-click the same one again, and all are back. If you export the song, the file has only
the voices you can hear.

## What's on the screen

- **The spectrum** above the channels shows how much bass and treble there is right now.
- **Two more panels are hidden at first:** the spectrogram, with treble at the top and bass at the bottom, and the stereo image.
  Right-click a channel to show them, or choose them in Settings. To hide a panel, point at it and click the cross.
- **The dot under the stereo image** moves right when the left and right channels agree, and turns red when they work against each other.
- **Each voice** has its own waveform and level. Voices the song never uses are hidden.
- **The buttons at the lower left** can have more room: drag the short line above them. A double click makes that part low again.
- **The marks under the timeline** show where instruments come in or drop out. Click near one to start there.
- **The meter at the end of the timeline** shows the overall level, left and right.
- **The last line of the display** says what the song is made of. [More about that](songs.md#samples-or-synths).
- **A bar in the display** appears if the computer needs time to get the sound ready. In Nexus, the bright part is ready and the dim part is still to come.

## Themes

Choose one at the top of Settings. It changes how all windows look, the small player too, and nothing in the sound.

- **Nexus** is a dark room with one lamp, and the lamp is the place in the song. The light and the shadows of the knobs move with it, it
  flares up a little on the beat, and a galaxy of dust turns slowly behind the pause button while there is music. Its heart lights up when
  another song begins. The other pictures here show this one.
- **Horizon** is dark and plain.
- **A500** looks like the machine: light plastic with keys and red lamps, and dark glass for everything that shows the sound. The two
  lamps at the bottom tell something: POWER is bright while the Amiga's treble filter is on, and DISK is lit while a song is prepared.
- **Glenz** is made of see-through triangles, as in the demos around 1991. The figure behind the pause button turns while there is music,
  and mountains stand along the lower edge.
- **Giza** is a desert, at night or by day. The spectrum, the waves and the meters are made of grains, and small drifts below the timeline show
  where in the song you often go back to. The moon or the sun goes over the spectrum once in each song, and is highest in the middle of it.
  Pyramids stand beside the buttons, and the wind blows sand over the dunes, most of it when a new song begins.
- **Sandstone** is the one it starts with, and the lightest. The window is one stone in daylight: what shows something is cut into it,
  and what you can press stands a little out of it. The waves lie in sand that has been raked, and the furrows go around the buttons too.
  A new song gets new ones.

*Dark or light* below the theme is there when the theme has both, as Giza does. *System* follows the setting in Windows or macOS; Linux does not
tell the player, so it is not offered there. *Day/Night* follows the sun in Giza, so it is light for about 10 hours in winter and 14 in summer.
The times are shown by your own clock.

Giza and Sandstone are inspired by the Amiga demo *Desert Dream* by Kefrens, and Nexus by *Nexus 7* by Andromeda. Everything in
them is drawn for Wavelodia; nothing is taken from the demos.

<img src="theme-a500.webp" width="800" alt="The window in the A500 theme">

<img src="theme-glenz.webp" width="800" alt="The window in the Glenz theme">

<img src="theme-giza.webp" width="800" alt="The window in the Giza theme">

<img src="theme-sandstone.webp" width="800" alt="The window in the Sandstone theme">

<img src="theme-horizon.webp" width="800" alt="The window in the Horizon theme">

## The small player

Press **M**, or click the small window next to the clock and the gear, and Wavelodia shrinks to the display, the timeline, the
transport, the volume and the three modes. The music goes on, song after song.

<img src="small.png" width="380" alt="The small player">

- **Move it** by dragging it anywhere that isn't a button.
- **The pin** keeps it in front of other windows. Click it to turn that on or off. There is no pin under Wayland on Linux, where
  a program can't put itself in front.
- **The two arrows**, or **M**, bring back the large window where it was.
- **The keys** work as before, except B for comparing two sounds.
- **The cross** closes Wavelodia.

## Song info

Click the **i** next to the title to open a window about the song that's playing.

- **Overview** shows which enhancements change this song, how the treble and bass differ between Original and Enhanced, and
  facts like the tracker, the length and the number of samples.
- **Samples** lists every sample with its waveform, length, loop and how fast it's played, and what Enhanced fixes in it. If
  the composer left a message in the song, you can read it here.
- **Sound** compares Original, Clean and Enhanced over the whole song: spectrum, loudness, peaks and stereo width. Analyzing a
  song takes a while the first time, and it waits if the computer is busy. Louder or wider isn't always better.
- **Patterns** shows the notes as the tracker did, with the row you hear in the middle. Point at a command to see what it does, or
  at a sample number to see its name. It stays on screen until you move the mouse. So far this works for MOD songs with four channels.

<img src="patterns.png" width="800" alt="The Patterns page: four channels of notes, with the row that is heard in the middle">

## Headphones and other settings

- **Headphones** places the voices around your head. On Windows, it turns on by itself when you use headphones, and off again when
  you don't. If you change it, Wavelodia remembers your choice for headphones and for speakers.
- **Best live** uses higher quality while you listen, and makes the computer work harder.
- **Normalize** plays all songs at the same loudness, measured over the whole song (EBU R 128). It doesn't compress
  anything. It's off until you turn it on.
- **Fuller bass** makes up for the bass your ears miss at low volume. It follows the volume in the window, and is off until you turn it on.
- **Repeat**, the two arrows next to the play buttons, keeps a looping song going. Without it, the song fades out.
- **The queue, random order and crossfade** are described under [Your songs](songs.md#the-queue-random-order-and-crossfade).

## New versions

Once a day, Wavelodia asks GitHub for the number of the newest release. If yours is older, a sign appears beside the version at the top
of the window. Click it to read what is new and download it. *About*, which opens when you click the logo, tells whether you have
the newest, and lets you look at once.

Only the number is fetched. Nothing is installed, and nothing about you or your music is sent. GitHub sees your IP address, as when you open
a web page. Turn off *Look for new versions* in Settings if you don't want that. It uses `curl`, which comes with Windows and macOS and
with most Linux systems. Without it, *About* says that GitHub did not answer.

## If the sound stutters

Original and Clean hardly use the processor. Enhanced needs several times as much, and even more for songs with many voices.
These make it work harder still:

- *Best live* needs several times as much again. With many voices, that can be more than one processor core.
- *A/B* plays two sounds at once, so it needs about twice as much. *Crossfade* also makes two songs at once, for a short while before one goes over into the next.
- *Rebuilt synths* does most of its work before a song starts and right after you change something, so you may have to wait a moment.

If the computer gets so busy that the sound might fall behind, Wavelodia first pauses the visuals: the bars fall, and the window says why. The time, the timeline
and all buttons go on. If that isn't enough, it switches to a simpler quality and says so in the display. Both can be turned off in Settings. On a slow computer, turn
off *Best live* or listen in Clean. Exported files always get the quality you picked.

## Exporting

**Export** saves what you hear as FLAC or WAV, for speakers or for headphones.

- **Quality:** *Best* is right for nearly everything. *Maximum* takes about twice as long.
- **Format:** 16 bits at 44.1 or 48 kHz is plenty for listening. 24 bits and 96 kHz sound the same, but are handy if you want
  to keep working on the file in a studio.

The file also says which song it is and how it was made. It never includes the name of a folder.
[See everything it says](sound.md#what-a-file-tells).

<img src="export.png" width="240" alt="The Export menu, with quality and file type">

## Keyboard and mouse

| Key | |
|---|---|
| Space | Play or pause |
| Left, Right | Jump 5 seconds back or forward |
| 1, 2, 3 | Original, Clean, Enhanced |
| B | Start comparing two sounds, then switch between them |
| M | Switch between the small player and the large window |
| F | Add to favourites, or remove |
| + and - | One star more or less, for the song you selected in the list, or else the one that's playing |
| Backspace | Go back to the last song you heard |
| Up, Down, Page Up, Page Down, Home, End | Move around in the song list. Down also takes you there from the search box |
| Enter | Play the selected song, or open and close a folder. Left and Right open and close folders too |
| Alt+Up | Go up one folder |
| F5 | Check the folders for new files |

| Mouse | |
|---|---|
| Click a song | Select it |
| Double-click a song | Play it, or start it again if it's already playing. You can change this to one click in the settings |
| Right-click a song | Play it next, add it to the queue or copy its details |
| Double-click a knob | Back to the preset's value |
| Hold Shift while turning a knob | Finer steps |
| Hold Shift while clicking S | Hear that voice alone |
