# Changelog

All notable changes to RustMusic are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project
uses version numbers of the form `MAJOR.MINOR.PATCH`. Versions before 3.0.0 were development
versions without a changelog.

## [6.3.0] - 2026-12-07

A catalog's results can be shown one kind at a time, and an album or a playlist is downloaded
whole from its row. Flacora downloads the best quality by default, and new settings sort the
downloads into a folder per artist and album. The server, its routes and its answers are
unchanged.

### Added

- A catalog's results can be shown one kind at a time: **Tracks**, **Albums**, **Playlists**
  or **Artists**, with the pills over the list. The albums of a search no longer hide under
  its tracks.
- An album or a playlist of a catalog is downloaded whole from its row: its download button
  asks the catalog for its tracks, queues them all and comes back to the list, with a notice
  that says how many were queued.
- **Select All Tracks** over a catalog's result selects every track of it at once.

### Changed

- Flacora downloads the best quality by default: each extension that lets you choose a
  quality starts on its best one (Hi-Res where the service has it) instead of CD quality,
  with the fallback to the next best where the extension has one. A quality you chose
  yourself is kept; the choice shows where links are pasted and in the extension's options.
- New Flacora settings put the downloads in a folder per artist and album (**Folder
  Organization: Artist / Album**) instead of one folder. Settings that exist are kept.

## [6.2.0] - 2026-12-07

RustMusic comes with all 22 of Flacora's extensions. **Every earlier version is deprecated:
use 6.2.0 or later.**

Players up to 6.1.0 cannot update themselves to this version: its files are about 265 to
285 MB, more than the 200 MB their updater accepts, and they say that 6.2.0 could not be
installed. Download this version once by hand (see the README); from then on it updates
itself. RustMusic 6.1.1 updates itself to it. The server, its routes and its answers are
unchanged.

### Changed

- All 22 of Flacora's extensions are built in: `amazon-web`, `apple-web`, `lucida`,
  `spotify-web`, `tidal-web`, `ytmusic-web` and `zarz` join the 15 that came with 6.1.1. As
  before, each is installed once when Flacora first starts, an extension you removed is not
  installed again, and one you already have is not replaced.
- A release file may be up to 500 MB (200 MB before), within the 512 MB that the updater
  accepts since 6.1.1.

### Deprecated

- Every version before 6.2.0. The players up to 6.1.0 cannot install this version or a later
  one by themselves; the older ones had already stopped (see 5.5.0).

## [6.1.1] - 2026-12-07

The first published release of RustMusic 6.1. 6.1.0 was tagged but never published: with every
extension built in, its files were about 266 MB, more than the 200 MB that the release check
and the updater of the players already installed accept. Everything listed under 6.1.0 in
CHANGELOG.md is in this release, with 15 of the 22 extensions built in. The server, its routes
and its answers are unchanged.

### Changed

- RustMusic comes with 15 of Flacora's extensions instead of all 22, so that its files stay
  under 200 MB and every installed player can update itself: `betterlyrics`, `cyan-dl`,
  `deezer-web`, `doubledouble`, `flacdownloader`, `lrc-red`, `lrclib`, `lyricsplus`,
  `monochrome`, `musicbrainz`, `musixmatch`, `odesli`, `odskyler`, `qobuz-web` and `squigly`.
  The other seven (`amazon-web`, `apple-web`, `lucida`, `spotify-web`, `tidal-web`,
  `ytmusic-web` and `zarz`) wait in `vendor/extensions/later` for a later release; until then
  they are installed by hand, as before.
- The updater accepts release files up to 512 MB (200 MB before), so that a later release can
  come with every extension and still be installed by the players from this version on.

## [6.1.0] - 2026-12-07

Flacora's page has RustMusic's own look, RustMusic comes with Flacora's extensions built in,
and Flacora keeps its data in RustMusic's own folder. Its Library section no longer keeps a
processor busy while it is open. The server, its routes and its answers are unchanged.

### Added

- RustMusic comes with Flacora's extensions: the packages of `vendor/extensions` are built into
  the program and installed once each when Flacora first starts, in the background. An
  extension you remove is not installed again, and one you already have is not replaced.

### Changed

- Flacora keeps its extensions, settings and download history in RustMusic's own data folder
  (`flacora` in it) instead of sharing the standalone Flacora's. The first start copies the
  standalone Flacora's data there, so nothing has to be installed again.
- Downloads go to RustMusic's music folder from the start: **Use RustMusic's Music Folder** is
  on in new Flacora settings. Settings copied from the standalone Flacora are kept as they were.
- Flacora's page has RustMusic's own look throughout. The queue, a catalog's results, the
  download history and the extensions are rows separated by hairlines, as RustMusic's lists:
  a cover, a title over a grey line, the state at the right, one button for what the row is
  mostly there for (play, retry, cancel, download) and a **more** menu with the rest, which a
  right click on the row opens too. A double click plays a downloaded track. The buttons are
  RustMusic's own (the rounded ones of its settings, and its accent button for what a line is
  there for), the fields are rounded as the search field, the choices (the downloader, a
  quality, the file names, the sort order) are buttons that open a menu with the one in use
  ticked, the filters are pills with the chosen one in the accent colour, and the settings are
  grouped as RustMusic's own, with its switches.
- A download's progress fills the line under its row; a job that gives no figure shows a
  stretch moving along it.
- The tabs of Flacora's sections stay in place while the page scrolls, and each section keeps
  its own place in its list.
- Flacora's notices (what was done, with **Undo** where it applies, and what went wrong) show
  just above the floating player, as RustMusic's own, instead of at the end of the page. A
  notice stays while the pointer is on it.
- The Extensions section says when the version feed knows a newer version of an extension,
  beside its name, and each extension has a coloured mark for its state (online in green).
