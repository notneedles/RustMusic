//! Configuration read from environment variables.

use std::fmt;
use std::path::PathBuf;

use reqwest::Url;

/// Default address the server binds to.
pub const DEFAULT_HOST: &str = "127.0.0.1";
/// Default port the server listens on.
pub const DEFAULT_PORT: u16 = 8080;
/// Default CORS origin (the local web client).
pub const DEFAULT_ALLOWED_ORIGINS: &str = "http://localhost:3000";
/// Default base address of the Spotify Web API.
pub const DEFAULT_SPOTIFY_API_URL: &str = "https://api.spotify.com/v1";
/// Default base address of the Spotify accounts service (token endpoint).
pub const DEFAULT_SPOTIFY_ACCOUNTS_URL: &str = "https://accounts.spotify.com";

/// Names of the environment variables that are read.
pub mod vars {
    pub const SPOTIFY_CLIENT_ID: &str = "SPOTIFY_CLIENT_ID";
    pub const SPOTIFY_CLIENT_SECRET: &str = "SPOTIFY_CLIENT_SECRET";
    pub const HOST: &str = "RUSTMUSIC_HOST";
    pub const PORT: &str = "RUSTMUSIC_PORT";
    pub const ALLOWED_ORIGINS: &str = "RUSTMUSIC_ALLOWED_ORIGINS";
    pub const LIBRARY_ROOT: &str = "RUSTMUSIC_LIBRARY_ROOT";
    pub const SPOTIFY_API_URL: &str = "SPOTIFY_API_URL";
    pub const SPOTIFY_ACCOUNTS_URL: &str = "SPOTIFY_ACCOUNTS_URL";
}

/// Application configuration.
#[derive(Clone)]
pub struct Config {
    pub client_id: String,
    pub client_secret: String,
    pub host: String,
    pub port: u16,
    pub allowed_origins: Vec<String>,
    /// Canonical path of the library root, when one is configured.
    pub library_root: Option<PathBuf>,
    pub spotify_api_url: Url,
    pub spotify_accounts_url: Url,
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("client_id", &"<set>")
            .field("client_secret", &"<redacted>")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("allowed_origins", &self.allowed_origins)
            .field("library_root", &self.library_root)
            .field("spotify_api_url", &self.spotify_api_url.as_str())
            .field("spotify_accounts_url", &self.spotify_accounts_url.as_str())
            .finish()
    }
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

        let client_id = required(&get, vars::SPOTIFY_CLIENT_ID, &mut problems);
        let client_secret = required(&get, vars::SPOTIFY_CLIENT_SECRET, &mut problems);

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

        let spotify_api_url = base_url(
            &get,
            vars::SPOTIFY_API_URL,
            DEFAULT_SPOTIFY_API_URL,
            &mut problems,
        );
        let spotify_accounts_url = base_url(
            &get,
            vars::SPOTIFY_ACCOUNTS_URL,
            DEFAULT_SPOTIFY_ACCOUNTS_URL,
            &mut problems,
        );

        match (
            client_id,
            client_secret,
            spotify_api_url,
            spotify_accounts_url,
        ) {
            (Some(client_id), Some(client_secret), Some(api), Some(accounts))
                if problems.is_empty() =>
            {
                Ok(Self {
                    client_id,
                    client_secret,
                    host,
                    port,
                    allowed_origins,
                    library_root,
                    spotify_api_url: api,
                    spotify_accounts_url: accounts,
                })
            }
            _ => Err(ConfigError { problems }),
        }
    }
}

