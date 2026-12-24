//! A small HTTP/1.1 server on 127.0.0.1, for cloudflared or a program on this computer.
//!
//! Every request is authorized from its head alone, before its body is read, so a stranger
//! who finds the address of a tunnel cannot make this process store anything.

use std::cell::Cell;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

/// The request line and all headers together.
const MAX_HEAD: u64 = 32_768;
const MAX_BODY: usize = 1_048_576;
const MAX_CONNECTIONS: usize = 128;
/// How long a connection may wait for its next request.
const IDLE_LIMIT: Duration = Duration::from_secs(60);
/// How long all of a head may take, from its first byte.
const HEAD_LIMIT: Duration = Duration::from_secs(10);
const BODY_LIMIT: Duration = Duration::from_secs(60);
const WRITE_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Head {
    pub method: String,
    /// The path as sent, without its query.
    pub path: String,
    headers: Vec<(String, String)>,
    http_10: bool,
}

impl Head {
    /// The first header called `name`, which must be lowercase.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.all(name).next()
    }

    fn all<'a, 'b>(&'a self, name: &'b str) -> impl Iterator<Item = &'a str> + use<'a, 'b> {
        self.headers
            .iter()
            .filter(move |(known, _)| known == name)
            .map(|(_, value)| value.as_str())
    }

    fn lists(&self, name: &str, token: &str) -> bool {
        self.all(name)
            .flat_map(|value| value.split(','))
            .any(|item| item.trim().eq_ignore_ascii_case(token))
    }

    fn keeps_alive(&self) -> bool {
        !self.http_10 && !self.lists("connection", "close")
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: Vec<u8>,
}

impl Response {
    pub fn empty(status: u16) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    pub fn json(status: u16, value: &serde_json::Value) -> Self {
        Self {
            status,
            headers: vec![("Content-Type", "application/json".to_owned())],
            body: value.to_string().into_bytes(),
        }
    }

    pub fn with(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.headers.push((name, value.into()));
        self
    }

    fn write(&self, output: &mut impl Write, head_only: bool, keep: bool) -> io::Result<()> {
        // One write, so that small answers travel in one packet.
        let mut bytes = format!(
            "HTTP/1.1 {} {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\n",
            self.status,
            reason(self.status)
        )
        .into_bytes();
        for (name, value) in &self.headers {
            bytes.extend_from_slice(format!("{name}: {value}\r\n").as_bytes());
        }
        // 204 has no body, and must not announce one either.
        if self.status != 204 {
            bytes.extend_from_slice(format!("Content-Length: {}\r\n", self.body.len()).as_bytes());
        }
        if !keep {
            bytes.extend_from_slice(b"Connection: close\r\n");
        }
        bytes.extend_from_slice(b"\r\n");
        if !head_only {
            bytes.extend_from_slice(&self.body);
        }
        output.write_all(&bytes)?;
        output.flush()
    }
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        202 => "Accepted",
        204 => "No Content",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        411 => "Length Required",
        413 => "Content Too Large",
        415 => "Unsupported Media Type",
        431 => "Request Header Fields Too Large",
        501 => "Not Implemented",
        503 => "Service Unavailable",
        505 => "HTTP Version Not Supported",
        _ => "Error",
    }
}

pub trait Service: Send + Sync + 'static {
    /// `Err` answers the request without reading its body.
    fn authorize(&self, head: &Head) -> Result<(), Response>;
    fn answer(&self, head: &Head, body: &[u8]) -> Response;
}

/// Why a request could not be read.
#[derive(Debug)]
enum Unreadable {
    /// The connection ended, or stood still for too long.
    Gone,
    Bad(u16),
}

impl From<io::Error> for Unreadable {
    fn from(_: io::Error) -> Self {
        Self::Gone
    }
}

