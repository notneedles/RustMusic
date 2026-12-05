//! Spotify Web API client: client-credentials token, search, single-object lookups.
//!
//! * One shared HTTP client with timeouts and a user agent.
//! * The access token is cached and renewed shortly before it expires, and once when Spotify
//!   answers 401.
//! * A 429 answer is retried after its `Retry-After` delay (bounded wait, bounded retries).
//! * Track searches made by the scan are cached in memory by normalised artist and title.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use reqwest::header::{HeaderMap, RETRY_AFTER};
use reqwest::{StatusCode, Url};
use serde::de::DeserializeOwned;

use crate::config::Config;
use crate::matching;
use crate::models::{Item, SearchResponse, SpotifyErrorBody, TokenResponse};

/// User agent sent to Spotify.
pub const USER_AGENT: &str = concat!(
    "rustmusic/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/notneedles/RustMusic)"
);
/// Time allowed to open a connection.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// Time allowed for a whole request.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
/// The token is renewed this long before Spotify says it expires.
pub const TOKEN_RENEW_MARGIN: Duration = Duration::from_secs(60);
/// Lifetime assumed when the token answer has no `expires_in`.
pub const DEFAULT_TOKEN_LIFETIME: Duration = Duration::from_secs(3600);
/// Number of times a 429 answer is retried.
pub const MAX_RATE_LIMIT_RETRIES: u32 = 3;
/// Longest `Retry-After` delay that is waited for; a longer one fails the request.
pub const MAX_RETRY_AFTER: Duration = Duration::from_secs(10);
/// Delay used when a 429 answer has no usable `Retry-After` header.
pub const DEFAULT_RETRY_AFTER: Duration = Duration::from_secs(1);
/// Number of candidates asked for when matching a scanned file (Spotify allows at most 10).
pub const MATCH_CANDIDATES: u8 = 5;
/// Maximum number of cached searches.
pub const SEARCH_CACHE_CAPACITY: usize = 2048;
/// Lifetime of a cached search.
pub const SEARCH_CACHE_TTL: Duration = Duration::from_secs(60 * 60);
/// Longest error text taken over from Spotify.
const MAX_MESSAGE_LEN: usize = 200;

/// A failed Spotify call. The text is short and safe to send to API clients.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SpotifyError {
    #[error("Spotify could not be reached")]
    Unreachable,
    #[error("Spotify rejected the client credentials")]
    InvalidCredentials,
    #[error("Spotify rate limit exceeded, try again later")]
    RateLimited,
    #[error("Spotify answered with status {status}: {message}")]
    Status { status: u16, message: String },
    #[error("Spotify sent an answer that could not be read")]
    InvalidResponse,
}

/// The kinds of objects that `GET /spotify/get` may fetch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectKind {
    Tracks,
    Albums,
    Artists,
}

impl ObjectKind {
    /// Parses the `endpoint` parameter.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "tracks" => Some(Self::Tracks),
            "albums" => Some(Self::Albums),
            "artists" => Some(Self::Artists),
            _ => None,
        }
    }

    /// The path segment of the Web API endpoint.
    pub fn segment(self) -> &'static str {
        match self {
            Self::Tracks => "tracks",
            Self::Albums => "albums",
            Self::Artists => "artists",
        }
    }
}

struct CachedToken {
    value: String,
    renew_at: Instant,
}

/// Bounded in-memory cache of track searches with an expiry.
pub struct SearchCache {
    entries: Mutex<HashMap<String, CacheEntry>>,
    capacity: usize,
    ttl: Duration,
}

struct CacheEntry {
    stored_at: Instant,
    tracks: Vec<Item>,
}