- The Catalog section shows a home feed under the headings of its sections.
- A queue with several downloads waiting has **Cancel All…**, which asks first.

### Fixed

- With Flacora's Library section open, RustMusic no longer looks at every file of the download
  history again at each frame, which kept a processor busy and the window redrawing for as
  long as the section was shown. The files are looked at when the section opens.
- A long queue or download history is as cheap to show as the rows in view: the rows out of
  view are not laid out, and their covers are not loaded.
- Flacora's covers take far less graphics memory: they are kept at the size they are shown at,
  not at the size they were downloaded at. A cover that had been dropped to make room is
  loaded again when its row comes back into view; it stayed empty before.
- Flacora's notices go away on time by themselves, not at the next move of the pointer.
- The history loading at the start is no longer taken for a new download, which scanned the
  music folder a second time; a download landing in a full history (500 entries) now is.
- The services of the Library section keep their order; they could change place from one
  frame to the next.
- **Default extensions** in Flacora's settings names the chosen extension, not its identifier.
- A catalog item with no detail is shown as "Track", not "Track · Track".
- Enter in the links field starts the download without leaving an empty line in the field.

## [6.0.1] - 2026-12-06

The first published release of RustMusic 6: Flacora, the lossless downloader, is a page of its
own inside RustMusic. 6.0.0 was tagged but never published, because it could not be built on
GitHub; everything listed under 6.0.0 in CHANGELOG.md is in this release. The server, its
routes and its answers are unchanged.

### Added

- A **Flacora** button on the welcome screen, so Flacora can be used before a music folder is
  chosen.

### Fixed

- RustMusic builds from its repository alone: Flacora's engine is now part of it, in
  `vendor/flacora` with its licence, instead of a folder next to it.
- Screen readers announce Flacora's settings for the file name, the folder organization and the
  number of concurrent downloads.
- The Linux builds install the keyboard library's development files (`libxkbcommon-dev`), which
  Flacora's interface library needs.

## [6.0.0] - 2026-12-06

Flacora is now built into RustMusic as a full page of its own. Download lossless music, browse
catalogs, inspect your download history and manage extensions without leaving the player.
The server, its routes and its answers are unchanged.

### Added

- **Flacora**, a complete lossless downloader page inside RustMusic: paste track or collection
  links, let installed extensions handle the download, and play the result without leaving the
  window. Five sections in one page:
  - **Downloads**: paste links, pick a service and quality, monitor the queue (active,
    choosing, failed, done), retry or cancel jobs, show or hide each job's log, and play or
    reveal a finished file.
  - **Catalog**: search or browse the catalogs of installed providers, open collections,
    select tracks and send them to Downloads in one click.
  - **Library**: the full download history, searchable and filterable by service or sort
    order; play, inspect (sample rate, bit depth, tags), re-download or remove any entry;
    export to CSV or JSON.
  - **Extensions**: install `.fext` packages by picking them or dropping them anywhere in the
    window, check status, check for updates, open the data folder, configure per-extension
    options and remove extensions.
  - **Settings**: download folder (or link it to RustMusic's music folder so new files appear
    automatically), file naming, folder layout, concurrent jobs, FFmpeg and CloakBrowser
    helpers, and a link to Flacora's shared data folder.
- **Flacora** in the sidebar, between Home and the Library section.
- Dropped `.fext` packages anywhere in the window are installed directly into Flacora.
- Files downloaded through Flacora into RustMusic's music folder trigger the automatic scan
  and appear in the library at once.

### Changed

- The version jumps from 5.x to 6.0.0 because this release adds a major new feature
  (the integrated Flacora page) and a new dependency on the Flacora library.

The settings file of 5.5.1 is read as it is; Flacora starts with its own defaults.

## [5.5.1] - 2026-12-06

The search field's magnifier and text start at the left of the field again. The server, its
routes and its answers are unchanged.

### Changed

- The search field's magnifier and text start at the left of the field again, as in 5.4.2;
  they stay in the middle of its height, the hint as well as the text you type.

## [5.5.0] - 2026-12-06

One file per system instead of archives, two more systems (Linux on arm64 and Macs with Intel
processors), and the server inside the player's program (`rustmusic --server`). The search
field's magnifier and text sit together in the middle of the field. The server's routes and
answers are unchanged.

Players up to 5.4.2 cannot update themselves to this version, because they look for the
archives that releases no longer have: they say that 5.5.0 is available but not yet for their
system. Download this version once by hand (see the README); from then on it updates itself
again.

### Added

- Releases are one file per system, ready to start: `RustMusic-<version>-windows-x64.exe` (the
  program), `RustMusic-<version>-linux-x64.AppImage` and `RustMusic-<version>-linux-arm64.AppImage`
  (AppImages) and `RustMusic-<version>-macos-arm64.dmg` and `RustMusic-<version>-macos-x64.dmg`
  (disk images holding `RustMusic.app`).
- Builds for Linux on arm64 and for Macs with Intel processors.
- `rustmusic --server` runs the HTTP server, exactly as `rustmusic-server` did: the same
  settings, `.env` file, log and exit statuses. `rustmusic --server --help` lists the settings.
  On Windows, the log shows in the console the server is started from, or in a console window
  of its own when it is started from a shortcut; Ctrl+C or closing that console stops it.
- `rustmusic --licences` prints the licences of RustMusic and of its interface font, and
  **Licences** in the About group of the settings shows them. The macOS app also holds them in
  `Contents/Resources`, and the AppImages in `usr/share/licenses/rustmusic`.

### Changed

- Updates download the one file made for the system and check its exact size and GitHub's
  SHA-256 digest of it; a file without a readable SHA-256 digest is not installed. On Linux,
  the AppImage the player was started from is replaced (a Linux copy started any other way says
  that a new version exists and does not update itself); on macOS, the app is copied out of the
  disk image.
