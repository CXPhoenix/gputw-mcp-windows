use crate::keys::secret::{zero_bytes, Secret};
use std::io::{self, IsTerminal, Read};
use std::mem::MaybeUninit;

const MAX_LINE: usize = 1_024;
const INPUT: libc::c_int = libc::STDIN_FILENO;

pub fn stdin_is_console() -> bool {
    io::stdin().is_terminal()
}

/// Restores the terminal when dropped. Anything typed or pasted after the first line, such as
/// a second line that holds the key, is thrown away: otherwise the shell would read it, echo
/// it and keep it in history.
struct Hidden(libc::termios);

impl Hidden {
    fn start() -> io::Result<Self> {
        let mut mode = MaybeUninit::uninit();
        if unsafe { libc::tcgetattr(INPUT, mode.as_mut_ptr()) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let before = unsafe { mode.assume_init() };
        let mut hidden = before;
        // Without signals, so that Ctrl+C and Ctrl+Z arrive here and cannot leave the
        // terminal without echo.
        hidden.c_lflag &= !(libc::ECHO | libc::ICANON | libc::ISIG | libc::IEXTEN);
        hidden.c_cc[libc::VMIN] = 1;
        hidden.c_cc[libc::VTIME] = 0;
        if unsafe { libc::tcsetattr(INPUT, libc::TCSAFLUSH, &hidden) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(before))
    }
}

impl Drop for Hidden {
    fn drop(&mut self) {
        unsafe { libc::tcsetattr(INPUT, libc::TCSAFLUSH, &self.0) };
    }
}

/// Reads one line with echo turned off. `Ok(None)` when the line is not a valid key;
/// `Err` of kind `Interrupted` when the user pressed Ctrl+C (the terminal is restored).
pub fn read_hidden() -> io::Result<Option<Secret>> {
    let _hidden = Hidden::start()?;
    read_line(&mut io::stdin().lock())
}

fn read_line(input: &mut impl Read) -> io::Result<Option<Secret>> {
    // Never grows, so no copy is left behind.
    let mut line = Vec::with_capacity(MAX_LINE);
    let mut too_long = false;
    let result = loop {
        let mut byte = [0];
        match input.read(&mut byte) {
            Ok(0) => break Ok(false),
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => break Err(error),
        }
        match byte[0] {
            b'\r' | b'\n' => break Ok(true),
            // Ctrl+C, and Ctrl+D on an empty line.
            3 => break Err(io::ErrorKind::Interrupted.into()),
            4 if line.is_empty() => break Err(io::ErrorKind::Interrupted.into()),
            4 => {}
            8 | 127 => {
                // The whole character, not only its last byte.
                while line.pop().is_some_and(|byte| byte & 0xC0 == 0x80) {}
            }
            // Ctrl+U
            21 => line.clear(),
            _ if line.len() == MAX_LINE => too_long = true,
            byte => line.push(byte),
        }
    };
    let secret = match result {
        Ok(true) if !too_long => std::str::from_utf8(&line).ok().and_then(Secret::from_input),
        _ => None,
    };
    let filled = line.capacity();
    line.resize(filled, 0);
    zero_bytes(&mut line);
    result.map(|_| secret)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(typed: &str) -> io::Result<Option<String>> {
        read_line(&mut typed.as_bytes()).map(|key| key.map(|key| key.expose().to_owned()))
    }

    #[test]
    fn a_line_ends_with_enter() {
        assert_eq!(
            read("gputw_live_1\rsecond").unwrap().as_deref(),
            Some("gputw_live_1")
        );
        assert_eq!(read("gputw_live_1").unwrap(), None);
        assert_eq!(read("\n").unwrap(), None);
        assert_eq!(read(&format!("{}\n", "a".repeat(2_000))).unwrap(), None);
    }

    #[test]
    fn keys_for_editing_work() {
        assert_eq!(read("abx\u{7f}c\n").unwrap().as_deref(), Some("abc"));
        assert_eq!(read("ab金\u{8}c\n").unwrap().as_deref(), Some("abc"));
        assert_eq!(read("wrong\u{15}abc\n").unwrap().as_deref(), Some("abc"));
        for typed in ["ab\u{3}c\n", "\u{4}"] {
            let error = read(typed).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::Interrupted);
        }
    }
}
