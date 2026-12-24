//! The login keychain, one generic password for each secret.

use super::{invalid_secret, SystemVault, Vault};
use crate::keys::name::KeyName;
use crate::keys::secret::{zero_bytes, Secret};
use security_framework::base::Error;
use security_framework::item::{ItemClass, ItemSearchOptions, Limit};
use security_framework::passwords::{
    delete_generic_password, generic_password, set_generic_password, PasswordOptions,
};
use std::io;

// From Security/SecBase.h.
const NOT_FOUND: i32 = -25_300;
/// The keychain is missing or locked, the user said no, or there is nobody to ask.
const UNAVAILABLE: [i32; 6] = [
    -128,    // errSecUserCanceled
    -25_291, // errSecNotAvailable
    -25_293, // errSecAuthFailed
    -25_294, // errSecNoSuchKeychain
    -25_307, // errSecNoDefaultKeychain
    -25_308, // errSecInteractionNotAllowed
];

pub fn is_unavailable(error: &io::Error) -> bool {
    error
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<Error>())
        .is_some_and(|error| UNAVAILABLE.contains(&error.code()))
}

#[cfg(test)]
pub fn unavailable() -> io::Error {
    io::Error::other(Error::from_code(UNAVAILABLE[1]))
}

/// `None` when there is no such entry.
fn found<T>(result: Result<T, Error>) -> io::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.code() == NOT_FOUND => Ok(None),
        Err(error) => Err(io::Error::other(error)),
    }
}

impl Vault for SystemVault {
    fn read(&self, name: &KeyName) -> io::Result<Option<Secret>> {
        let options = PasswordOptions::new_generic_password(&self.prefix, name.as_str());
        let Some(bytes) = found(generic_password(options))? else {
            return Ok(None);
        };
        let text = String::from_utf8(bytes).map_err(|error| {
            zero_bytes(&mut error.into_bytes());
            invalid_secret()
        })?;
        Secret::new(text).map(Some).ok_or_else(invalid_secret)
    }

    fn write(&self, name: &KeyName, secret: &Secret) -> io::Result<()> {
        set_generic_password(&self.prefix, name.as_str(), secret.expose().as_bytes())
            .map_err(io::Error::other)
    }

    fn delete(&self, name: &KeyName) -> io::Result<bool> {
        found(delete_generic_password(&self.prefix, name.as_str())).map(|gone| gone.is_some())
    }

    /// Reads only attributes, for which macOS does not ask the user.
    fn names(&self) -> io::Result<Vec<KeyName>> {
        let entries = found(
            ItemSearchOptions::new()
                .class(ItemClass::generic_password())
                .service(&self.prefix)
                .load_attributes(true)
                .limit(Limit::All)
                .search(),
        )?;
        let mut names: Vec<KeyName> = entries
            .into_iter()
            .flatten()
            .filter_map(|entry| KeyName::parse(entry.simplify_dict()?.get("acct")?))
            .collect();
        names.sort();
        Ok(names)
    }
}