/// One line without its line ending. `Ok(None)` at the end of the stream.
fn line(input: &mut impl BufRead, room: &mut u64) -> Result<Option<Vec<u8>>, Unreadable> {
    let mut bytes = Vec::new();
    let read = input.take(*room).read_until(b'\n', &mut bytes)? as u64;
    if read == 0 && *room > 0 {
        return Ok(None);
    }
    *room -= read;
    if bytes.pop() != Some(b'\n') {
        return Err(if *room == 0 {
            Unreadable::Bad(431)
        } else {
            Unreadable::Gone
        });
    }
    if bytes.last() == Some(&b'\r') {
        bytes.pop();
    }
    Ok(Some(bytes))
}

fn is_token(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte))
}

/// `Ok(None)` when the other side closed the connection between two requests.
fn read_head(input: &mut impl BufRead) -> Result<Option<Head>, Unreadable> {
    let bad = Unreadable::Bad(400);
    let mut room = MAX_HEAD;
    let Some(first) = line(input, &mut room)? else {
        return Ok(None);
    };
    let first = String::from_utf8(first).map_err(|_| Unreadable::Bad(400))?;
    let mut parts = first.split(' ');
    let (Some(method), Some(target), Some(version), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(bad);
    };
    if !is_token(method) || !target.starts_with('/') {
        return Err(bad);
    }
    let http_10 = match version {
        "HTTP/1.1" => false,
        "HTTP/1.0" => true,
        _ => return Err(Unreadable::Bad(505)),
    };
    let mut headers = Vec::new();
    loop {
        let Some(field) = line(input, &mut room)? else {
            return Err(Unreadable::Gone);
        };
        if field.is_empty() {
            break;
        }
        let field = String::from_utf8_lossy(&field);
        // A name with a space before the colon, or a folded line, is not a token.
        let Some((name, value)) = field.split_once(':').filter(|(name, _)| is_token(name)) else {
            return Err(bad);
        };
        headers.push((name.to_ascii_lowercase(), value.trim().to_owned()));
    }
    Ok(Some(Head {
        method: method.to_owned(),
        path: target.split('?').next().unwrap_or_default().to_owned(),
        headers,
        http_10,
    }))
}

#[derive(Debug, PartialEq, Eq)]
enum Framing {
    Length(usize),
    Chunked,
}

/// Refuses anything two HTTP implementations could read differently.
fn framing(head: &Head) -> Result<Framing, Unreadable> {
    let mut lengths = head.all("content-length");
    let length = lengths.next();
    let mut encodings = head.all("transfer-encoding");
    let encoding = encodings.next();
    if lengths.next().is_some() || encodings.next().is_some() {
        return Err(Unreadable::Bad(400));
    }
    match (length, encoding) {
        (Some(_), Some(_)) => Err(Unreadable::Bad(400)),
        (None, None) => Ok(Framing::Length(0)),
        (None, Some(value)) if value.eq_ignore_ascii_case("chunked") => Ok(Framing::Chunked),
        (None, Some(_)) => Err(Unreadable::Bad(501)),
        (Some(value), None) => {
            if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
                return Err(Unreadable::Bad(400));
            }
            value
                .parse()
                .ok()
                .filter(|&length| length <= MAX_BODY)
                .map(Framing::Length)
                .ok_or(Unreadable::Bad(413))
        }
    }
}

fn read_body(input: &mut impl BufRead, framing: Framing) -> Result<Vec<u8>, Unreadable> {
    let mut body = Vec::new();
    match framing {
        Framing::Length(length) => {
            // Grows with what arrives, not with what was announced.
            if input.take(length as u64).read_to_end(&mut body)? < length {
                return Err(Unreadable::Gone);
            }
        }
        Framing::Chunked => loop {
            let mut room = 1_024;
            let size = line(input, &mut room)?.ok_or(Unreadable::Gone)?;
            let size = String::from_utf8_lossy(&size);
            let size = size.split(';').next().unwrap_or_default().trim();
            if size.is_empty() || !size.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return Err(Unreadable::Bad(400));
            }
            let size = usize::from_str_radix(size, 16).map_err(|_| Unreadable::Bad(413))?;
            if size > MAX_BODY - body.len() {
                return Err(Unreadable::Bad(413));
            }
            if size == 0 {
                let mut room = MAX_HEAD;
                // Trailers, up to the empty line.
                while !line(input, &mut room)?.ok_or(Unreadable::Gone)?.is_empty() {}
                break;
            }
            if input.take(size as u64).read_to_end(&mut body)? < size {
                return Err(Unreadable::Gone);
            }
            let mut end = [0; 2];
            input.read_exact(&mut end)?;
            if end != *b"\r\n" {
                return Err(Unreadable::Bad(400));
            }
        },
    }
    Ok(body)
}

