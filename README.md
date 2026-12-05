# RustMusic

RustMusic is a small HTTP API server. It scans a folder of music files on the computer it runs
on, reads the artist and title tags of each file, looks each track up on the Spotify Web API and
answers with the matched tracks, albums and artists as JSON.

It is only the server: no client application (web page, desktop or mobile app) is included.
Any program that can send HTTP requests can use it, for example `curl` or a web front end
running on `http://localhost:3000` (the default CORS origin).

Version 3.0.0 is the first stable release. See [CHANGELOG.md](CHANGELOG.md) for the changes
since the 2.x development versions.

## Contents

- [Download and run](#download-and-run)
- [Build from source](#build-from-source)
- [Settings](#settings)
- [Spotify credentials](#spotify-credentials)
- [API](#api)
- [How matching and grouping work](#how-matching-and-grouping-work)
- [Supported audio formats](#supported-audio-formats)
- [Behaviour worth knowing](#behaviour-worth-knowing)
- [Development](#development)
- [Licence](#licence)

## Download and run

Each [release](https://github.com/notneedles/RustMusic/releases) has one archive per system:

| System                   | Archive                                              |
| ------------------------ | ---------------------------------------------------- |
| Linux x86_64             | `rustmusic-<version>-x86_64-unknown-linux-musl.tar.gz` |
| Windows x86_64           | `rustmusic-<version>-x86_64-pc-windows-msvc.zip`     |
| macOS on Apple Silicon   | `rustmusic-<version>-aarch64-apple-darwin.tar.gz`    |

The Linux binary is statically linked and runs on any x86_64 distribution. Each archive holds
the `rustmusic` binary (`rustmusic.exe` on Windows), this README, the licence, the changelog
and `.env.example`. `SHA256SUMS.txt` in the release lists the checksums of the archives.

1. Unpack the archive and open a terminal in the unpacked folder.
2. Copy `.env.example` to `.env` and fill in `SPOTIFY_CLIENT_ID` and `SPOTIFY_CLIENT_SECRET`
   (see [Spotify credentials](#spotify-credentials)).
3. Start the server:

   ```sh
   ./rustmusic          # Linux and macOS
   .\rustmusic.exe      # Windows
   ```

   It logs `RustMusic 3.0.0 listening on http://127.0.0.1:8080` and runs until you stop it
   (Ctrl+C).
4. Check that it answers:

   ```sh
   curl http://127.0.0.1:8080/health
   ```

The `.env` file is read from the folder the program is started in (or one of its parent
folders). Variables already set in the environment take precedence over the file, so the
settings can also be given as ordinary environment variables without any `.env` file. When the
credentials are missing or a setting is invalid, the program prints every problem and exits with
status 1.

The binaries are not signed. macOS may refuse to open a downloaded binary; in that case remove
the quarantine attribute with `xattr -d com.apple.quarantine rustmusic`. Windows may show a
SmartScreen warning.

## Build from source

You need Rust 1.100 or later (install it with [rustup](https://rustup.rs)).

```sh
git clone https://github.com/notneedles/RustMusic.git
cd RustMusic
cp .env.example .env    # then fill in the Spotify credentials
cargo build --release --locked
./target/release/rustmusic
```

`cargo run --release` builds and starts the server in one step.

## Settings

Settings are environment variables, optionally read from a `.env` file (see `.env.example`).
Empty or blank values count as unset.

| Name                        | Default                       | Meaning |
| --------------------------- | ----------------------------- | ------- |
| `SPOTIFY_CLIENT_ID`         | none, required                | Client ID of your Spotify app. |
| `SPOTIFY_CLIENT_SECRET`     | none, required                | Client secret of your Spotify app. Never printed or logged. |
| `RUSTMUSIC_HOST`            | `127.0.0.1`                   | Address the server listens on: an IP address or a host name. |
| `RUSTMUSIC_PORT`            | `8080`                        | Port the server listens on, from 1 to 65535. |
| `RUSTMUSIC_ALLOWED_ORIGINS` | `http://localhost:3000`       | Comma-separated list of origins allowed by CORS. Each one is a scheme, a host and an optional port, such as `https://music.example.org`. |
| `RUSTMUSIC_LIBRARY_ROOT`    | unset                         | When set, only folders inside this folder may be scanned (see [Library root](#library-root)). It must be an existing folder. |
| `RUST_LOG`                  | `info`                        | Log filter: `error`, `warn`, `info`, `debug` or `trace` (or any `env_logger` filter). Logs go to standard error. |
| `SPOTIFY_API_URL`           | `https://api.spotify.com/v1`  | Base address of the Spotify Web API. Only useful for tests. |
| `SPOTIFY_ACCOUNTS_URL`      | `https://accounts.spotify.com`| Base address of the Spotify accounts service (token endpoint). Only useful for tests. |

## Spotify credentials

RustMusic uses Spotify's
[client credentials flow](https://developer.spotify.com/documentation/web-api/tutorials/client-credentials-flow):
the server exchanges your app's client ID and secret for an access token and calls the Web API
with it. No user ever logs in to Spotify through RustMusic, and it only uses endpoints that do
not access user data (search and the lookup of tracks, albums and artists).

To get credentials:

1. Log in to the [Spotify developer dashboard](https://developer.spotify.com/dashboard) with
   your Spotify account.
2. Create an app: give it a name and a description and accept the Developer Terms of Service.
   If the form asks for a redirect URI, enter any valid address (for example
   `http://127.0.0.1:8080/callback`); RustMusic does not use it.
3. On the app's overview page, copy the **Client ID** and the **Client secret** into `.env`.

Keep the secret private. If it leaks, rotate it in the dashboard and update `.env`.

### Development mode

New Spotify apps start in development mode. According to Spotify's pages on
[quota modes](https://developer.spotify.com/documentation/web-api/concepts/quota-modes),
[apps](https://developer.spotify.com/documentation/web-api/concepts/apps),
[rate limits](https://developer.spotify.com/documentation/web-api/concepts/rate-limits) and the
[February 2026 migration guide](https://developer.spotify.com/documentation/web-api/tutorials/february-2026-migration-guide)
(checked on 2026-12-05):

- The owner of a development-mode app must have an active Spotify **Premium** subscription;
  if it lapses, the app stops working until the owner subscribes again.
- Up to 5 authenticated Spotify users, each added to the app's allowlist, can use a
  development-mode app. RustMusic does not log users in, so this limit does not come into play
  for it.
- Development-mode apps have a much lower rate limit than apps in extended quota mode.
  Endpoints are grouped into quota buckets that share a limit, and a request over the quota
  gets a `429 Too Many Requests` answer. Spotify does not publish the numbers and says they may
  change.
- Extended quota mode is only open to organisations (a registered business with a launched
  service and at least 250,000 monthly active users), not to individuals.
- A search returns at most 10 results per request (RustMusic asks for 5), and several fields
  are no longer sent to development-mode apps, among them `popularity`, `available_markets`
  and `linked_from` on tracks. RustMusic answers `null` for `popularity` and an empty list for
  `available_markets`.

## API

All routes answer `GET` requests with JSON. Examples assume the default address
`http://127.0.0.1:8080`; the answers below are trimmed (`…`).

| Route               | Parameters                          | Answer |
| ------------------- | ----------------------------------- | ------ |
| `/`                 | none                                | Welcome message and version. |
| `/health`           | none                                | `{"status": "ok", "version": "3.0.0"}` |
| `/spotify/tracks`   | `path`: folder to scan              | Matched tracks and unmatched files. |
| `/spotify/albums`   | `path`: folder to scan              | Albums of the matched tracks and unmatched files. |
| `/spotify/artists`  | `path`: folder to scan              | Artists of the matched tracks and unmatched files. |
| `/spotify/search`   | `query`: search text                | The best Spotify track result for the text. |
| `/spotify/get`      | `endpoint`: `tracks`, `albums` or `artists`; `id`: Spotify ID | The Spotify object, unchanged. |

### `GET /` and `GET /health`

```sh
curl http://127.0.0.1:8080/
```

```json
{ "message": "Welcome to RustMusic 3.0.0", "version": "3.0.0" }
```

`/health` answers `{"status": "ok", "version": "3.0.0"}` without contacting Spotify.

### `GET /spotify/tracks?path=…`

Scans the folder `path` and all its sub-folders. `path` is an absolute path, or a path
relative to the library root when one is set. Remember to URL-encode it (`curl -G
--data-urlencode` does that).

```sh
curl -G http://127.0.0.1:8080/spotify/tracks --data-urlencode "path=/home/me/Music"
```

```json
{
  "tracks": [
    {
      "id": "0DiWol3AO6WpXZgp0goxAV",
      "name": "One More Time",
      "artist": "Daft Punk",
      "path": "/home/me/Music/Daft Punk/Discovery/01 One More Time.flac",
      "album": {
        "id": "2noRn2Aes5aoNVsU6iWThc",
        "name": "Discovery",
        "artist": "Daft Punk",
        "album_type": "album",
        "release_date": "2001-03-12",
        "images": [{ "url": "https://i.scdn.co/image/…", "height": 640, "width": 640 }],
        "artists": [{ "id": "4tZwfgrHOc3mvqYlEYSvVi", "name": "Daft Punk", "…": "…" }],
        "…": "…"
      },
      "artists": [{ "id": "4tZwfgrHOc3mvqYlEYSvVi", "name": "Daft Punk", "…": "…" }],
      "disc_number": 1,
      "track_number": 1,
      "duration_ms": 320357,
      "explicit": false,
      "popularity": null,
      "preview_url": null,
      "available_markets": [],
      "external_ids": { "isrc": "GBDUW0000053" },
      "external_urls": { "spotify": "https://open.spotify.com/track/0DiWol3AO6WpXZgp0goxAV" },
      "uri": "spotify:track:0DiWol3AO6WpXZgp0goxAV",
      "…": "…"
    }
  ],
  "unmatched": [
    {
      "path": "/home/me/Music/Misc/voice memo.m4a",
      "artist": null,
      "title": "voice memo",
      "reason": "no artist tag"
    }
  ]
}
```

Each track is the Spotify track object with two local fields: `artist` (the artist tag of the
file) and `path` (the file's path). `album.artist` is the artist tag of the album's first
scanned track. Fields Spotify no longer sends are empty: `popularity`, `preview_url`, image
`height` and `width` and `external_ids.isrc` are `null` when absent, other fields `""`, `0`,
`false` or `[]`.

### `GET /spotify/albums?path=…`

Same scan, grouped by album:

```sh
curl -G http://127.0.0.1:8080/spotify/albums --data-urlencode "path=/home/me/Music"
```

```json
{
  "albums": [
    {
      "id": "2noRn2Aes5aoNVsU6iWThc",
      "name": "Discovery",
      "artist": "Daft Punk",
      "artists": [{ "name": "Daft Punk", "…": "…" }],
      "items": [
        { "name": "One More Time", "track_number": 1, "path": "/home/me/Music/…", "…": "…" },
        { "name": "Digital Love", "track_number": 3, "path": "/home/me/Music/…", "…": "…" }
      ],
      "…": "…"
    }
  ],
  "unmatched": []
}
```

### `GET /spotify/artists?path=…`

Same scan, grouped by artist:

```sh
curl -G http://127.0.0.1:8080/spotify/artists --data-urlencode "path=/home/me/Music"
```

```json
{
  "artists": [
    {
      "id": "4tZwfgrHOc3mvqYlEYSvVi",
      "name": "Daft Punk",
      "albums": [
        { "name": "Discovery", "items": [{ "name": "One More Time", "…": "…" }], "…": "…" }
      ],
      "…": "…"
    }
  ],
  "unmatched": []
}
```

### The `unmatched` list

The three scan routes list every supported audio file that did not give a track under
`unmatched`, ordered by path. Each entry has the file's `path`, its artist tag (`artist`, or
`null`), the `title` used (the title tag, or the file name without its extension) and a
`reason`:

| Reason                       | Meaning |
| ---------------------------- | ------- |
| `tags could not be read`     | The file could not be parsed as audio (damaged, or not really in the format its extension says). |
| `no artist tag`              | The file has no artist tag, so it was not looked up. |
| `no matching Spotify track`  | Spotify was searched, but none of the results matched (see [matching](#how-matching-and-grouping-work)). |

Files with other extensions are skipped silently and appear nowhere.

### `GET /spotify/search?query=…`

Searches Spotify tracks and returns the first result. Backslashes are removed and spaces
collapsed; the text may be up to 200 characters.

```sh
curl -G http://127.0.0.1:8080/spotify/search --data-urlencode "query=daft punk one more time"
```

```json
{
  "message": "Successfully retrieved Spotify data",
  "result": {
    "tracks": {
      "href": "https://api.spotify.com/v1/search?…",
      "limit": 1,
      "offset": 0,
      "total": 900,
      "next": "https://api.spotify.com/v1/search?…",
      "previous": null,
      "items": [{ "id": "0DiWol3AO6WpXZgp0goxAV", "name": "One More Time", "…": "…" }]
    }
  }
}
```

The track objects have the same shape as in `/spotify/tracks`; their local `artist` and `path`
fields are empty strings here.

### `GET /spotify/get?endpoint=…&id=…`

Fetches one track, album or artist by its Spotify ID and returns Spotify's JSON unchanged.
`endpoint` must be `tracks`, `albums` or `artists`; `id` may only contain letters and digits (up
to 64).

```sh
curl "http://127.0.0.1:8080/spotify/get?endpoint=artists&id=4tZwfgrHOc3mvqYlEYSvVi"
```

```json
{
  "message": "Successfully retrieved Spotify data",
  "result": { "id": "4tZwfgrHOc3mvqYlEYSvVi", "name": "Daft Punk", "type": "artist", "…": "…" }
}
```

### Errors

Every error is a JSON object with a `message` in English:

```json
{ "message": "missing parameter: path" }
```

| Status | When | Messages |
| ------ | ---- | -------- |
| 400 | A parameter is missing or invalid. | `missing parameter: path` (also `query`, `endpoint`, `id`), `invalid parameter: path`, `path is not a folder`, `parameter query is longer than 200 characters`, `parameter endpoint must be tracks, albums or artists`, `parameter id is not a Spotify id`, `invalid query parameters` (for example a repeated parameter) |
| 403 | The folder is outside the library root, or the `Host` header is refused. | `path is outside the library root`, `host not allowed` |
| 404 | The folder does not exist, or the route (or method) is unknown. | `folder not found`, `route not found` |
| 500 | Anything else, for example a folder that cannot be read. Details go to the log only. | `internal server error` |
| 502 | Spotify could not be reached or answered with an error. | `Spotify could not be reached`, `Spotify rejected the client credentials`, `Spotify rate limit exceeded, try again later`, `Spotify answered with status <code>: <Spotify's message>`, `Spotify sent an answer that could not be read` |

During a scan, a Spotify error fails the whole request with 502; files that could not be read or
matched do not.

## How matching and grouping work

For every supported audio file found in the folder and its sub-folders (symbolic links are not
followed):

1. The tags are read with the [`lofty`](https://crates.io/crates/lofty) crate: the artist and
   title of the file's main tag (or of its first tag). The title falls back to the file name
   without its extension.
2. A file without an artist tag is listed as unmatched (`no artist tag`).
3. Otherwise Spotify is searched for the text `<artist> <title>`, asking for 5 tracks.
4. The first result that matches is kept. Comparing in lower case, with backslashes removed and
   runs of spaces collapsed, a result matches when
   - one of the track's artists is the tagged artist or is contained in it
     (`Daft Punk & Friends` contains `Daft Punk`), and
   - the tagged title contains the track's name
     (`One More Time (Remastered)` contains `One More Time`).
5. When no result matches, the file is listed as unmatched (`no matching Spotify track`).

The matched tracks are then grouped:

- `tracks`: every matched file, ordered by path. Two files that match the same Spotify track
  both appear.
- `albums`: each album once (identified by its Spotify ID, or by its name when the ID is
  missing), ordered by name. `items` holds all scanned tracks of the album, ordered by disc
  number, track number and path.
- `artists`: each artist credited on a matched track once, ordered by name. `albums` holds the
  albums they have a scanned track on.

Nesting stops there: a track inside `album.items` has an album without `items`, and the artists
inside tracks and albums have no `albums`.

## Supported audio formats

Files are recognised by their extension (in any case): `aac`, `aif`, `aiff`, `ape`, `flac`,
`m4a`, `mp3`, `mpc`, `ogg`, `opus`, `spx`, `wav`, `wv`. That is MPEG audio, FLAC, WAV, AIFF,
MP4/M4A, AAC (ADTS), Ogg Vorbis, Opus, Speex, Monkey's Audio, WavPack and Musepack. WMA is not
supported.

## Behaviour worth knowing

- **Loopback by default.** The server listens on `127.0.0.1`, so only programs on the same
  computer can reach it. Set `RUSTMUSIC_HOST=0.0.0.0` (or another address) to reach it from
  other computers. RustMusic has no authentication: anyone who can reach it can scan folders
  the server's user can read and use your Spotify app's quota. Use a library root and a
  firewall when you open it to a network.
- **`Host` check.** While the server listens on a loopback address, it accepts only requests
  whose `Host` header is `localhost`, `127.0.0.1` or `[::1]` with the server's port (the port
  may be left out when it is 80); others get 403 `host not allowed`. This blocks web pages that
  try to reach the server through DNS rebinding. On any other address the check is off.
- <a id="library-root"></a>**Library root.** Without `RUSTMUSIC_LIBRARY_ROOT`, any folder the
  server's user can read can be scanned. With it, `path` may be relative to the root (`.` is the
  root itself) and folders outside it, including through `..` or symbolic links, are refused
  with 403, even when they do not exist.
- **Paths.** Folders are canonicalised before the scan, so the paths in the answers are absolute,
  with symbolic links of the folder itself resolved. On Windows they have the usual `C:\…`
  form.
- **CORS.** Only the origins in `RUSTMUSIC_ALLOWED_ORIGINS` get CORS headers, for `GET`
  requests with the headers `Accept`, `Content-Type` and `Authorization`. Programs that are not
  browsers, such as `curl`, are not affected by CORS.
- **Search cache.** The searches made during a scan are kept in memory for one hour (up to
  2,048 of them), so scanning the same folder again, or calling another scan route on it, does
  not search Spotify again. The cache is lost when the server stops. `/spotify/search` and
  `/spotify/get` are not cached. The Spotify access token is reused until shortly before it
  expires.
- **Large first scans and rate limits.** A scan makes one Spotify search per tagged file not in
  the cache, 4 at a time, and answers only when all files are done; a large library can take a
  while, so give your client a generous timeout. When Spotify answers 429, RustMusic waits for
  the `Retry-After` delay and retries, up to 3 times, if the delay is 10 seconds or less.
  Otherwise the scan stops with 502 `Spotify rate limit exceeded, try again later`. The searches
  finished before that stay in the cache, so a later attempt continues where the previous one
  stopped. Scanning a large library folder by folder also helps.
- **No storage.** RustMusic writes nothing to disk; every scan reads the folder again.

## Development

```sh
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

The unit tests live next to the code in `src/`. The integration tests in `tests/api.rs` start
the server in-process against a mock Spotify ([wiremock](https://crates.io/crates/wiremock)) and
a temporary folder of generated WAV files; `tests/startup.rs` checks the binary's start-up
messages. None of them needs internet access or credentials.

`tests/live.rs` holds one test against the real Spotify Web API. It is ignored by default; run it
with credentials in the environment (the `.env` file is not read by tests):

```sh
SPOTIFY_CLIENT_ID=… SPOTIFY_CLIENT_SECRET=… cargo test --locked --test live -- --ignored
```

GitHub Actions:

- `.github/workflows/ci.yml` runs formatting, clippy and the tests on Linux for every push and
  pull request. Its live job runs the ignored test when the repository secrets
  `SPOTIFY_CLIENT_ID` and `SPOTIFY_CLIENT_SECRET` are set, and is skipped with a notice
  otherwise.
- `.github/workflows/release.yml` builds the release archives. For each target (Linux x86_64
  with musl, Windows x86_64, macOS on Apple Silicon) it runs the tests, builds the release
  binary, smoke-tests it (it must refuse to start without credentials, answer `/health` with
  the right version and refuse a foreign `Host`) and packages it. Pushing a tag that is exactly
  the version in `Cargo.toml` (for example `3.0.0`) also creates the GitHub release with the
  archives, `SHA256SUMS.txt` and that version's section of `CHANGELOG.md` as notes, or adds the
  files to the release if it already exists. Starting the workflow by hand is a dry run that
  only keeps the archives as workflow artifacts.

## Licence

RustMusic is released under the [MIT License](LICENSE).
