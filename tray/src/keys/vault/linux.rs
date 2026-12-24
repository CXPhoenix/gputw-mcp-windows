//! The Secret Service that GNOME Keyring, KWallet and KeePassXC offer over D-Bus.

use super::{invalid_secret, SystemVault, Vault};
use crate::keys::name::KeyName;
use crate::keys::secret::{zero_bytes, Secret};
use dbus_secret_service::{Collection, EncryptionType, Error, Item, SecretService};
use std::collections::HashMap;
use std::env;
use std::fmt;
use std::io;
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::Path;
use std::sync::Once;

/// How long the user has to unlock the key store when it asks for a password.
const PROMPT_SECONDS: u64 = 60;
const BUS: &str = "DBUS_SESSION_BUS_ADDRESS";

/// There is no key store, or it stays locked.
#[derive(Debug)]
struct Unavailable(String);

impl fmt::Display for Unavailable {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(&self.0)
    }
}

impl std::error::Error for Unavailable {}

pub fn is_unavailable(error: &io::Error) -> bool {
    error
        .get_ref()
        .is_some_and(|inner| inner.is::<Unavailable>())
}

#[cfg(test)]
pub fn unavailable() -> io::Error {
    io::Error::other(Unavailable("no key store".into()))
}

fn failed(error: Error) -> io::Error {
    match error {
        Error::Parse | Error::Path(_) | Error::Crypto(_) | Error::UnsupportedSecretFormat => {
            io::Error::other(error.to_string())
        }
        // No bus, nobody who offers the service, or a prompt that was not answered.
        error => io::Error::other(Unavailable(error.to_string())),
    }
}

/// MCP clients often start servers without the variable that names the session bus. Its usual
/// place is known.
fn find_bus() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        if env::var_os(BUS).is_some_and(|value| !value.is_empty()) {
            return;
        }
        let user = unsafe { libc::getuid() };
        let socket = format!("/run/user/{user}/bus");
        let ours = Path::new(&socket)
            .symlink_metadata()
            .is_ok_and(|data| data.file_type().is_socket() && data.uid() == user);
        if ours {
            env::set_var(BUS, format!("unix:path={socket}"));
        }
    });
}

fn connect() -> io::Result<SecretService> {
    find_bus();
    // The bus connects only programs of this user, and does not leave this computer.
    SecretService::connect_with_max_prompt_timeout(EncryptionType::Plain, PROMPT_SECONDS)
        .map_err(failed)
}

/// `None` when the user has no key collection yet.
fn open(service: &SecretService) -> io::Result<Option<Collection<'_>>> {
    let collection = match service.get_default_collection() {
        Err(Error::NoResult) => return Ok(None),
        collection => collection.map_err(failed)?,
    };
    collection.ensure_unlocked().map_err(failed)?;
    Ok(Some(collection))
}

impl SystemVault {
    fn attributes<'a>(&'a self, name: Option<&'a KeyName>) -> HashMap<&'a str, &'a str> {
        let mut attributes = HashMap::from([
            ("application", "gputw-mcp"),
            ("vault", self.prefix.as_str()),
        ]);
        if let Some(name) = name {
            attributes.insert("name", name.as_str());
        }
        attributes
    }

    fn find<'a>(
        &self,
        collection: &'a Collection<'_>,
        name: Option<&KeyName>,
    ) -> io::Result<Vec<Item<'a>>> {
        let items = collection
            .search_items(self.attributes(name))
            .map_err(failed)?;
        Ok(items)
    }
}

impl Vault for SystemVault {
    fn read(&self, name: &KeyName) -> io::Result<Option<Secret>> {
        let service = connect()?;
        let Some(collection) = open(&service)? else {
            return Ok(None);
        };
        let items = self.find(&collection, Some(name))?;
        let Some(item) = items.first() else {
            return Ok(None);
        };
        // Some stores lock single entries.
        item.ensure_unlocked().map_err(failed)?;
        let text = String::from_utf8(item.get_secret().map_err(failed)?).map_err(|error| {
            zero_bytes(&mut error.into_bytes());
            invalid_secret()
        })?;
        Secret::new(text).map(Some).ok_or_else(invalid_secret)
    }

    fn write(&self, name: &KeyName, secret: &Secret) -> io::Result<()> {
        let service = connect()?;
        let collection = match open(&service)? {
            Some(collection) => collection,
            None => service
                .create_collection("Login", "default")
                .map_err(failed)?,
        };
        collection
            .create_item(
                &self.target(name),
                self.attributes(Some(name)),
                secret.expose().as_bytes(),
                true,
                "text/plain",
            )
            .map(drop)
            .map_err(failed)
    }

    fn delete(&self, name: &KeyName) -> io::Result<bool> {
        let service = connect()?;
        let Some(collection) = open(&service)? else {
            return Ok(false);
        };
        let items = self.find(&collection, Some(name))?;
        for item in &items {
            item.delete().map_err(failed)?;
        }
        Ok(!items.is_empty())
    }

    fn names(&self) -> io::Result<Vec<KeyName>> {
        let service = connect()?;
        let Some(collection) = open(&service)? else {
            return Ok(Vec::new());
        };
        let mut names = Vec::new();
        for item in self.find(&collection, None)? {
            let attributes = item.get_attributes().map_err(failed)?;
            names.extend(attributes.get("name").and_then(|name| KeyName::parse(name)));
        }
        names.sort();
        names.dedup();
        Ok(names)
    }
}
