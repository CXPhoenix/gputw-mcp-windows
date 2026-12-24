//! Named keys in the key store of the system, one entry each: Windows Credential Manager, the
//! macOS Keychain, or the Secret Service of a Linux desktop.

use crate::instance;
use crate::keys::name::KeyName;
use crate::keys::secret::Secret;
use std::io;

#[cfg(target_os = "linux")]
#[path = "vault/linux.rs"]
mod system;
#[cfg(target_os = "macos")]
#[path = "vault/macos.rs"]
mod system;
#[cfg(windows)]
#[path = "vault/windows.rs"]
mod system;

pub use system::is_unavailable;
#[cfg(test)]
pub use system::unavailable;

pub trait Vault {
    fn read(&self, name: &KeyName) -> io::Result<Option<Secret>>;
    fn write(&self, name: &KeyName, secret: &Secret) -> io::Result<()>;
    /// `Ok(false)` when no such key exists.
    fn delete(&self, name: &KeyName) -> io::Result<bool>;
    fn names(&self) -> io::Result<Vec<KeyName>>;
}

pub fn target_prefix(instance: Option<&str>) -> String {
    match instance {
        Some(name) => format!("GPUtw MCP.{name}/key/"),
        None => "GPUtw MCP/key/".to_owned(),
    }
}

fn web_prefix(instance: Option<&str>) -> String {
    match instance {
        Some(name) => format!("GPUtw MCP.{name}/web/"),
        None => "GPUtw MCP/web/".to_owned(),
    }
}

pub struct SystemVault {
    prefix: String,
}

impl SystemVault {
    pub fn for_instance(instance: Option<&str>) -> Self {
        Self {
            prefix: target_prefix(instance),
        }
    }

    pub fn current() -> io::Result<Self> {
        Ok(Self::for_instance(instance::current()?.as_deref()))
    }

    /// Secrets of web access, kept apart so that they never show up as API keys.
    pub fn web() -> io::Result<Self> {
        Ok(Self {
            prefix: web_prefix(instance::current()?.as_deref()),
        })
    }

    pub fn target(&self, name: &KeyName) -> String {
        format!("{}{name}", self.prefix)
    }
}

fn invalid_secret() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Stored key is not text")
}

#[cfg(test)]
#[derive(Default)]
pub struct MemoryVault {
    pub keys: std::cell::RefCell<std::collections::BTreeMap<KeyName, String>>,
    pub unavailable: std::cell::Cell<bool>,
    /// Keys whose credential exists but cannot be read.
    pub unreadable: std::cell::RefCell<Vec<KeyName>>,
}

#[cfg(test)]
impl MemoryVault {
    pub fn with(entries: &[(&str, &str)]) -> Self {
        let vault = Self::default();
        for (name, secret) in entries {
            vault
                .keys
                .borrow_mut()
                .insert(KeyName::parse(name).unwrap(), (*secret).to_owned());
        }
        vault
    }

    fn check(&self) -> io::Result<()> {
        if self.unavailable.get() {
            return Err(unavailable());
        }
        Ok(())
    }
}

#[cfg(test)]
impl Vault for MemoryVault {
    fn read(&self, name: &KeyName) -> io::Result<Option<Secret>> {
        self.check()?;
        if self.unreadable.borrow().contains(name) {
            return Err(invalid_secret());
        }
        Ok(self.keys.borrow().get(name).cloned().and_then(Secret::new))
    }

    fn write(&self, name: &KeyName, secret: &Secret) -> io::Result<()> {
        self.check()?;
        self.keys
            .borrow_mut()
            .insert(name.clone(), secret.expose().to_owned());
        Ok(())
    }

    fn delete(&self, name: &KeyName) -> io::Result<bool> {
        self.check()?;
        Ok(self.keys.borrow_mut().remove(name).is_some())
    }

    fn names(&self) -> io::Result<Vec<KeyName>> {
        self.check()?;
        Ok(self.keys.borrow().keys().cloned().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets_carry_the_test_group() {
        let name = KeyName::parse("school").unwrap();
        assert_eq!(
            SystemVault::for_instance(None).target(&name),
            "GPUtw MCP/key/school"
        );
        assert_eq!(
            SystemVault::for_instance(Some("test-1")).target(&name),
            "GPUtw MCP.test-1/key/school"
        );
        assert_eq!(web_prefix(None), "GPUtw MCP/web/");
        assert_eq!(web_prefix(Some("test-1")), "GPUtw MCP.test-1/web/");
    }

    #[test]
    fn an_unavailable_store_is_told_from_other_errors() {
        assert!(is_unavailable(&unavailable()));
        assert!(!is_unavailable(&invalid_secret()));
    }

    #[test]
    #[ignore = "uses the real key store"]
    fn system_vault_round_trip() {
        let vault = SystemVault::for_instance(Some(&format!("unit-{}", std::process::id())));
        let name = KeyName::parse("roundtrip").unwrap();
        let secret = Secret::from_input("gputw_live_unit_test_value_1234").unwrap();
        vault.write(&name, &secret).unwrap();
        assert_eq!(
            vault.read(&name).unwrap().unwrap().expose(),
            secret.expose()
        );
        assert_eq!(vault.names().unwrap(), std::slice::from_ref(&name));
        assert!(vault.delete(&name).unwrap());
        assert!(vault.read(&name).unwrap().is_none());
        assert!(!vault.delete(&name).unwrap());
    }
}
