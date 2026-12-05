//! Configuration read from environment variables. Every setting is optional.

use std::fmt;
use std::path::PathBuf;

use reqwest::Url;

/// Default address the server binds to.
pub const DEFAULT_HOST: &str = "127.0.0.1";
/// Default port the server listens on.
pub const DEFAULT_PORT: u16 = 8080;
/// Default CORS origin (the local web client).
pub const DEFAULT_ALLOWED_ORIGINS: &str = "http://localhost:3000";
/// Whether online extras are on when `RUSTMUSIC_ONLINE` is not set.
pub const DEFAULT_ONLINE: bool = true;
/// Default base address of the MusicBrainz web service.
pub const DEFAULT_MUSICBRAINZ_URL: &str = "https://musicbrainz.org/ws/2";
/// Default base address of the Cover Art Archive.
pub const DEFAULT_COVERART_URL: &str = "https://coverartarchive.org";

/// Names of the environment variables that are read.
pub mod vars {
    pub const HOST: &str = "RUSTMUSIC_HOST";
    pub const PORT: &str = "RUSTMUSIC_PORT";
    pub const ALLOWED_ORIGINS: &str = "RUSTMUSIC_ALLOWED_ORIGINS";
    pub const LIBRARY_ROOT: &str = "RUSTMUSIC_LIBRARY_ROOT";
    pub const ONLINE: &str = "RUSTMUSIC_ONLINE";
    pub const MUSICBRAINZ_URL: &str = "RUSTMUSIC_MUSICBRAINZ_URL";
    pub const COVERART_URL: &str = "RUSTMUSIC_COVERART_URL";
}

/// Application configuration.
#[derive(Debug, Clone)]
pub struct Config {
    pub host: String,
    pub port: u16,
    pub allowed_origins: Vec<String>,
    /// Canonical path of the library root, when one is configured.
    pub library_root: Option<PathBuf>,
    /// Whether the online extras (MusicBrainz and the Cover Art Archive) may be used. When
    /// `false`, the program makes no outgoing request at all.
    pub online: bool,
    pub musicbrainz_url: Url,
    pub coverart_url: Url,
}

/// Every problem found in the configuration, reported together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError {
    pub problems: Vec<String>,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.problems.join("; "))
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    /// Reads the configuration from the process environment.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    /// Reads the configuration through `lookup`, which returns the value of a variable.
    ///
    /// Empty or blank values count as unset.
    pub fn from_lookup<F>(lookup: F) -> Result<Self, ConfigError>
    where
        F: Fn(&str) -> Option<String>,
    {
        let get = |name: &str| {
            lookup(name)
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        };
        let mut problems = Vec::new();

        let host = get(vars::HOST).unwrap_or_else(|| DEFAULT_HOST.to_owned());
        if let Err(reason) = validate_host(&host) {
            problems.push(format!("{} is invalid: {reason}", vars::HOST));
        }

        let port = match get(vars::PORT) {
            None => DEFAULT_PORT,
            Some(raw) => parse_port(&raw).unwrap_or_else(|reason| {
                problems.push(format!("{} is invalid: {reason}", vars::PORT));
                DEFAULT_PORT
            }),
        };

        let allowed_origins = parse_origins(
            &get(vars::ALLOWED_ORIGINS).unwrap_or_else(|| DEFAULT_ALLOWED_ORIGINS.to_owned()),
        )
        .unwrap_or_else(|reason| {
            problems.push(format!("{} is invalid: {reason}", vars::ALLOWED_ORIGINS));
            Vec::new()
        });

        let library_root = get(vars::LIBRARY_ROOT).and_then(|raw| {
            parse_library_root(&raw)
                .map_err(|reason| {
                    problems.push(format!("{} is invalid: {reason}", vars::LIBRARY_ROOT));
                })
                .ok()
        });

        let online = match get(vars::ONLINE) {
            None => DEFAULT_ONLINE,
            Some(raw) => parse_bool(&raw).unwrap_or_else(|reason| {
                problems.push(format!("{} is invalid: {reason}", vars::ONLINE));
                DEFAULT_ONLINE
            }),
        };

        let musicbrainz_url = base_url(
            &get,
            vars::MUSICBRAINZ_URL,
            DEFAULT_MUSICBRAINZ_URL,
            &mut problems,
        );
        let coverart_url = base_url(
            &get,
            vars::COVERART_URL,
            DEFAULT_COVERART_URL,
            &mut problems,
        );

        match (musicbrainz_url, coverart_url) {
            (Some(musicbrainz_url), Some(coverart_url)) if problems.is_empty() => Ok(Self {
                host,
                port,
                allowed_origins,
                library_root,
                online,
                musicbrainz_url,
                coverart_url,
            }),
            _ => Err(ConfigError { problems }),
        }
    }
}