/// Answers requests until either side is done. Returns whether the last answer left part of
/// a request unread.
fn converse(
    input: &mut impl BufRead,
    output: &mut impl Write,
    service: &dyn Service,
    allow: impl Fn(Duration),
) -> io::Result<bool> {
    loop {
        allow(IDLE_LIMIT);
        if !matches!(input.fill_buf(), Ok(bytes) if !bytes.is_empty()) {
            return Ok(false);
        }
        allow(HEAD_LIMIT);
        let head = match read_head(input) {
            Ok(Some(head)) => head,
            Ok(None) | Err(Unreadable::Gone) => return Ok(false),
            Err(Unreadable::Bad(status)) => {
                Response::empty(status).write(output, false, false)?;
                return Ok(true);
            }
        };
        let head_only = head.method == "HEAD";
        let body = service.authorize(&head).and_then(|()| {
            allow(BODY_LIMIT);
            let framing = framing(&head)?;
            if head.lists("expect", "100-continue") {
                output
                    .write_all(b"HTTP/1.1 100 Continue\r\n\r\n")
                    .map_err(|_| Response::empty(400))?;
            }
            Ok(read_body(input, framing)?)
        });
        let body = match body {
            Ok(body) => body,
            Err(response) => {
                response.write(output, head_only, false)?;
                return Ok(true);
            }
        };
        let keep = head.keeps_alive();
        service
            .answer(&head, &body)
            .write(output, head_only, keep)?;
        if !keep {
            return Ok(false);
        }
    }
}

impl From<Unreadable> for Response {
    fn from(problem: Unreadable) -> Self {
        Response::empty(match problem {
            Unreadable::Gone => 400,
            Unreadable::Bad(status) => status,
        })
    }
}

/// Reads until a deadline. A socket's own timeout starts again with every byte.
struct Punctual<'a> {
    stream: &'a TcpStream,
    deadline: &'a Cell<Instant>,
}

impl Read for Punctual<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let left = self
            .deadline
            .get()
            .saturating_duration_since(Instant::now());
        if left < Duration::from_millis(1) {
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.stream.set_read_timeout(Some(left))?;
        self.stream.read(buffer)
    }
}

fn serve_connection(stream: &TcpStream, service: &dyn Service) -> io::Result<()> {
    stream.set_nodelay(true)?;
    stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
    let deadline = Cell::new(Instant::now());
    let mut input = BufReader::new(Punctual {
        stream,
        deadline: &deadline,
    });
    let mut output = stream;
    let allow = |time| deadline.set(Instant::now() + time);
    if converse(&mut input, &mut output, service, allow)? {
        // Closing with unread data resets the connection, which can discard the answer.
        stream.shutdown(Shutdown::Write)?;
        deadline.set(Instant::now() + Duration::from_millis(500));
        io::copy(&mut input.take(65_536), &mut io::sink())?;
    }
    Ok(())
}

/// Counts a connection for as long as it lives.
struct Slot(Arc<AtomicUsize>);