- On Windows, `--version`, `--update`, `--licences` and `--help` print to the console they are
  started from (before, their output only showed when redirected to a file).
- The magnifier and the hint, or the text you type, sit side by side in the middle of the
  search field and stay centred as the text changes; a text too long for that starts from the
  left side as before. A click anywhere on the field, the magnifier included, puts the cursor
  in it.

### Removed

- The release archives (`.zip` and `.tar.gz`) and `SHA256SUMS.txt`: GitHub's digest of each
  file takes the place of the sums file.
- The separate `rustmusic-server` program in the releases; `rustmusic --server` replaces it.
  It is still in the repository for those who build from source.
- The README, the changelog, the licence files and `.env.example` beside the program: they are
  in the repository, and the licences are built into the program.

### Fixed

- The search field's hint sat about 2 points higher than the magnifier; it is now centred on
  the field like the magnifier and the typed text.

## [5.4.2] - 2026-12-06

A cleaner Discord card whose cover no longer goes missing, album and artist pages without the
strip at the top, a lighter floating player with links to the artist and the album, and the
mouse's back button. The server, its routes and its answers are unchanged.

### Added

- The mouse's back button goes back to the previous page, on every page (not while a menu is
  open).

### Changed

- The Discord card no longer shows the album's title as a third line under the artist. The
  text shown when someone points at the cover went with it, because Discord uses one field for
  both. The album's title is still used to find the cover.
- Album and artist pages no longer have an empty strip at the top with a round back button
  and a round rescan button: the cover or the picture starts at the top of the page, as far
  from the top as from the side, and the album page keeps the wash of the cover's colour behind
  it. Escape or the mouse's back button goes back; **Rescan** stays in Settings and on the
  other pages.
- The playing track in the middle of the floating player no longer sits on a lighter block:
  its cover, title, artist and position line are drawn on the player itself.
- In the floating player, the artist and the album of the playing track are two links: the
  artist opens the artist's page, the album opens the album.

### Fixed