fn base_url<G>(get: &G, name: &str, default: &str, problems: &mut Vec<String>) -> Option<Url>
where
    G: Fn(&str) -> Option<String>,
{
    let raw = get(name).unwrap_or_else(|| default.to_owned());
    match parse_base_url(&raw) {
        Ok(url) => Some(url),
        Err(reason) => {
            problems.push(format!("{name} is invalid: {reason}"));
            None
        }
    }
}

/// Checks that a host is an IP address or a plain host name.
pub fn validate_host(host: &str) -> Result<(), String> {
    if host.parse::<std::net::IpAddr>().is_ok() {
        return Ok(());
    }
    let valid_name = !host.is_empty()
        && host.len() <= 253
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
        && !host.starts_with(['-', '.']);
    if valid_name {
        Ok(())
    } else {
        Err(format!("`{host}` is not an IP address or host name"))
    }
}

/// Parses a TCP port between 1 and 65535.
pub fn parse_port(raw: &str) -> Result<u16, String> {
    match raw.parse::<u16>() {
        Ok(0) | Err(_) => Err(format!("`{raw}` is not a port between 1 and 65535")),
        Ok(port) => Ok(port),
    }
}

/// Parses `true` or `false`, in any case.
pub fn parse_bool(raw: &str) -> Result<bool, String> {
    if raw.eq_ignore_ascii_case("true") {
        Ok(true)
    } else if raw.eq_ignore_ascii_case("false") {
        Ok(false)
    } else {
        Err(format!("`{raw}` is neither true nor false"))
    }
}

/// Parses a comma-separated list of CORS origins such as `http://localhost:3000`.
pub fn parse_origins(raw: &str) -> Result<Vec<String>, String> {
    let mut origins = Vec::new();
    for item in raw.split(',') {
        let origin = item.trim();
        if origin.is_empty() {
            return Err("the list contains an empty origin".to_owned());
        }
        let url = Url::parse(origin).map_err(|_| format!("`{origin}` is not a valid origin"))?;
        let only_origin = matches!(url.scheme(), "http" | "https")
            && url.host_str().is_some()
            && url.path() == "/"
            && url.query().is_none()
            && url.fragment().is_none()
            && url.username().is_empty()
            && url.password().is_none();
        if !only_origin {
            return Err(format!(
                "`{origin}` must be scheme, host and optional port, like http://localhost:3000"
            ));
        }
        origins.push(origin.trim_end_matches('/').to_owned());
    }
    Ok(origins)
}

/// Parses the library root and returns its canonical form.
///
/// On Windows this is the usual `C:\Music` form rather than the verbatim `\\?\C:\Music` form
/// returned by [`std::fs::canonicalize`], so it compares equal to the paths resolved by
/// [`crate::library::resolve`] and reads well in the JSON answers.
pub fn parse_library_root(raw: &str) -> Result<PathBuf, String> {
    let canonical = dunce::canonicalize(raw).map_err(|_| format!("`{raw}` does not exist"))?;
    if canonical.is_dir() {
        Ok(canonical)
    } else {
        Err(format!("`{raw}` is not a folder"))
    }
}

