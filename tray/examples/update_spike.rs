//! Checks where an in-app update would write, and whether its installer survives the client. See `windows/update_spike.rs`.

#[cfg(windows)]
#[path = "windows/update_spike.rs"]
mod spike;

fn main() {
    #[cfg(windows)]
    spike::main();
}
