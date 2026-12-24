//! HTTPS GET with WinHTTP, or with rustls on other systems: no cookies and no automatic redirects. `get` reads small answers
//! from fixed hosts and can carry the key. `download` never carries one, and follows the one
//! redirect that GitHub uses for release files.

use crate::keys::secret::Secret;
use std::io;
use std::time::Duration;

#[cfg(windows)]
#[path = "http/windows.rs"]
mod system;
#[cfg(unix)]
#[path = "http/unix.rs"]
mod system;

use system::Exchange;

const MAX_RESPONSE: usize = 1_048_576;
const NETWORK_TIMEOUT: Duration = Duration::from_secs(5);
/// How long a download may stand still.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30);
/// GitHub serves release files from hosts under this domain.
const DOWNLOAD_DOMAIN: &str = ".githubusercontent.com";

pub struct Response {
    pub status: u32,
    pub body: Vec<u8>,
}

pub fn get(host: &str, path: &str, bearer: Option<&Secret>) -> io::Result<Response> {
    get_as("application/json", host, path, bearer)
}

/// Whether `name` exists according to Cloudflare's public DNS. This computer is not
/// asked, because it and the network's DNS would remember for a while that a new name does not exist yet.
pub fn name_exists(name: &str) -> io::Result<bool> {
    let path = format!("/dns-query?name={name}&type=A");
    let answer = get_as("application/dns-json", "cloudflare-dns.com", &path, None)?;
    if answer.status != 200 {
        return Err(io::Error::other(format!("HTTP {}", answer.status)));
    }
    let json: serde_json::Value =
        serde_json::from_slice(&answer.body).map_err(|_| invalid("Unexpected answer"))?;
    Ok(json["Answer"]
        .as_array()
        .is_some_and(|answers| !answers.is_empty()))
}

fn get_as(accept: &str, host: &str, path: &str, bearer: Option<&Secret>) -> io::Result<Response> {
    let mut exchange = Exchange::send(host, path, accept, bearer, NETWORK_TIMEOUT)?;
    let mut body = Vec::new();
    exchange.read(&mut |chunk| {
        if body.len() + chunk.len() > MAX_RESPONSE {
            return Err(invalid("Response too large"));
        }
        body.extend_from_slice(chunk);
        Ok(())
    })?;
    Ok(Response {
        status: exchange.status,
        body,
    })
}

/// Downloads a public file. `sink` receives the body in pieces and can stop it by returning
/// an error; it also has to limit the size.
pub fn download(
    host: &str,
    path: &str,
    sink: &mut dyn FnMut(&[u8]) -> io::Result<()>,
) -> io::Result<()> {
    follow_once(host, path, |host, path| {
        let exchange = Exchange::send(host, path, "*/*", None, DOWNLOAD_TIMEOUT)?;
        Ok((exchange.status, exchange.location(), exchange))
    })?
    .read(sink)
}

/// Sends a request, and once more if the answer redirects to GitHub's file hosts.
fn follow_once<T>(
    host: &str,
    path: &str,
    mut send: impl FnMut(&str, &str) -> io::Result<(u32, Option<String>, T)>,
) -> io::Result<T> {
    let (mut status, location, mut answer) = send(host, path)?;
    if matches!(status, 301 | 302 | 303 | 307 | 308) {
        let (host, path) = location
            .as_deref()
            .and_then(download_target)
            .ok_or_else(|| invalid("Unexpected redirect"))?;
        (status, _, answer) = send(host, path)?;
    }
    if status == 200 {
        Ok(answer)
    } else {
        Err(io::Error::other(format!("HTTP {status}")))
    }
}

/// The host and path of an HTTPS address on GitHub's file hosts, default port only.
fn download_target(url: &str) -> Option<(&str, &str)> {
    let rest = url.strip_prefix("https://")?;
    let (host, path) = rest.split_at(rest.find('/')?);
    let plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
    let name = host.strip_suffix(DOWNLOAD_DOMAIN)?;
    let allowed = !name.is_empty()
        && name.bytes().all(plain)
        && path
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && byte != b'#');
    allowed.then_some((host, path))
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "https://release-assets.githubusercontent.com/a/b?sp=r&sig=x%2By";

    #[test]
    fn only_https_file_hosts_of_github_are_redirect_targets() {
        assert_eq!(
            download_target(FILE),
            Some((
                "release-assets.githubusercontent.com",
                "/a/b?sp=r&sig=x%2By"
            ))
        );
        for url in [
            "http://release-assets.githubusercontent.com/a",
            "https://githubusercontent.com/a",
            "https://.githubusercontent.com/a",
            "https://evilgithubusercontent.com/a",
            "https://release-assets.githubusercontent.com.evil.test/a",
            "https://evil.test/release-assets.githubusercontent.com/a",
            "https://user@release-assets.githubusercontent.com/a",
            "https://evil.test\\.githubusercontent.com/a",
            "https://release-assets.githubusercontent.com:8443/a",
            "https://release-assets.githubusercontent.com",
            "https://release-assets.githubusercontent.com/a b",
            "https://release-assets.githubusercontent.com/a\r\nX: y",
            "//release-assets.githubusercontent.com/a",
            "/a",
            "",
        ] {
            assert_eq!(download_target(url), None, "{url}");
        }
    }

    #[test]
    fn at_most_one_redirect_is_followed() {
        let run = |answers: &[(u32, Option<&str>)]| {
            let mut sent = Vec::new();
            let result = follow_once("github.com", "/file", |host, path| {
                let (status, location) = answers[sent.len()];
                sent.push(format!("{host}{path}"));
                Ok((status, location.map(str::to_owned), sent.len()))
            });
            (result.map_err(|error| error.to_string()), sent.len())
        };
        assert_eq!(run(&[(200, None)]), (Ok(1), 1));
        assert_eq!(run(&[(302, Some(FILE)), (200, None)]), (Ok(2), 2));
        assert_eq!(
            run(&[(302, Some(FILE)), (302, Some(FILE))]),
            (Err("HTTP 302".into()), 2)
        );
        assert_eq!(run(&[(404, None)]), (Err("HTTP 404".into()), 1));
        for location in [None, Some("https://evil.test/file")] {
            assert_eq!(
                run(&[(302, location)]),
                (Err("Unexpected redirect".into()), 1)
            );
        }
    }
}
