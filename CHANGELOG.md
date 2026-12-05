# Changelog

All notable changes to RustMusic are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project
uses version numbers of the form `MAJOR.MINOR.PATCH`. Versions before 3.0.0 were development
versions without a changelog.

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

[3.0.0]: https://github.com/notneedles/RustMusic/releases/tag/3.0.0
