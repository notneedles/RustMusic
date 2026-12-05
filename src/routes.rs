//! HTTP routes.

use std::path::PathBuf;

use actix_web::{HttpRequest, HttpResponse, get, web};
use futures_util::{StreamExt, TryStreamExt, stream};
use serde::Deserialize;
use serde_json::json;

use crate::error::AppError;
use crate::grouping::{Grouped, group};
use crate::library::{self, AudioFile};
use crate::matching;
use crate::models::{Item, Unmatched};
use crate::spotify::{ObjectKind, SpotifyClient};

/// Version reported by `/` and `/health`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Number of Spotify lookups run at the same time during a scan.
pub const LOOKUP_CONCURRENCY: usize = 4;
/// Longest accepted search text, in characters.
pub const MAX_QUERY_LEN: usize = 200;
/// Longest accepted Spotify id, in characters (Spotify ids have 22).
pub const MAX_ID_LEN: usize = 64;

/// Reasons given for unmatched files.
pub mod reasons {
    pub const UNREADABLE: &str = "tags could not be read";
    pub const NO_ARTIST: &str = "no artist tag";
    pub const NO_MATCH: &str = "no matching Spotify track";
}

/// State shared by every worker.
pub struct AppState {
    pub spotify: SpotifyClient,
    pub library_root: Option<PathBuf>,
}

/// Registers all routes.
pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(home).service(health).service(
        web::scope("/spotify")
            .service(tracks)
            .service(albums)
            .service(artists)
            .service(search)
            .service(get_object),
    );
}

