//! Talking to GitHub: the latest release of the repository, the asset made for this build,
//! the release's `SHA256SUMS.txt`, and downloads that stop at a size limit.
//!
//! Only public endpoints are used, without an account or a key: GitHub sees the computer's
//! IP address and the User-Agent (the program's name and version).

use std::fmt;
use std::fs::File;
use std::io::{self, Write};
use std::path::Path;
use std::time::Duration;

use reqwest::header::{ACCEPT, HeaderMap, HeaderValue};
use reqwest::{Response, StatusCode, redirect};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::{Build, Version};

/// The repository of RustMusic on GitHub, by its number rather than its owner and name.
///
/// GitHub keeps a repository's number through renames and transfers, so the player still
/// finds its releases if the repository or its owner is renamed; and a different repository
/// that later takes the old owner and name can never be mistaken for this one.
pub const REPOSITORY_ID: u64 = 1_484_461_827;
/// GitHub's API.
pub const DEFAULT_API: &str = "https://api.github.com";
/// The page of the latest release, opened in the browser when the player cannot install it.
pub const RELEASES_PAGE: &str = "https://github.com/notneedles/RustMusic/releases/latest";
/// The version of GitHub's REST API the answers are read in.
pub const API_VERSION: &str = "2022-11-28";
/// The file of each release that lists the SHA-256 sums of its archives.
pub const SUMS_FILE: &str = "SHA256SUMS.txt";
/// Largest release description accepted.
pub const MAX_RELEASE_BYTES: u64 = 1024 * 1024;
/// Largest `SHA256SUMS.txt` accepted.
pub const MAX_SUMS_BYTES: u64 = 64 * 1024;
/// Largest archive accepted.
pub const MAX_ARCHIVE_BYTES: u64 = 200 * 1024 * 1024;
/// Time allowed to open a connection.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Longest wait for the next piece of an answer.
const READ_TIMEOUT: Duration = Duration::from_secs(30);
/// Time allowed for the release description and the sums file.
const SMALL_TIMEOUT: Duration = Duration::from_secs(30);
/// Time allowed for the whole archive.
const ARCHIVE_TIMEOUT: Duration = Duration::from_secs(15 * 60);
/// Most redirects followed (the download of an asset is one redirect to GitHub's file host).
const MAX_REDIRECTS: usize = 5;

/// A release, as GitHub describes it (only the fields used).
#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    pub tag_name: String,
    pub draft: bool,
    pub prerelease: bool,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

/// A file attached to a release.
#[derive(Debug, Clone, Deserialize)]
pub struct Asset {
    pub id: u64,
    pub name: String,
    pub size: u64,
    /// `sha256:<hex>`, when GitHub gives it.
    #[serde(default)]
    pub digest: Option<String>,
}

/// The version of `release` when it is a published release (not a draft or a pre-release)
/// whose tag is a plain `N.N.N` newer than `current`.
pub fn newer_version(release: &Release, current: Version) -> Option<Version> {
    if release.draft || release.prerelease {
        return None;
    }
    Version::parse(&release.tag_name).filter(|version| *version > current)
}

/// The asset made for `build`, named exactly `rustmusic-<tag>-<target>.<extension>`.
pub fn choose_asset<'a>(release: &'a Release, build: &Build) -> Option<&'a Asset> {
    let name = build.asset_name(&release.tag_name);
    release.assets.iter().find(|asset| asset.name == name)
}

/// The asset holding the release's SHA-256 sums.
pub fn sums_asset(release: &Release) -> Option<&Asset> {
    release.assets.iter().find(|asset| asset.name == SUMS_FILE)
}

/// The sum given for `file_name` in a `SHA256SUMS.txt` (lines `<hex>  <name>`, or
/// `<hex> *<name>` as `sha256sum --binary` writes them). `None` when no line names the file,
/// or when two lines name it with different sums.
pub fn sum_for(sums: &str, file_name: &str) -> Option<[u8; 32]> {
    let mut found: Option<[u8; 32]> = None;
    for line in sums.lines() {
        let line = line.trim_end_matches('\r');
        let Some((hex, rest)) = line.split_once(' ') else {
            continue;
        };
        let name = rest.strip_prefix(' ').or_else(|| rest.strip_prefix('*'));
        if name != Some(file_name) {
            continue;
        }
        let sum = parse_sha256(hex)?;
        if found.is_some_and(|earlier| earlier != sum) {
            return None;
        }
        found = Some(sum);
    }
    found
}

