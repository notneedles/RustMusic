//! Version numbers of releases: exactly three decimal numbers, `MAJOR.MINOR.PATCH`, compared
//! number by number (so 5.10.0 is newer than 5.9.0).

use std::fmt;

/// A release version such as 5.3.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl Version {
    pub const fn new(major: u64, minor: u64, patch: u64) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// Reads `N.N.N`: three numbers of decimal digits separated by dots, nothing else (no `v`
    /// in front, no `-beta` behind, no spaces, no leading zeros such as `05`).
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('.');
        let major = number(parts.next()?)?;
        let minor = number(parts.next()?)?;
        let patch = number(parts.next()?)?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self::new(major, minor, patch))
    }

    /// The version of this program.
    pub fn running() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Self::new(0, 0, 0))
    }
}

/// One part of a version: decimal digits only, without a leading zero (except `0` itself).
fn number(part: &str) -> Option<u64> {
    if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if part.len() > 1 && part.starts_with('0') {
        return None;
    }
    part.parse().ok()
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.major
            .cmp(&other.major)
            .then(self.minor.cmp(&other.minor))
            .then(self.patch.cmp(&other.patch))
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_versions_are_read() {
        assert_eq!(Version::parse("5.3.0"), Some(Version::new(5, 3, 0)));
        assert_eq!(Version::parse("0.0.1"), Some(Version::new(0, 0, 1)));
        assert_eq!(Version::parse("10.20.300"), Some(Version::new(10, 20, 300)));
        assert_eq!(Version::new(5, 10, 0).to_string(), "5.10.0");
    }

    #[test]
    fn other_forms_are_refused() {
        for text in [
            "v5.3.0",
            "5.3",
            "5",
            "",
            "5.3.0-beta",
            "5.3.0-rc.1",
            "5.3.0+build",
            "5.3.0.1",
            " 5.3.0",
            "5.3.0 ",
            "5..0",
            "5.3.",
            ".3.0",
            "5.03.0",
            "05.3.0",
            "+5.3.0",
            "5.-3.0",
            "five.3.0",
            "５.3.0",
            "99999999999999999999.0.0",
        ] {
            assert_eq!(Version::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn versions_compare_number_by_number() {
        let v = |text: &str| Version::parse(text).unwrap();
        assert!(v("5.10.0") > v("5.9.0"));
        assert!(v("5.3.0") > v("5.2.9"));
        assert!(v("6.0.0") > v("5.99.99"));
        assert!(v("5.3.1") > v("5.3.0"));
        assert!(v("5.3.0") == v("5.3.0"));
        assert!(v("0.0.1") < v("5.2.0"));
        assert!(v("10.0.0") > v("9.0.0"));
    }

    #[test]
    fn the_running_version_is_the_package_version() {
        assert_eq!(Version::running().to_string(), env!("CARGO_PKG_VERSION"));
    }
}
