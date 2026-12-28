//! Port of ModVersion. The regexes are small enough to write by hand, which avoids a regex crate.

use std::cmp::Ordering;

/// The original release this port follows. The update check compares against this, not the port's own version.
pub const PORTED: ModVersion = ModVersion { major: 2, minor: 0, patch: 1, snapshot: false, commit: None };

/// The original's jars are what gets published, and its Fabric build is the one ported.
pub const LOADER: &str = "fabric";

/// Said once at start, as the original does.
pub fn log_start(minecraft: &str) {
    log::info!(
        "[MarlowCrystal] Mod initialized, version {} for Minecraft {minecraft}, a port of Marlow's Crystal Optimizer {}",
        env!("CARGO_PKG_VERSION"),
        PORTED.to_display_string()
    );
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModVersion {
    pub major: i32,
    pub minor: i32,
    pub patch: i32,
    pub snapshot: bool,
    pub commit: Option<String>,
}

impl ModVersion {
    /// `Ok(None)` is text that is not a version. A number too large for an int is an error, which in the
    /// original throws and so fails the whole answer it came from.
    pub fn try_parse(version: &str) -> Result<Option<Self>, std::num::ParseIntError> {
        // Java's trim: everything up to and including the space.
        let text = version.trim_matches(|c: char| c <= ' ');
        let text = text.strip_prefix(['v', 'V']).unwrap_or(text);

        let Some((major, rest)) = digits(text) else { return Ok(None) };
        let Some((minor, mut rest)) = rest.strip_prefix('.').and_then(digits) else { return Ok(None) };
        let mut patch = None;
        if let Some((number, after)) = rest.strip_prefix('.').and_then(digits) {
            patch = Some(number);
            rest = after;
        }

        let mut snapshot = false;
        if rest.get(..9).is_some_and(|s| s.eq_ignore_ascii_case("-SNAPSHOT")) {
            snapshot = true;
            rest = &rest[9..];
        }

        let mut metadata = None;
        if let Some(value) = rest.strip_prefix('+') {
            if value.is_empty() || !value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') {
                return Ok(None);
            }
            metadata = Some(value);
        } else if !rest.is_empty() {
            return Ok(None);
        }

        Ok(Some(Self {
            major: major.parse()?,
            minor: minor.parse()?,
            patch: patch.map_or(Ok(0), str::parse)?,
            snapshot,
            commit: metadata.filter(|m| is_commit(m)).map(str::to_owned),
        }))
    }

    /// Not `Ord`: the commit takes part in equality but not in the order, as in the original.
    pub fn compare(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            // A snapshot comes before its release.
            .then_with(|| other.snapshot.cmp(&self.snapshot))
    }

    pub fn is_newer_than(&self, other: &Self) -> bool {
        self.compare(other) == Ordering::Greater
    }

    pub fn to_display_string(&self) -> String {
        let suffix = if self.snapshot { "-SNAPSHOT" } else { "" };
        format!("{}.{}.{}{suffix}", self.major, self.minor, self.patch)
    }
}

impl std::fmt::Display for ModVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_display_string())?;
        match &self.commit {
            Some(commit) => write!(f, "+{commit}"),
            None => Ok(()),
        }
    }
}

/// Splits off the leading ASCII digits, if there are any.
fn digits(text: &str) -> Option<(&str, &str)> {
    let end = text.bytes().position(|b| !b.is_ascii_digit()).unwrap_or(text.len());
    (end > 0).then(|| text.split_at(end))
}

fn is_commit(metadata: &str) -> bool {
    (7..=40).contains(&metadata.len()) && metadata.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Option<ModVersion> {
        ModVersion::try_parse(text).unwrap()
    }

    fn version(text: &str) -> ModVersion {
        parse(text).unwrap_or_else(|| panic!("{text} did not parse"))
    }

    #[test]
    fn parses_every_accepted_form() {
        assert_eq!(version("2.0.1"), PORTED);
        assert_eq!(version(" v2.0.1\n"), PORTED);
        assert_eq!(version("V2.0.1"), PORTED);
        assert_eq!(version("2.0").to_display_string(), "2.0.0");
        assert!(version("2.0.1-SNAPSHOT").snapshot);
        assert!(version("2.0.1-snapshot+abc1234").snapshot);
        assert_eq!(version("2.0.0+mc26.1-26.3").commit, None);
        assert_eq!(version("2.0.1+abc1234").commit.as_deref(), Some("abc1234"));
        assert_eq!(version("2.0.1+ABC1234").commit, None);
        assert_eq!(version("2.0.1+abc123").commit, None);
        assert_eq!(version("2.0.1+abc1234").to_string(), "2.0.1+abc1234");
    }

    #[test]
    fn rejects_what_the_pattern_does_not_match() {
        for text in ["", "v", "2", "2.", "2.0.", "2.0.1.3", "2.0.1-beta", "2.0.1+", "2.0.1+a_b", "x2.0", "vv2.0", "2.0.1 x", "é2.0"] {
            assert_eq!(parse(text), None, "{text}");
        }
        assert!(ModVersion::try_parse("99999999999.0").is_err());
    }

    #[test]
    fn orders_like_the_original() {
        assert!(version("2.0.2").is_newer_than(&PORTED));
        assert!(version("2.1").is_newer_than(&PORTED));
        assert!(version("10.0").is_newer_than(&version("9.9.9")));
        assert!(!version("2.0.1").is_newer_than(&PORTED));
        assert!(version("2.0.1").is_newer_than(&version("2.0.1-SNAPSHOT")));
        assert!(!version("2.0.1-SNAPSHOT").is_newer_than(&PORTED));
        assert_eq!(version("2.0.1+abc1234").compare(&PORTED), Ordering::Equal);
    }
}