/// The SHA-256 in GitHub's `digest` field of an asset. `Ok(None)` when there is no digest, or
/// one made with another algorithm; an error when it says SHA-256 but cannot be read.
pub fn digest_sha256(digest: Option<&str>) -> Result<Option<[u8; 32]>, String> {
    match digest.and_then(|digest| digest.strip_prefix("sha256:")) {
        None => Ok(None),
        Some(hex) => parse_sha256(hex)
            .map(Some)
            .ok_or_else(|| format!("GitHub's digest of the archive cannot be read: {hex:?}")),
    }
}

/// 64 hexadecimal digits.
fn parse_sha256(hex: &str) -> Option<[u8; 32]> {
    if hex.len() != 64 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let mut sum = [0u8; 32];
    for (index, byte) in sum.iter_mut().enumerate() {
        let pair = hex.get(index * 2..index * 2 + 2)?;
        *byte = u8::from_str_radix(pair, 16).ok()?;
    }
    Some(sum)
}

/// Lower-case hexadecimal.
pub fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Why a request to GitHub did not give what was asked.
#[derive(Debug)]
pub enum FetchError {
    /// No answer: no connection, a timeout, a refused or broken connection.
    Network(String),
    /// An answer whose status is not a success.
    Status {
        status: StatusCode,
        url: String,
        rate_limited: bool,
    },
    /// An answer that is too large, of the wrong size, or cannot be read.
    Invalid(String),
    /// The download could not be written.
    Disk(io::Error),
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Network(message) | Self::Invalid(message) => f.write_str(message),
            Self::Status {
                status,
                url,
                rate_limited,
            } => {
                write!(f, "{url} answered {status}")?;
                if *rate_limited {
                    f.write_str(" (rate limit reached)")?;
                }
                Ok(())
            }
            Self::Disk(error) => write!(f, "the download cannot be written: {error}"),
        }
    }
}

/// An error of reqwest with its causes, which say what really went wrong.
fn describe(error: &reqwest::Error) -> String {
    let mut text = error.to_string();
    let mut source = std::error::Error::source(error);
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    text
}

fn network(error: &reqwest::Error) -> FetchError {
    FetchError::Network(describe(error))
}

/// The client for GitHub's API.
pub struct GitHub {
    client: reqwest::Client,
    api: String,
    token: Option<String>,
}