/// Parses an http(s) base address.
pub fn parse_base_url(raw: &str) -> Result<Url, String> {
    let url = Url::parse(raw).map_err(|_| format!("`{raw}` is not a valid URL"))?;
    if !matches!(url.scheme(), "http" | "https") || url.cannot_be_a_base() {
        return Err(format!("`{raw}` must be an http or https address"));
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(format!("`{raw}` must not contain a query or fragment"));
    }
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn config_from(pairs: &[(&str, &str)]) -> Result<Config, ConfigError> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        Config::from_lookup(|name| map.get(name).cloned())
    }

    #[test]
    fn defaults_apply_without_any_setting() {
        let config = config_from(&[]).unwrap();
        assert_eq!(config.host, "127.0.0.1");
        assert_eq!(config.port, 8080);
        assert_eq!(config.allowed_origins, vec!["http://localhost:3000"]);
        assert_eq!(config.library_root, None);
        assert!(config.online);
        assert_eq!(
            config.musicbrainz_url.as_str(),
            "https://musicbrainz.org/ws/2"
        );
        assert_eq!(config.coverart_url.as_str(), "https://coverartarchive.org/");
    }

    #[test]
    fn blank_values_count_as_unset() {
        let config = config_from(&[(vars::PORT, "  "), (vars::ONLINE, "")]).unwrap();
        assert_eq!(config.port, 8080);
        assert!(config.online);
    }

    #[test]
    fn values_are_read_and_trimmed() {
        let config = config_from(&[
            (vars::HOST, " 0.0.0.0 "),
            (vars::PORT, "9000"),
            (
                vars::ALLOWED_ORIGINS,
                "http://localhost:3000, https://music.example.org/",
            ),
            (vars::ONLINE, " FALSE "),
            (vars::MUSICBRAINZ_URL, "http://127.0.0.1:1234/ws/2"),
            (vars::COVERART_URL, "http://127.0.0.1:1235"),
        ])
        .unwrap();
        assert_eq!(config.host, "0.0.0.0");
        assert_eq!(config.port, 9000);
        assert_eq!(
            config.allowed_origins,
            vec!["http://localhost:3000", "https://music.example.org"]
        );
        assert!(!config.online);
        assert_eq!(
            config.musicbrainz_url.as_str(),
            "http://127.0.0.1:1234/ws/2"
        );
        assert_eq!(config.coverart_url.as_str(), "http://127.0.0.1:1235/");
    }

    #[test]
    fn online_accepts_only_true_or_false() {
        assert_eq!(parse_bool("true"), Ok(true));
        assert_eq!(parse_bool("True"), Ok(true));
        assert_eq!(parse_bool("false"), Ok(false));
        for bad in ["yes", "no", "1", "0", "off", "tru"] {
            let error = config_from(&[(vars::ONLINE, bad)]).unwrap_err();
            assert!(
                error.to_string().contains("RUSTMUSIC_ONLINE is invalid"),
                "{bad}"
            );
        }
    }

    #[test]
    fn invalid_port_is_reported() {
        for bad in ["0", "65536", "http", "-1"] {
            let error = config_from(&[(vars::PORT, bad)]).unwrap_err();
            assert!(
                error.to_string().contains("RUSTMUSIC_PORT is invalid"),
                "{bad}"
            );
        }
    }

    #[test]
    fn invalid_origins_are_reported() {
        for bad in [
            "http://localhost:3000,",
            ",http://localhost:3000",
            "http://a, ,http://b",
            "*",
            "localhost:3000",
            "ftp://example.org",
            "http://example.org/path",
        ] {
            let error = config_from(&[(vars::ALLOWED_ORIGINS, bad)]).unwrap_err();
            assert!(
                error
                    .to_string()
                    .contains("RUSTMUSIC_ALLOWED_ORIGINS is invalid"),
                "{bad}"
            );
        }
    }

    #[test]
    fn every_problem_is_reported_together() {
        let error = config_from(&[
            (vars::HOST, "not a host"),
            (vars::PORT, "99999"),
            (vars::ONLINE, "maybe"),
            (vars::MUSICBRAINZ_URL, "mailto:someone@example.org"),
            (vars::COVERART_URL, "not a url"),
        ])
        .unwrap_err();
        assert_eq!(error.problems.len(), 5, "{error}");
    }

    #[test]
    fn base_urls_must_be_plain_http_addresses() {
        assert!(parse_base_url("https://musicbrainz.org/ws/2").is_ok());
        assert!(parse_base_url("http://127.0.0.1:9").is_ok());
        assert!(parse_base_url("https://example.org/?q=1").is_err());
        assert!(parse_base_url("https://example.org/#x").is_err());
        assert!(parse_base_url("file:///tmp").is_err());
    }

    #[test]
    fn library_root_must_exist_and_be_a_folder() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file.txt");
        std::fs::write(&file, b"x").unwrap();

        let dir_str = dir.path().to_str().unwrap().to_owned();
        let config = config_from(&[(vars::LIBRARY_ROOT, dir_str.as_str())]).unwrap();
        assert_eq!(
            config.library_root,
            Some(dunce::canonicalize(dir.path()).unwrap())
        );
        let root = config.library_root.unwrap();
        assert!(
            !root.to_string_lossy().starts_with(r"\\?\"),
            "{}",
            root.display()
        );

        let missing = dir.path().join("missing").to_str().unwrap().to_owned();
        assert!(config_from(&[(vars::LIBRARY_ROOT, missing.as_str())]).is_err());

        let file_str = file.to_str().unwrap().to_owned();
        assert!(config_from(&[(vars::LIBRARY_ROOT, file_str.as_str())]).is_err());
    }
}