fn required<G>(get: &G, name: &str, problems: &mut Vec<String>) -> Option<String>
where
    G: Fn(&str) -> Option<String>,
{
    let value = get(name);
    if value.is_none() {
        problems.push(format!("{name} is required but not set"));
    }
    value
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
/// returned by [`std::fs::canonicalize`], so it compares equal to the folders resolved by
/// [`crate::library::resolve_folder`] and reads well in the JSON answers.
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

    const CREDENTIALS: [(&str, &str); 2] = [
        (vars::SPOTIFY_CLIENT_ID, "id"),
        (vars::SPOTIFY_CLIENT_SECRET, "secret"),
    ];

    #[test]
    fn defaults_apply_when_only_credentials_are_set() {
        let config = config_from(&CREDENTIALS).unwrap();
        assert_eq!(config.host, "127.0.0.1");
        assert_eq!(config.port, 8080);
        assert_eq!(config.allowed_origins, vec!["http://localhost:3000"]);
        assert_eq!(config.library_root, None);
        assert_eq!(
            config.spotify_api_url.as_str(),
            "https://api.spotify.com/v1"
        );
        assert_eq!(
            config.spotify_accounts_url.as_str(),
            "https://accounts.spotify.com/"
        );
    }

    #[test]
    fn missing_credentials_are_reported() {
        let error = config_from(&[]).unwrap_err();
        assert_eq!(error.problems.len(), 2);
        assert!(error.to_string().contains("SPOTIFY_CLIENT_ID is required"));
        assert!(
            error
                .to_string()
                .contains("SPOTIFY_CLIENT_SECRET is required")
        );
    }

    #[test]
    fn blank_values_count_as_unset() {
        let error = config_from(&[
            (vars::SPOTIFY_CLIENT_ID, "  "),
            (vars::SPOTIFY_CLIENT_SECRET, "secret"),
        ])
        .unwrap_err();
        assert_eq!(
            error.problems,
            vec!["SPOTIFY_CLIENT_ID is required but not set"]
        );
    }

    #[test]
    fn values_are_read_and_trimmed() {
        let mut pairs = CREDENTIALS.to_vec();
        pairs.extend([
            (vars::HOST, " 0.0.0.0 "),
            (vars::PORT, "9000"),
            (
                vars::ALLOWED_ORIGINS,
                "http://localhost:3000, https://music.example.org/",
            ),
            (vars::SPOTIFY_API_URL, "http://127.0.0.1:1234/v1"),
        ]);
        let config = config_from(&pairs).unwrap();
        assert_eq!(config.host, "0.0.0.0");
        assert_eq!(config.port, 9000);
        assert_eq!(
            config.allowed_origins,
            vec!["http://localhost:3000", "https://music.example.org"]
        );
        assert_eq!(config.spotify_api_url.as_str(), "http://127.0.0.1:1234/v1");
    }

    #[test]
    fn invalid_port_is_reported() {
        for bad in ["0", "65536", "http", "-1"] {
            let mut pairs = CREDENTIALS.to_vec();
            pairs.push((vars::PORT, bad));
            let error = config_from(&pairs).unwrap_err();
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
            let mut pairs = CREDENTIALS.to_vec();
            pairs.push((vars::ALLOWED_ORIGINS, bad));
            let error = config_from(&pairs).unwrap_err();
            assert!(
                error
                    .to_string()
                    .contains("RUSTMUSIC_ALLOWED_ORIGINS is invalid"),
                "{bad}"
            );
        }
    }

    #[test]
    fn invalid_host_and_urls_are_reported_together() {
        let mut pairs = CREDENTIALS.to_vec();
        pairs.extend([
            (vars::HOST, "not a host"),
            (vars::SPOTIFY_API_URL, "mailto:someone@example.org"),
            (vars::SPOTIFY_ACCOUNTS_URL, "not a url"),
        ]);
        let error = config_from(&pairs).unwrap_err();
        assert_eq!(error.problems.len(), 3, "{error}");
    }

    #[test]
    fn library_root_must_exist_and_be_a_folder() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file.txt");
        std::fs::write(&file, b"x").unwrap();

        let mut pairs = CREDENTIALS.to_vec();
        let dir_str = dir.path().to_str().unwrap().to_owned();
        pairs.push((vars::LIBRARY_ROOT, dir_str.as_str()));
        let config = config_from(&pairs).unwrap();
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
        let mut pairs = CREDENTIALS.to_vec();
        pairs.push((vars::LIBRARY_ROOT, missing.as_str()));
        assert!(config_from(&pairs).is_err());

        let file_str = file.to_str().unwrap().to_owned();
        let mut pairs = CREDENTIALS.to_vec();
        pairs.push((vars::LIBRARY_ROOT, file_str.as_str()));
        assert!(config_from(&pairs).is_err());
    }

    #[test]
    fn debug_output_hides_the_secret() {
        let config = config_from(&CREDENTIALS).unwrap();
        let debug = format!("{config:?}");
        assert!(!debug.contains("secret\""));
        assert!(debug.contains("<redacted>"));
    }
}