impl Slot {
    fn take(used: &Arc<AtomicUsize>) -> Option<Self> {
        let slot = Self(Arc::clone(used));
        (used.fetch_add(1, Ordering::Relaxed) < MAX_CONNECTIONS).then_some(slot)
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Serves in the background until the process ends.
pub fn start(listener: TcpListener, service: Arc<dyn Service>) -> io::Result<()> {
    let used = Arc::new(AtomicUsize::new(0));
    thread::Builder::new()
        .name("GPUtw web access".into())
        .spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else {
                    // Out of sockets, for example. Do not spin.
                    thread::sleep(Duration::from_millis(100));
                    continue;
                };
                let Some(slot) = Slot::take(&used) else {
                    let _ = stream.set_write_timeout(Some(Duration::from_millis(100)));
                    let _ = Response::empty(503).write(&mut &stream, false, false);
                    continue;
                };
                let service = Arc::clone(&service);
                let _ = thread::Builder::new()
                    .name("GPUtw web request".into())
                    .spawn(move || {
                        let _slot = slot;
                        let _ = serve_connection(&stream, &*service);
                    });
            }
        })
        .map(|_| ())
}

#[cfg(test)]
pub mod testing {
    use super::Head;

    pub fn head(method: &str, path: &str, headers: &[(&str, &str)]) -> Head {
        let owned = |&(name, value): &(&str, &str)| (name.to_owned(), value.to_owned());
        Head {
            method: method.to_owned(),
            path: path.to_owned(),
            headers: headers.iter().map(owned).collect(),
            http_10: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Accepts `/ok` and answers with the body it received.
    struct Echo;

    impl Service for Echo {
        fn authorize(&self, head: &Head) -> Result<(), Response> {
            if head.path == "/ok" {
                Ok(())
            } else {
                Err(Response::empty(404))
            }
        }

        fn answer(&self, _head: &Head, body: &[u8]) -> Response {
            Response {
                status: 200,
                headers: Vec::new(),
                body: body.to_vec(),
            }
        }
    }

    fn exchange(request: &str) -> (String, bool) {
        let mut output = Vec::new();
        let unread = converse(&mut request.as_bytes(), &mut output, &Echo, |_| {}).unwrap();
        (String::from_utf8(output).unwrap(), unread)
    }

    fn status(request: &str) -> u16 {
        let (answer, _) = exchange(request);
        answer
            .get(9..12)
            .and_then(|code| code.parse().ok())
            .unwrap_or(0)
    }

    #[test]
    fn requests_share_a_connection() {
        let (answers, unread) = exchange(
            "POST /ok?x=1 HTTP/1.1\r\nHost: a\r\nContent-Length: 3\r\n\r\none\
             POST /ok HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n2;x=y\r\ntw\r\n1\r\no\r\n0\r\nT: v\r\n\r\n\
             POST /ok HTTP/1.1\r\nConnection: close\r\nContent-Length: 5\r\n\r\nthree\
             POST /ok HTTP/1.1\r\nContent-Length: 4\r\n\r\nnone",
        );
        assert!(!unread);
        assert!(answers.contains("\r\n\r\noneHTTP/1.1 200 OK"), "{answers}");
        assert!(answers.contains("\r\n\r\ntwoHTTP/1.1 200 OK"), "{answers}");
        assert!(
            answers.ends_with("Connection: close\r\n\r\nthree"),
            "{answers}"
        );
    }

    #[test]
    fn a_refused_request_is_answered_without_its_body() {
        // The body never arrives, and the connection is not reused.
        let (answer, unread) =
            exchange("POST /no HTTP/1.1\r\nContent-Length: 900000\r\nExpect: 100-continue\r\n\r\n");
        assert!(answer.starts_with("HTTP/1.1 404 "), "{answer}");
        assert!(answer.contains("Connection: close"));
        assert!(unread);
    }

    #[test]
    fn a_client_that_waits_is_told_to_continue() {
        let (answer, _) =
            exchange("POST /ok HTTP/1.1\r\nExpect: 100-continue\r\nContent-Length: 2\r\n\r\nhi");
        assert!(
            answer.starts_with("HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK"),
            "{answer}"
        );
    }

    #[test]
    fn head_answers_have_no_body() {
        let (answer, _) = exchange("HEAD /ok HTTP/1.1\r\nContent-Length: 2\r\n\r\nhi");
        assert!(answer.contains("Content-Length: 2\r\n") && answer.ends_with("\r\n\r\n"));
    }

    #[test]
    fn ambiguous_or_oversized_requests_are_refused() {
        let huge = "a".repeat(MAX_HEAD as usize);
        for (request, expected) in [
            ("GET /ok\r\n\r\n".to_owned(), 400),
            ("GET http://a/ok HTTP/1.1\r\n\r\n".to_owned(), 400),
            ("GET /ok HTTP/2.0\r\n\r\n".to_owned(), 505),
            ("GET /ok HTTP/1.1\r\nBad Name: x\r\n\r\n".to_owned(), 400),
            (
                "GET /ok HTTP/1.1\r\nA: b\r\n folded\r\n\r\n".to_owned(),
                400,
            ),
            (format!("GET /ok HTTP/1.1\r\nA: {huge}\r\n\r\n"), 431),
            (
                "POST /ok HTTP/1.1\r\nContent-Length: +2\r\n\r\nhi".to_owned(),
                400,
            ),
            (
                "POST /ok HTTP/1.1\r\nContent-Length: 2\r\nContent-Length: 2\r\n\r\nhi".to_owned(),
                400,
            ),
            (
                "POST /ok HTTP/1.1\r\nContent-Length: 2\r\nTransfer-Encoding: chunked\r\n\r\nhi"
                    .to_owned(),
                400,
            ),
            (
                "POST /ok HTTP/1.1\r\nTransfer-Encoding: gzip, chunked\r\n\r\n".to_owned(),
                501,
            ),
            (
                "POST /ok HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n-1\r\n".to_owned(),
                400,
            ),
            (
                "POST /ok HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n1\r\nabc".to_owned(),
                400,
            ),
            (
                "POST /ok HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\nffffffffffffffffff\r\n"
                    .to_owned(),
                413,
            ),
            (
                format!(
                    "POST /ok HTTP/1.1\r\nContent-Length: {}\r\n\r\n",
                    MAX_BODY + 1
                ),
                413,
            ),
            (
                format!(
                    "POST /ok HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n",
                    MAX_BODY + 1
                ),
                413,
            ),
        ] {
            let shown = &request[..request.len().min(90)];
            assert_eq!(status(&request), expected, "{shown}");
        }
    }

    #[test]
    fn broken_connections_get_no_answer_or_an_error() {
        assert_eq!(exchange(""), (String::new(), false));
        assert_eq!(exchange("POST /ok HT"), (String::new(), false));
        assert_eq!(
            exchange("POST /ok HTTP/1.1\r\nHost: a\r\n"),
            (String::new(), false)
        );
        // The body stops early.
        assert_eq!(
            status("POST /ok HTTP/1.1\r\nContent-Length: 9\r\n\r\nhi"),
            400
        );
    }

    #[test]
    fn a_deadline_does_not_start_again_with_every_byte() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        let sender = thread::spawn(move || {
            while client.write_all(b"x").is_ok() {
                thread::sleep(Duration::from_millis(20));
            }
        });
        let deadline = Cell::new(Instant::now() + Duration::from_millis(200));
        let begun = Instant::now();
        let mut reader = Punctual {
            stream: &server,
            deadline: &deadline,
        };
        assert!(io::copy(&mut reader, &mut io::sink()).is_err());
        assert!(begun.elapsed() < Duration::from_secs(5));
        drop(server);
        sender.join().unwrap();
    }

    #[test]
    fn a_refusal_reaches_a_client_that_is_still_sending() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = listener.local_addr().unwrap();
        start(listener, Arc::new(Echo)).unwrap();
        let mut stream = TcpStream::connect(address).unwrap();
        stream
            .write_all(b"POST /no HTTP/1.1\r\nContent-Length: 20000\r\n\r\n")
            .unwrap();
        stream.write_all(&[b'x'; 20_000]).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        assert!(answer.starts_with("HTTP/1.1 404 "), "{answer}");
    }
}
