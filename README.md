# RustMusic

<img src="assets/icon.png" alt="RustMusic icon" width="128">

RustMusic is a small local music library server. It reads a folder of music files on the
computer it runs on and serves their tags, their cover images and the files themselves over
HTTP: tracks, albums and artists as JSON, covers as images, and audio that a browser can play
and seek.

Everything essential comes from the music files themselves, so RustMusic works fully offline
and needs no key and no account. When online extras are on and the computer is online, it can
also fetch a missing album cover from the [Cover Art Archive](https://coverartarchive.org) and
look up details of a track on [MusicBrainz](https://musicbrainz.org), two free services that
need no account either (see [Online extras](#online-extras)).

It is only the server: no client application (web page, desktop or mobile app) is included.
Any program that can send HTTP requests can use it, for example `curl` or a web front end
running on `http://localhost:3000` (the default CORS origin).

The icon above appears on the Windows program file (`rustmusic.exe`, in Explorer and the
taskbar) and in the browser tab, as `/favicon.ico`. The Linux and macOS programs are plain
command-line files, which cannot carry an icon.

Versions up to 3.0.0 looked every track up on Spotify and needed Spotify credentials; 4.0.0
does not use Spotify at all. See [CHANGELOG.md](CHANGELOG.md) for the changes and how to
upgrade.

## Contents

- [Download and run](#download-and-run)
- [Build from source](#build-from-source)
- [Settings](#settings)
- [API](#api)
- [How albums and artists are built](#how-albums-and-artists-are-built)
- [Covers](#covers)
- [Playback](#playback)
- [Online extras](#online-extras)
- [Supported audio formats](#supported-audio-formats)
- [Behaviour worth knowing](#behaviour-worth-knowing)
- [Development](#development)
- [Licence](#licence)

## Download and run

Each [release](https://github.com/notneedles/RustMusic/releases) has one archive per system:

| System                   | Archive                                                |
| ------------------------ | ------------------------------------------------------ |
| Linux x86_64             | `rustmusic-<version>-x86_64-unknown-linux-musl.tar.gz` |
| Windows x86_64           | `rustmusic-<version>-x86_64-pc-windows-msvc.zip`       |
| macOS on Apple Silicon   | `rustmusic-<version>-aarch64-apple-darwin.tar.gz`      |

The Linux binary is statically linked and runs on any x86_64 distribution. Each archive holds
the `rustmusic` binary (`rustmusic.exe` on Windows), this README, the licence, the changelog
and `.env.example`. `SHA256SUMS.txt` in the release lists the checksums of the archives.

1. Unpack the archive and open a terminal in the unpacked folder.
2. Start the server:

   ```sh
   ./rustmusic          # Linux and macOS
   .\rustmusic.exe      # Windows
   ```

   It logs `RustMusic 4.0.0 listening on http://127.0.0.1:8080` and runs until you stop it
   (Ctrl+C). That is all: no setting is required.
3. Ask for the tracks of a music folder:

   ```sh
   curl -G http://127.0.0.1:8080/tracks --data-urlencode "path=/home/me/Music"
   ```

To change a setting, copy `.env.example` to `.env` in the folder the program is started in (or
one of its parent folders) and uncomment the lines you need, or set ordinary environment
variables; variables already set in the environment take precedence over the file. When a
setting is invalid, the program prints every problem and exits with status 1.

The binaries are not signed. macOS may refuse to open a downloaded binary; in that case remove
the quarantine attribute with `xattr -d com.apple.quarantine rustmusic`. Windows may show a
SmartScreen warning.

## Build from source

You need Rust 1.100 or later (install it with [rustup](https://rustup.rs)).

```sh
git clone https://github.com/notneedles/RustMusic.git
cd RustMusic
cargo build --release --locked
./target/release/rustmusic
```

`cargo run --release` builds and starts the server in one step.

## Settings

Settings are environment variables, optionally read from a `.env` file (see `.env.example`).
All of them are optional. Empty or blank values count as unset.

| Name                        | Default                         | Meaning |
| --------------------------- | ------------------------------- | ------- |
| `RUSTMUSIC_HOST`            | `127.0.0.1`                     | Address the server listens on: an IP address or a host name. |
| `RUSTMUSIC_PORT`            | `8080`                          | Port the server listens on, from 1 to 65535. |
| `RUSTMUSIC_ALLOWED_ORIGINS` | `http://localhost:3000`         | Comma-separated list of origins allowed by CORS. Each one is a scheme, a host and an optional port, such as `https://music.example.org`. |
| `RUSTMUSIC_LIBRARY_ROOT`    | unset                           | When set, only folders and files inside this folder may be read (see [Library root](#library-root)). It must be an existing folder. |
| `RUSTMUSIC_ONLINE`          | `true`                          | `true` or `false`. With `false`, the [online extras](#online-extras) are off and the program makes no outgoing request of any kind. |
| `RUST_LOG`                  | `info`                          | Log filter: `error`, `warn`, `info`, `debug` or `trace` (or any `env_logger` filter). Logs go to standard error. |
| `RUSTMUSIC_MUSICBRAINZ_URL` | `https://musicbrainz.org/ws/2`  | Base address of the MusicBrainz web service. Only useful for tests. |
| `RUSTMUSIC_COVERART_URL`    | `https://coverartarchive.org`   | Base address of the Cover Art Archive. Only useful for tests. |

## API

All routes answer `GET` requests. Lists and errors are JSON with `snake_case` field names;
`/cover` answers an image and `/stream` an audio file. Examples assume the default address
`http://127.0.0.1:8080`; the answers below are trimmed (`…`).

| Route      | Parameters                                   | Answer |
| ---------- | -------------------------------------------- | ------ |
| `/`        | none                                         | Welcome message and version. |
| `/health`  | none                                         | `{"status": "ok", "version": "4.0.0", "online": true}` |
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

### `GET /` and `GET /health`

```sh
curl http://127.0.0.1:8080/
```

```json
{ "message": "Welcome to RustMusic 4.0.0", "version": "4.0.0" }
```

`/health` answers `{"status": "ok", "version": "4.0.0", "online": true}`, where `online` says
whether the online extras are turned on. It never contacts anything.

`/favicon.ico` answers the RustMusic icon, so a browser tab pointed at the server shows it. It
may be cached for a day.

### `GET /tracks?path=…`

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

### `GET /albums?path=…`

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

### `GET /artists?path=…`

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

### `GET /search?path=…&query=…`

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

### `GET /cover?path=…`

Answers the cover image of an audio file with its content type (see [Covers](#covers)), or 404
`no cover image`.

```sh
curl -G http://127.0.0.1:8080/cover --data-urlencode "path=/home/me/Music/Daft Punk/Discovery/01 One More Time.flac" -o cover.jpg
```

### `GET /stream?path=…`

Answers the audio file itself (see [Playback](#playback)).

```sh
curl -G http://127.0.0.1:8080/stream --data-urlencode "path=/home/me/Music/Daft Punk/Discovery/01 One More Time.flac" -H "Range: bytes=0-1023" -o start.flac
```

### `GET /lookup?path=…`

Looks the track up on MusicBrainz by its artist and title tags, with its album as a hint (see
[Online extras](#online-extras)).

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

### Errors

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

## How albums and artists are built

For every supported audio file found in the folder and its sub-folders (symbolic links are not
followed), the tags and audio properties are read with the [`lofty`](https://crates.io/crates/lofty)
crate. Then:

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

## Covers

`GET /cover?path=…` answers the cover of an audio file from the first source that has one:

1. **The picture embedded in the file**: the front cover when there is one, otherwise the first
   other picture.
2. **An image file in the same folder** named `cover`, `folder`, `front` or `album`, with the
   extension `jpg`, `jpeg`, `png` or `webp`, in any case (`Folder.JPG` counts). When several
   exist, the order of that list decides.
3. **The Cover Art Archive**, only when online extras are on and the file has an artist (or
   album-artist) tag and an album tag: the front cover (500 pixels) of the matching release
   group (see [Online extras](#online-extras)).

Only real images are served: the content type of an embedded picture or a downloaded cover is
recognised from its bytes (JPEG, PNG, GIF, WebP or BMP), whatever type the file or the server
declares, and anything else counts as no cover from that source, so the next source is tried.
Folder images get the type of their extension. Every answer of the server carries
`X-Content-Type-Options: nosniff`, so browsers do not guess types either.

Otherwise the answer is 404 `no cover image`. An online failure is never an error here: it is a
404 too. Covers are only read when `/cover` is called, never during a scan.

## Playback

`GET /stream?path=…` answers the audio file itself with the content type of its format (for
example `audio/mpeg`, `audio/flac` or `audio/ogg`) and supports `Range` requests: a request
with `Range: bytes=…` gets 206 Partial Content with a `Content-Range` header. A browser can
therefore play and seek a track directly:

```html
<audio controls src="http://127.0.0.1:8080/stream?path=%2Fhome%2Fme%2FMusic%2Fsong.mp3"></audio>
```

Only files with a [supported extension](#supported-audio-formats) are served. Whether the
browser can decode the format is up to the browser (MP3, AAC/M4A, FLAC, WAV, Ogg Vorbis and
Opus play in most browsers; APE, WavPack and Musepack usually do not).

## Online extras

Two things can use the internet, and only when they are asked for: step 3 of `/cover` and
`/lookup`. Scans and everything else are purely local and never wait for the network.

- **What is sent.** Only text from the tags: the artist and album of a file to find its cover,
  its artist and title to look it up. Never a file, a picture, a path or anything about your
  computer.
- **To whom.** Search requests go to the MusicBrainz web service (`musicbrainz.org`); cover
  images come from the Cover Art Archive (`coverartarchive.org`, which redirects to the
  Internet Archive where the images are stored). Neither needs a key or an account. Every
  request carries the User-Agent `RustMusic/4.0.0 ( https://github.com/notneedles/RustMusic )`,
  as MusicBrainz asks.
- **One request per second.** MusicBrainz asks every application to send at most one request
  per second, and blocks addresses that send more. RustMusic sends at most one MusicBrainz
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
  nothing. Nothing from the internet is ever written to disk or into your files, and local tags
  are never overridden by online data.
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
- **Turning them off.** Set `RUSTMUSIC_ONLINE=false`: the program then makes no outgoing request
  of any kind, `/cover` uses only local images and `/lookup` answers 403.

## Supported audio formats

Files are recognised by their extension (in any case): `aac`, `aif`, `aiff`, `ape`, `flac`,
`m4a`, `mp3`, `mpc`, `ogg`, `opus`, `spx`, `wav`, `wv`. That is MPEG audio, FLAC, WAV, AIFF,
MP4/M4A, AAC (ADTS), Ogg Vorbis, Opus, Speex, Monkey's Audio, WavPack and Musepack. WMA is not
supported.

## Behaviour worth knowing

- **Loopback by default.** The server listens on `127.0.0.1`, so only programs on the same
  computer can reach it. Set `RUSTMUSIC_HOST=0.0.0.0` (or another address) to reach it from
  other computers. RustMusic has no authentication: anyone who can reach it can list and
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
- **No storage.** RustMusic writes nothing to disk.

## Development

```sh
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

The unit tests live next to the code in `src/`. The integration tests in `tests/api.rs` start
the server in-process on a temporary folder of WAV and MP3 files that the tests generate (one
of them with an embedded picture), against a mock MusicBrainz and Cover Art Archive
([wiremock](https://crates.io/crates/wiremock)); `tests/startup.rs` starts the binary itself.
None of them needs internet access or a real music file.

GitHub Actions:

- `.github/workflows/ci.yml` runs formatting, clippy and the tests on Linux for every push and
  pull request.
- `.github/workflows/release.yml` builds the release archives. For each target (Linux x86_64
  with musl, Windows x86_64, macOS on Apple Silicon) it runs the tests, builds the release
  binary, smoke-tests it (started with no configuration except `RUSTMUSIC_ONLINE=false` and a
  free port, it must answer `/health` with the right version, refuse a foreign `Host` and list
  an empty folder), checks on Windows that `rustmusic.exe` carries the icon, and packages it. Pushing a tag that is exactly the version in `Cargo.toml`
  (for example `4.0.0`) also creates the GitHub release with the archives, `SHA256SUMS.txt` and
  that version's section of `CHANGELOG.md` as notes, or adds the files to the release if it
  already exists. Starting the workflow by hand is a dry run that only keeps the archives as
  workflow artifacts.

## Licence

RustMusic is released under the [MIT License](LICENSE).
