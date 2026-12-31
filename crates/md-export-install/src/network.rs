use std::{env, fs, io::Read, time::Duration};

use reqwest::{
    Certificate, StatusCode, Url,
    blocking::{Client, ClientBuilder, Response},
    header::LOCATION,
    redirect::Policy,
};

use crate::address::Address;

/// Names a file of certificates to accept besides the computer's own.
const CERTIFICATES: &str = "MD_EXPORT_CERTIFICATES";
/// Any user name will do with a token on GitHub and GitLab. This is the one that GitHub suggests.
pub(crate) const USER: &str = "x-access-token";
const LARGEST_DOWNLOAD: u64 = 1 << 30;
/// Of the files of a release.
const LARGEST_LIST: u64 = 1 << 20;

/// The variable with the token for a host's private repositories, named as Terraform names its own.
pub(crate) fn token_variable(host: &str) -> String {
    let host = host.replace('-', "__").replace(['.', ':'], "_");
    format!("MD_EXPORT_TOKEN_{host}")
}

pub(crate) fn token(host: &str) -> Option<String> {
    let token = env::var(token_variable(host)).ok()?;
    Some(token.trim().into()).filter(|token: &String| !token.is_empty())
}

pub(crate) fn certificates() -> Result<Vec<Certificate>, String> {
    let Some(path) = env::var_os(CERTIFICATES).filter(|path| !path.is_empty()) else {
        return Ok(vec![]);
    };
    let text = fs::read(path).map_err(|error| format!("{CERTIFICATES}: {error}"))?;
    let found = Certificate::from_pem_bundle(&text);
    found.map_err(|error| format!("{CERTIFICATES}: {}", causes(&error)))
}

/// The same rules for everything: HTTPS only, redirects included, and nothing that stalls.
pub(crate) fn set_up(builder: ClientBuilder, certificates: Vec<Certificate>) -> ClientBuilder {
    builder
        .https_only(true)
        .connect_timeout(Duration::from_secs(30))
        .timeout(Duration::from_secs(60)) // for each read, not all of them
        .user_agent(concat!("md-export/", env!("CARGO_PKG_VERSION")))
        .tls_certs_merge(certificates)
}

/// Downloads a file, with the token for `host` only if it is there. A redirect elsewhere does not get it.
pub(crate) fn download(address: &Address, host: &str) -> Result<Vec<u8>, String> {
    let token = token(host).filter(|_| address.host() == host);
    get(&address.to_string(), token)
}

/// Reads a file at an `https://` or `file://` address that the user chose.
///
/// # Errors
/// If it cannot, or is redirected to anything but HTTPS.
pub fn fetch(url: &str) -> Result<Vec<u8>, String> {
    let file = Url::parse(url).ok().filter(|url| url.scheme() == "file");
    let Some(file) = file else {
        return get(url, None);
    };
    let path = file
        .to_file_path()
        .map_err(|()| format!("{url} is not a file"))?;
    fs::read(path).map_err(|error| format!("cannot read {url}: {error}"))
}

/// What an address says at once.
pub enum Answer {
    /// What is elsewhere, at this address.
    Elsewhere(String),
    Found(Vec<u8>),
}

/// Asks once, without any token, and follows no redirect.
///
/// # Errors
/// If there is nothing, or no answer.
pub fn first_answer(url: &str) -> Result<Answer, String> {
    if url.starts_with("file:") {
        return fetch(url).map(Answer::Found);
    }
    let request = Request {
        token: None,
        redirects: Policy::none(),
        most: LARGEST_LIST,
    };
    let answer = send(url, request)?;
    let to = answer.headers().get(LOCATION);
    if let Some(to) = to.and_then(|to| to.to_str().ok())
        && answer.status().is_redirection()
    {
        return Ok(Answer::Elsewhere(to.into()));
    }
    match received(url, answer, LARGEST_LIST)? {
        (StatusCode::OK, data) => Ok(Answer::Found(data)),
        (status, _) => Err(refused(url, status)),
    }
}

fn get(url: &str, token: Option<String>) -> Result<Vec<u8>, String> {
    let request = Request {
        token,
        redirects: Policy::default(),
        most: LARGEST_DOWNLOAD,
    };
    match ask(url, request)? {
        (StatusCode::OK, data) => Ok(data),
        (status, _) => Err(refused(url, status)),
    }
}

pub(crate) fn refused(url: &str, status: StatusCode) -> String {
    format!("cannot download {url}: {status}")
}

pub(crate) struct Request {
    pub(crate) token: Option<String>,
    pub(crate) redirects: Policy,
    /// Bytes, of which more is an error.
    pub(crate) most: u64,
}

/// Gives what there is at the address, unless the answer is not OK, and then nothing of it.
pub(crate) fn ask(url: &str, request: Request) -> Result<(StatusCode, Vec<u8>), String> {
    let most = request.most;
    received(url, send(url, request)?, most)
}

fn send(url: &str, request: Request) -> Result<Response, String> {
    let failed = |error: &reqwest::Error| format!("cannot download {url}: {}", causes(error));
    let client = set_up(Client::builder(), certificates()?).redirect(request.redirects);
    let client = client.build().map_err(|error| failed(&error))?;
    let mut sent = client.get(url);
    if let Some(token) = request.token {
        sent = sent.basic_auth(USER, Some(token));
    }
    sent.send().map_err(|error| failed(&error))
}

fn received(url: &str, answer: Response, most: u64) -> Result<(StatusCode, Vec<u8>), String> {
    let status = answer.status();
    let mut data = vec![];
    if status != StatusCode::OK {
        return Ok((status, data));
    }
    let read = answer.take(most + 1).read_to_end(&mut data);
    read.map_err(|error| format!("cannot download {url}: {}", causes(&error)))?;
    if data.len() as u64 > most {
        return Err(format!("{url} is larger than {} MB", most >> 20));
    }
    Ok((status, data))
}

/// An error and what led to it, on one line.
pub(crate) fn causes(error: &(dyn std::error::Error + 'static)) -> String {
    let all = std::iter::successors(Some(error), |error| error.source());
    let mut texts: Vec<String> = vec![];
    for text in all.map(ToString::to_string) {
        // Many repeat their cause.
        if !texts.iter().any(|known| known.contains(&text)) {
            texts.push(text);
        }
    }
    texts
        .join(": ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_host_has_its_own_variable() {
        for (host, expected) in [
            ("github.com", "MD_EXPORT_TOKEN_github_com"),
            (
                "git.my-company.com:8443",
                "MD_EXPORT_TOKEN_git_my__company_com_8443",
            ),
        ] {
            assert_eq!(token_variable(host), expected);
        }
    }
}
