//! Updates from the folder `update-test` next to the program, for end-to-end tests. Only
//! builds with the `update-test` feature contain this, and those are never packaged.

use super::download::Source;
use super::signature::{self, PublicKey};
use crate::updates::Version;
use crate::verified::Sink;
use std::env;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

fn file(name: &str) -> io::Result<PathBuf> {
    Ok(env::current_exe()?.with_file_name("update-test").join(name))
}

pub fn latest() -> io::Result<Version> {
    let text = fs::read_to_string(file("latest.txt")?)?;
    Version::parse(text.trim()).ok_or_else(|| io::ErrorKind::InvalidData.into())
}

pub fn keys() -> Vec<PublicKey> {
    file("keys.json")
        .and_then(fs::read)
        .map(|bytes| signature::parse_keys(&bytes))
        .unwrap_or_default()
}

pub struct Folder;

impl Source for Folder {
    fn read(&self, _release: Version, name: &str, sink: &mut Sink) -> io::Result<()> {
        let mut input = File::open(file(name)?)?;
        // A test that needs time to act during the download creates this file.
        let slow = file("slow")?.is_file();
        let mut buffer = vec![0; 262_144];
        loop {
            let count = input.read(&mut buffer)?;
            if count == 0 {
                return Ok(());
            }
            sink(&buffer[..count])?;
            if slow {
                thread::sleep(Duration::from_millis(100));
            }
        }
    }
}
