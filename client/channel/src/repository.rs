//! The public repository a build was made from: the one address every other address of the project is derived from.
//! Shared by the build script, which checks the address it is given, and the crate, which carries it.

/// The public repository this build was made from, stamped at build (`CHATKORD_REPOSITORY`): every address of the
/// project is derived from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Repository(pub(crate) &'static str);

/// Why `at` is not a repository's address: an `https` address with a host, holding no space, quote, `\`, `?` or `#`,
/// and no `/` at its end.
pub(crate) fn check(at: &str) -> Result<(), &'static str> {
    let host = at.strip_prefix("https://").ok_or("it does not start with https://")?;
    if host.is_empty() || host.starts_with('/') {
        return Err("it has no host");
    }
    if at.contains(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '\\' | '?' | '#')) {
        return Err("it holds a space, a quote, a backslash, ? or #");
    }
    if at.ends_with('/') {
        return Err("it ends in /");
    }
    Ok(())
}

impl Repository {
    /// The repository at `at`, if it is an address [`check`] takes.
    pub fn parse(at: &'static str) -> Option<Repository> {
        check(at).ok().map(|()| Repository(at))
    }

    /// The address itself: `https`, a host and a path, no `/` at its end.
    pub const fn address(self) -> &'static str {
        self.0
    }

    /// This release's notes: `{address}/releases/tag/v{version}`.
    pub fn release_notes(self, version: &str) -> String {
        format!("{}/releases/tag/v{version}", self.0)
    }

    /// Where a person reports a problem or asks for something: `{address}/issues`.
    pub fn issues(self) -> String {
        format!("{}/issues", self.0)
    }
}
