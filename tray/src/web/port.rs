//! Finds a local port when another program has the chosen one.

use super::settings::Mode;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::time::Duration;

/// How many ports after the chosen one are tried.
const NEIGHBORS: u16 = 9;
/// A program on this computer answers at once.
const ANSWER_LIMIT: Duration = Duration::from_millis(100);

/// Listens on `port`. Only a temporary tunnel may move to another one: cloudflared is told
/// about it at every start, while the other modes have the port in a URL or in Cloudflare.
pub fn listen(mode: Mode, port: u16) -> io::Result<TcpListener> {
    let chosen = bind(port);
    if mode != Mode::Temporary || chosen.is_ok() {
        return chosen;
    }
    neighbors(port)
        .find_map(|port| bind(port).ok())
        .map_or_else(|| TcpListener::bind((Ipv4Addr::LOCALHOST, 0)), Ok)
}

/// A port near `port` that is free right now.
pub fn suggest(port: u16) -> Option<u16> {
    neighbors(port).find(|&port| bind(port).is_ok())
}

fn neighbors(port: u16) -> impl Iterator<Item = u16> {
    (1..=NEIGHBORS).filter_map(move |step| port.checked_add(step))
}

fn bind(port: u16) -> io::Result<TcpListener> {
    // Windows lets this address be bound while another program listens on all addresses, and
    // would then take that program's local connections away from it.
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    if TcpStream::connect_timeout(&address, ANSWER_LIMIT).is_ok() {
        return Err(io::ErrorKind::AddrInUse.into());
    }
    TcpListener::bind(address)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn port_of(listener: &TcpListener) -> u16 {
        listener.local_addr().unwrap().port()
    }

    #[test]
    fn only_a_temporary_url_moves_to_another_port() {
        let other = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let taken = port_of(&other);
        for mode in [Mode::Fixed, Mode::Local] {
            assert!(listen(mode, taken).is_err(), "{mode:?}");
        }
        let moved = listen(Mode::Temporary, taken).unwrap();
        assert_ne!(port_of(&moved), taken);
        assert!(moved.local_addr().unwrap().ip().is_loopback());

        drop(other);
        // A free port is used as chosen.
        assert_eq!(port_of(&listen(Mode::Temporary, taken).unwrap()), taken);
    }

    #[test]
    fn a_suggestion_is_near_and_free() {
        let other = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let taken = port_of(&other);
        if let Some(free) = suggest(taken) {
            assert!((1..=NEIGHBORS).contains(&(free - taken)));
        }
        assert_eq!(neighbors(47_820).last(), Some(47_829));
        assert_eq!(neighbors(65_534).collect::<Vec<_>>(), [65_535]);
        assert_eq!(suggest(65_535), None);
    }
}