#[derive(Debug, Deserialize)]
pub struct PathQuery {
    pub path: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub query: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct GetQuery {
    pub endpoint: Option<String>,
    pub id: Option<String>,
}

#[get("/")]
async fn home() -> HttpResponse {
    HttpResponse::Ok().json(json!({
        "message": format!("Welcome to RustMusic {VERSION}"),
        "version": VERSION,
    }))
}

#[get("/health")]
async fn health() -> HttpResponse {
    HttpResponse::Ok().json(json!({ "status": "ok", "version": VERSION }))
}

#[get("/tracks")]
async fn tracks(
    state: web::Data<AppState>,
    query: web::Query<PathQuery>,
) -> Result<HttpResponse, AppError> {
    let (grouped, unmatched) = scan_folder(&state, query.into_inner().path).await?;
    Ok(HttpResponse::Ok().json(json!({ "tracks": grouped.tracks, "unmatched": unmatched })))
}

#[get("/albums")]
async fn albums(
    state: web::Data<AppState>,
    query: web::Query<PathQuery>,
) -> Result<HttpResponse, AppError> {
    let (grouped, unmatched) = scan_folder(&state, query.into_inner().path).await?;
    Ok(HttpResponse::Ok().json(json!({ "albums": grouped.albums, "unmatched": unmatched })))
}

#[get("/artists")]
async fn artists(
    state: web::Data<AppState>,
    query: web::Query<PathQuery>,
) -> Result<HttpResponse, AppError> {
    let (grouped, unmatched) = scan_folder(&state, query.into_inner().path).await?;
    Ok(HttpResponse::Ok().json(json!({ "artists": grouped.artists, "unmatched": unmatched })))
}

#[get("/search")]
async fn search(
    state: web::Data<AppState>,
    query: web::Query<SearchQuery>,
) -> Result<HttpResponse, AppError> {
    let text = validate_search_query(query.query.as_deref())?;
    let result = state.spotify.search_tracks(&text, 1).await?;
    Ok(HttpResponse::Ok().json(json!({
        "message": "Successfully retrieved Spotify data",
        "result": result,
    })))
}

#[get("/get")]
async fn get_object(
    state: web::Data<AppState>,
    query: web::Query<GetQuery>,
) -> Result<HttpResponse, AppError> {
    let kind = validate_endpoint(query.endpoint.as_deref())?;
    let id = validate_id(query.id.as_deref())?;
    let result = state.spotify.get_object(kind, id).await?;
    Ok(HttpResponse::Ok().json(json!({
        "message": "Successfully retrieved Spotify data",
        "result": result,
    })))
}

/// Answer for unknown routes.
pub async fn not_found(req: HttpRequest) -> HttpResponse {
    log::debug!("no route for {} {}", req.method(), req.path());
    HttpResponse::NotFound().json(json!({ "message": "route not found" }))
}

/// JSON 400 answer for query strings that cannot be decoded.
pub fn query_config() -> web::QueryConfig {
    web::QueryConfig::default().error_handler(|error, _req| {
        log::debug!("invalid query string: {error}");
        AppError::bad_request("invalid query parameters").into()
    })
}

/// Validates the `query` parameter of `/spotify/search`.
pub fn validate_search_query(query: Option<&str>) -> Result<String, AppError> {
    let text = matching::normalize(query.unwrap_or_default());
    if text.is_empty() {
        return Err(AppError::bad_request("missing parameter: query"));
    }
    if text.chars().count() > MAX_QUERY_LEN {
        return Err(AppError::bad_request(format!(
            "parameter query is longer than {MAX_QUERY_LEN} characters"
        )));
    }
    Ok(text)
}

/// Validates the `endpoint` parameter of `/spotify/get`.
pub fn validate_endpoint(endpoint: Option<&str>) -> Result<ObjectKind, AppError> {
    match endpoint.map(str::trim) {
        None | Some("") => Err(AppError::bad_request("missing parameter: endpoint")),
        Some(value) => ObjectKind::parse(value).ok_or_else(|| {
            AppError::bad_request("parameter endpoint must be tracks, albums or artists")
        }),
    }
}

/// Validates the `id` parameter of `/spotify/get`: letters and digits only.
pub fn validate_id(id: Option<&str>) -> Result<&str, AppError> {
    match id.map(str::trim) {
        None | Some("") => Err(AppError::bad_request("missing parameter: id")),
        Some(value)
            if value.len() <= MAX_ID_LEN && value.chars().all(|c| c.is_ascii_alphanumeric()) =>
        {
            Ok(value)
        }
        Some(_) => Err(AppError::bad_request("parameter id is not a Spotify id")),
    }
}

enum Lookup {
    Matched(Box<Item>),
    Unmatched(Unmatched),
}

/// Scans the requested folder, looks every file up on Spotify and groups the matches.
async fn scan_folder(
    state: &AppState,
    path: Option<String>,
) -> Result<(Grouped, Vec<Unmatched>), AppError> {
    let raw = path.unwrap_or_default();
    let root = state.library_root.clone();
    let files = web::block(move || {
        let folder = library::resolve_folder(&raw, root.as_deref())?;
        library::scan(&folder)
    })
    .await
    .map_err(|error| {
        log::error!("scan task failed: {error}");
        AppError::Internal
    })??;

    let lookups: Vec<Lookup> = stream::iter(files)
        .map(|file| lookup(&state.spotify, file))
        .buffered(LOOKUP_CONCURRENCY)
        .try_collect()
        .await?;

    let mut matched = Vec::new();
    let mut unmatched = Vec::new();
    for result in lookups {
        match result {
            Lookup::Matched(track) => matched.push(*track),
            Lookup::Unmatched(file) => unmatched.push(file),
        }
    }
    log::info!(
        "scan finished: {} matched, {} unmatched",
        matched.len(),
        unmatched.len()
    );
    Ok((group(matched), unmatched))
}

async fn lookup(spotify: &SpotifyClient, file: AudioFile) -> Result<Lookup, AppError> {
    let path = file.display_path();
    let title = file.title();
    let artist = file.artist();
    let unmatched = |artist: Option<String>, reason: &str| {
        Lookup::Unmatched(Unmatched {
            path: path.clone(),
            artist,
            title: title.clone(),
            reason: reason.to_owned(),
        })
    };

    if file.tags.is_none() {
        return Ok(unmatched(None, reasons::UNREADABLE));
    }
    let Some(artist) = artist else {
        return Ok(unmatched(None, reasons::NO_ARTIST));
    };

    let candidates = spotify.match_candidates(&artist, &title).await?;
    match matching::best_match(&artist, &title, &candidates) {
        Some(track) => {
            let mut track = track.clone();
            track.artist = artist;
            track.path.clone_from(&path);
            Ok(Lookup::Matched(Box::new(track)))
        }
        None => Ok(unmatched(Some(artist), reasons::NO_MATCH)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_query_is_required_and_normalised() {
        assert_eq!(
            validate_search_query(Some("  daft   punk ")).unwrap(),
            "daft punk"
        );
        for bad in [None, Some(""), Some("   "), Some("\\\\")] {
            assert_eq!(
                validate_search_query(bad),
                Err(AppError::bad_request("missing parameter: query"))
            );
        }
        let long = "a".repeat(MAX_QUERY_LEN + 1);
        assert!(validate_search_query(Some(long.as_str())).is_err());
    }

    #[test]
    fn endpoint_must_be_a_known_kind() {
        assert_eq!(validate_endpoint(Some("albums")), Ok(ObjectKind::Albums));
        assert_eq!(
            validate_endpoint(None),
            Err(AppError::bad_request("missing parameter: endpoint"))
        );
        assert!(validate_endpoint(Some("me")).is_err());
        assert!(validate_endpoint(Some("tracks/../me")).is_err());
    }

    #[test]
    fn id_must_be_letters_and_digits() {
        assert_eq!(
            validate_id(Some("4uLU6hMCjMI75M1A2tKUQC")),
            Ok("4uLU6hMCjMI75M1A2tKUQC")
        );
        assert_eq!(
            validate_id(Some("")),
            Err(AppError::bad_request("missing parameter: id"))
        );
        let long = "a".repeat(MAX_ID_LEN + 1);
        for bad in ["a/b", "a b", "../x", "é", "a?b=c", long.as_str()] {
            assert_eq!(
                validate_id(Some(bad)),
                Err(AppError::bad_request("parameter id is not a Spotify id")),
                "{bad}"
            );
        }
    }
}