impl GitHub {
    /// A client for the API at `api` (normally [`DEFAULT_API`]). Plain `http://` is refused
    /// unless `allow_http`; certificates are checked as usual. `token` is sent as a bearer
    /// token (only the test builds set one).
    pub fn new(api: &str, allow_http: bool, token: Option<String>) -> Result<Self, String> {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-github-api-version",
            HeaderValue::from_static(API_VERSION),
        );
        let client = reqwest::Client::builder()
            .user_agent(rustmusic_core::online::USER_AGENT)
            .default_headers(headers)
            .https_only(!allow_http)
            .connect_timeout(CONNECT_TIMEOUT)
            .read_timeout(READ_TIMEOUT)
            .redirect(redirect::Policy::limited(MAX_REDIRECTS))
            .build()
            .map_err(|error| format!("cannot create the HTTP client: {}", describe(&error)))?;
        Ok(Self {
            client,
            api: api.trim_end_matches('/').to_owned(),
            token,
        })
    }

    fn release_url(&self) -> String {
        format!("{}/repositories/{REPOSITORY_ID}/releases/latest", self.api)
    }

    fn asset_url(&self, asset: &Asset) -> String {
        format!(
            "{}/repositories/{REPOSITORY_ID}/releases/assets/{}",
            self.api, asset.id
        )
    }

    async fn get(
        &self,
        url: &str,
        accept: &str,
        timeout: Duration,
    ) -> Result<Response, FetchError> {
        let mut request = self.client.get(url).header(ACCEPT, accept).timeout(timeout);
        if let Some(token) = &self.token {
            request = request.bearer_auth(token);
        }
        let response = request.send().await.map_err(|error| network(&error))?;
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        let rate_limited = status == StatusCode::TOO_MANY_REQUESTS
            || response
                .headers()
                .get("x-ratelimit-remaining")
                .is_some_and(|remaining| remaining.as_bytes() == b"0");
        Err(FetchError::Status {
            status,
            url: url.to_owned(),
            rate_limited,
        })
    }

    /// The latest published release, or `None` when the repository has none.
    pub async fn latest_release(&self) -> Result<Option<Release>, FetchError> {
        let url = self.release_url();
        let response = match self
            .get(&url, "application/vnd.github+json", SMALL_TIMEOUT)
            .await
        {
            Ok(response) => response,
            Err(FetchError::Status { status, .. }) if status == StatusCode::NOT_FOUND => {
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        let body = read_limited(response, MAX_RELEASE_BYTES).await?;
        serde_json::from_slice(&body).map(Some).map_err(|error| {
            FetchError::Invalid(format!("{url} gave an unreadable answer: {error}"))
        })
    }

    /// A small asset (the sums file), at most `limit` bytes and exactly its listed size.
    pub async fn download_small(&self, asset: &Asset, limit: u64) -> Result<Vec<u8>, FetchError> {
        if asset.size > limit {
            return Err(FetchError::Invalid(format!(
                "{} is listed with {} bytes, more than the {limit} accepted",
                asset.name, asset.size
            )));
        }
        let response = self
            .get(
                &self.asset_url(asset),
                "application/octet-stream",
                SMALL_TIMEOUT,
            )
            .await?;
        let body = read_limited(response, limit).await?;
        if body.len() as u64 != asset.size {
            return Err(FetchError::Invalid(format!(
                "{} has {} bytes instead of the {} listed",
                asset.name,
                body.len(),
                asset.size
            )));
        }
        Ok(body)
    }

    /// Downloads an archive into the new file `path`, at most [`MAX_ARCHIVE_BYTES`] and
    /// exactly its listed size, and returns its SHA-256.
    pub async fn download_archive(
        &self,
        asset: &Asset,
        path: &Path,
    ) -> Result<[u8; 32], FetchError> {
        if asset.size > MAX_ARCHIVE_BYTES {
            return Err(FetchError::Invalid(format!(
                "{} is listed with {} bytes, more than the {MAX_ARCHIVE_BYTES} accepted",
                asset.name, asset.size
            )));
        }
        let mut response = self
            .get(
                &self.asset_url(asset),
                "application/octet-stream",
                ARCHIVE_TIMEOUT,
            )
            .await?;
        if let Some(length) = response.content_length()
            && length != asset.size
        {
            return Err(FetchError::Invalid(format!(
                "{} has {length} bytes instead of the {} listed",
                asset.name, asset.size
            )));
        }
        let mut file = File::create_new(path).map_err(FetchError::Disk)?;
        let mut hasher = Sha256::new();
        let mut received: u64 = 0;
        while let Some(chunk) = response.chunk().await.map_err(|error| network(&error))? {
            received = received.saturating_add(chunk.len() as u64);
            if received > asset.size {
                return Err(FetchError::Invalid(format!(
                    "{} is larger than the {} bytes listed",
                    asset.name, asset.size
                )));
            }
            hasher.update(&chunk);
            file.write_all(&chunk).map_err(FetchError::Disk)?;
        }
        if received != asset.size {
            return Err(FetchError::Invalid(format!(
                "{} has {received} bytes instead of the {} listed",
                asset.name, asset.size
            )));
        }
        file.sync_all().map_err(FetchError::Disk)?;
        let mut sum = [0u8; 32];
        sum.copy_from_slice(hasher.finalize().as_slice());
        Ok(sum)
    }
}

/// Reads a whole answer, giving up as soon as it is larger than `limit`.
async fn read_limited(mut response: Response, limit: u64) -> Result<Vec<u8>, FetchError> {
    let too_large = || FetchError::Invalid(format!("an answer was larger than {limit} bytes"));
    if response
        .content_length()
        .is_some_and(|length| length > limit)
    {
        return Err(too_large());
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| network(&error))? {
        if (body.len() as u64).saturating_add(chunk.len() as u64) > limit {
            return Err(too_large());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::ArchiveKind;

    fn asset(id: u64, name: &str) -> Asset {
        Asset {
            id,
            name: name.to_owned(),
            size: 10,
            digest: None,
        }
    }

    fn release(tag: &str) -> Release {
        Release {
            tag_name: tag.to_owned(),
            draft: false,
            prerelease: false,
            assets: [
                "rustmusic-{tag}-x86_64-pc-windows-msvc.zip",
                "rustmusic-{tag}-x86_64-unknown-linux-gnu.tar.gz",
                "rustmusic-{tag}-aarch64-apple-darwin.tar.gz",
                "rustmusic-{tag}-x86_64-unknown-linux-gnu.zip",
                "rustmusic-{tag}-x86_64-unknown-linux-musl.tar.gz",
                "SHA256SUMS.txt",
            ]
            .iter()
            .enumerate()
            .map(|(id, name)| asset(id as u64 + 1, &name.replace("{tag}", tag)))
            .collect(),
        }
    }

    #[test]
    fn a_release_counts_when_published_plain_and_newer() {
        let current = Version::new(5, 3, 0);
        assert_eq!(
            newer_version(&release("5.4.0"), current),
            Some(Version::new(5, 4, 0))
        );
        assert_eq!(
            newer_version(&release("5.10.0"), Version::new(5, 9, 0)),
            Some(Version::new(5, 10, 0))
        );
        assert_eq!(newer_version(&release("5.3.0"), current), None, "same");
        assert_eq!(newer_version(&release("5.2.0"), current), None, "older");
        for tag in ["v5.4.0", "5.4", "5.4.0-beta", "latest", ""] {
            assert_eq!(newer_version(&release(tag), current), None, "{tag}");
        }
        let mut draft = release("6.0.0");
        draft.draft = true;
        assert_eq!(newer_version(&draft, current), None);
        let mut prerelease = release("6.0.0");
        prerelease.prerelease = true;
        assert_eq!(newer_version(&prerelease, current), None);
    }

    #[test]
    fn each_build_takes_exactly_its_own_archive() {
        let release = release("5.4.0");
        let name = |build: &Build| choose_asset(&release, build).map(|asset| asset.name.clone());
        assert_eq!(
            name(&Build::WINDOWS).as_deref(),
            Some("rustmusic-5.4.0-x86_64-pc-windows-msvc.zip")
        );
        assert_eq!(
            name(&Build::LINUX).as_deref(),
            Some("rustmusic-5.4.0-x86_64-unknown-linux-gnu.tar.gz")
        );
        assert_eq!(
            name(&Build::MACOS).as_deref(),
            Some("rustmusic-5.4.0-aarch64-apple-darwin.tar.gz")
        );
        assert_eq!(Build::WINDOWS.kind, ArchiveKind::Zip);
        assert_eq!(Build::LINUX.kind, ArchiveKind::TarGz);
        assert_eq!(Build::MACOS.kind, ArchiveKind::TarGz);
        assert_eq!(sums_asset(&release).map(|asset| asset.id), Some(6));

        // Without the exact name, nothing is chosen.
        let mut renamed = release.clone();
        for asset in &mut renamed.assets {
            asset.name = asset.name.replace("rustmusic-", "RustMusic-");
        }
        assert!(choose_asset(&renamed, &Build::LINUX).is_none());
        let empty = Release {
            assets: Vec::new(),
            ..release
        };
        assert!(choose_asset(&empty, &Build::WINDOWS).is_none());
    }

    #[test]
    fn this_build_is_one_of_the_three_or_none() {
        let this = crate::update::this_build();
        if cfg!(all(
            target_os = "linux",
            target_arch = "x86_64",
            target_env = "gnu"
        )) {
            assert_eq!(this, Some(Build::LINUX));
        } else if cfg!(all(windows, target_arch = "x86_64", target_env = "msvc")) {
            assert_eq!(this, Some(Build::WINDOWS));
        } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            assert_eq!(this, Some(Build::MACOS));
        } else {
            assert_eq!(this, None);
        }
    }

    #[test]
    fn the_sums_file_is_read_line_by_line() {
        let a = "26c69c4a813db950917e132c3b8cfad80023042a1313d816c658ed2824116c71";
        let b = "be5faae9db32dcdb0d2a54b29f2aed8797bbea89d9dca075e8ffa7688878c271";
        let text = format!(
            "{a}  rustmusic-5.2.0-aarch64-apple-darwin.tar.gz\n\
             {b}  rustmusic-5.2.0-x86_64-pc-windows-msvc.zip\r\n\
             {}  rustmusic-5.2.0-x86_64-unknown-linux-gnu.tar.gz\n",
            b.to_uppercase()
        );
        let sum = sum_for(&text, "rustmusic-5.2.0-aarch64-apple-darwin.tar.gz").unwrap();
        assert_eq!(to_hex(&sum), a);
        let sum = sum_for(&text, "rustmusic-5.2.0-x86_64-pc-windows-msvc.zip").unwrap();
        assert_eq!(to_hex(&sum), b);
        let sum = sum_for(&text, "rustmusic-5.2.0-x86_64-unknown-linux-gnu.tar.gz").unwrap();
        assert_eq!(to_hex(&sum), b, "upper-case digits");

        // `sha256sum --binary` marks the name with a star.
        let binary = format!("{a} *rustmusic.zip\n");
        assert!(sum_for(&binary, "rustmusic.zip").is_some());

        // No line for the file, a part of its name, or a damaged sum: nothing.
        assert_eq!(sum_for(&text, "rustmusic-5.2.0.zip"), None);
        assert_eq!(sum_for(&text, "aarch64-apple-darwin.tar.gz"), None);
        assert_eq!(sum_for(&text, ""), None);
        assert_eq!(sum_for(&format!("{}  x.zip\n", &a[..63]), "x.zip"), None);
        assert_eq!(sum_for(&format!("{}g  x.zip\n", &a[..63]), "x.zip"), None);
        assert_eq!(sum_for(&format!("{a}\tx.zip\n"), "x.zip"), None);
        // Two different sums for one file: refused.
        assert_eq!(sum_for(&format!("{a}  x.zip\n{b}  x.zip\n"), "x.zip"), None);
        assert!(sum_for(&format!("{a}  x.zip\n{a}  x.zip\n"), "x.zip").is_some());
    }

    #[test]
    fn github_digests_are_read_when_they_are_sha256() {
        let hex = "69b82f3e4e4eb0e8517a7ddb68eaad593254301530ea24682abd739fb3275993";
        let digest = format!("sha256:{hex}");
        assert_eq!(
            digest_sha256(Some(&digest))
                .unwrap()
                .map(|sum| to_hex(&sum)),
            Some(hex.to_owned())
        );
        assert_eq!(digest_sha256(None).unwrap(), None);
        assert_eq!(digest_sha256(Some("sha512:abcd")).unwrap(), None);
        assert!(digest_sha256(Some("sha256:abcd")).is_err());
    }

    #[test]
    fn the_release_description_of_github_is_understood() {
        let json = r#"{
            "url": "https://api.github.com/repos/notneedles/RustMusic/releases/1",
            "tag_name": "5.2.0", "name": "5.2.0", "draft": false, "prerelease": false,
            "assets": [{
                "id": 123, "name": "SHA256SUMS.txt", "size": 333,
                "digest": "sha256:69b82f3e4e4eb0e8517a7ddb68eaad593254301530ea24682abd739fb3275993",
                "browser_download_url": "https://github.com/x"
            }, {"id": 124, "name": "a.zip", "size": 5, "digest": null}]
        }"#;
        let release: Release = serde_json::from_str(json).unwrap();
        assert_eq!(release.tag_name, "5.2.0");
        assert_eq!(release.assets.len(), 2);
        assert_eq!(release.assets[0].id, 123);
        assert!(release.assets[1].digest.is_none());
        // Without the draft or pre-release flags, the answer is not trusted.
        assert!(serde_json::from_str::<Release>(r#"{"tag_name": "9.9.9"}"#).is_err());
    }

    #[test]
    fn a_rate_limit_is_named_in_the_report() {
        let error = FetchError::Status {
            status: StatusCode::FORBIDDEN,
            url: "https://api.github.com/x".to_owned(),
            rate_limited: true,
        };
        assert_eq!(
            error.to_string(),
            "https://api.github.com/x answered 403 Forbidden (rate limit reached)"
        );
    }
}