impl SearchCache {
    pub fn new(capacity: usize, ttl: Duration) -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
            capacity: capacity.max(1),
            ttl,
        }
    }

    /// The cached result, if present and not expired.
    pub fn get(&self, key: &str) -> Option<Vec<Item>> {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        match entries.get(key) {
            Some(entry) if entry.stored_at.elapsed() < self.ttl => Some(entry.tracks.clone()),
            Some(_) => {
                entries.remove(key);
                None
            }
            None => None,
        }
    }

    /// Stores a result, dropping expired entries and then the oldest one when full.
    pub fn insert(&self, key: String, tracks: Vec<Item>) {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        if !entries.contains_key(&key) && entries.len() >= self.capacity {
            let ttl = self.ttl;
            entries.retain(|_, entry| entry.stored_at.elapsed() < ttl);
            if entries.len() >= self.capacity {
                let oldest = entries
                    .iter()
                    .min_by_key(|(_, entry)| entry.stored_at)
                    .map(|(key, _)| key.clone());
                if let Some(oldest) = oldest {
                    entries.remove(&oldest);
                }
            }
        }
        entries.insert(
            key,
            CacheEntry {
                stored_at: Instant::now(),
                tracks,
            },
        );
    }

    /// Number of entries, expired ones included.
    pub fn len(&self) -> usize {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Client of the Spotify Web API, shared by all workers.
pub struct SpotifyClient {
    http: reqwest::Client,
    api_url: Url,
    accounts_url: Url,
    client_id: String,
    client_secret: String,
    token: tokio::sync::Mutex<Option<CachedToken>>,
    cache: SearchCache,
}

impl SpotifyClient {
    /// Builds the client from the configuration.
    pub fn new(config: &Config) -> Result<Self, reqwest::Error> {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .build()?;
        Ok(Self {
            http,
            api_url: config.spotify_api_url.clone(),
            accounts_url: config.spotify_accounts_url.clone(),
            client_id: config.client_id.clone(),
            client_secret: config.client_secret.clone(),
            token: tokio::sync::Mutex::new(None),
            cache: SearchCache::new(SEARCH_CACHE_CAPACITY, SEARCH_CACHE_TTL),
        })
    }

    /// Searches tracks matching `query`, asking for `limit` results.
    pub async fn search_tracks(
        &self,
        query: &str,
        limit: u8,
    ) -> Result<SearchResponse, SpotifyError> {
        let limit = limit.to_string();
        let query = [("q", query), ("type", "track"), ("limit", limit.as_str())];
        self.get_json(&["search"], &query).await
    }

    /// Fetches one track, album or artist by id and returns Spotify's JSON unchanged.
    pub async fn get_object(
        &self,
        kind: ObjectKind,
        id: &str,
    ) -> Result<serde_json::Value, SpotifyError> {
        self.get_json(&[kind.segment(), id], &[]).await
    }

    /// Candidate tracks for a tagged artist and title, served from the cache when possible.
    pub async fn match_candidates(
        &self,
        artist: &str,
        title: &str,
    ) -> Result<Vec<Item>, SpotifyError> {
        let key = matching::cache_key(artist, title);
        if let Some(tracks) = self.cache.get(&key) {
            return Ok(tracks);
        }
        let response = self
            .search_tracks(&matching::search_text(artist, title), MATCH_CANDIDATES)
            .await?;
        let tracks = response.tracks.items;
        self.cache.insert(key, tracks.clone());
        Ok(tracks)
    }

    /// The search cache (exposed for diagnostics and tests).
    pub fn cache(&self) -> &SearchCache {
        &self.cache
    }

    fn api_endpoint(&self, segments: &[&str]) -> Result<Url, SpotifyError> {
        endpoint(&self.api_url, segments)
    }

    /// Sends an authenticated GET and decodes the JSON answer.
    async fn get_json<T: DeserializeOwned>(
        &self,
        segments: &[&str],
        query: &[(&str, &str)],
    ) -> Result<T, SpotifyError> {
        let url = self.api_endpoint(segments)?;
        let mut token = self.token(None).await?;
        let mut renewed = false;
        let mut retries = 0;

        loop {
            let response = self
                .http
                .get(url.clone())
                .bearer_auth(&token)
                .query(query)
                .send()
                .await
                .map_err(|error| {
                    log::warn!("Spotify request failed: {error}");
                    SpotifyError::Unreachable
                })?;
            let status = response.status();

            if status.is_success() {
                let body = response.bytes().await.map_err(|error| {
                    log::warn!("reading the Spotify answer failed: {error}");
                    SpotifyError::Unreachable
                })?;
                return serde_json::from_slice(&body).map_err(|error| {
                    log::warn!("unexpected Spotify answer: {error}");
                    SpotifyError::InvalidResponse
                });
            }

            if status == StatusCode::UNAUTHORIZED && !renewed {
                log::info!("Spotify refused the access token, renewing it");
                renewed = true;
                token = self.token(Some(&token)).await?;
                continue;
            }

            if status == StatusCode::TOO_MANY_REQUESTS {
                let wait = retry_after(response.headers());
                if retries >= MAX_RATE_LIMIT_RETRIES || wait > MAX_RETRY_AFTER {
                    log::warn!("Spotify rate limit: giving up (Retry-After {wait:?})");
                    return Err(SpotifyError::RateLimited);
                }
                retries += 1;
                log::info!(
                    "Spotify rate limit: retrying in {wait:?} ({retries}/{MAX_RATE_LIMIT_RETRIES})"
                );
                tokio::time::sleep(wait).await;
                continue;
            }

            let message = error_message(response).await;
            log::warn!("Spotify answered {status}: {message}");
            return Err(SpotifyError::Status {
                status: status.as_u16(),
                message,
            });
        }
    }

    /// A valid access token. `stale` is a token Spotify has just refused: unless another task
    /// already replaced it, a new one is requested.
    async fn token(&self, stale: Option<&str>) -> Result<String, SpotifyError> {
        let mut cached = self.token.lock().await;
        if let Some(token) = cached.as_ref()
            && Instant::now() < token.renew_at
            && stale.is_none_or(|stale| stale != token.value)
        {
            return Ok(token.value.clone());
        }
        let fresh = self.request_token().await?;
        let value = fresh.value.clone();
        *cached = Some(fresh);
        Ok(value)
    }

    async fn request_token(&self) -> Result<CachedToken, SpotifyError> {
        let url = endpoint(&self.accounts_url, &["api", "token"])?;
        let response = self
            .http
            .post(url)
            .basic_auth(&self.client_id, Some(&self.client_secret))
            .form(&[("grant_type", "client_credentials")])
            .send()
            .await
            .map_err(|error| {
                log::warn!("Spotify token request failed: {error}");
                SpotifyError::Unreachable
            })?;
        let status = response.status();
        if matches!(status, StatusCode::BAD_REQUEST | StatusCode::UNAUTHORIZED) {
            log::error!("Spotify refused the client credentials ({status})");
            return Err(SpotifyError::InvalidCredentials);
        }
        if !status.is_success() {
            let message = error_message(response).await;
            log::warn!("Spotify token request answered {status}: {message}");
            return Err(SpotifyError::Status {
                status: status.as_u16(),
                message,
            });
        }
        let body = response
            .bytes()
            .await
            .map_err(|_| SpotifyError::Unreachable)?;
        let token: TokenResponse =
            serde_json::from_slice(&body).map_err(|_| SpotifyError::InvalidResponse)?;
        let lifetime = token
            .expires_in
            .map_or(DEFAULT_TOKEN_LIFETIME, Duration::from_secs);
        log::debug!("new Spotify access token, valid for {lifetime:?}");
        Ok(CachedToken {
            value: token.access_token,
            renew_at: Instant::now() + lifetime.saturating_sub(TOKEN_RENEW_MARGIN),
        })
    }
}

/// Appends path segments (percent-encoded) to a base address.
pub fn endpoint(base: &Url, segments: &[&str]) -> Result<Url, SpotifyError> {
    let mut url = base.clone();
    url.path_segments_mut()
        .map_err(|()| SpotifyError::InvalidResponse)?
        .pop_if_empty()
        .extend(segments);
    Ok(url)
}

/// The delay asked for by a 429 answer.
pub fn retry_after(headers: &HeaderMap) -> Duration {
    headers
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok())
        .map_or(DEFAULT_RETRY_AFTER, Duration::from_secs)
}