- The Discord card no longer shows the logo for albums whose cover the Cover Art Archive has:
  checking for the cover is quicker (the archive's first answer is enough), a check that fails
  is tried again after 10 seconds instead of 10 minutes, and it goes before the player's own
  picture downloads. "No cover" is now believed for 3 days instead of 30, and the answers of
  5.4.1 without a cover are checked again.

## [5.4.1] - 2026-12-06

The Discord card shows the album and its cover far more often. The server, its routes and its
answers are unchanged.

### Changed

- The Discord card shows the album's title under the artist and when someone points at the
  cover, instead of "RustMusic"; a track without an album shows no third line.
- A new track waits up to three seconds for its cover before Discord is told, so the logo no
  longer flashes before the cover.
- Covers for Discord are also found through the track itself: for a track without an album,
  or when no version of its album has a cover, MusicBrainz is asked for the recording and the
  albums it appears on are tried. Albums that 5.4.0 found without a cover are asked once more.

### Fixed

- When MusicBrainz knew several versions of an album, only the first was asked for a cover in
  the Cover Art Archive, so the logo showed even when another version had a cover. Now each
  version is tried in turn (the first five).

## [5.4.0] - 2026-12-05

Discord Rich Presence: while a track plays, your Discord profile shows it. The server, its
routes and its answers are unchanged.

### Added

- **Discord Rich Presence**, on by default: while a track plays and the Discord desktop
  program runs on the same computer, your Discord profile shows "Listening to RustMusic" with
  the title, the artist, the album's cover and a bar with the time played and the length; the
  text "RustMusic" shows when someone points at the cover. Pausing or stopping clears it; a new
  track, a seek or playing again updates it. RustMusic talks only to the Discord program on
  the computer (a named pipe on Windows, a local socket on macOS and Linux, including the
  Flatpak and Snap of Discord), looks for it again every half minute when it is not running,
  and never uses an account, a token or a key. Covers come from the Cover Art Archive when
  "Find missing album covers online" is on and the album is found there (the answer is
  remembered for each album); otherwise the RustMusic logo is shown.
- **Discord** in Settings: the switch "Show what I'm listening to on Discord" and a line
  saying whether RustMusic is connected to Discord. Switching it off clears what Discord shows
  at once.
- `rustmusic --self-test` prints a line saying that Discord Rich Presence is built in (the
  self-test never connects to Discord).

### Fixed

- On Windows, after an update the taskbar could keep showing the player's old picture and,
  for a running window, its old name ("RustMusic music player"): Windows remembers both per
  program file, and an update replaces the file in place. The player now tells Windows that
  its program changed, right after an update and at its first start afterwards, and drops the
  old name Windows remembered for it, so both are read again. A pinned player keeps the name
  its pin got when it was made, and Windows named new pins with the old name it remembered,
  so pinning again did not help before. To get "RustMusic" on a pinned player: start 5.4.0,
  close it, start it again (Windows then remembers the new name), then unpin it and pin it
  again.

The settings file of 5.3.2 is read as it is; Discord Rich Presence is on when it has no
setting for it.

## [5.3.2] - 2026-12-05

Clickable things look clickable, album and artist pages scroll as one piece, scroll bars keep
out of the way, and the logo smiles. The server, its routes and its answers are unchanged.

### Changed

- **The mouse cursor becomes a hand** over everything that does something on one click:
  buttons, the sidebar, album and artist cards, section titles, menus, switches, the theme
  choice, the floating player's controls, the seek bar and the volume, and the queue's
  buttons. Disabled buttons keep the arrow, the search field keeps the text cursor, and a
  track row keeps the arrow (one click selects it, a double click plays it). Some controls
  that did not change under the pointer now do, like their neighbours: the switches, the
  theme choice, the shuffle and repeat buttons when they are on, the queue button while the
  queue is open, the queue's **Clear**, and the link to the files that could not be read.
- **Album and artist pages no longer have a bar across the top.** The page scrolls as one
  piece from the top of the window, the cover's colour scrolling away with it, and nothing is
  cut off at its edges; the back and rescan buttons float over the page as small round
  buttons.
- **Scroll bars are thinner and quieter, and sit at the edge of the page**, clear of the rows
  and cards (in the queue, at the edge of its panel). They show while the pointer is over the
  list or it scrolls, and fade away otherwise.
- **A new logo**: the same character, now smiling. On macOS the application's icon now has
  every size up to 1024 pixels, so it is sharp in the Dock.

## [5.3.1] - 2026-12-05

The sidebar and the queue fill their side of the window, a highlighted track row is a little
wider than the lines between rows, and the player has its plain name on Windows. The server,
its routes and its answers are unchanged.

### Changed

- **The sidebar and the queue panel (Playing Next) now fill their side of the window** from
  top to bottom, instead of floating with a gap around them: no black border above, below or
  beside them any more. They keep their colour, their width and the place of everything in
  them, with a thin line where they meet the page.
- **Track rows**: the rounded fill of a hovered or selected row is now a little wider than the
  lines between the rows, which sit inside it.
- On Windows the player is now named "RustMusic" in the taskbar and Task Manager (it was
  "RustMusic music player").

## [5.3.0] - 2026-12-05

The player keeps itself up to date: when the computer is online, it looks for a new version on
GitHub at start and installs it for the next start. The server, its routes and its answers are
unchanged.

RustMusic 5.2.0 and earlier cannot update themselves: install 5.3.0 by hand once more, as
before. From 5.3.0 on, new versions arrive by themselves.

### Added

- **Automatic update**, on by default: a few seconds after a normal start, the player asks
  GitHub once for the latest release of RustMusic, without slowing the window. When it is
  newer, the archive for your system is downloaded, checked against the release's
  `SHA256SUMS.txt` (and GitHub's own checksum of the file) and its listed size, and the new
  player is put in place of the old one. The old one is kept next to it as
  `<name>.before-update` and removed at the next start. Only the player is replaced, never
  `rustmusic-server` or the other files; on macOS the whole application is replaced, under
  the name and in the place you gave it. Nothing restarts by itself: a small notice says
  "RustMusic … is installed." with **Restart now** and **Later**. Without a connection, or
  when GitHub does not answer, nothing is shown except a line in Settings. No account or key
  is used; GitHub sees the computer's address and the player's version. When the player
  cannot install the new version itself (a folder it may not write to, an app opened straight
  from the Downloads folder on macOS, a build for another system, or a download that failed
  its checks), a notice says "RustMusic … is available." with **Open the releases page** and
  **Later**.
- **Updates** in Settings: the switch "Update automatically", a line saying where updates are,
  **Check now** (also with the switch off) and **Restart now**.
- `rustmusic --update` looks for a new version, installs it, prints one line and exits with
  status 0 (up to date or updated), 2 (GitHub could not be asked) or 1 (found but not
  installed), using the same code as the player.
- `rustmusic --self-test` prints a line saying whether this build can update itself.

The settings file of 5.2.0 is read as it is; automatic updates are on when it has no setting
for them.

## [5.2.0] - 2026-12-05

Media keys, an automatic scan of the music folder, a player that remembers its window and its
queue, a queue that can be edited, and a new layout for the player that makes better use of
large screens, in the same colours. The server, its routes and its answers are unchanged.

### Added

- **Media keys and the system's media controls** on Windows, macOS and Linux: the keyboard's
  play/pause, next and previous keys (and headset buttons) control RustMusic also when its
  window is not in front, and the system's media panel shows the title, artist, album, length,
  position, playing or paused, and the cover. It uses the System Media Transport Controls on
  Windows, the Now Playing centre and remote commands on macOS, and MPRIS over D-Bus on Linux
  (as `org.mpris.MediaPlayer2.rustmusic`, without any extra system library). Play, pause,
  play/pause, next, previous and stop are handled, and moving the position where the system
  offers it. When the system's interface cannot be set up (for example without a D-Bus session
  bus), the player works as before and logs one line.
- **Automatic scan**, on by default: the music folder is watched, and once files have been
  added, changed or removed and the changes have stopped for a few seconds (or at the latest
  after half a minute of continuous changes), the folder is scanned again, reading only the
  files that changed. Copying an album gives one or two scans. Where the folder cannot be
  watched (a network share, Linux's limit of watched folders, an error of the system), it is
  checked every 10 minutes instead and Settings says why. A scan never interrupts playback or
  changes the queue; when the open album or artist no longer exists, its list is shown. The
  switch "Scan automatically when files change" is in Settings; the Rescan button stays.
- **The window is remembered**: its size, position and maximised state are restored at the
  next start (in `window.ron` next to the settings).
- **The queue is remembered**: the queue, the current track and the position in it are saved
  (in `queue.json` next to the settings) and restored paused at the next start, once the folder
  has been checked; press play to continue where it stopped. Tracks that are no longer in the
  folder are left out; if the current one is gone, the tracks after it are kept with none
  playing.
- **Editing the queue** in Playing Next: a cross on each upcoming row removes it, its menu (the
  three dots or a right click) has **Play Now**, **Play Next** (to the top) and **Remove from
  Queue**, rows can be dragged to reorder them, and **Clear** removes everything after the
  current track. All of it works with shuffle on and off and never interrupts the current
  track.
- `rustmusic --self-test` prints a line saying whether the media controls were set up.

### Changed

- **A new layout, same colours.** The pages now grow with the window instead of leaving empty
  space on a large screen:
  - **Album pages** have a large cover with the title in bold beside it, the artist in the
    accent colour just under it (click it for the artist's page), a line with the genre and
    year, the number of tracks and the total time, and the Play and Shuffle buttons, all
    centred on the cover. The track list spans the width of the page with thin lines between
    the rows. In a narrow window the cover goes above the title.
  - **Search** is now a page of its own: click **Search** at the top of the sidebar (or press
    Ctrl+F) to get a large search field, ready for typing, with the results under it as you
    type. The search field is no longer in the sidebar. The text stays when you open a result,
    so Back returns to the same results.
  - **Home** shows fewer, larger album covers that fill the row (about three across in a
    1280-wide window, five on a 1920-wide screen) with the start of the next one showing, the
    newest tracks in one to four even columns, and larger artist pictures.
  - **Albums, Recently Added and Artists** fill each row to the right margin. The Artists page
    is now a grid of round pictures with the name and the numbers of albums and tracks under
    each.
  - **Every track row shows its three-dots menu button**, not only under the pointer.
  - The sidebar has a larger icon and name at the top, and slightly larger entries.
  - Page margins and titles grow with the window, from the smallest window (900 × 600) to a
    large screen.
- When the album or artist page that is open disappears after a scan, the albums or artists
  page is shown instead of the home page.
- A scan that finds nothing new leaves the page as it is, including the selected row.

### Fixed

- With the window minimised or hidden behind other windows, playback goes on to the next
  track. Before, it stopped at the end of the current track until the window was shown again.
  The new media keys, the system's media panel and the saved queue also keep working while the
  window is hidden.

The settings file of 5.1.0 is read as it is; the automatic scan is on when it has no setting
for it.

## [5.1.0] - 2026-12-05

A new look for the player: floating rounded panels, a home page with what you added last, a
floating player at the bottom of the page and a menu on every track. The server, its routes
and its answers are unchanged.

### Added

- **Home**, the page the player now opens on: shelves of the albums added last (large covers
  that scroll sideways), the newest tracks (one to three columns, depending on the width of
  the window) and the artists of the newest albums (round pictures made from their covers).
  The arrow after each heading opens the whole list.
- **Recently Added** in the sidebar: every album as a grid, the one with the newest file first.
  "Recently added" means the newest file modification time, which the scan already read; it is
  now kept with the library.
- A menu on every track row: a button with three dots at the end of the row (shown under the
  pointer and on the selected row), or a right click on the row. It has **Play**, **Play
  Next** (after the track that plays, with shuffle on or off), **Add to Queue** (at the end),
  **Go to Album** and **Go to Artist**. With an empty queue, Play Next and Add to Queue start
  the track at once; otherwise a short notice says what was queued.
- Round pictures for artists on the artists page and the artist pages: the cover of their
  newest album, or their initial.

### Changed

- The player bar is now a floating rounded player, centred at the bottom of the page, with the
  page scrolling under it. Shuffle, previous, play or pause, next and repeat are on its left;
  the cover, title, artist and album of the track in the middle; mute, the volume line and the
  queue button on its right. In a narrow window the volume line, then shuffle and repeat, are
  left out.
- The position is a thin line along the bottom of the track in the middle of the player: click
  or drag it to seek. The elapsed and total times show while the pointer is on the line,
  instead of always.
- The sidebar and the queue (**Playing Next**) are floating rounded panels. The sidebar lists
  Home, then Recently Added, Artists, Albums and Tracks under "Library", without the counts
  next to them; the numbers of tracks and albums stay at its bottom.
- Escape first closes an open menu, and only then goes back; Enter does not play the selected
  track while a menu is open.
- Larger page titles, more space around the content, and small headings in sentence case
  ("Now playing", the settings groups, the columns of the tracks table) instead of capitals.
- The grey text is a little lighter in the dark theme and a little darker in the light theme,
  and the warning colour of the light theme is darker, so that they stay readable on the new
  surfaces. The sidebar of the dark theme is a little lighter than the page.

The settings file, the library cache and the saved covers of 5.0.0 are used as they are.

## [5.0.0] - 2026-12-05

RustMusic is now a desktop music player. `rustmusic` opens a window that shows the albums,
artists and tracks of a music folder and plays them. Like the server, it needs no key and no
account and works offline. The HTTP server is still included, under the new name
`rustmusic-server`.

### Added

- `rustmusic`, a desktop music player for Windows, Linux and macOS, written with egui:
  - A welcome screen and a folder chooser drawn inside the window (on Windows it lists the
    drives too). The chosen folder and its sub-folders are scanned in the background with a
    progress bar, and the folder is remembered.
  - Albums as a grid of covers, an album page (cover colour behind the header, tracks by disc
    and number, Play and Shuffle), artists with their albums and tracks without an album, and
    a table of all tracks that sorts by title, artist, album or duration.
  - Search in the sidebar over tracks, albums and artists, with the server's rule (case is
    ignored, any part of a title or name matches).
  - Playback through the computer's default sound device: play, pause, previous, next,
    seeking, volume and mute, shuffle, and repeat off, all or one. Playing a track queues the
    rest of its list; the queue panel shows what plays next. Previous restarts the track
    after three seconds of play.
  - Keyboard shortcuts: Space plays or pauses, Enter plays the selected track, Ctrl+F (Cmd+F
    on macOS) goes to the search field, Escape goes back.
  - Light and dark themes, with the Inter typeface bundled (SIL Open Font License, see
    `assets/fonts/Inter-LICENSE.txt`) and the system's fonts for other scripts.
    Right-to-left names are put in the right reading order.
  - Plays MP3, FLAC, WAV, AIFF, Ogg Vorbis, AAC and ALAC with pure-Rust decoders. Opus, Speex,
    WavPack, Monkey's Audio and Musepack files are listed but cannot be played; they are
    skipped with a short notice.
  - Covers from the picture in the file or an image file in its folder and, when the setting
    is on (the default), from the Cover Art Archive through MusicBrainz. Covers found online
    are kept in the cache folder (up to 200 MB) so they are not asked for again; "no cover"
    answers are remembered for 30 days.
  - Settings (folder, online covers, theme, volume, mute, shuffle, repeat) in a small JSON
    file, and a library cache file that shows the library at once on the next start while
    the folder is checked again. Files that could not be read are counted and listed.
  - `rustmusic --self-test` opens the window on a generated library, draws a few frames and
    exits with status 0 when everything worked; `--version` and `--help`.
  - On Windows, no console window and the RustMusic icon on the program file; on macOS, a
    `RustMusic.app` bundle with its icon.
- A test of the right-to-left layout with real Hebrew and Arabic fonts (Linux), interface
  tests of the player, its self-test in CI under Xvfb, and a CI job that renders screenshots
  of the main screens.

### Changed

- The HTTP server is now the program `rustmusic-server` (`rustmusic-server.exe` on Windows).
  `rustmusic` is now the desktop player: **scripts, services and shortcuts that start
  `rustmusic` to run the server must start `rustmusic-server` instead.** Its routes, answers
  and settings are unchanged.
- The error messages the server prints on standard error (invalid settings, an address it
  cannot listen on, a server error) now begin with `rustmusic-server:` instead of
  `rustmusic:`.
- The repository is a Cargo workspace with one version and one `Cargo.lock`:
  `crates/core` (the `rustmusic-core` library: scanning, tags, grouping, covers and the
  online client), `crates/server` (`rustmusic-server`) and `crates/player` (`rustmusic`).
  Build the server with `cargo build --release -p rustmusic-server`.
- Each release archive holds both programs, with the README, the licence, the changelog,
  `.env.example` and the licence of the Inter font. The Linux archive is now
  `rustmusic-<version>-x86_64-unknown-linux-gnu.tar.gz` (it was `…-x86_64-unknown-linux-musl`):
  the player is built against glibc on Ubuntu 22.04 and needs the usual desktop libraries,
  while `rustmusic-server` in it is still a static musl program. The Windows programs link
  the C runtime statically, so they need no Visual C++ redistributable.
- The release workflow tests every system, runs the server's smoke test and the player's
  self-test on each, checks the icon and version information of both Windows programs, lists
  the contents of each archive, and can be run by hand for some systems only.
- `LICENSE` names the holder as Needles, for 2023 to 2026.

### Upgrading from 4.0.0

- Replace `rustmusic` with `rustmusic-server` wherever the server is started. `.env` files
  and environment variables keep working as they are.
- The Linux archive has a new name (`…-linux-gnu` instead of `…-linux-musl`).

## [4.0.0] - 2026-12-05

RustMusic is now a local music library server. Everything essential comes from the music files
themselves: their tags, their cover images and the files, which can be played in a browser. It
needs no key and no account, and works fully offline. When online extras are on and the
computer is online, two free services that need no account, MusicBrainz and its Cover Art
Archive, can add a missing album cover and details of a track.

### Removed

- Spotify: the Web API client, the Spotify track, album and artist objects, the matching rule
  against Spotify search results, the `/spotify/...` routes (they now answer 404), the
  `SPOTIFY_CLIENT_ID`, `SPOTIFY_CLIENT_SECRET`, `SPOTIFY_API_URL` and `SPOTIFY_ACCOUNTS_URL`
  settings, the live test and its CI job.
- The `unmatched` list of the scan answers (see `skipped`).
- The `futures-util` dependency and reqwest's `form` feature, which only the Spotify client
  used.

### Added

- `GET /tracks`, `GET /albums` and `GET /artists` built from the files' own tags. A track has
  its path, title (or file name), artist, album, album artist, track and disc numbers, year,
  genre, duration, bit rate, sample rate, channels, format, size, and the addresses of its
  stream, cover and lookup. Albums are identified by name and album artist, ignoring case
  (an album-artist tag on one track applies to its whole folder), or by name and folder when
  there is no album-artist tag, so compilations stay one album (`Various Artists`) and
  multi-disc albums in several folders stay one album when tagged. Albums list their tracks by
  disc and track number. Artists list their albums and their tracks without an album.
- Stable ids (64-bit FNV-1a hashes of the path, the album identity or the artist name), the
  same on every run and every system.
- `GET /search?path=…&query=…`: case-insensitive search of tracks, albums and artists.
- `GET /cover?path=…`: the cover image of a file, from the picture embedded in it (front cover
  preferred), else an image file named `cover`, `folder`, `front` or `album` (`.jpg`, `.jpeg`,
  `.png` or `.webp`, any case) in its folder, else, with online extras on, the front cover of the
  matching release group from the Cover Art Archive.
- `GET /stream?path=…`: the audio file with its content type and `Range` support (206 partial
  content), so a browser `<audio>` element can play and seek.
- `GET /lookup?path=…`: details of the track from MusicBrainz, found by its artist and title
  tags (album as a hint): recording id, title, length, artist credits, first release date, up to
  five releases and the musicbrainz.org address.
- Online extras with no key or account: at most one MusicBrainz request per second for the
  whole program (a request that would wait more than 15 seconds gives up), a User-Agent that
  names RustMusic and its address, short timeouts, a one-minute pause after a network failure,
  no retry loop on a 503, and bounded in-memory caches of searches, images and lookups. Nothing
  from the internet is written to disk or into the files.
- `RUSTMUSIC_ONLINE` (default `true`): with `false`, the program makes no outgoing request at
  all. `RUSTMUSIC_MUSICBRAINZ_URL` and `RUSTMUSIC_COVERART_URL` set the service addresses (for
  tests).
- `online` in the answer of `GET /health`.
- `X-Content-Type-Options: nosniff` on every answer. Covers are only served when their bytes
  are a recognised image (JPEG, PNG, GIF, WebP or BMP); the type declared inside an audio file
  or by the Cover Art Archive is ignored.
- An application icon (`assets/icon.ico` and `assets/icon.png`): embedded in the Windows
  executable with its version information (product name, description, version) by a
  `build.rs` that only runs the resource compiler for Windows targets, and served as
  `GET /favicon.ico` (`image/x-icon`, cached for a day) on every system. The release workflow
  checks that `rustmusic.exe` carries the icon. The Linux and macOS programs are plain
  command-line files without an icon.
- An in-memory cache of the tags read from each file, valid while the file's size and
  modification time are unchanged (up to 100,000 files), so scanning a folder again, or calling
  another list route on it, does not parse the files again.
- `actix-files` for the file answers (ranges, `ETag`, `Last-Modified`), and `winresource` as a
  build dependency on Windows only.
- CORS: the `Range` request header is allowed, and `Content-Range`, `Accept-Ranges` and
  `Content-Length` are exposed to browser scripts.

### Changed

- The server starts without any configuration; every setting is optional.
- The scan routes moved from `/spotify/tracks`, `/spotify/albums` and `/spotify/artists` to
  `/tracks`, `/albums` and `/artists`, and `/spotify/search` became `/search`, which searches
  the scanned folder instead of Spotify.
- Every audio file that can be read is a track, with or without tags; a file without a title
  tag gets its file name. Files that cannot be read are listed in `skipped` with a reason.
- Scans never wait for the network.
- A 502 answer now means that MusicBrainz could not be reached or refused the request
  (`online lookup unavailable`); 404 is also used for a missing file, a missing cover and a
  lookup without match.
- The release smoke test starts the binary without configuration (only
  `RUSTMUSIC_ONLINE=false` and a free port) and checks `/health`, the `Host` check and the scan
  of an empty folder.

### Upgrading from 3.0.0

- No keys are needed any more: remove `SPOTIFY_CLIENT_ID`, `SPOTIFY_CLIENT_SECRET`,
  `SPOTIFY_API_URL` and `SPOTIFY_ACCOUNTS_URL` from `.env` (they are ignored). The other
  settings keep their names and defaults.
- Routes moved: `/spotify/tracks`, `/spotify/albums` and `/spotify/artists` are now `/tracks`,
  `/albums` and `/artists`; `/spotify/search?query=…` is now `/search?path=…&query=…` and
  searches your files. `/spotify/get` has no replacement; `/lookup?path=…` gives MusicBrainz
  details of one file. The old routes answer 404.
- Tracks, albums and artists have new fields (see the README): tracks carry their tags and
  audio properties and `stream_url`, `cover_url` and `lookup_url`; albums have `artist`, `year`,
  `track_count`, `duration_ms`, `cover_url` and `tracks` (instead of `items`); artists have
  `track_count`, `album_count`, `albums` and `loose_tracks`. Spotify fields such as
  `popularity`, `external_urls` or `uri` are gone, and ids are RustMusic's own.
- `unmatched` is replaced by `skipped`, which only lists files that could not be read, as
  `{"path", "reason"}`. Files without tags are now tracks.
- `/health` answers an extra `online` field.
- To make sure nothing is sent over the network, set `RUSTMUSIC_ONLINE=false`.

## [3.0.0] - 2026-12-05

First stable release. The code was rewritten; the routes and the JSON field names of tracks,
albums and artists stay the ones of the 2.x versions, but several answers changed (see
"Upgrading from 2.x" below).

### Added

- Configuration through environment variables, optionally read from a `.env` file in the
  working folder (see `.env.example`): Spotify credentials, listening address and port, CORS
  origins, an optional library root, a log filter, and the Spotify base addresses. Missing
  credentials or invalid values stop the program at start with a message listing every problem.
- `GET /health`, answering `{"status": "ok", "version": "…"}`.
- An `unmatched` list in the answers of `/spotify/tracks`, `/spotify/albums` and
  `/spotify/artists`: every audio file that could not be matched, with its path, artist tag,
  title and a reason (`tags could not be read`, `no artist tag` or
  `no matching Spotify track`).
- Optional library root (`RUSTMUSIC_LIBRARY_ROOT`): when set, only folders inside it can be
  scanned, relative `path` values are resolved against it, and other folders are refused
  with 403.
- `Host` header check against DNS rebinding when the server listens on a loopback address.
- Spotify access token cache: the token is reused until shortly before it expires and renewed
  once when Spotify answers 401.
- Retry of Spotify 429 answers after their `Retry-After` delay (up to 3 retries, delays of up to
  10 seconds).
- In-memory cache of the searches made by the scan (one hour, up to 2,048 entries), so repeated
  scans of the same folder do not search Spotify again.
- Up to 4 Spotify lookups run at the same time during a scan.
- More audio formats, read with the `lofty` crate: `aac`, `aif`, `aiff`, `ape`, `flac`, `m4a`,
  `mp3`, `mpc`, `ogg`, `opus`, `spx`, `wav`, `wv`.
- Request logging and log levels through `RUST_LOG` (default `info`).
- Unit and integration tests (the integration tests run the server against a mock Spotify and
  generated audio files), a CI workflow, and a release workflow that builds, tests and packages
  binaries for Linux x86_64 (static musl), Windows x86_64 and macOS on Apple Silicon.
- Release archives containing the binary, `README.md`, `LICENSE`, `CHANGELOG.md` and
  `.env.example`, with a `SHA256SUMS.txt` file.

### Changed

- The package and the binary are named `rustmusic` (the 2.x package was named `n`). Rust edition
  2024; Rust 1.100 or later is needed to build.
- Every error is a JSON object `{"message": "…"}` in English with a matching status: 400 for a
  missing or invalid parameter, 403 for a refused folder or `Host`, 404 for a missing folder or
  an unknown route, 502 when Spotify cannot be reached or answers with an error, 500 for
  anything else. Unknown routes answer a JSON 404.
- A scan no longer fails as a whole because of one file: files that are not audio files are
  skipped, and audio files that cannot be read or matched go to `unmatched`.
- The scan no longer waits one second after every folder entry.
- Each scanned file is compared with up to 5 Spotify search results instead of 1. The matching
  rule itself is unchanged: one of the track's artists is the tagged artist or is contained in
  it, and the tagged title contains the track name, ignoring case and extra spaces.
- Albums list every scanned track of the album in `items`, ordered by disc and track number,
  and artists list every album they have a scanned track on. Tracks, albums and artists are
  ordered deterministically (tracks by path, albums and artists by name).
- Spotify fields that Spotify no longer sends, or documents as nullable, no longer break the
  scan: `popularity`, `preview_url`, the image `height` and `width` and `external_ids.isrc` are
  `null` when absent, and other missing fields are empty (`""`, `0`, `false`, `[]`).
- `GET /` answers `{"message": "Welcome to RustMusic 3.0.0", "version": "3.0.0"}`.
- Search text and parameters are URL-encoded before they are sent to Spotify.
- `/spotify/get` accepts only `tracks`, `albums` or `artists` as `endpoint` and only letters
  and digits as `id`; other values are refused with 400 instead of being passed on to Spotify.
- Folders are canonicalised before the scan; on Windows, paths in the answers use the normal
  `C:\…` form.
- Symbolic links inside the scanned folder are not followed.
- TLS through rustls; the HTTP client has connection and request timeouts.

### Removed

- The source file with hard-coded Spotify credentials (`src/settings`); credentials now come
  from the environment.
- `wma` from the supported formats: WMA files are not read.
- The unused SQLite database module and the editor settings folder.
- Dependencies that are no longer needed: `uuid`, `image`, `base64`, `rusqlite`,
  `percent-encoding`, `audiotags` (replaced by `lofty`) and `dotenv` (replaced by `dotenvy`).

### Fixed

- A scan stopped with a 500 error at the first file that was not an audio file or could not be
  matched.
- `/spotify/artists` could crash the request when no artist was found.
- Albums held only the first scanned track, and artists were associated with albums
  inconsistently.
- Search text with characters such as `&`, `#` or `?` changed the request sent to Spotify.
- A new Spotify access token was requested for every call.
- Spotify answers without `popularity`, image sizes or other fields made the request fail.

### Upgrading from 2.x

- Credentials: the git-ignored `src/settings` source file is no longer used. Copy
  `.env.example` to `.env` next to the place where you start the program (or set environment
  variables) and fill in `SPOTIFY_CLIENT_ID` and `SPOTIFY_CLIENT_SECRET`. The program does not
  start without them.
- Defaults are unchanged: the server listens on `127.0.0.1:8080` and allows the CORS origin
  `http://localhost:3000`. Change them with `RUSTMUSIC_HOST`, `RUSTMUSIC_PORT` and
  `RUSTMUSIC_ALLOWED_ORIGINS`.
- Scan answers have a new `unmatched` array next to `tracks`, `albums` or `artists`. Files that
  used to make the whole request fail are listed there.
- Errors are JSON objects with a `message` field and a status other than 500 in most cases.
  Clients that looked for the French message or for a plain-text body must read `message` and
  the status instead.
- `popularity`, `preview_url`, image `height` and `width` and `external_ids.isrc` may be
  `null`; other Spotify fields may be empty.
- WMA files are no longer listed or scanned.
- A client that reaches the server through a host name other than `localhost`, `127.0.0.1` or
  `[::1]` while it listens on a loopback address gets 403; listen on another address
  (`RUSTMUSIC_HOST`) to serve other host names.
- `GET /` returns a different welcome message and a `version` field.

[6.3.0]: https://github.com/notneedles/RustMusic/releases/tag/6.3.0
[6.2.0]: https://github.com/notneedles/RustMusic/releases/tag/6.2.0
[6.1.1]: https://github.com/notneedles/RustMusic/releases/tag/6.1.1
[6.1.0]: https://github.com/notneedles/RustMusic/releases/tag/6.1.0
[6.0.1]: https://github.com/notneedles/RustMusic/releases/tag/6.0.1
[6.0.0]: https://github.com/notneedles/RustMusic/releases/tag/6.0.0
[5.5.1]: https://github.com/notneedles/RustMusic/releases/tag/5.5.1
[5.5.0]: https://github.com/notneedles/RustMusic/releases/tag/5.5.0
[5.4.2]: https://github.com/notneedles/RustMusic/releases/tag/5.4.2
[5.4.1]: https://github.com/notneedles/RustMusic/releases/tag/5.4.1
[5.4.0]: https://github.com/notneedles/RustMusic/releases/tag/5.4.0
[5.3.2]: https://github.com/notneedles/RustMusic/releases/tag/5.3.2
[5.3.1]: https://github.com/notneedles/RustMusic/releases/tag/5.3.1
[5.3.0]: https://github.com/notneedles/RustMusic/releases/tag/5.3.0
[5.2.0]: https://github.com/notneedles/RustMusic/releases/tag/5.2.0
[5.1.0]: https://github.com/notneedles/RustMusic/releases/tag/5.1.0
[5.0.0]: https://github.com/notneedles/RustMusic/releases/tag/5.0.0
[4.0.0]: https://github.com/notneedles/RustMusic/releases/tag/4.0.0
[3.0.0]: https://github.com/notneedles/RustMusic/releases/tag/3.0.0
