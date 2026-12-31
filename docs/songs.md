# Your songs

- [Opening songs and folders](#opening-songs-and-folders)
- [Sorting and grouping](#sorting-and-grouping)
- [Playlists](#playlists)
- [The queue, random order and crossfade](#the-queue-random-order-and-crossfade)
- [Finding songs](#finding-songs)
- [Stars](#stars)
- [History](#history)
- [Titles and artists](#titles-and-artists)
- [Samples or synths](#samples-or-synths)
- [Copying song details](#copying-song-details)

## Opening songs and folders

Drop a song or a folder on the window, or press **Open**. A folder includes everything below it, and the list shows it as a tree.
The folder you're in stays at the top while you scroll.

**More than one folder.** Drop another folder on the window, or press the plus above the list, and it's added next to the first.
**Open** and *A folder* replace everything that's open instead.

**Removing a folder from the list.** Point at it and click the cross. This also works for folders inside other folders. Your files stay where they are, and
a song that's playing plays to the end. To get the folder back, click `1 left out` above the list.

**Finding your way around:**

- The round arrow, or F5, checks for new files. The list also updates by itself when files come or go.
- The arrow next to the folder's name, or Alt+Up, goes up one folder.
- The ring with a dot in it takes you to the song that's playing. If the filter hides that song, it's shown with a dashed line around it.
- You can drag the right edge of the list to make it wider.

Next time you start Wavelodia, it opens the same folders, song and filters, and waits for you to press Play. If you'd rather have
it carry on where you stopped, you can choose that in the settings, behind the wheel next to the logo.

## Sorting and grouping

The button with three lines, next to **Filter**, sorts the list by name, age, format or size. Click the same choice again to reverse it.
It can also group the songs by folder, by artist or not at all. Artists come from file names like `Artist - Title`, and songs
without one are at the end. Playlists keep their own order when they're grouped by folder.

## Playlists

To make a playlist, use the filter or **Find** until the list shows the songs you want. Then save it with the arrow above the
list. To play one, drop it on the window or press **Open**. You can have playlists and folders open at the same time.

Playlists are ordinary M3U8 files, so most other players can read them, and Wavelodia can read theirs. Wavelodia adds a few lines
of its own, which other players ignore, about the folders and which tune in a song you mean. If you move the
playlist together with the folders below it, it still finds the songs.

## The queue, random order and crossfade

**The queue** holds songs you want to hear next. Right-click a song in the list and choose *Play next* or *Add to queue*. The button to the
far right of Play shows how many there are, and opens the queue. Drag a song there to move it, click it to play it now, or click the cross to
take it out. When the queue is empty, the list goes on where it was. The queue is empty again the next time you start Wavelodia.

**Random order** is the button with the crossing arrows. Every song in the list plays once before any plays again, and songs that the filter
hides are left out. The button for the song before goes back to what you actually heard. It's off until you turn it on, and Wavelodia
remembers your choice. Songs in the queue still come first.

**Crossfade** fades the end of a song into the beginning of the next, over 1 to 12 seconds. Choose how long in Settings. It's off until you
turn it on. It's for songs that follow each other by themselves: when you go to another song yourself, that one starts at once. There's no
crossfade while Repeat is on, or while you compare two sounds with A/B. Short songs overlap for no more than half their length. If the
computer hasn't time for two songs at once, the next one starts when the first has ended, as without crossfade.

## Finding songs

- **Find** searches the list. It appears when the list is long.
- **The star** shows only songs with stars. Hold it to choose how many.
- **The dot** shows only songs you haven't heard yet.
- **Filter** opens a panel where you can filter by stars, format, what you've played, and what the songs are made of.

When the panel is closed, you can see the filters that are on. Click one to remove it. If a song has several tunes, each tune is
filtered on its own, and only the ones that match are shown and played.

## Stars

Click the star next to a song, or press F, to make it a favourite. Press + or - to give it more or fewer stars, up to five. Take
the last one away, and it's no longer a favourite.

Wavelodia recognises a song by what's in the file, so it keeps its stars if you move it, rename it or open
a copy from another folder. They're saved in `favourites.txt`, next to your presets.

A song with several tunes shows them below it while it plays. Each tune can have its own stars, and the song starts with
the one that has the most.

## History

**The last songs.** The small arrow to the left of the play buttons takes you back to the last song you listened to, and then the one
before that. Hold it or right-click it to pick from a list. The button next to it starts the song again, or goes to the song above
in the list if you press it in the first three seconds.

**Day by day.** The clock next to the logo shows what you've played. Click a song to play it again.

A song counts as played after 30 seconds or a quarter of its length, whichever comes first. You can change that in the settings.

- A small dot in the list marks songs you haven't heard yet.
- Point at a song to see how many times you've played it.
- The filter can show songs you played today, recently or never.
- A faint glow under the timeline shows the parts you go back to most.

It's all saved in `history.txt`, next to your presets, and it stays on your computer. You can turn it off in the settings.

## Titles and artists

The artist is shown next to the title when Wavelodia can find it. It looks in the file itself, in file names like
`Artist - Title`, and for "composed by" in the sample names. If it isn't sure, it doesn't show anything. The [Song info](manual.md#song-info) window
says where it found the name.

## Samples or synths

The last line of the display says if the song is made of samples, synths or both, and how much treble the samples have. Point at it
to see how fast the samples are played and what Wavelodia does with them.

You can filter by the same things:

- **Synths, samples** and **where the treble ends**.
- **Chip** picks out chiptunes by their sound, whether they use synths or very short samples. Choose *none* to hide them.
- **Size** finds very small and very large files.
- **For Rebuilt synths** finds songs where a synthesizer can play at least half of what you hear.

The first time, Wavelodia has to go through all your songs. It does that in the background and remembers the result.

## Copying song details

Right-click a song in the list, or the display, to copy what Wavelodia knows about it: file, folder, title, artist, format, length
and size.
