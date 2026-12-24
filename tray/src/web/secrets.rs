//! The two secrets of web access, both in Windows Credential Manager: the random part of the
//! URL and the token of the user's own Cloudflare tunnel.

use crate::keys::name::KeyName;
use crate::keys::secret::{zero_bytes, Secret};
use crate::keys::vault::Vault;
use serde_json::Value;
use std::io;
use std::ptr::null_mut;
use windows_sys::Win32::Security::Cryptography::{
    BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
};

const URL_SECRET: &str = "url-secret";
const TUNNEL_TOKEN: &str = "tunnel-token";
/// 32 random bytes in base64url.
const URL_SECRET_LENGTH: usize = 43;
const URL_ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn entry(name: &str) -> KeyName {
    KeyName::parse(name).expect("a valid name")
}

/// The random part of the URL, made the first time it is needed.
pub fn url_secret(vault: &dyn Vault) -> io::Result<Secret> {
    match vault.read(&entry(URL_SECRET))? {
        Some(secret) if is_url_secret(secret.expose()) => Ok(secret),
        _ => renew_url_secret(vault),
    }
}

/// The random part of the URL if there already is one.
pub fn existing_url_secret(vault: &dyn Vault) -> io::Result<Option<Secret>> {
    let secret = vault.read(&entry(URL_SECRET))?;
    Ok(secret.filter(|secret| is_url_secret(secret.expose())))
}

/// Replaces the random part of the URL, so every earlier URL stops working.
pub fn renew_url_secret(vault: &dyn Vault) -> io::Result<Secret> {
    let secret = random()?;
    vault.write(&entry(URL_SECRET), &secret)?;
    Ok(secret)
}

fn is_url_secret(text: &str) -> bool {
    text.len() == URL_SECRET_LENGTH && text.bytes().all(|byte| URL_ALPHABET.contains(&byte))
}

