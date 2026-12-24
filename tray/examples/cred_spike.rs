//! Checks whether a process can read Windows Credential Manager. See `windows/cred_spike.rs`.

#[cfg(windows)]
#[path = "windows/cred_spike.rs"]
mod spike;

fn main() {
    #[cfg(windows)]
    spike::main();
}
