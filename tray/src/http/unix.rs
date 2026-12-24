//! `ureq` with rustls and the certificates the system trusts.

use super::NETWORK_TIMEOUT;
use crate::keys::secret::{zero_bytes, Secret};
use crate::package::USER_AGENT;
use std::env;
use std::io::{self, Read};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use ureq::http::{header, HeaderValue, Response};
use ureq::tls::{RootCerts, TlsConfig};
use ureq::{Agent, Body, Proxy};

/// The proxy of the environment in the order of curl. The one that `ureq` finds by itself can
/// be a SOCKS proxy for everything although there is one for HTTPS.
fn proxy(variable: impl Fn(&str) -> Option<String>) -> io::Result<Option<Proxy>> {
    let find = |names: &[&str]| {
        names
            .iter()
            .filter_map(|name| variable(name))
            .find(|value| !value.is_empty())
    };
    let Some(address) = find(&["https_proxy", "HTTPS_PROXY", "all_proxy", "ALL_PROXY"]) else {
        return Ok(None);
    };
    // Connecting without it would go around what the user has set up. The address is not
    // repeated, because it can contain a password.
    let unusable = |_| io::Error::other("the proxy in the environment cannot be used");
    let parsed = Proxy::new(&address).map_err(unusable)?;
    let mut builder = Proxy::builder(parsed.protocol())
        .host(parsed.host())
        .port(parsed.port())
        .resolve_target(parsed.resolve_target());
    if let Some(user) = parsed.username() {
        builder = builder.username(user);
    }
    if let Some(password) = parsed.password() {
        builder = builder.password(password);
    }
    let direct = find(&["no_proxy", "NO_PROXY"]).unwrap_or_default();
    for host in direct
        .split(',')
        .map(str::trim)
        .filter(|host| !host.is_empty())
    {
        builder = builder.no_proxy(host);
    }
    builder.build().map(Some).map_err(unusable)
}

/// Every request opens a connection of its own.
fn agent() -> &'static Agent {
    static AGENT: OnceLock<Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        // Its only fault is that it has no post-quantum key exchange.
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let tls = TlsConfig::builder()
            .root_certs(RootCerts::PlatformVerifier)
            .unversioned_rustls_crypto_provider(Arc::new(provider))
            .build();
        Agent::config_builder()
            .tls_config(tls)
            .https_only(true)
            .http_status_as_error(false)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .max_idle_connections(0)
            .user_agent(USER_AGENT)
            .timeout_resolve(Some(NETWORK_TIMEOUT))
            .timeout_connect(Some(NETWORK_TIMEOUT))
            .timeout_send_request(Some(NETWORK_TIMEOUT))
            .build()
            .new_agent()
    })
}

/// The value is zeroed here, but the HTTP library makes copies that are not.
fn authorization(secret: &Secret) -> io::Result<HeaderValue> {
    let mut text = Vec::with_capacity(7 + secret.expose().len());
    text.extend_from_slice(b"Bearer ");
    text.extend_from_slice(secret.expose().as_bytes());
    let value = HeaderValue::from_bytes(&text);
    zero_bytes(&mut text);
    let mut value = value.map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    value.set_sensitive(true);
    Ok(value)
}

/// An answered request.
pub(super) struct Exchange {
    pub(super) status: u32,
    response: Response<Body>,
}

impl Exchange {
    /// `patience` is how long the answer and each piece of its body may take.
    pub(super) fn send(
        host: &str,
        path: &str,
        accept: &str,
        bearer: Option<&Secret>,
        patience: Duration,
    ) -> io::Result<Self> {
        let proxy = proxy(|name| env::var(name).ok())?;
        let mut request = agent()
            .get(format!("https://{host}{path}"))
            .header(header::ACCEPT, accept);
        if let Some(secret) = bearer {
            request = request.header(header::AUTHORIZATION, authorization(secret)?);
        }
        let response = request
            .config()
            .proxy(proxy)
            .timeout_recv_response(Some(patience))
            .timeout_per_read(Some(patience))
            .build()
            .call()
            .map_err(ureq::Error::into_io)?;
        Ok(Self {
            status: u32::from(response.status().as_u16()),
            response,
        })
    }

    pub(super) fn location(&self) -> Option<String> {
        let location = self.response.headers().get(header::LOCATION)?;
        location.to_str().ok().map(str::to_owned)
    }

    /// Hands the body to `sink` in pieces, and stops at the first error `sink` returns.
    pub(super) fn read(&mut self, sink: &mut dyn FnMut(&[u8]) -> io::Result<()>) -> io::Result<()> {
        let mut body = self.response.body_mut().as_reader();
        let mut chunk = [0; 8192];
        loop {
            match body.read(&mut chunk)? {
                0 => return Ok(()),
                size => sink(&chunk[..size])?,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(variables: &[(&str, &str)]) -> io::Result<Option<Proxy>> {
        proxy(|name| {
            let (_, value) = variables.iter().find(|(known, _)| *known == name)?;
            Some((*value).to_owned())
        })
    }

    #[test]
    fn the_proxy_for_https_comes_first() {
        assert!(found(&[]).unwrap().is_none());
        let both = found(&[
            ("all_proxy", "socks5://127.0.0.1:1080"),
            ("https_proxy", "http://me:secret@127.0.0.1:7890"),
            ("no_proxy", "localhost, .example.com"),
        ])
        .unwrap()
        .unwrap();
        assert_eq!((both.host(), both.port()), ("127.0.0.1", 7890));
        assert_eq!(
            (both.username(), both.password()),
            (Some("me"), Some("secret"))
        );
        assert!(both.is_no_proxy(&"https://a.example.com/".parse().unwrap()));
        assert!(!both.is_no_proxy(&"https://api.gputw.ai/".parse().unwrap()));
        let only = found(&[
            ("https_proxy", ""),
            ("ALL_PROXY", "socks5h://127.0.0.1:1080"),
        ]);
        assert_eq!(only.unwrap().unwrap().port(), 1080);
    }

    #[test]
    fn an_unusable_proxy_is_not_ignored() {
        let error = found(&[("https_proxy", "ftp://me:secret@host")]).unwrap_err();
        assert!(!error.to_string().contains("secret"));
    }
}
