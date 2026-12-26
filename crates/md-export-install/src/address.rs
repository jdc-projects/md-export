use std::fmt;

use reqwest::Url;

/// A web address in one spelling, so that what is checked is what is then used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Address {
    /// With the port, if it is not the usual one.
    host: String,
    path: String,
}

impl Address {
    pub(crate) fn repository(text: &str) -> Result<Self, String> {
        let mut address = Self::parse(text)?;
        if let Some(path) = address.path.strip_suffix(".git") {
            address.path = path.into();
        }
        if !address.path.contains('/') {
            return Err(format!("{text:?} has no owner and repository"));
        }
        Ok(address)
    }

    pub(crate) fn file(text: &str) -> Result<Self, String> {
        Self::parse(text)
    }

    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let wrong = |message: &str| format!("{text:?} {message}");
        let url =
            Url::parse(text).map_err(|error| wrong(&format!("is not an address: {error}")))?;
        if url.scheme() != "https" {
            return Err(wrong("must start with https://"));
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err("must not hold a user or password".into()); // nor may the message
        }
        if url.query().is_some() || url.fragment().is_some() {
            return Err(wrong("must not have `?` or `#`"));
        }
        let mut host = url.host_str().unwrap_or_default().to_owned();
        if let Some(port) = url.port() {
            host = format!("{host}:{port}");
        }
        let path = url.path().trim_matches('/');
        let is_plain = |c: char| c.is_ascii_alphanumeric() || "-_.~+".contains(c);
        if let Some(c) = path.chars().find(|c| *c != '/' && !is_plain(*c)) {
            return Err(wrong(&format!("must not have {c:?} in its path")));
        }
        if path.is_empty() || path.split('/').any(str::is_empty) {
            return Err(wrong("lacks a part of its path"));
        }
        Ok(Self {
            host,
            path: path.into(),
        })
    }

    pub(crate) fn host(&self) -> &str {
        &self.host
    }

    pub(crate) fn place(&self) -> String {
        format!("{}/{}", self.host, self.path)
    }

    /// The first part of the path is an account on every well-known host.
    pub(crate) fn owner(&self) -> String {
        let owner = self.path.split('/').next().unwrap_or_default();
        format!("{}/{owner}", self.host)
    }

    pub(crate) fn is_from(&self, source: &str) -> bool {
        let (mut place, mut source) = (self.place(), source.to_owned());
        // GitHub gives the same account for both. Elsewhere they may be two.
        if self.host == "github.com" {
            place.make_ascii_lowercase();
            source.make_ascii_lowercase();
        }
        let rest = place.strip_prefix(&source);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    }
}

impl fmt::Display for Address {
    fn fmt(&self, to: &mut fmt::Formatter) -> fmt::Result {
        write!(to, "https://{}/{}", self.host, self.path)
    }
}

/// An owner of repositories, or one of them, as the list of trusted ones has it: `github.com/someone`.
///
/// # Errors
/// If it is not such a place.
pub fn source(text: &str) -> Result<String, String> {
    let address = if text.contains("://") {
        Address::parse(text)
    } else {
        Address::parse(&format!("https://{text}"))
    }?;
    let place = address.place();
    Ok(place.strip_suffix(".git").unwrap_or(&place).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_repository_has_one_place() {
        for text in [
            "https://github.com/someone/plugin",
            "https://GitHub.com:443/someone/plugin.git",
            "https://github.com/other/../someone/plugin/",
            "https:\\\\github.com\\someone\\plugin",
        ] {
            let address = Address::repository(text).unwrap();
            assert_eq!(address.place(), "github.com/someone/plugin", "{text}");
            assert_eq!(address.to_string(), "https://github.com/someone/plugin");
        }
    }

    #[test]
    fn an_owner_covers_only_its_own() {
        let address = Address::repository("https://github.com/someone/plugin").unwrap();
        for source in [
            "github.com/someone",
            "github.com/Someone",
            "github.com/someone/plugin",
        ] {
            assert!(address.is_from(source), "{source}");
        }
        for source in [
            "github.com/some",
            "github.com/someone/plug",
            "github.com:8443/someone",
            "hub.com/someone",
            "github.com/someone/plugin/more",
        ] {
            assert!(!address.is_from(source), "{source}");
        }
        let address = Address::repository("https://git.example.com/someone/plugin").unwrap();
        assert!(!address.is_from("git.example.com/Someone"));
    }

    #[test]
    fn what_could_mislead_is_refused() {
        for text in [
            "http://github.com/a/b",
            "ssh://git@github.com/a/b",
            "git@github.com:a/b",
            "file:///a/b",
            "../a/b",
            "https://github.com/a",
            "https://github.com//b",
            "https://github.com/a/b?c",
            "https://github.com/a/b#c",
            "https://github.com/a%2Fb/c",
            "https://github.com/a/ü",
        ] {
            assert!(Address::repository(text).is_err(), "{text}");
        }
        let error = Address::repository("https://me:secret@github.com/a/b").unwrap_err();
        assert!(!error.contains("secret"), "{error}");
    }

    #[test]
    fn a_source_needs_an_owner() {
        assert_eq!(source("github.com/someone").unwrap(), "github.com/someone");
        assert_eq!(
            source("https://GitHub.com/a/b.git").unwrap(),
            "github.com/a/b"
        );
        for text in ["github.com", "github.com/", "http://github.com/a", ""] {
            assert!(source(text).is_err(), "{text}");
        }
    }
}
