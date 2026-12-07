# RustMusic

<img src="assets/icon.png" alt="RustMusic icon" width="128">

RustMusic is a desktop music player for the music files on your computer. You choose a
folder, and it shows what you added last, your albums, artists and tracks, and plays them. It
needs no account and no key, and it works offline. When the computer is online, it looks for
a new version on GitHub a few seconds after it starts and installs it for the next start (see
[Updates](#updates); it can be switched off). While a track plays, your Discord profile can
show it, with its cover and the time played (see [Discord](#discord); on by default).

For people who want an HTTP interface instead, the same program also runs a small local
server, `rustmusic --server`, that serves a music folder as JSON, images and audio.

![The home page of RustMusic in the dark theme: the albums added last, the newest tracks and the floating player](docs/screenshots/home.png)

The albums in the screenshots are generated sample data: invented names with generated covers
and sounds.

| System                                  | Download                                 |
| --------------------------------------- | ---------------------------------------- |
| Windows 10 or 11, x64                   | `RustMusic-<version>-windows-x64.exe`    |
| Linux, x64 (Intel or AMD)               | `RustMusic-<version>-linux-x64.AppImage`   |
| Linux, arm64                            | `RustMusic-<version>-linux-arm64.AppImage` |
| macOS 11 or later, Apple Silicon        | `RustMusic-<version>-macos-arm64.dmg`    |
| macOS 11 or later, Intel                | `RustMusic-<version>-macos-x64.dmg`      |

The files are on the [releases page](https://github.com/notneedles/RustMusic/releases). Each
is the whole program, with nothing to unpack or install, and nothing else is needed beside it.
GitHub shows the SHA-256 checksum of each file on that page.

## Contents

- [Download and run](#download-and-run)
- [Using the player](#using-the-player)
- [Flacora](#flacora)
- [Audio formats](#audio-formats)
- [Covers and online extras](#covers-and-online-extras)
- [Updates](#updates)
- [Discord](#discord)
- [Where the player keeps its files](#where-the-player-keeps-its-files)
- [Known limits](#known-limits)
- [The server: rustmusic --server](#the-server-rustmusic---server)
- [Build from source](#build-from-source)
- [Development](#development)
- [Licence and credits](#licence-and-credits)

## Download and run

The programs are not signed with a paid certificate, so Windows and macOS warn you the first
time you open them. The steps below say what to click.

RustMusic updates itself in place (see [Updates](#updates)), so keep it in a folder that your
own user can write to: your Downloads, Desktop or home folder, a folder of your own for
programs, or the Applications folder on macOS.

**Every version before 6.2.0 is deprecated: use 6.2.0 or later**, which comes with all of
Flacora's extensions. Players up to 6.1.0 cannot update themselves to it: its files are larger
than the 200 MB their updater accepts, so they say that the new version "could not be
installed". Download it by hand once as described here; it replaces the old program (which you
can delete, after closing the old player), and updates itself from then on. RustMusic 6.1.1
updates itself to 6.2.0.

Players up to 5.4.2 cannot update themselves to 5.5.0 or later: they say that the new version
is "not yet for this system". Download it by hand once as described here; it replaces the old
folder (which you can delete, after closing the old player), and updates itself from then on.
Your settings, the remembered queue and the covers are kept, since they are not stored next to
the program.

### Windows

1. Download `RustMusic-<version>-windows-x64.exe` and put it in a folder of your choice (it can
   stay in Downloads).
2. Double-click it.
3. Windows may show "Windows protected your PC" (SmartScreen). Click **More info**, then
   **Run anyway**. This is only asked the first time.

Nothing needs to be installed: the program needs no Visual C++ redistributable and no other
download. You can rename it (for example to `RustMusic.exe`); updates keep its name. To remove
it, delete the file (and the files listed in
[Where the player keeps its files](#where-the-player-keeps-its-files) if you want).

### macOS

1. Download `RustMusic-<version>-macos-arm64.dmg` for a Mac with Apple Silicon (M1 and later),
   or `RustMusic-<version>-macos-x64.dmg` for a Mac with an Intel processor (Apple menu,
   **About This Mac**, says which). Double-click it, and drag `RustMusic.app` onto the
   Applications folder in the window that opens. Then eject the disk image.
2. The first time, macOS refuses to open the app because it is not notarized by Apple:
   - On macOS 14 and earlier: right-click (or Control-click) `RustMusic.app`, choose **Open**,
     then **Open** again.
   - On macOS 15 and later: double-click the app once and close the warning. Then open
     **System Settings**, **Privacy & Security**, scroll down to the message about RustMusic
     and click **Open Anyway**, and confirm.

   After that, it opens normally. In a terminal, `xattr -dr com.apple.quarantine
   /Applications/RustMusic.app` does the same.

Open the app from the Applications folder (or another folder you moved it to), not from the
disk image: an app started from the disk image cannot update itself.

### Linux

1. Download the AppImage for your computer (`linux-x64` for Intel and AMD processors,
   `linux-arm64` for ARM), make it executable and start it:

   ```sh
   chmod +x RustMusic-<version>-linux-x64.AppImage
   ./RustMusic-<version>-linux-x64.AppImage
   ```

   Most file managers can also do it: open the file's properties, allow it to run as a
   program, then double-click it.

2. An AppImage mounts itself with FUSE. Most desktop distributions have it; if the AppImage
   says that it cannot mount itself, install FUSE (`sudo apt install libfuse2` on Debian and
   Ubuntu, `fuse` or `fuse3` elsewhere), or start it with `--appimage-extract-and-run`, which
   unpacks it to a temporary folder instead:

   ```sh
   ./RustMusic-<version>-linux-x64.AppImage --appimage-extract-and-run
   ```

3. The player is built on Ubuntu 22.04 and needs glibc 2.35 or newer (Ubuntu 22.04,
   Debian 12, Fedora 36 and later, and other distributions of 2022 or later). It uses the
   libraries every desktop already has:
   - ALSA (`libasound.so.2`) for sound. PulseAudio and PipeWire systems provide it too.
   - A Vulkan or OpenGL driver (Mesa or your GPU vendor's driver).
   - X11 (`libX11`, `libXcursor`, `libXrandr`, `libXi`, `libxkbcommon-x11`) or Wayland
     (`libwayland-client`, `libxkbcommon`).
   - Fontconfig, to find fonts for names in scripts that the bundled font does not cover.

   On a minimal Debian or Ubuntu system, these packages provide them:

   ```sh
   sudo apt install libasound2 libvulkan1 mesa-vulkan-drivers libegl1 libgl1-mesa-dri \
     libx11-6 libxcursor1 libxrandr2 libxi6 libxkbcommon-x11-0 libwayland-client0 libfontconfig1
   ```

   (On Ubuntu 24.04 and later the sound package is called `libasound2t64`.)

The AppImage adds no menu entry by itself: start it from a file manager, a terminal or a
launcher you create. It updates itself only when started
as the AppImage file (directly or with `--appimage-extract-and-run`).

## Using the player

### First start and the music folder

The first start shows a welcome screen. Click **Choose music folder…**. A folder chooser opens
inside the window:

- The buttons above the list lead to your home folder (**Home**), your **Music** folder and,
  on Windows, every drive (`C:`, `D:`, …). On Linux and macOS, **Computer** leads to the root
  of the computer (`/`), from where you reach other disks (for example under `/media`,
  `/mnt` or `/Volumes`).
- Click a folder in the list to open it, and the arrow next to the path field to go to the
  parent folder. On Windows, the parent of a drive is "This computer", which lists the drives.
  Hidden folders are not listed.
- You can also type a path in the field, such as `D:\Music` or `/media/me/disk`, and press
  Enter.
- Click **Use this folder** to choose the folder that is open.

RustMusic reads that folder and all its sub-folders (symbolic links are not followed). A bar
at the bottom of the sidebar shows the progress. The folder is remembered: the next start
shows your library at once from a saved copy, and checks the folder again in the background,
reading only the files that changed.

While the player is open, it watches the folder: files you add, change or remove show up by
themselves a few seconds after the changes stop (copying a whole album gives one or two scans,
not one per file; during a long copy the library is brought up to date every half minute). A
scan reads only the files that changed. It never interrupts what plays and never changes the
queue; when the album or artist page you are on no longer exists, you are taken to the albums
or artists. You can turn this off in **Settings** ("Scan automatically when files change").

Where the folder cannot be watched, RustMusic looks for changes every 10 minutes instead, and
Settings says why in one line under the switch. This happens when the folder is on a network
share (NFS, SMB/CIFS, SSHFS and similar, or a network drive on Windows), whose changes are often
not reported, when Linux's limit of watched folders is reached (very large libraries; the limit
is `fs.inotify.max_user_watches`), or when the system reports an error while watching.

To use another folder, open **Settings** and click **Change folder…**. To check the folder at
once, click the round arrow at the top right of the page (album and artist pages do not have
it), or **Rescan** in Settings.

Files that have a music extension but cannot be read (damaged, or not really in the format
their name says) are left out. The sidebar then says, for example, "2 files could not be
read"; click it to see which files and why.

### The sidebar and the home page

The sidebar fills the left side of the window. From top to bottom it has the icon and name of
the program, **Search**, **Home**, then under **Library**: **Recently Added**, **Artists**,
**Albums** and **Tracks**.
At the bottom are the numbers of tracks and albums (or the progress of a scan), the link to
the files that could not be read when there are any, and **Settings**.

Once the library is loaded, the player opens on **Home**, which shows what you added last in
three shelves:

- **Recently Added**: up to 12 albums as large covers, the newest first, in a row that
  scrolls sideways. The covers grow with the window and fill the row, about three across in
  a 1280-wide window and five on a 1920-wide screen, with the start of the next one showing
  at the right end. Above each cover are the genre and year, the title and the artist. Click
  an album to open it, or the play button that shows when you hover over its cover to play
  it.
- **Tracks**: the newest tracks, four rows of one to three columns depending on the width of
  the window (four on a very wide one), each with its cover, title, artist and three-dots
  menu. Double-click one (or select it and press Enter) to play it; the tracks added before it
  are queued after it.
- **Artists**: up to 12 artists who have an album, the artist of the newest album first, as
  round pictures (the cover of their newest album, or their initial when it has no cover), in
  a row that scrolls sideways and fills the width the same way. Click one to open their page.

The arrow after each heading opens the whole list: the Recently Added page, the tracks table
or the artists.

"Recently added" means the newest file modification time. An album counts from the newest of
its files. Files that were copied or restored without keeping their times count as new.

### Albums, artists and tracks

- **Recently Added**: all albums as a grid of covers, the one with the newest file first.
- **Artists**: a grid of everyone named in an artist or album-artist tag, each with a round
  picture (the cover of their newest album, or their initial when there is none), their name
  and their numbers of albums and tracks. An artist's page lists their albums, then their
  tracks without an album, with a **Play** button that plays all of them.
- **Albums**: a grid of covers, ordered by artist, then name. Hover over a cover to show its
  play button. The grids fill the width of the window: the covers get a little larger or
  smaller so that each row ends at the right margin.

Click an album to open its page. At the top are the cover and, beside it, the title, the
artist (click it to open the artist's page), the genre and year, the number of tracks and the
total time, and the **Play** and **Shuffle** buttons, on a wash of the cover's colour. In a
narrow window the cover goes above the title. Under it, the tracks are listed by disc and
track number across the width of the page, separated by thin lines: the number (the track that
plays shows a sound or pause mark instead, and its title is in the accent colour), the title
(with the track's artist under it when it is not the album's), the length and the three-dots
menu.
- **Tracks**: a table of every track. Click a column header (Title, Artist, Album, Duration)
  to sort by it; click it again to reverse the order.

The page margins and titles grow with the window, from a small window (900 × 600 at least) to
a large screen.

Albums and artists are built from the tags of the files, the same way as in the server (see
[How albums and artists are built](#how-albums-and-artists-are-built)). A track without an
album tag is not in any album, but it is in the tracks table and on its artist's page.

To go back to the page you came from, press Escape or the mouse's back button. The other pages
also have a back arrow at the top left; album and artist pages have nothing above the cover or
the picture.

### Search

Click **Search** in the sidebar (or press Ctrl+F, Cmd+F on macOS) to open the search page:
a large field at the top, ready for typing, with the magnifier and the text at its left side.
As you type, the page shows the artists, albums and tracks that match, or says that nothing
matches. Case is ignored, and any part of a title or name matches: tracks match on their
title, artist, album or album artist. Up to 100 matching tracks are shown. The cross at the
end of the field empties it. The text stays when you open a result or another page, so Back
(or **Search** again) shows the same results.

### Playing music

- Double-click a track to play it, or click it once to select it and press Enter.
- Playing a track queues the rest of the list it is in: the rest of the album, of the
  artist's tracks, of the tracks table in its current order, of the search results, or of the
  newest tracks on the home page. It replaces what was queued before.
- Click the cover or title in the player to open the album of the track that plays.

### The floating player

The player is a rounded bar that floats at the bottom of the page, centred on it; the page
scrolls under it, and every page leaves room at its end so its last row can be scrolled out
from under it.

- On the left: shuffle, previous, play or pause, next, and repeat. Previous restarts the track
  when it has played for three seconds or more, and goes to the previous track before that.
- In the middle: the cover, the title, and the artist and album of the track that plays, with
  a thin line along the bottom that shows the position. The artist's name opens the artist's
  page and the album's title opens the album; the cover and the title open the album too.
  Click the line to jump to that point, or drag along it. While the pointer is on the line (or
  you drag it), the line gets thicker and the elapsed and total times show at the end of the
  title line. The position can be changed while a track plays or is paused, when its length is
  known.
- On the right: mute, the volume line, and the button that shows or hides the queue.

In a narrow window the player gets narrower too: the volume line is left out first (the mute
button stays), then shuffle, repeat and mute.

Sound goes to the computer's default sound device. When there is none, the player says "No
audio device found"; RustMusic looks for a device again each time you start a track, so
headphones or speakers connected later work without a restart. Tracks in a format that cannot
be played (see [Audio formats](#audio-formats)) are shown in a fainter colour and are skipped
with a short message.

### The queue

The queue button on the right of the player opens **Playing Next**, a panel that fills the
right side of the window from top to bottom. It shows the track that plays and the tracks
after it, in the order they will play. Double-click one to play it. The button shows a dot
while the panel is open.

The tracks after the current one can be changed without interrupting it:

- **Remove a track**: point at its row and click the cross at its right end, or open its menu
  (the three dots next to the cross, or a right click on the row) and choose **Remove from
  Queue**.
- **Play a track next**: choose **Play Next** in its menu; it moves to the top of the list.
  **Play Now** in the same menu plays it at once, like a double-click.
- **Reorder**: drag a row up or down; a line shows where it will go.
- **Clear**, next to the "Next up" heading, removes every track after the current one. The
  current track keeps playing.

With shuffle off, the new order is kept when you later turn shuffle on and off again. With
shuffle on, the changes apply to the shuffled order; turning shuffle off goes back to the order
of the list, as before.

### The track menu

Every track row (on album and artist pages, in the tracks table, in search results and on the
home page) has a button with three dots at its right end, always shown. Click it, or
right-click the row, to open a menu:

- **Play**: plays the track and queues the rest of its list, like a double-click.
- **Play Next**: puts the track right after the one that plays, without interrupting it (with
  shuffle on too).
- **Add to Queue**: puts the track at the end of the queue.
- **Go to Album**: opens the track's album. It is only there when the track has an album.
- **Go to Artist**: opens the page of the track's artist (or album artist). It is only there
  when the track has one.

When the queue is empty, **Play Next** and **Add to Queue** start playing the track at once.
Otherwise a short notice above the player says that the track will play next or was added to
the queue. When playback stopped at the end of the queue, the added track waits there: press
next to hear it.

Click outside the menu or press Escape to close it.

### Shuffle and repeat

Shuffle is the first button on the left of the player, repeat the last of the play controls.

- **Shuffle** plays the queue in a random order. Turning it on keeps the current track and
  shuffles the ones after it; turning it off goes back to the list order. The **Shuffle**
  button of an album turns shuffle on and starts at a random track.
- **Repeat** goes through three states with each click: off (stop after the last track), all
  (start the queue again) and one (play the current track again). With "one", next still
  moves on to the next track.

### Keyboard shortcuts

| Key | What it does |
| --- | ------------ |
| Space | Play or pause (not while you type in a field) |
| Enter | Play the selected track (not while a menu is open) |
| Ctrl+F (Cmd+F on macOS) | Open the search page with its field ready for typing |
| Escape | Close the open menu; otherwise go back to the previous page (also from the search field) |
| Mouse back button | Go back to the previous page (not while a menu is open) |

### Media keys and the system's media controls

The play/pause, next and previous keys of your keyboard (on many laptops with Fn), and the
buttons of headsets that have them, control RustMusic also when its window is not in front or
is minimised. The system's media panel shows the title, artist, album, length, position and
whether the track plays or is paused, with the cover when the track has one (embedded, a
cover file in its folder, or one found online earlier).

| System | How it works | What you see |
| --- | --- | --- |
| Windows 10 and 11 | The System Media Transport Controls | The media keys; the media box that appears with the volume (Windows 10) or in the quick settings (Windows 11) |
| macOS | The Now Playing centre and the remote commands | The keys with ⏮ ⏯ ⏭ (F7 to F9); Now Playing in Control Centre |
| Linux | MPRIS over D-Bus (`org.mpris.MediaPlayer2.rustmusic`) | The media keys, where your desktop passes them to MPRIS players (GNOME, KDE Plasma and others do); the media controls of the desktop; `playerctl` |

Play, pause, play/pause, next, previous and stop work everywhere; previous restarts the track
after three seconds, like the button. Where the system offers it, you can also move the
position from its panel (fast forward and rewind on Windows move by 10 seconds). The system's
volume, shuffle and repeat controls are not used.

Where it does not work:

- On Linux, it needs a D-Bus session bus, which every desktop has. Without one (some minimal
  window managers, or a session over SSH), the player works as before and only the keys do
  nothing. If your desktop does not pass media keys to MPRIS players, bind them yourself to
  `playerctl play-pause`, `playerctl next` and `playerctl previous`. A second RustMusic
  window registers as `org.mpris.MediaPlayer2.rustmusic.instance<number>`.
- On macOS, the keys go to the app that played sound last: after another app has played,
  press play in RustMusic once to get them back.
- When the system's interface cannot be set up, RustMusic says so in one line of its log and
  works as before, without media keys.

### Settings and themes

**Settings** (at the bottom of the sidebar) has:

- **Music folder**: the folder, its numbers of tracks, albums and artists, **Change folder…**,
  **Rescan**, and the switch "Scan automatically when files change" (on by default, see
  [First start and the music folder](#first-start-and-the-music-folder)), with a line under it
  that says when the folder is checked every 10 minutes instead of being watched.
- **Online extras**: the switch "Find missing album covers online" (see
  [Covers and online extras](#covers-and-online-extras)).
- **Updates**: the switch "Update automatically" (on by default), a line saying where updates
  are (up to date, looking, downloading, installed, or why a new version could not be
  installed), **Check now**, and **Restart now** once a new version is installed (see
  [Updates](#updates)).
- **Discord**: the switch "Show what I'm listening to on Discord" (on by default) and a line
  saying whether RustMusic is connected to Discord (see [Discord](#discord)).
- **Appearance**: a dark theme (the default) and a light theme.
- **About**: the version and the credits.

![An album page while it plays, in the dark theme: the cover with the title, artist, genre and year beside it, the track list, and the queue open on the right](docs/screenshots/album-playing.png)

![The search page with results for "night": an album and the matching tracks](docs/screenshots/search.png)

![The tracks table with the menu of a track open: Play, Play Next, Add to Queue, Go to Album, Go to Artist](docs/screenshots/track-menu.png)

![The home page in the light theme, with a track playing](docs/screenshots/home-light.png)

![The home page on a 1920 × 1080 screen: five large album covers across with the start of the next one, the newest tracks in four columns, and the artists](docs/screenshots/home-1920.png)

The player remembers the folder, the online switch, the automatic scan switch, the automatic
update switch, the Discord switch, the theme, the volume, mute, shuffle and repeat (in `settings.json`), the size and position of the window and
whether it was maximised (in `window.ron`), and the queue with the current track and the
position in it (in `queue.json`); see
[Where the player keeps its files](#where-the-player-keeps-its-files).

At the next start, the window opens where it was, at its size (maximised if it was). On
Windows, a window that was on a screen that is no longer connected is moved onto one that is;
on macOS, the system places it on a connected screen. On Linux under X11 the position is
restored as it was and the window manager keeps the window on a screen; under Wayland the
system always places the window, and only its size and maximised state are restored. The queue comes
back once the folder has been checked, paused: the player shows the track that was playing at
the position where it stopped, and pressing play continues from there. Tracks that are no
longer in the folder are left out of the queue. If the track that was playing is gone, the
tracks that were to come after it are kept, with none playing: press play to start the first
of them. The queue is saved when the track or the queue changes, when you pause, every few
seconds while music plays, and when the window closes.

## Flacora

The **Flacora** entry in the left sidebar opens the integrated download center. It uses the real
[Flacora](https://github.com/spotbye/Flacora) engine rather than opening a separate program, in a
page styled like the rest of RustMusic. Five tabs inside the page bring together:

- **Downloads**: paste one or more track or collection links, choose a compatible extension and
  follow, pause, retry or cancel the download queue. Resolved tracks ask which available service
  to use. Completed files can play in RustMusic immediately.
- **Catalog**: choose an installed metadata provider, search or paste a music page, browse its
  home feed and send selected tracks to Downloads. The pills over a result show one kind of
  it (tracks, albums, playlists or artists), and the download button of an album or a playlist
  queues all of its tracks at once.
- **Library**: search and sort download history, play or reveal files, inspect FLAC metadata,
  apply lyrics or metadata extensions, export the list and download items again.
- **Extensions**: install `.fext` packages with the file chooser or by dropping them on the
  window, configure them and check their health and available versions. RustMusic comes with
  the packages of `vendor/extensions` and installs each of them once, when Flacora first
  starts; an extension you remove stays removed, and one you already have is not replaced.
  These are all 22 of them since 6.2.0 (6.1.1 came with 15). Install more providers from
  [Rentry](https://rentry.org/flacora).
- **Settings**: choose the output and filename/folder layouts, default providers, automatic
  tagging, download concurrency and helper/storage settings. New settings put the downloads
  in a folder per artist and album, and each extension starts on the best quality it offers.

The lists of these tabs are rows as RustMusic's own. Each row has a button for what it is
mostly there for (play, retry, cancel, download) and a **more** button whose menu holds the
rest; a right click on the row opens the same menu, and a double click plays a downloaded
track. What Flacora did, or could not do, shows in a notice just above the player, with
**Undo** where it applies.

The theme follows RustMusic's light or dark setting. Flacora's extensions, preferences and history
are kept in RustMusic's own data folder, in `flacora`: `%LOCALAPPDATA%\RustMusic\data\flacora` on
Windows, `~/Library/Application Support/RustMusic/flacora` on macOS and
`~/.local/share/rustmusic/flacora` on Linux. The first time, RustMusic copies the standalone
Flacora's data folder there, if there is one; from then on the two are separate.

Downloads go to RustMusic's music folder: **Use RustMusic's Music Folder** is on from the start,
so new tracks land in the player's library and its folder watcher discovers them. Turn it off
under Flacora Settings to choose another folder. Until a music folder is chosen, downloads go to
`Music/Flacora`.

Flacora only downloads content your installed extensions and their services permit. Keep to the
services' terms and applicable copyright laws; no music service account is required by Flacora
itself, although an extension can have its own requirements.

## Audio formats

The player lists every file with one of these extensions (in any case) and plays most of
them with decoders built into the program, so nothing else needs to be installed:

| Plays | Listed, but cannot be played |
| ----- | ---------------------------- |
| MP3 (`.mp3`), FLAC (`.flac`), WAV (`.wav`), AIFF (`.aif`, `.aiff`), Ogg Vorbis (`.ogg`), AAC in ADTS (`.aac`), MP4 audio with AAC or ALAC (`.m4a`) | Opus (`.opus`), Speex (`.spx`), WavPack (`.wv`), Monkey's Audio (`.ape`), Musepack (`.mpc`) |

The second column has no decoder in RustMusic yet: those tracks appear in the lists with
their tags, in a fainter colour, and hovering over one says that it cannot be played. WMA
files are not listed at all. An `.ogg` file that holds Opus instead of Vorbis cannot be played
either.

## Covers and online extras

The cover of an album comes from the first of these sources that has one:

1. **The picture embedded in a music file** of the album: the front cover when there is one,
   otherwise the first other picture.
2. **An image file in the same folder** named `cover`, `folder`, `front` or `album`, with the
   extension `jpg`, `jpeg`, `png` or `webp`, in any case (`Folder.JPG` counts).
3. **The Cover Art Archive**, only when the setting "Find missing album covers online" is on
   (it is on by default) and the album has an artist and a name.

Only real images are shown (JPEG, PNG, GIF, WebP or BMP, recognised from their bytes).

What happens online, and when:

- A cover is only looked for when an album or track without a cover of its own appears on
  screen (in the grid, on a page or a shelf, in the player or in the queue). Scanning never uses the
  network.
- RustMusic sends the album's artist and name to the MusicBrainz web service
  (`musicbrainz.org`) to find the album, then downloads its front cover (500 pixels) from the
  Cover Art Archive (`coverartarchive.org`, which redirects to the Internet Archive where the
  images are stored). Nothing else is sent: no file, no path, nothing about your computer.
  Every request names the program in its User-Agent, `RustMusic/<version>
  ( https://github.com/notneedles/RustMusic )`, as MusicBrainz asks.
- At most one MusicBrainz request is sent per second, so the covers of a large library arrive
  one album at a time. After a network failure, online requests pause for a minute. An album
  is only matched when its name and artist match the MusicBrainz entry.
- Covers found online are kept on your computer, in the `covers` folder of the cache folder
  (see [Where the player keeps its files](#where-the-player-keeps-its-files)), up to 200 MB;
  the least recently used ones are deleted beyond that. When the services have no cover for an
  album, that answer is remembered for 30 days. Nothing is ever written into your music files.
- Neither service needs a key or an account. MusicBrainz's data is published under open
  licences; the cover images belong to their owners.

To turn it off, open **Settings** and switch off "Find missing album covers online". The
player then makes no network request for covers and only shows the covers in your files and
folders. Turning it on again looks again for the covers that were missing. (The look for a
new version is a separate switch; see [Updates](#updates).)

## Updates

RustMusic keeps itself up to date. Every version before 6.2.0 is deprecated: the players
from 5.5.0 to 6.1.0 cannot update to 6.2.0 or later, whose files are larger than the 200 MB
they accept (they say that it could not be installed). Download 6.2.0 or later by hand once,
as described in [Download and run](#download-and-run); RustMusic 6.1.1 updates itself.

RustMusic 5.5.0 and later keep themselves up to date. Players up to 5.4.2 cannot update to
5.5.0, because releases no longer have the archives they look for: they say that 5.5.0 is
available but not yet for their system. Download 5.5.0 by hand once, as described in
[Download and run](#download-and-run). RustMusic 5.2.0 and earlier never updated themselves.

**What happens.** A few seconds after the player starts, while you can already use it, it
asks GitHub once for the latest release of RustMusic. If that release is newer than the
running player, the player downloads the file for your system, checks it, and puts the new
program in place of the old one. Nothing restarts by itself: a small notice says
"RustMusic 5.5.0 is installed." with **Restart now** and **Later**, and Settings says the same.
**Restart now** closes the window as usual (the queue and the settings are saved) and starts
the new version. **Later** hides the notice; the new version starts the next time you open
RustMusic. Without a connection, or when GitHub does not answer, nothing pops up: Settings
says that it could not look for a new version, and the player tries again at its next start.

**What is contacted.** Only GitHub: its API (`api.github.com`) for the description of the
latest release, and GitHub's download host (`release-assets.githubusercontent.com`, where
`api.github.com` sends downloads) for the file. GitHub sees your computer's IP address and the
player's name and version (in the User-Agent, `RustMusic/<version>
( https://github.com/notneedles/RustMusic )`), as for any visit. No account, key or token is
used, and nothing about your music or your computer is sent. The release is found by the
repository's number on GitHub, not by its name, so a renamed or moved repository still works
and another repository that later takes the old name is never used.

**How the download is checked.** A release counts only when it is published (not a draft or a
pre-release) and its tag is a plain version number such as `5.5.0`. The file must be the one
made for your system (`RustMusic-<version>-<system>.exe`, `.AppImage` or `.dmg`), at most
512 MB (200 MB for the players up to 6.1.0), and exactly the size GitHub lists. Its SHA-256 checksum must be the one GitHub shows for
the file; a file for which GitHub shows no SHA-256 checksum is not installed. The new program
must then answer `--version` with the new version before it replaces anything:

- On Windows, the downloaded file is the program.
- On Linux, the downloaded file is an AppImage, and it replaces the AppImage the player was
  started from. The player only takes that file when the AppImage really started it (the
  `APPIMAGE` and `APPDIR` variables of the AppImage agree with where the player runs from, and
  the file is a real AppImage). The new AppImage is checked unpacked, so the check does not
  need FUSE.
- On macOS, the downloaded file is a disk image. It is attached read-only and hidden (it
  appears neither in the Finder nor on the desktop), `RustMusic.app` is copied out of it with
  its signature (at most 500 MB), and it is detached again, whatever happened.

The old program is renamed to `<name>.before-update` next to it (for example
`RustMusic-5.5.0-linux-x64.AppImage.before-update`, `RustMusic.exe.before-update` on Windows,
`RustMusic.app.before-update` on macOS), and removed at the next start. The new one takes the
old one's name, whatever it was. If anything fails, the running player stays as it was.

On Windows, the player then tells Windows that its program changed, so that the taskbar and
Explorer show its new picture and name. A player pinned to the taskbar keeps the name its pin
got when it was pinned, and Windows names a new pin with the name it remembered for the
program, so a pin made after an older version keeps "RustMusic music player". To fix it once:
start RustMusic 5.4.0 (or later), close it, start it again, then unpin it from the taskbar and
pin it again.

These checks catch a damaged, incomplete or swapped download and a file that differs from what
the release lists. They cannot tell whether the release itself was published by the right
person: the update trusts the RustMusic repository on GitHub exactly as a manual download from
it does.

**Switching it off.** Open **Settings** and switch off "Update automatically". The player then
never looks for a new version by itself. **Check now** in the same section still looks for one
and installs it when you ask.

**From a terminal.** `rustmusic --update` looks for a new version now, installs it, prints one
line saying what happened and exits, without opening the window (with the downloaded file, for
example `./RustMusic-<version>-linux-x64.AppImage --update`). Its exit status is 0 when the
player is up to date or was updated, 2 when GitHub could not be asked (offline, rate limit,
server error), and 1 when a new version was found but could not be installed. On Windows the
line shows in the console the program was started from (cmd or PowerShell do not wait for a
window program: `start /wait RustMusic-<version>-windows-x64.exe --update` keeps it apart from
the next prompt), or in a file when redirected.

**When it cannot install by itself**, a small notice says "RustMusic 5.5.0 is available." with
**Open the releases page**, which opens the
[releases page](https://github.com/notneedles/RustMusic/releases/latest) in your browser, and
**Later**, which hides it until the next start. Settings says why, with the same button. This
happens in these cases, and also when downloading or checking the new version failed:

- The player's folder cannot be written by your user, for example when it was put in a system
  folder by an administrator: "5.5.0 is available, but RustMusic cannot write to its folder."
  The player never asks for administrator rights.
- On macOS, RustMusic was opened straight from the Downloads folder or from the disk image
  without being moved (macOS then runs it from a temporary read-only copy): move
  `RustMusic.app` to the Applications folder, open it from there, and press **Check now**.
- On Linux, the player was not started from its AppImage (for example a program unpacked from
  it, or built from source): "This copy of RustMusic does not update itself".
- The player was built for another system than the five published ones: it only says that a
  new version exists.

A player installed through a package manager, or started from a folder that belongs to another
user, may need to be updated the same way it was installed.

## Discord

While a track plays, RustMusic can show it on your Discord profile, as music players do:
"Listening to RustMusic", with the album's cover, the title, the artist, and a bar with the
time played and the length of the track. The album's title is not shown, and pointing at the
cover shows no text: Discord would show that text as a third line under the artist too. When
you pause or stop, it disappears; a new track, a seek or playing again updates it within a few
seconds.

**Who sees it.** The people who can see your activity on Discord, under Discord's own
settings (in Discord: **User Settings**, **Activity Privacy**, "Share your detected activities
with others"). If that switch is off in Discord, nobody sees it.

**What it needs.** The Discord desktop program running on the same computer, signed in.
RustMusic talks only to that program, on the computer itself (a named pipe on Windows, a local
socket on macOS and Linux, including Discord installed as a Flatpak or a Snap). The Discord
website and the phone app cannot receive it. When Discord is not running, RustMusic looks for
it again every half minute, without a word. It never uses an account, a token or a key: the
Application ID written in RustMusic's code (`1578867972728946688`, the application named
"RustMusic" on Discord) is a public identifier that only tells Discord which name to show.

**The cover.** Discord shows pictures from the web, not from your computer. When "Find missing
album covers online" is on (see [Covers and online extras](#covers-and-online-extras)),
RustMusic asks MusicBrainz for the album, as it does for missing covers, and gives Discord the
address of a front cover in the Cover Art Archive. It tries each version of the album
MusicBrainz knows (the first five) until one has a cover there; for a track without an album,
or when none has, it looks up the track itself and tries the albums it appears on. The answer
is remembered (a track or album without a cover there is asked about again after 3 days, since
new albums often get their cover some days after they come out). When the services cannot be
reached, the question is asked again while the track plays: after 10 seconds, 30 seconds and a
minute, then every 5 minutes, and the cover replaces the logo as soon as it is found. A new
track waits up to three seconds for its cover before Discord is told, so the logo does not
flash. Only an album the Cover Art Archive does not have shows the RustMusic logo.

**What leaves the computer.** The title, the artist and the cover's address go only to the
Discord program on your computer, which shows them on your profile. With online
covers on and Discord switched on in RustMusic, only the artist with the album's title or the
track's title goes to MusicBrainz, and the Cover Art Archive is asked whether a cover exists;
nothing else is sent for this.

**Switching it off.** Open **Settings** and switch off "Show what I'm listening to on
Discord" (it is on by default). What Discord shows is cleared at once, and RustMusic stops
talking to Discord.

## Where the player keeps its files

| | Windows | macOS | Linux |
| --- | --- | --- | --- |
| Settings | `%APPDATA%\RustMusic\config\settings.json` | `~/Library/Application Support/RustMusic/settings.json` | `~/.config/rustmusic/settings.json` |
| Queue | `%APPDATA%\RustMusic\config\queue.json` | `~/Library/Application Support/RustMusic/queue.json` | `~/.config/rustmusic/queue.json` |
| Window size and position | `%APPDATA%\RustMusic\config\window.ron` | `~/Library/Application Support/RustMusic/window.ron` | `~/.config/rustmusic/window.ron` |
| Library cache | `%LOCALAPPDATA%\RustMusic\cache\library-cache.json` | `~/Library/Caches/RustMusic/library-cache.json` | `~/.cache/rustmusic/library-cache.json` |
| Covers found online | `%LOCALAPPDATA%\RustMusic\cache\covers\` | `~/Library/Caches/RustMusic/covers/` | `~/.cache/rustmusic/covers/` |
| Cover for the system's media panel | `%LOCALAPPDATA%\RustMusic\cache\now-playing\` | `~/Library/Caches/RustMusic/now-playing/` | `~/.cache/rustmusic/now-playing/` |
| Covers' web addresses for Discord | `%LOCALAPPDATA%\RustMusic\cache\discord-covers.json` | `~/Library/Caches/RustMusic/discord-covers.json` | `~/.cache/rustmusic/discord-covers.json` |

On Linux, `$XDG_CONFIG_HOME` and `$XDG_CACHE_HOME` replace `~/.config` and `~/.cache` when
they are set.

The settings file is small JSON. If it is damaged, the player starts with the default settings
and says so, and writes a new file the next time a setting changes. The queue file is small
JSON too (the paths of the queued tracks, their order, and the position); a damaged one is
ignored. `window.ron` is written by the window library (eframe). The library cache holds the
tags read from each file, so that the next start is quick; it is rebuilt when it is missing,
damaged or made for another folder. The `now-playing` folder holds at most two pictures: the
cover of the current track, when it is embedded in the file or was found online, written there
for the system's media panel. All of them can be deleted at any time (while the player is
closed, for the queue and the window).

## Known limits

- Opus, Speex, WavPack, Monkey's Audio and Musepack files are listed but cannot be played
  (no decoder yet).
- Right-to-left names (Hebrew, Arabic) are shown in the correct reading order, but aligned to
  the left like everything else.
- The programs are not signed with a paid certificate or notarized: Windows SmartScreen and
  macOS Gatekeeper warn on the first start (see [Download and run](#download-and-run)).
- There is no build for Windows on ARM or for 32-bit systems. You can build those yourself
  (see [Build from source](#build-from-source)); such a build only reports new versions.
- One music folder at a time. Changes in a folder on a network share, or one that cannot be
  watched, show only after the next check (every 10 minutes), **Rescan** or the next start.
- No playlists, no editing of tags and no equalizer. The sound device cannot be chosen: the
  default device is used.
- Media keys on Linux need a D-Bus session bus and a desktop that passes the keys to MPRIS
  players; on macOS they go to the app that played sound last. The system's volume, shuffle and
  repeat controls are not used.
- On Linux under Wayland, the window's position is not restored (the system places it). Under
  X11, RustMusic does not itself check that the restored position is on a connected screen; it
  relies on the window manager for that.
- Search shows at most 100 tracks.
- The queue cannot be saved as a playlist, and the current track cannot be removed from it
  (play another one, or clear the rest of the queue).
- "Recently added" follows the files' modification times: files copied without their times
  count as new, and a tag edit that changes a file makes it new again.
- The floating player is nearly opaque: what scrolls under it shows through only a little,
  without blur.
- The Linux AppImage adds no menu entry, and on Wayland the window may show a generic icon.
- Automatic updates work only in a folder your user can write to, and on Linux only for the
  AppImage (see [Updates](#updates)).

## The server: rustmusic --server

`rustmusic --server` runs a small local music library server, for people who want to build their
own client or use the library from scripts. It reads a folder of music files on the computer
it runs on and serves their tags, their cover images and the files themselves over HTTP:
tracks, albums and artists as JSON, covers as images, and audio that a browser can play and
seek. It is the same program as the player, started with `--server`: it opens no window and
plays nothing, and the player does not need it.

Everything essential comes from the music files, so it works fully offline and needs no key
and no account. When online extras are on and the computer is online, it can also fetch a
missing album cover from the [Cover Art Archive](https://coverartarchive.org) and look up
details of a track on [MusicBrainz](https://musicbrainz.org) (see
[Server online extras](#server-online-extras)).

No client is included: any program that can send HTTP requests can use it, for example
`curl` or a web front end running on `http://localhost:3000` (the default CORS origin). The
server answers the RustMusic icon as `/favicon.ico`.

Up to 5.4.2, the releases shipped the server as a separate program, `rustmusic-server`. It is
still in the repository for those who build from source (see
[Build from source](#build-from-source)) and behaves exactly like `rustmusic --server`; scripts
that started the downloaded `rustmusic-server` start `rustmusic --server` now.

### Starting the server

1. Open a terminal in the folder that holds the program you downloaded (see
   [Download and run](#download-and-run)).
2. Start the server:

   ```sh
   ./RustMusic-<version>-linux-x64.AppImage --server                      # Linux
   RustMusic.app/Contents/MacOS/rustmusic --server                        # macOS
   .\RustMusic-<version>-windows-x64.exe --server                         # Windows
   ```

   It logs `RustMusic 6.3.0 listening on http://127.0.0.1:8080` and runs until you stop it
   (Ctrl+C, or by closing its console window). That is all: no setting is required.
   `--server --help` lists the settings.
3. Ask for the tracks of a music folder:

   ```sh
   curl -G http://127.0.0.1:8080/tracks --data-urlencode "path=/home/me/Music"
   ```

On Windows the program is a window program, so in `--server` mode it shows its log in the
console it was started from (cmd, PowerShell or Windows Terminal), or opens a console window of
its own when started from a shortcut; output redirected to a file or a pipe stays there. A
window program does not hold the prompt of cmd: `start /wait RustMusic-<version>-windows-x64.exe
--server` keeps the log apart from the next prompt. On Linux, the AppImage needs the same
libraries as the player even for the server, since it is the same program.

To change a setting, write the lines you need (for example `RUSTMUSIC_PORT=9000`) in a file
called `.env` in the folder the server is started in (or one of its parent folders), or set
ordinary environment variables; variables already set in the environment take precedence over
the file. [`.env.example`](.env.example) in the repository lists them all. When a setting is
invalid, the server prints every problem and exits with status 1.

To build and run it from source: `cargo run --release -p rustmusic -- --server`, or the server
alone, without any window or sound library: `cargo run --release -p rustmusic-server`.

### Server settings

Settings are environment variables, optionally read from a `.env` file (see `.env.example`,
or `rustmusic --server --help`). All of them are optional. Empty or blank values count as unset. The player does not read
them.

| Name                        | Default                         | Meaning |
| --------------------------- | ------------------------------- | ------- |
| `RUSTMUSIC_HOST`            | `127.0.0.1`                     | Address the server listens on: an IP address or a host name. |
| `RUSTMUSIC_PORT`            | `8080`                          | Port the server listens on, from 1 to 65535. |
| `RUSTMUSIC_ALLOWED_ORIGINS` | `http://localhost:3000`         | Comma-separated list of origins allowed by CORS. Each one is a scheme, a host and an optional port, such as `https://music.example.org`. |
| `RUSTMUSIC_LIBRARY_ROOT`    | unset                           | When set, only folders and files inside this folder may be read (see [Library root](#library-root)). It must be an existing folder. |
| `RUSTMUSIC_ONLINE`          | `true`                          | `true` or `false`. With `false`, the [online extras](#server-online-extras) are off and the server makes no outgoing request of any kind. |
| `RUST_LOG`                  | `info`                          | Log filter: `error`, `warn`, `info`, `debug` or `trace` (or any `env_logger` filter). Logs go to standard error. |
| `RUSTMUSIC_MUSICBRAINZ_URL` | `https://musicbrainz.org/ws/2`  | Base address of the MusicBrainz web service. Only useful for tests. |
| `RUSTMUSIC_COVERART_URL`    | `https://coverartarchive.org`   | Base address of the Cover Art Archive. Only useful for tests. |

### API

All routes answer `GET` requests. Lists and errors are JSON with `snake_case` field names;
`/cover` answers an image and `/stream` an audio file. Examples assume the default address
`http://127.0.0.1:8080`; the answers below are trimmed (`…`).

| Route      | Parameters                                   | Answer |
| ---------- | -------------------------------------------- | ------ |
| `/`        | none                                         | Welcome message and version. |
| `/health`  | none                                         | `{"status": "ok", "version": "6.3.0", "online": true}` |
| `/favicon.ico` | none                                     | The RustMusic icon (`image/x-icon`). |
| `/tracks`  | `path`: folder                               | The tracks of the folder and the files that could not be read. |
| `/albums`  | `path`: folder                               | The albums of the folder and the files that could not be read. |
| `/artists` | `path`: folder                               | The artists of the folder and the files that could not be read. |
| `/search`  | `path`: folder; `query`: search text         | Matching tracks, albums and artists. |
| `/cover`   | `path`: audio file                           | The cover image of the file. |
| `/stream`  | `path`: audio file                           | The file itself, with `Range` support. |
| `/lookup`  | `path`: audio file                           | Details of the track from MusicBrainz. |

`path` is an absolute path, or a path relative to the library root when one is set. Remember
to URL-encode it (`curl -G --data-urlencode` does that). The folder routes read the folder and
all its sub-folders.

#### `GET /` and `GET /health`

```sh
curl http://127.0.0.1:8080/
```

```json
{ "message": "Welcome to RustMusic 6.3.0", "version": "6.3.0" }
```

`/health` answers `{"status": "ok", "version": "6.3.0", "online": true}`, where `online` says
whether the online extras are turned on. It never contacts anything.

`/favicon.ico` answers the RustMusic icon, so a browser tab pointed at the server shows it. It
may be cached for a day.

#### `GET /tracks?path=…`

```sh
curl -G http://127.0.0.1:8080/tracks --data-urlencode "path=/home/me/Music"
```

```json
{
  "tracks": [
    {
      "id": "4f1d2c7a9b03e5d8",
      "path": "/home/me/Music/Daft Punk/Discovery/01 One More Time.flac",
      "title": "One More Time",
      "artist": "Daft Punk",
      "album": "Discovery",
      "album_artist": "Daft Punk",
      "track_number": 1,
      "disc_number": 1,
      "year": 2001,
      "genre": "House",
      "duration_ms": 320357,
      "bitrate_kbps": 1011,
      "sample_rate_hz": 44100,
      "channels": 2,
      "format": "flac",
      "size_bytes": 40489012,
      "stream_url": "/stream?path=%2Fhome%2Fme%2FMusic%2FDaft%20Punk%2FDiscovery%2F01%20One%20More%20Time.flac",
      "cover_url": "/cover?path=%2Fhome%2Fme%2FMusic%2FDaft%20Punk%2FDiscovery%2F01%20One%20More%20Time.flac",
      "lookup_url": "/lookup?path=%2Fhome%2Fme%2FMusic%2FDaft%20Punk%2FDiscovery%2F01%20One%20More%20Time.flac"
    }
  ],
  "skipped": [
    {
      "path": "/home/me/Music/Misc/damaged.mp3",
      "reason": "the file could not be read as audio: …"
    }
  ]
}
```

Every supported audio file that can be read is a track, ordered by path, whether it has tags or
not:

- `title` is the title tag, or the file name without its extension.
- `artist`, `album`, `album_artist`, `track_number`, `disc_number`, `year` and `genre` come from
  the file's main tag (or its first tag) and are `null` when the tag is missing.
- `duration_ms`, `bitrate_kbps`, `sample_rate_hz` and `channels` come from the audio properties
  and are `null` when the file does not say.
- `format` is the lower-case extension and `size_bytes` the file size.
- `stream_url`, `cover_url` and `lookup_url` are relative addresses of `/stream`, `/cover` and
  `/lookup` for this file, with the path percent-encoded. A client finds out whether a cover
  exists by requesting `cover_url`.
- `id` is stable across runs and systems for the same path (see [Ids](#ids)).

`skipped` lists the audio files that could not be read (damaged, or not really in the format
their extension says), ordered by path, with a reason. Files with other extensions are ignored
and appear nowhere.

#### `GET /albums?path=…`

Same scan, grouped by album (see [How albums and artists are built](#how-albums-and-artists-are-built)):

```sh
curl -G http://127.0.0.1:8080/albums --data-urlencode "path=/home/me/Music"
```

```json
{
  "albums": [
    {
      "id": "9c2e41b07d5a3f18",
      "name": "Discovery",
      "artist": "Daft Punk",
      "year": 2001,
      "track_count": 14,
      "duration_ms": 3654000,
      "cover_url": "/cover?path=%2Fhome%2Fme%2FMusic%2FDaft%20Punk%2FDiscovery%2F01%20One%20More%20Time.flac",
      "tracks": [
        { "title": "One More Time", "track_number": 1, "…": "…" },
        { "title": "Aerodynamic", "track_number": 2, "…": "…" }
      ]
    }
  ],
  "skipped": []
}
```

`year` is the earliest year of its tracks, `duration_ms` the sum of their durations and
`cover_url` the cover address of its first track. `tracks` holds full track objects.

#### `GET /artists?path=…`

Same scan, grouped by artist:

```sh
curl -G http://127.0.0.1:8080/artists --data-urlencode "path=/home/me/Music"
```

```json
{
  "artists": [
    {
      "id": "e07a55c1f39b2d64",
      "name": "Daft Punk",
      "track_count": 15,
      "album_count": 1,
      "albums": [{ "name": "Discovery", "tracks": [{ "…": "…" }], "…": "…" }],
      "loose_tracks": [{ "title": "Live at the Club", "album": null, "…": "…" }]
    }
  ],
  "skipped": []
}
```

`track_count` counts the tracks whose artist tag is the artist, `albums` holds full album
objects and `loose_tracks` the artist's tracks without an album tag.

#### `GET /search?path=…&query=…`

Scans the folder and returns what matches the text, ignoring case: tracks whose title, artist,
album or album artist contains it, albums whose name or artist contains it, and artists whose
name contains it. Runs of spaces in the text count as one; it may be up to 200 characters.

```sh
curl -G http://127.0.0.1:8080/search --data-urlencode "path=/home/me/Music" --data-urlencode "query=daft"
```

```json
{
  "tracks": [{ "title": "One More Time", "artist": "Daft Punk", "…": "…" }],
  "albums": [{ "name": "Discovery", "artist": "Daft Punk", "…": "…" }],
  "artists": [{ "name": "Daft Punk", "…": "…" }]
}
```

#### `GET /cover?path=…`

Answers the cover image of an audio file with its content type (see [Server covers](#server-covers)),
or 404 `no cover image`.

```sh
curl -G http://127.0.0.1:8080/cover --data-urlencode "path=/home/me/Music/Daft Punk/Discovery/01 One More Time.flac" -o cover.jpg
```

#### `GET /stream?path=…`

Answers the audio file itself (see [Playback in a browser](#playback-in-a-browser)).

```sh
curl -G http://127.0.0.1:8080/stream --data-urlencode "path=/home/me/Music/Daft Punk/Discovery/01 One More Time.flac" -H "Range: bytes=0-1023" -o start.flac
```

#### `GET /lookup?path=…`

Looks the track up on MusicBrainz by its artist and title tags, with its album as a hint (see
[Server online extras](#server-online-extras)).

```sh
curl -G http://127.0.0.1:8080/lookup --data-urlencode "path=/home/me/Music/Daft Punk/Discovery/01 One More Time.flac"
```

```json
{
  "source": "musicbrainz",
  "recording_id": "1f1ad1ab-8a1f-4f33-a2a9-84a4b8b5e1d2",
  "title": "One More Time",
  "length_ms": 320357,
  "artists": [{ "id": "056e4f3e-d505-4dad-8ec1-d04f521cbb56", "name": "Daft Punk" }],
  "first_release_date": "2000-11-13",
  "releases": [
    {
      "id": "7b3a9c11-…",
      "title": "Discovery",
      "date": "2001-03-07",
      "country": "FR",
      "release_group_id": "48117b82-…",
      "release_group_type": "Album"
    }
  ],
  "url": "https://musicbrainz.org/recording/1f1ad1ab-8a1f-4f33-a2a9-84a4b8b5e1d2"
}
```

`releases` lists up to five releases that contain the recording, those named like the file's
album first. `length_ms`, `first_release_date` and the release fields are `null` when
MusicBrainz does not know them. The answer is 404 `the file has no artist tag` when the file
has no artist tag, 404 `no matching recording found` when nothing matches confidently, 502
`online lookup unavailable` when MusicBrainz cannot be reached or refuses the request, and 403
`online extras are turned off` with `RUSTMUSIC_ONLINE=false`.

#### Errors

Every error is a JSON object with a `message` in English:

```json
{ "message": "missing parameter: path" }
```

| Status | When | Messages |
| ------ | ---- | -------- |
| 400 | A parameter is missing or invalid, or the path is the wrong kind. | `missing parameter: path` (also `query`), `invalid parameter: path`, `path is not a folder`, `path is not a file`, `path is not a supported audio file`, `parameter query is longer than 200 characters`, `the file could not be read as audio` (`/lookup`), `invalid query parameters` (for example a repeated parameter) |
| 403 | The path is outside the library root, the `Host` header is refused, or online extras are off (`/lookup`). | `path is outside the library root`, `host not allowed`, `online extras are turned off` |
| 404 | The folder, file, cover or match does not exist, or the route (or method) is unknown. | `folder not found`, `file not found`, `no cover image`, `the file has no artist tag`, `no matching recording found`, `route not found` |
| 500 | Anything else, for example a folder that cannot be read. Details go to the log only. | `internal server error` |
| 502 | MusicBrainz could not be reached or refused the request (`/lookup`). | `online lookup unavailable` |

### How albums and artists are built

The player and the server group tracks the same way. For every supported audio file found in
the folder and its sub-folders (symbolic links are not followed), the tags and audio
properties are read with the [`lofty`](https://crates.io/crates/lofty) crate. Then:

- **Albums.** Tracks without an album tag belong to no album. For the others:
  - Within one folder, when any track of an album name carries an album-artist tag, that tag
    is the album artist of every track of that folder with that album name.
  - Tracks with an album artist belong to the album identified by album name and album artist,
    compared without case, even across folders: a two-disc album in `CD1` and `CD2` folders
    stays one album.
  - Tracks without one belong to the album identified by album name and folder: all the tracks
    of a folder with the same album name are one album, so a compilation without album-artist
    tags stays together. Two folders with the same album name and no album-artist tags give
    two albums.

  An album's `artist` is its album-artist tag; otherwise the track artist when all its tracks
  share one (ignoring case); otherwise `Various Artists`. Its tracks are ordered by disc
  number, track number, then title. Albums are ordered by artist, then name.
- **Artists.** An artist is a track-artist or album-artist tag, compared without case (the
  spelling of the first file by path is shown). A `Various Artists` that RustMusic only derived
  for a compilation without tags is not an artist; the compilation is listed under each of its
  track artists. `albums` holds the albums the artist has a track on or is the album artist
  of; `loose_tracks` holds their tracks without an album. Artists are ordered by name.
- <a id="ids"></a>**Ids.** Every `id` is the 64-bit FNV-1a hash, in 16 hexadecimal digits, of
  the track's path, of the album's identity (name and album artist, or name and folder path, in
  lower case except the path) or of the artist's name in lower case. It is the same on every
  run and every system for the same input, and changes when a file is moved or a tag is
  renamed.

### Server covers

`GET /cover?path=…` answers the cover of an audio file from the first source that has one:

1. **The picture embedded in the file**: the front cover when there is one, otherwise the first
   other picture.
2. **An image file in the same folder** named `cover`, `folder`, `front` or `album`, with the
   extension `jpg`, `jpeg`, `png` or `webp`, in any case (`Folder.JPG` counts). When several
   exist, the order of that list decides.
3. **The Cover Art Archive**, only when online extras are on and the file has an artist (or
   album-artist) tag and an album tag: the front cover (500 pixels) of the matching release
   group (see [Server online extras](#server-online-extras)).

Only real images are served: the content type of an embedded picture or a downloaded cover is
recognised from its bytes (JPEG, PNG, GIF, WebP or BMP), whatever type the file or the server
declares, and anything else counts as no cover from that source, so the next source is tried.
Folder images get the type of their extension. Every answer of the server carries
`X-Content-Type-Options: nosniff`, so browsers do not guess types either.

Otherwise the answer is 404 `no cover image`. An online failure is never an error here: it is a
404 too. Covers are only read when `/cover` is called, never during a scan.

### Playback in a browser

`GET /stream?path=…` answers the audio file itself with the content type of its format (for
example `audio/mpeg`, `audio/flac` or `audio/ogg`) and supports `Range` requests: a request
with `Range: bytes=…` gets 206 Partial Content with a `Content-Range` header. A browser can
therefore play and seek a track directly:

```html
<audio controls src="http://127.0.0.1:8080/stream?path=%2Fhome%2Fme%2FMusic%2Fsong.mp3"></audio>
```

Only files with a supported extension (the extensions in [Audio formats](#audio-formats)) are
served. Whether the browser can decode the format is up to the browser (MP3, AAC/M4A, FLAC,
WAV, Ogg Vorbis and Opus play in most browsers; APE, WavPack and Musepack usually do not).

### Server online extras

Two things can use the internet, and only when they are asked for: step 3 of `/cover` and
`/lookup`. Scans and everything else are purely local and never wait for the network.

- **What is sent.** Only text from the tags: the artist and album of a file to find its cover,
  its artist and title to look it up. Never a file, a picture, a path or anything about your
  computer.
- **To whom.** Search requests go to the MusicBrainz web service (`musicbrainz.org`); cover
  images come from the Cover Art Archive (`coverartarchive.org`, which redirects to the
  Internet Archive where the images are stored). Neither needs a key or an account. Every
  request carries the User-Agent `RustMusic/6.3.0 ( https://github.com/notneedles/RustMusic )`,
  as MusicBrainz asks.
- **One request per second.** MusicBrainz asks every application to send at most one request
  per second, and blocks addresses that send more. The server sends at most one MusicBrainz
  request per second for the whole program and queues the others; a request that would have to
  wait more than about 15 seconds gives up (404 for a cover, 502 for a lookup). When a client
  opens a large library for the first time and asks for the covers of many albums without a
  local cover, they therefore arrive at about one album per second, and some requests may give
  up and need to be repeated later. Albums with an embedded picture or a cover file are not
  affected. A 503 answer from MusicBrainz ("slow down") pauses the queue for five seconds (or as
  long as its `Retry-After` header asks, up to a minute) and is not retried.
- **Caching.** Results are kept in memory: the release group found for an artist and album
  (24 hours; "not found" for one hour), up to 256 cover images (64 MB in all), and up to 2,048
  lookups (24 hours; "not found" for one hour). Asking again for the same album or track sends
  nothing. The server never writes anything from the internet to disk or into your files, and
  local tags are never overridden by online data.
- **Confidence.** A release group is used only when its title is the album name (ignoring case
  and punctuation) and its artist credit, or one credited artist, is the tagged artist or is
  contained in it. A recording is used only when its title is the tagged title (a trailing part
  in brackets, such as `(Remastered)`, may be ignored) and its artist matches the same way.
- **Offline computers.** Requests time out after a few seconds. After a network failure, online
  requests are skipped for about a minute, so an offline computer does not wait on every cover.
- **Terms.** MusicBrainz's web service is free for non-commercial use; commercial use needs one
  of their [commercial plans](https://metabrainz.org/supporters/account-type) (see the
  [MusicBrainz API page](https://musicbrainz.org/doc/MusicBrainz_API)). Its data is published
  under open licences; cover images belong to their respective owners.
- **Turning them off.** Set `RUSTMUSIC_ONLINE=false`: the server then makes no outgoing request
  of any kind, `/cover` uses only local images and `/lookup` answers 403.

### Behaviour worth knowing

- **Loopback by default.** The server listens on `127.0.0.1`, so only programs on the same
  computer can reach it. Set `RUSTMUSIC_HOST=0.0.0.0` (or another address) to reach it from
  other computers. The server has no authentication: anyone who can reach it can list and
  download the audio files the server's user can read and trigger online lookups. Use a library
  root and a firewall when you open it to a network.
- **`Host` check.** While the server listens on a loopback address, it accepts only requests
  whose `Host` header is `localhost`, `127.0.0.1` or `[::1]` with the server's port (the port
  may be left out when it is 80); others get 403 `host not allowed`. This blocks web pages that
  try to reach the server through DNS rebinding. On any other address the check is off.
- <a id="library-root"></a>**Library root.** Without `RUSTMUSIC_LIBRARY_ROOT`, any folder or
  audio file the server's user can read can be requested. With it, `path` may be relative to the
  root (`.` is the root itself) and paths outside it, including through `..` or symbolic links,
  are refused with 403, even when they do not exist. This applies to every route that takes a
  `path`.
- **Paths.** Paths are canonicalised, so the paths in the answers are absolute, with symbolic
  links of the requested folder itself resolved. On Windows they have the usual `C:\…` form.
- **CORS.** Only the origins in `RUSTMUSIC_ALLOWED_ORIGINS` get CORS headers, for `GET`
  requests with the headers `Accept`, `Content-Type`, `Authorization` and `Range`; the
  `Content-Range`, `Accept-Ranges` and `Content-Length` headers are exposed to their scripts.
  Programs that are not browsers, such as `curl`, are not affected by CORS. An `<audio>` or
  `<img>` element without the `crossorigin` attribute does not need CORS either.
- **Tag cache.** Reading tags is the slow part of a scan. The information read from each file
  is kept in memory while the file's size and modification time stay the same (up to 100,000
  files), so scanning the same folder again, or calling `/albums` after `/tracks`, does not
  read the files again; changed files are read again. The cache is lost when the server stops.
- **Large folders.** A scan answers when the whole folder has been read. The first scan of a
  large library can take a while, so give your client a generous timeout, or scan it folder by
  folder.
- **No storage.** The server writes nothing to disk.

## Build from source

You need Rust 1.100 or later (install it with [rustup](https://rustup.rs)). On Linux, the
player also needs the ALSA development files and `pkg-config` to build (on Debian and Ubuntu:
`sudo apt install libasound2-dev pkg-config`); the server needs nothing else.

```sh
git clone https://github.com/notneedles/RustMusic.git
cd RustMusic
cargo build --release --locked --workspace
./target/release/rustmusic            # the player
./target/release/rustmusic --server   # the server, in the same program
./target/release/rustmusic-server     # the server alone
```

`cargo run --release -p rustmusic` builds and starts the player in one step, and
`cargo run --release -p rustmusic-server` the server. `cargo build --release -p rustmusic-server`
builds only the server, without any window or sound library.

The repository is a Cargo workspace with one version and one `Cargo.lock`:

| Folder          | Package            | What it is |
| --------------- | ------------------ | ---------- |
| `crates/core`   | `rustmusic-core`   | The shared library: scanning, tags, albums and artists, covers, the MusicBrainz and Cover Art Archive client. No window, sound or HTTP server. |
| `crates/server` | `rustmusic-server` | The HTTP server: a library that `rustmusic --server` runs, and the program `rustmusic-server` (not in the releases). |
| `crates/player` | `rustmusic`        | The desktop player (program `rustmusic`, which also runs the server with `--server`), written with [egui](https://github.com/emilk/egui) and [rodio](https://github.com/RustAudio/rodio). |

On Windows, both programs carry the icon in `assets/icon.ico`, embedded by their `build.rs`
when they are built on Windows. The player bundles the Inter font from `assets/fonts/`, and
the text of its licence and of RustMusic's own (`rustmusic --licences`).

## Development

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

The tests need no internet access and no real music file:

- Unit tests live next to the code in each crate's `src/`.
- `crates/server/tests/api.rs` starts the server in-process on a temporary folder of WAV and
  MP3 files that the tests generate, against a mock MusicBrainz and Cover Art Archive
  ([wiremock](https://crates.io/crates/wiremock)); `crates/server/tests/startup.rs` starts the
  `rustmusic-server` program itself.
- `crates/player/tests/ui.rs` drives the player's interface with
  [egui_kittest](https://crates.io/crates/egui_kittest) on a generated library, with a fake
  sound output.
- `crates/player/tests/hidden.rs` drives the player without any window or drawing, as when
  the window is minimised or hidden: the next track starts when one ends, media keys work, the
  system's media panel is told what plays and the queue is saved.
- `crates/player/tests/update.rs` runs a copy of the built player with `--update` against a
  fake GitHub (wiremock), whose releases hold a small stand-in for the new version
  (`rustmusic-update-test-program`, which answers `rustmusic 9.9.9`), packed as each system's
  release file: the program on Windows, an AppImage on Linux (the copy is told that it runs
  from an AppImage), and a real disk image made with `hdiutil` on macOS. A newer release
  replaces the copy; the same or an older version, drafts, pre-releases and other tags change
  nothing; a wrong, missing or unreadable digest, a wrong size, a damaged file, a disk image
  that cannot be opened or holds no app, an `APPIMAGE` that cannot be trusted, or a program
  that gives the wrong version are refused and leave the copy as it was; a rate limit, a server
  error or no server give exit status 2; a folder that cannot be written is reported. The player only reads its
  test variables (`RUSTMUSIC_UPDATE_API`, `RUSTMUSIC_UPDATE_PRETEND_VERSION`,
  `RUSTMUSIC_UPDATE_TOKEN`) when built with the `update-test-hooks` feature, which the
  published programs never are, so this test needs it:

  ```sh
  cargo test --locked -p rustmusic --features update-test-hooks --test update
  ```

- `crates/player/tests/discord.rs` runs the connection to Discord against a fake Discord (a
  Unix socket in a temporary folder on macOS and Linux, a named pipe on Windows): the
  handshake, the activity of a playing track, the update after a seek, the clear on pause, the
  clear and close when switched off or when the program exits, and connecting again after
  Discord restarts. No real Discord is needed or contacted.
- `crates/player/tests/rtl.rs` checks the layout of Hebrew and Arabic names with real fonts.
  It only runs on Linux and needs the Noto fonts (`sudo apt install fonts-noto-core`); without
  them it fails rather than skipping.
- `crates/player/tests/mpris.rs` (Linux) starts the player's media controls on a D-Bus
  session bus, checks that it is listed as an MPRIS player that shows the current track, and
  that `PlayPause`, `Next` and `Play` calls from another connection reach playback (with the
  fake sound output). It needs a session bus of its own, so it is ignored by default; run it
  with `dbus-run-session` (package `dbus`):

  ```sh
  dbus-run-session -- cargo test --locked -p rustmusic --test mpris -- --ignored
  ```

The player has a self-test that opens the real window on a small generated library, visits
the pages, draws frames and exits with status 0 when everything worked. It also prints one
line saying whether the system's media controls were set up (and through which interface, or
why not), and one saying whether this build can update itself (it never goes online):

```sh
cargo run -p rustmusic -- --self-test
```

On a Linux machine without a screen, run it under Xvfb with Mesa's software drivers
(`sudo apt install xvfb libxkbcommon-x11-0 libvulkan1 mesa-vulkan-drivers libegl1 libgl1-mesa-dri`):

```sh
xvfb-run -a -s "-screen 0 1280x800x24" target/debug/rustmusic --self-test
```

Screenshots of the main screens are rendered by an ignored test, into the folder named by
`SCREENSHOT_DIR` (or `target/screenshots`), at 1280 × 800, at 1920 × 1080 (files ending in
`-1920`) and at the smallest window, 900 × 600 (files ending in `-small`). It needs a wgpu adapter; Mesa's software Vulkan
(lavapipe) is enough, and the Noto fonts give the sample names in other scripts:

```sh
SCREENSHOT_DIR=$PWD/screenshots cargo test --locked -p rustmusic --test screenshots -- --ignored --nocapture
```

GitHub Actions:

- `.github/workflows/ci.yml` runs on Linux for every push and pull request: formatting,
  clippy (also with the `update-test-hooks` feature), the tests, the update test against a
  fake GitHub, the server's smoke test against `rustmusic --server` and `rustmusic-server`,
  checks of `--server --help` and `--licences`, a check that the server pulls in no window,
  sound or update crate, the media
  controls test on a private D-Bus session bus, and the player's self-test under Xvfb (with a
  session bus, so that its media controls are set up). A second job renders the screenshots and keeps them as the
  `screenshots` artifact.
- `.github/workflows/release.yml` builds the five release files, each on its own runner:
  - Windows x64 (`windows-latest`): the tests, the program built with the C runtime linked in
    (checked: it does not refer to `VCRUNTIME140.dll`), a check that it carries one icon and
    one version information, as "RustMusic", the server's smoke test, the self-test and
    `--licences`.
  - Linux x64 and arm64 (`ubuntu-22.04` and `ubuntu-22.04-arm`, so glibc 2.35): the tests, the
    program, and the AppImage, assembled by hand (the program, `AppRun`, the `.desktop` file,
    the icons and the licences, no library) and built by appimagetool with the type-2 runtime,
    both from named releases and checked against their SHA-256 sums before use. The AppImage
    is started normally (FUSE) and with `--appimage-extract-and-run`, its contents and its
    lack of update information are checked, and it runs the server's smoke test, the
    self-test under Xvfb (pointed at a D-Bus session bus that does not exist, which checks that
    the player works without one) and `--update`, where it must see itself as an AppImage.
  - macOS on Apple Silicon and on Intel (`macos-latest` and `macos-15-intel`): the tests,
    `RustMusic.app` (with `Info.plist`, an icon made from `assets/icon-1024.png` with every size
    up to 1024 pixels, checked, the licences, and an ad-hoc signature, verified), and the
    compressed disk image with a link to Applications. The disk image is attached, its contents
    checked, and the app copied out of it runs the self-test, the server's smoke test and
    `--version`.

  Each file is checked by `.github/scripts/check-package.sh` (its name, its kind, its size and
  the version its program answers). On each system the update test against a fake GitHub runs
  with the other tests (on Windows it shows that a running `rustmusic.exe` is replaced), and
  then a copy of the same package built with the test feature, told that it is version 0.0.1,
  updates itself through a small fake GitHub (`.github/scripts/fake-github.py`) to this run's
  real file, and must then be byte for byte that file (on macOS, the installed app must equal
  the one in the disk image). The shipped program is run with `--update` and
  `RUSTMUSIC_UPDATE_API` set to a closed local port: since published programs ignore that
  variable, it must ask the real GitHub over HTTPS and say that it is up to date (or, when the
  runner is rate-limited, that it could not check). A separate job, which the publishing does
  not wait for, builds the player with the test feature on each system, tells it that it is
  version 0.0.1 and lets it update a copy of itself from the latest real release, then checks
  that the copy now is that release; while the latest release has no file for a system, it
  says so in a notice and ends there.

  The smoke test starts `rustmusic --server` with no configuration except
  `RUSTMUSIC_ONLINE=false` and a free port; it must answer `/health` with the right version,
  refuse a foreign `Host` and list an empty folder. Pushing a tag that is exactly the
  workspace version (for example `6.3.0`) also creates the GitHub release with the five files
  and that version's section of `CHANGELOG.md` as notes, or adds the files to the release if
  it already exists. Starting the workflow by hand is a dry run that only keeps the files as
  workflow artifacts; it can build all systems, Windows, Linux (both), macOS (both), or Linux
  x64 and Windows.

## Licence and credits

RustMusic is released under the [MIT License](LICENSE).

- The player's interface font is [Inter](https://rsms.me/inter/), by the Inter Project
  Authors, under the SIL Open Font License 1.1 (`assets/fonts/Inter-LICENSE.txt`).

Both licences are built into the program: `rustmusic --licences` prints them, and **Licences**
in the About group of the settings shows them. The macOS app also has them in
`Contents/Resources`, and the Linux AppImage in `usr/share/licenses/rustmusic`.
- Album information and covers found online come from [MusicBrainz](https://musicbrainz.org)
  and the [Cover Art Archive](https://coverartarchive.org). MusicBrainz's data is published
  under open licences; cover images belong to their respective owners.