/// A short error text from a failed answer.
async fn error_message(response: reqwest::Response) -> String {
    let body = response.bytes().await.unwrap_or_default();
    let message = serde_json::from_slice::<SpotifyErrorBody>(&body)
        .map(|parsed| parsed.error.message)
        .unwrap_or_default();
    let message = if message.trim().is_empty() {
        "no details".to_owned()
    } else {
        message
    };
    truncate(&message, MAX_MESSAGE_LEN)
}

fn truncate(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let mut short: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        short.push('…');
    }
    short
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::header::HeaderValue;

    #[test]
    fn object_kinds_are_limited() {
        assert_eq!(ObjectKind::parse("tracks"), Some(ObjectKind::Tracks));
        assert_eq!(ObjectKind::parse("albums"), Some(ObjectKind::Albums));
        assert_eq!(ObjectKind::parse("artists"), Some(ObjectKind::Artists));
        for bad in ["", "me", "Tracks", "tracks/x", "playlists", "../token"] {
            assert_eq!(ObjectKind::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn endpoints_encode_segments() {
        let base = Url::parse("https://api.spotify.com/v1").unwrap();
        assert_eq!(
            endpoint(&base, &["tracks", "abc"]).unwrap().as_str(),
            "https://api.spotify.com/v1/tracks/abc"
        );
        let with_slash = Url::parse("http://127.0.0.1:9/v1/").unwrap();
        assert_eq!(
            endpoint(&with_slash, &["a b", "c/d"]).unwrap().as_str(),
            "http://127.0.0.1:9/v1/a%20b/c%2Fd"
        );
        let root = Url::parse("https://accounts.spotify.com").unwrap();
        assert_eq!(
            endpoint(&root, &["api", "token"]).unwrap().as_str(),
            "https://accounts.spotify.com/api/token"
        );
    }

    #[test]
    fn retry_after_is_read_in_seconds() {
        let mut headers = HeaderMap::new();
        assert_eq!(retry_after(&headers), DEFAULT_RETRY_AFTER);
        headers.insert(RETRY_AFTER, HeaderValue::from_static("3"));
        assert_eq!(retry_after(&headers), Duration::from_secs(3));
        headers.insert(RETRY_AFTER, HeaderValue::from_static("soon"));
        assert_eq!(retry_after(&headers), DEFAULT_RETRY_AFTER);
    }

    #[test]
    fn cache_returns_fresh_entries() {
        let cache = SearchCache::new(10, Duration::from_secs(60));
        assert!(cache.get("k").is_none());
        cache.insert("k".into(), vec![Item::default()]);
        assert_eq!(cache.get("k").map(|t| t.len()), Some(1));
    }

    #[test]
    fn cache_entries_expire() {
        let cache = SearchCache::new(10, Duration::ZERO);
        cache.insert("k".into(), Vec::new());
        assert!(cache.get("k").is_none());
        assert!(cache.is_empty());
    }

    #[test]
    fn cache_size_is_bounded() {
        let cache = SearchCache::new(2, Duration::from_secs(60));
        cache.insert("a".into(), Vec::new());
        std::thread::sleep(Duration::from_millis(2));
        cache.insert("b".into(), Vec::new());
        std::thread::sleep(Duration::from_millis(2));
        cache.insert("c".into(), Vec::new());
        assert_eq!(cache.len(), 2);
        assert!(cache.get("a").is_none(), "the oldest entry is dropped");
        assert!(cache.get("b").is_some());
        assert!(cache.get("c").is_some());
    }

    #[test]
    fn long_messages_are_truncated() {
        assert_eq!(truncate("abc", 5), "abc");
        assert_eq!(truncate("abcdef", 3), "abc…");
    }
}