/// 256 random bits that fit in a URL.
pub fn random() -> io::Result<Secret> {
    let mut bytes = [0u8; 32];
    let status = unsafe {
        BCryptGenRandom(
            null_mut(),
            bytes.as_mut_ptr(),
            bytes.len() as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status != 0 {
        return Err(io::Error::other("Windows could not create a random secret"));
    }
    let mut text = String::with_capacity(URL_SECRET_LENGTH);
    for group in bytes.chunks(3) {
        let bits = group
            .iter()
            .fold(0u32, |bits, &byte| (bits << 8) | u32::from(byte))
            << (8 * (3 - group.len()));
        for index in 0..=group.len() {
            text.push(char::from(
                URL_ALPHABET[(bits >> (18 - 6 * index) & 63) as usize],
            ));
        }
    }
    zero_bytes(&mut bytes);
    Secret::new(text).ok_or_else(|| io::Error::other("empty secret"))
}

pub fn tunnel_token(vault: &dyn Vault) -> io::Result<Option<Secret>> {
    vault.read(&entry(TUNNEL_TOKEN))
}

pub fn save_tunnel_token(vault: &dyn Vault, token: &Secret) -> io::Result<()> {
    vault.write(&entry(TUNNEL_TOKEN), token)
}

/// `Ok(false)` when there was none.
pub fn remove_tunnel_token(vault: &dyn Vault) -> io::Result<bool> {
    vault.delete(&entry(TUNNEL_TOKEN))
}

/// The token in what people paste: the token itself, or the whole command that Cloudflare
/// shows (`cloudflared.exe service install eyJ…`). `pasted` has had its spaces removed.
pub fn parse_tunnel_token(pasted: &Secret) -> Option<Secret> {
    // Every token is the base64 form of `{"…`.
    let start = pasted.expose().find("eyJ")?;
    let token = &pasted.expose()[start..];
    let mut decoded = decode_base64(token.as_bytes())?;
    let json = serde_json::from_slice::<Value>(&decoded);
    zero_bytes(&mut decoded);
    let mut json = json.ok()?;
    let valid = ["a", "t", "s"]
        .iter()
        .all(|field| json[field].as_str().is_some_and(|text| !text.is_empty()));
    if let Some(Value::String(secret)) = json.get_mut("s") {
        drop(Secret::new(std::mem::take(secret)));
    }
    valid.then(|| Secret::new(token.to_owned())).flatten()
}

/// Standard base64 with padding, the only form cloudflared accepts.
fn decode_base64(text: &[u8]) -> Option<Vec<u8>> {
    let value = |byte: u8| match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    if text.is_empty() || !text.len().is_multiple_of(4) {
        return None;
    }
    let padding = text.iter().rev().take_while(|&&byte| byte == b'=').count();
    if padding > 2 {
        return None;
    }
    let mut decoded = Vec::with_capacity(text.len() / 4 * 3);
    let digits = &text[..text.len() - padding];
    for group in digits.chunks(4) {
        let mut bits = 0u32;
        for &byte in group {
            bits = (bits << 6) | u32::from(value(byte)?);
        }
        bits <<= 6 * (4 - group.len());
        decoded.extend_from_slice(&bits.to_be_bytes()[1..group.len()]);
    }
    Some(decoded)
}

#[cfg(test)]
pub mod testing {
    /// `{"a":"account","t":"tunnel","s":"c2VjcmV0"}`
    pub const TOKEN: &str = "eyJhIjoiYWNjb3VudCIsInQiOiJ0dW5uZWwiLCJzIjoiYzJWamNtVjAifQ==";
}

#[cfg(test)]
mod tests {
    use super::testing::TOKEN;
    use super::*;
    use crate::keys::vault::MemoryVault;

    #[test]
    fn the_url_secret_is_kept_until_it_is_renewed() {
        let vault = MemoryVault::default();
        assert!(existing_url_secret(&vault).unwrap().is_none());
        let first = url_secret(&vault).unwrap();
        assert!(is_url_secret(first.expose()), "{}", first.expose());
        assert_eq!(url_secret(&vault).unwrap().expose(), first.expose());
        let second = renew_url_secret(&vault).unwrap();
        assert_ne!(first.expose(), second.expose());
        assert_eq!(
            existing_url_secret(&vault).unwrap().unwrap().expose(),
            second.expose()
        );
    }

    #[test]
    fn a_damaged_url_secret_is_replaced() {
        let vault = MemoryVault::with(&[(URL_SECRET, "short")]);
        assert!(is_url_secret(url_secret(&vault).unwrap().expose()));
        // An unreadable vault must not silently change the URL.
        vault.unavailable.set(true);
        assert!(url_secret(&vault).is_err());
    }

    #[test]
    fn tokens_are_found_in_the_command_cloudflare_shows() {
        for pasted in [
            TOKEN.to_owned(),
            format!("cloudflared.exe service install {TOKEN}\r\n"),
            format!("cloudflared tunnel run --token {TOKEN}"),
        ] {
            let token = parse_tunnel_token(&Secret::from_input(&pasted).unwrap()).unwrap();
            assert_eq!(token.expose(), TOKEN);
        }
        let without_secret = "eyJhIjoiYWNjb3VudCIsInQiOiJ0dW5uZWwifQ==";
        for wrong in [
            "gputw_live_abc",
            without_secret,
            &TOKEN[..TOKEN.len() - 1],
            "eyJhIjo_",
        ] {
            assert!(
                parse_tunnel_token(&Secret::from_input(wrong).unwrap()).is_none(),
                "{wrong}"
            );
        }
    }

    #[test]
    fn base64_matches_known_values() {
        for (text, expected) in [
            ("Zg==", "f"),
            ("Zm8=", "fo"),
            ("Zm9v", "foo"),
            ("Zm9vYg==", "foob"),
        ] {
            assert_eq!(decode_base64(text.as_bytes()).unwrap(), expected.as_bytes());
        }
        for text in ["", "Zg", "Z===", "Zg=a", "Zm9-"] {
            assert_eq!(decode_base64(text.as_bytes()), None, "{text}");
        }
    }
}
