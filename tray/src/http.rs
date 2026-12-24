//! HTTPS GET with WinHTTP: no cookies and no automatic redirects. `get` reads small answers
//! from fixed hosts and can carry the key. `download` never carries one, and follows the one
//! redirect that GitHub uses for release files.

use crate::keys::secret::{zero_wide, Secret};
use crate::win::wide;
use std::ffi::c_void;
use std::io;
use std::mem::{size_of, size_of_val};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Networking::WinHttp::*;

const MAX_RESPONSE: usize = 1_048_576;
const NETWORK_TIMEOUT_MS: i32 = 5_000;
/// How long a download may stand still.
const DOWNLOAD_TIMEOUT_MS: i32 = 30_000;
/// GitHub serves release files from hosts under this domain.
const DOWNLOAD_DOMAIN: &str = ".githubusercontent.com";

pub struct Response {
    pub status: u32,
    pub body: Vec<u8>,
}

struct HttpHandle(*mut c_void);

impl HttpHandle {
    fn new(handle: *mut c_void) -> io::Result<Self> {
        if handle.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(handle))
        }
    }
}

impl Drop for HttpHandle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}

/// Request headers, zeroed on drop because they can carry the key.
struct Headers(Vec<u16>);

impl Drop for Headers {
    fn drop(&mut self) {
        zero_wide(&mut self.0);
    }
}

fn winhttp(result: i32) -> io::Result<()> {
    if result == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// An answered request. The handles close in reverse order of opening.
struct Exchange {
    request: HttpHandle,
    _connection: HttpHandle,
    _session: HttpHandle,
    status: u32,
}

impl Exchange {
    fn send(host: &str, path: &str, headers: Headers, receive_ms: i32) -> io::Result<Self> {
        unsafe {
            let agent = wide(concat!("GPUtw-MCP-Windows/", env!("CARGO_PKG_VERSION")));
            let session = HttpHandle::new(WinHttpOpen(
                agent.as_ptr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                null(),
                null(),
                0,
            ))?;
            winhttp(WinHttpSetTimeouts(
                session.0,
                NETWORK_TIMEOUT_MS,
                NETWORK_TIMEOUT_MS,
                NETWORK_TIMEOUT_MS,
                receive_ms,
            ))?;
            let connection =
                HttpHandle::new(WinHttpConnect(session.0, wide(host).as_ptr(), 443, 0))?;
            let request = HttpHandle::new(WinHttpOpenRequest(
                connection.0,
                wide("GET").as_ptr(),
                wide(path).as_ptr(),
                null(),
                null(),
                null(),
                WINHTTP_FLAG_SECURE,
            ))?;
            let disabled = WINHTTP_DISABLE_COOKIES
                | WINHTTP_DISABLE_AUTHENTICATION
                | WINHTTP_DISABLE_REDIRECTS;
            winhttp(WinHttpSetOption(
                request.0,
                WINHTTP_OPTION_DISABLE_FEATURE,
                (&raw const disabled).cast(),
                size_of::<u32>() as u32,
            ))?;
            winhttp(WinHttpSendRequest(
                request.0,
                headers.0.as_ptr(),
                headers.0.len() as u32 - 1,
                null(),
                0,
                0,
                0,
            ))?;
            drop(headers);
            winhttp(WinHttpReceiveResponse(request.0, null_mut()))?;
            let mut status: u32 = 0;
            let mut size = size_of::<u32>() as u32;
            winhttp(WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&raw mut status).cast(),
                &mut size,
                null_mut(),
            ))?;
            Ok(Self {
                request,
                _connection: connection,
                _session: session,
                status,
            })
        }
    }

    fn location(&self) -> Option<String> {
        let mut text = [0u16; 4096];
        let mut size = size_of_val(&text) as u32;
        let read = unsafe {
            WinHttpQueryHeaders(
                self.request.0,
                WINHTTP_QUERY_LOCATION,
                null(),
                text.as_mut_ptr().cast(),
                &mut size,
                null_mut(),
            )
        };
        (read != 0).then(|| String::from_utf16_lossy(&text[..size as usize / 2]))
    }

    /// Hands the body to `sink` in pieces, and stops at the first error `sink` returns.
    fn read(&self, sink: &mut dyn FnMut(&[u8]) -> io::Result<()>) -> io::Result<()> {
        let mut chunk = [0; 8192];
        loop {
            let mut size = 0;
            winhttp(unsafe {
                WinHttpReadData(
                    self.request.0,
                    chunk.as_mut_ptr().cast(),
                    chunk.len() as u32,
                    &mut size,
                )
            })?;
            if size == 0 {
                return Ok(());
            }
            sink(&chunk[..size as usize])?;
        }
    }
}

pub fn get(host: &str, path: &str, bearer: Option<&Secret>) -> io::Result<Response> {
    get_as("application/json", host, path, bearer)
}

/// Whether `name` exists according to Cloudflare's public DNS. Windows is not asked, because
/// it and the network's DNS would remember for a while that a new name does not exist yet.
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
    // Reserve once so appending the key never reallocates and leaves a copy behind.
    let capacity = 128 + bearer.map_or(0, |secret| secret.expose().len());
    let mut headers = Headers(Vec::with_capacity(capacity));
    headers
        .0
        .extend(format!("Accept: {accept}\r\n").encode_utf16());
    if let Some(secret) = bearer {
        headers.0.extend("Authorization: Bearer ".encode_utf16());
        headers.0.extend(secret.expose().encode_utf16());
        headers.0.extend("\r\n".encode_utf16());
    }
    headers.0.push(0);
    let exchange = Exchange::send(host, path, headers, NETWORK_TIMEOUT_MS)?;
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
        let headers = Headers(wide("Accept: */*\r\n"));
        let exchange = Exchange::send(host, path, headers, DOWNLOAD_TIMEOUT_MS)?;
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
