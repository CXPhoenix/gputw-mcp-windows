//! The signed update information. Parse it only after its signature has been checked.

use crate::updates::Version;
use serde_json::Value;

const SCHEMA: u64 = 1;
const PRODUCT: &str = "gputw-mcp-windows";
pub const INSTALLER_NAME: &str = "GPUtw-MCP-windows-x64-setup.exe";
/// Far above any real installer, so a mistake in a release cannot fill the disk.
const MAX_INSTALLER: u64 = 512 * 1_048_576;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installer {
    pub size: u64,
    /// Lowercase hexadecimal SHA-256.
    pub sha256: String,
}

/// The version and its installer, or the field that is missing or not supported.
pub fn parse(bytes: &[u8]) -> Result<(Version, Installer), &'static str> {
    let json: Value = serde_json::from_slice(bytes).map_err(|_| "JSON")?;
    if json["schema"].as_u64() != Some(SCHEMA) {
        return Err("schema");
    }
    if json["product"].as_str() != Some(PRODUCT) {
        return Err("product");
    }
    // Only the plain form: no `v`, build metadata or pre-release.
    let version = json["version"]
        .as_str()
        .and_then(|text| Version::parse(text).filter(|version| version.to_string() == text))
        .ok_or("version")?;
    let installer = &json["installer"];
    if installer["name"].as_str() != Some(INSTALLER_NAME) {
        return Err("installer.name");
    }
    let size = installer["size"]
        .as_u64()
        .filter(|size| (1..=MAX_INSTALLER).contains(size))
        .ok_or("installer.size")?;
    let sha256 = installer["sha256"]
        .as_str()
        .filter(|hash| {
            hash.len() == 64
                && hash
                    .bytes()
                    .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        })
        .ok_or("installer.sha256")?
        .to_owned();
    Ok((version, Installer { size, sha256 }))
}

#[cfg(test)]
pub mod testing {
    use super::*;
    use serde_json::json;

    pub fn sample(version: &str) -> Value {
        json!({
            "schema": SCHEMA,
            "product": PRODUCT,
            "version": version,
            "installer": {
                "name": INSTALLER_NAME,
                "size": 24_842_446,
                "sha256": "d1d96458c774694920d8124d8be508db25e8bae985dfe08efad9980fdc6ce536",
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::testing::sample;
    use super::*;
    use serde_json::json;

    #[test]
    fn complete_information_is_read() {
        let (version, installer) = parse(sample("0.7.0").to_string().as_bytes()).unwrap();
        assert_eq!(version.to_string(), "0.7.0");
        assert_eq!(installer.size, 24_842_446);
        assert!(installer.sha256.starts_with("d1d96458"));
    }

    #[test]
    fn every_field_is_checked() {
        let cases = [
            ("/schema", json!(2), "schema"),
            ("/schema", json!("1"), "schema"),
            ("/product", json!("another-product"), "product"),
            ("/version", json!("v0.7.0"), "version"),
            ("/version", json!("0.7.0+build"), "version"),
            ("/version", json!("0.7.0-rc.1"), "version"),
            ("/installer/name", json!("setup.exe"), "installer.name"),
            (
                "/installer/name",
                json!("..\\GPUtw-MCP-windows-x64-setup.exe"),
                "installer.name",
            ),
            ("/installer/size", json!(0), "installer.size"),
            ("/installer/size", json!(-1), "installer.size"),
            (
                "/installer/size",
                json!(MAX_INSTALLER + 1),
                "installer.size",
            ),
            ("/installer/sha256", json!("abc"), "installer.sha256"),
            (
                "/installer/sha256",
                json!("G".repeat(64)),
                "installer.sha256",
            ),
            ("/installer", Value::Null, "installer.name"),
        ];
        for (pointer, value, field) in cases {
            let mut json = sample("0.7.0");
            *json.pointer_mut(pointer).unwrap() = value;
            assert_eq!(parse(json.to_string().as_bytes()), Err(field), "{json}");
        }
        assert_eq!(parse(b"not JSON"), Err("JSON"));
    }
}
