//! Passes MCP messages between HTTP requests and one official MCP server over stdio.
//!
//! This is the Streamable HTTP transport without its optional parts: no sessions and no event
//! streams, because free Cloudflare tunnels do not deliver those. All HTTP clients share one
//! server, so every request gets a new ID on its way through.

use super::server::{Head, Response, Service};
use super::settings::CustomImages;
use crate::keys::secret::Secret;
use crate::package::CLIENT;
use crate::text::t;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender, SyncSender, TrySendError};
use std::sync::{Mutex, MutexGuard, PoisonError, RwLock};
use std::thread;
use std::time::{Duration, Instant};

/// The official tools a URL may offer. A tool that is not listed here is hidden and refused,
/// so a new one stays out until someone has checked it. Left out on purpose:
///
/// - `upload-to-vault` reads any file on this computer that the user can read.
/// - `exec-in-instance` is a root shell in the user's containers.
pub const TOOLS: [&str; 25] = [
    "list-gpus",
    "list-available-nodes",
    "list-templates",
    "get-deploy-options",
    "list-overseas-gpus",
    "get-overseas-quote",
    "list-instances",
    "get-instance-status",
    "get-instance-resources",
    "get-instance-logs",
    "get-instance-events",
    "get-instance-metrics",
    "create-instance",
    "stop-instance",
    "delete-instance",
    "delete-stopped-instances",
    "restart-instance",
    "restart-container",
    "switch-instance-image",
    "set-instance-auto-stop",
    "rename-instance",
    "list-vault",
    "get-vault-stats",
    "download-model-to-vault",
    "list-vault-downloads",
];

/// The protocol versions of the bundled server.
const VERSIONS: [&str; 5] = [
    "2025-11-25",
    "2025-06-18",
    "2025-03-26",
    "2024-11-05",
    "2024-10-07",
];

/// ChatGPT gives up after about 60 seconds and Cloudflare after 125.
const ANSWER_LIMIT: Duration = Duration::from_secs(50);
/// Version 2025-03-26 allows several messages in one request.
const MAX_BATCH: usize = 20;

const PARSE_ERROR: i64 = -32_700;
const INVALID_REQUEST: i64 = -32_600;
const METHOD_NOT_FOUND: i64 = -32_601;
const INVALID_PARAMS: i64 = -32_602;
const INTERNAL_ERROR: i64 = -32_603;
/// What the official SDK uses for problems of the transport.
const TRANSPORT_ERROR: i64 = -32_000;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, PartialEq, Eq)]
pub enum CallError {
    /// No answer yet. The server may still be working on it.
    TimedOut,
    /// The server has ended.
    Gone,
    /// The server does not even read its input any more, so the request was not sent.
    Busy,
}

/// Requests that may wait for the server to read them.
const MAX_QUEUE: usize = 64;

/// The one official server.
pub struct Bridge {
    /// Lines for the server's input. A thread writes them, because a server that hangs would
    /// otherwise hold up everyone who has something to send, and the end of this process.
    input: Mutex<Option<SyncSender<Vec<u8>>>>,
    /// Who waits for which answer. `None` once the server has ended.
    waiting: Mutex<Option<HashMap<u64, Sender<Value>>>>,
    next: AtomicU64,
}

impl Bridge {
    pub fn new(mut input: impl Write + Send + 'static) -> Self {
        let (sender, lines) = mpsc::sync_channel::<Vec<u8>>(MAX_QUEUE);
        let writer = thread::Builder::new()
            .name("MCP input".into())
            .spawn(move || {
                for line in lines {
                    if input.write_all(&line).and_then(|()| input.flush()).is_err() {
                        return;
                    }
                }
            });
        Self {
            input: Mutex::new(writer.is_ok().then_some(sender)),
            waiting: Mutex::new(Some(HashMap::new())),
            next: AtomicU64::new(1),
        }
    }

    fn send(&self, message: &Value) -> Result<(), CallError> {
        let mut line = message.to_string().into_bytes();
        line.push(b'\n');
        match lock(&self.input).as_ref() {
            Some(input) => input.try_send(line).map_err(|problem| match problem {
                TrySendError::Full(_) => CallError::Busy,
                TrySendError::Disconnected(_) => CallError::Gone,
            }),
            None => Err(CallError::Gone),
        }
    }

    /// Closes the server's input, which ends it.
    pub fn close(&self) {
        lock(&self.input).take();
    }

    /// Hands out the server's answers until it ends.
    pub fn pump(&self, mut output: impl BufRead) {
        let mut line = Vec::new();
        while matches!(output.read_until(b'\n', &mut line), Ok(count) if count > 0) {
            if let Ok(message) = serde_json::from_slice::<Value>(&line) {
                self.receive(message);
            }
            line.clear();
        }
        // Drops the senders, so everyone who still waits learns that it is over.
        lock(&self.waiting).take();
    }

    fn receive(&self, message: Value) {
        if message.get("method").is_some() {
            // A request to the client. Clients behind HTTP cannot be asked anything, and the
            // server was told so when it was initialized.
            if let Some(id) = message.get("id") {
                let refusal = error(id.clone(), METHOD_NOT_FOUND, "Method not found");
                let _ = self.send(&refusal);
            }
            return;
        }
        let Some(id) = message["id"].as_u64() else {
            return;
        };
        let sender = lock(&self.waiting)
            .as_mut()
            .and_then(|waiting| waiting.remove(&id));
        if let Some(sender) = sender {
            let _ = sender.send(message);
        }
    }

    /// Sends a request and returns the whole answer, which carries the bridge's own ID.
    pub fn call(&self, method: &str, params: Value, limit: Duration) -> Result<Value, CallError> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (sender, receiver) = mpsc::channel();
        lock(&self.waiting)
            .as_mut()
            .ok_or(CallError::Gone)?
            .insert(id, sender);
        let request = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        let answer = match self.send(&request) {
            Ok(()) => receiver
                .recv_timeout(limit)
                .map_err(|problem| match problem {
                    RecvTimeoutError::Timeout => CallError::TimedOut,
                    RecvTimeoutError::Disconnected => CallError::Gone,
                }),
            Err(problem) => Err(problem),
        };
        if answer.is_err() {
            if let Some(waiting) = lock(&self.waiting).as_mut() {
                waiting.remove(&id);
            }
        }
        answer
    }

    /// The handshake that tells whether the server works.
    pub fn initialize(&self, limit: Duration) -> Result<(), CallError> {
        let params = json!({
            "protocolVersion": VERSIONS[0],
            "capabilities": {},
            "clientInfo": { "name": CLIENT, "version": env!("CARGO_PKG_VERSION") },
        });
        let answer = self.call("initialize", params, limit)?;
        if answer["result"]["protocolVersion"].is_string() {
            let ready = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
            self.send(&ready)
        } else {
            Err(CallError::Gone)
        }
    }
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// An error of the transport, which belongs to no message.
fn transport_error(status: u16, code: i64, message: &str) -> Response {
    let body = json!({ "jsonrpc": "2.0", "error": { "code": code, "message": message } });
    Response::json(status, &body)
}

/// What happens on the URL, for the log.
pub type Journal = dyn Fn(&str) + Send + Sync;

/// Answers the HTTP requests of web access.
pub struct Mcp {
    bridge: std::sync::Arc<Bridge>,
    /// `/mcp/<secret>`.
    path: RwLock<Secret>,
    custom_images: CustomImages,
    /// Answers a request that only this process can have sent, to see whether the public
    /// address leads here.
    probe: String,
    limit: Duration,
    journal: Box<Journal>,
}

/// Compares without telling through its timing how much of the text was right.
fn same(left: &str, right: &str) -> bool {
    left.len() == right.len()
        && left
            .bytes()
            .zip(right.bytes())
            .fold(0, |different, (left, right)| different | (left ^ right))
            == 0
}

/// The official server puts `instanceId` into the path of an API request. Before 1.4.1 it did
/// so unchecked, and `../` and `?` let a harmless tool reach any other part of the GPUtw API.
/// This check stays as a second barrier.
fn has_safe_ids(arguments: Option<&Value>) -> bool {
    let Some(id) = arguments.and_then(|arguments| arguments.get("instanceId")) else {
        return true;
    };
    id.as_str().is_some_and(|id| {
        (1..=128).contains(&id.len())
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    })
}

/// The answer to a call that may not go on, in words for the assistant.
fn refusal(id: &Value, text: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": { "content": [{ "type": "text", "text": text }], "isError": true },
    })
}

/// Why `tool` may not get these arguments: what to log and what to answer. Looks at whether
/// a field is there, not at its value, so an odd value does not slip through.
fn refused_image(
    choice: CustomImages,
    tool: &str,
    arguments: Option<&Value>,
) -> Option<(&'static str, &'static str)> {
    let image = arguments?.get("customImage")?;
    if !choice.allow(tool) {
        Some(("customImage", t().web_custom_image_refused))
    } else if image.get("registryAuth").is_some() {
        Some(("registryAuth", t().web_registry_auth_refused))
    } else {
        None
    }
}

/// Takes what `refused_image` would refuse out of the description of a tool, so that the
/// assistant does not try it. The refusal is what protects.
fn hide_refused(choice: CustomImages, tool: &mut Value) {
    let allowed = tool["name"].as_str().is_some_and(|name| choice.allow(name));
    let Some(fields) = tool
        .pointer_mut("/inputSchema/properties")
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    let Some(image) = fields.get_mut("customImage") else {
        return;
    };
    let note = if allowed {
        if let Some(fields) = image.get_mut("properties").and_then(Value::as_object_mut) {
            fields.remove("registryAuth");
        }
        " Over this URL, customImage works with public images only: registryAuth is refused."
    } else {
        fields.remove("customImage");
        " Over this URL, customImage is turned off: use templateId or template."
    };
    if let Some(Value::String(description)) = tool.get_mut("description") {
        description.push_str(note);
    }
}

fn path_for(secret: &Secret) -> Secret {
    Secret::new(format!("/mcp/{}", secret.expose())).expect("a path")
}

/// Where `probe` is answered.
pub fn probe_path(probe: &str) -> String {
    format!("/gputw-mcp-check/{probe}")
}

/// Whether `host`, a `Host` header or the host of an origin, is this computer.
fn is_loopback(host: &str) -> bool {
    let name = match host.strip_prefix('[') {
        Some(rest) => rest.split(']').next().unwrap_or_default(),
        None => host.split(':').next().unwrap_or_default(),
    };
    matches!(name, "127.0.0.1" | "::1") || name.eq_ignore_ascii_case("localhost")
}

impl Mcp {
    pub fn new(
        bridge: std::sync::Arc<Bridge>,
        secret: &Secret,
        custom_images: CustomImages,
        probe: String,
        journal: Box<Journal>,
    ) -> Self {
        Self {
            bridge,
            path: RwLock::new(path_for(secret)),
            custom_images,
            probe,
            limit: ANSWER_LIMIT,
            journal,
        }
    }

    /// From now on, only URLs with `secret` work.
    pub fn renew(&self, secret: &Secret) {
        *self.path.write().unwrap_or_else(PoisonError::into_inner) = path_for(secret);
    }

    fn is_probe(&self, head: &Head) -> bool {
        head.method == "GET" && head.path == probe_path(&self.probe)
    }

    fn post(&self, head: &Head, body: &[u8]) -> Response {
        let Ok(message) = serde_json::from_slice::<Value>(body) else {
            return transport_error(400, PARSE_ERROR, "Parse error");
        };
        // A newer client asks with its own version first and falls back after this answer.
        // `initialize` negotiates the version itself.
        let version = head.header("mcp-protocol-version");
        if message["method"] != "initialize" {
            if let Some(version) = version.filter(|version| !VERSIONS.contains(version)) {
                let shown: String = version.chars().take(40).collect();
                let message = format!(
                    "Bad Request: Unsupported protocol version: {shown} (supported versions: {})",
                    VERSIONS.join(", ")
                );
                return transport_error(400, TRANSPORT_ERROR, &message);
            }
        }
        let deadline = Instant::now() + self.limit;
        let answer = match message {
            Value::Array(messages) => {
                if messages.is_empty() || messages.len() > MAX_BATCH {
                    return transport_error(400, INVALID_REQUEST, "Invalid batch size");
                }
                let answers: Vec<Value> = messages
                    .into_iter()
                    .filter_map(|message| self.message(message, deadline))
                    .collect();
                (!answers.is_empty()).then_some(Value::Array(answers))
            }
            Value::Object(_) => self.message(message, deadline),
            _ => return transport_error(400, INVALID_REQUEST, "Invalid request"),
        };
        match answer {
            // An ID that cannot be repeated makes the whole request invalid.
            Some(answer) if answer["id"].is_null() && answer.is_object() => {
                transport_error(400, INVALID_REQUEST, "Invalid request")
            }
            Some(answer) => Response::json(200, &answer),
            None => Response::empty(202),
        }
    }

    /// `None` for anything that is not a request. Notifications carry nothing the shared
    /// server needs, and the IDs in them are the client's own.
    fn message(&self, mut message: Value, deadline: Instant) -> Option<Value> {
        let Some(fields) = message.as_object_mut() else {
            return Some(error(Value::Null, INVALID_REQUEST, "Invalid request"));
        };
        let method = fields.remove("method");
        let id = fields.remove("id");
        let (method, id) = match (method, id) {
            (Some(Value::String(method)), Some(id)) if id.is_string() || id.is_number() => {
                (method, id)
            }
            (Some(Value::String(_)), None) => return None,
            // An answer to a question the server never asked.
            (None, Some(_)) if fields.contains_key("result") || fields.contains_key("error") => {
                return None
            }
            _ => return Some(error(Value::Null, INVALID_REQUEST, "Invalid request")),
        };
        let params = match fields.remove("params") {
            None => Map::new(),
            Some(Value::Object(params)) => params,
            Some(_) => return Some(error(id, INVALID_PARAMS, "Invalid params")),
        };
        Some(self.request(&method, id, params, deadline))
    }

    fn request(
        &self,
        method: &str,
        id: Value,
        mut params: Map<String, Value>,
        deadline: Instant,
    ) -> Value {
        // It asks for things that cannot be delivered here, such as progress. The official
        // server also gives no answer at all when something in it is invalid.
        params.remove("_meta");
        match method {
            "ping" => return json!({ "jsonrpc": "2.0", "id": id, "result": {} }),
            "initialize" => {
                // Nothing the server could ask of this client would reach it.
                params.insert("capabilities".to_owned(), json!({}));
                (self.journal)("initialize");
            }
            "tools/list" => {}
            "tools/call" => {
                let Some(tool) = params
                    .get("name")
                    .and_then(Value::as_str)
                    .and_then(|name| TOOLS.into_iter().find(|tool| *tool == name))
                else {
                    (self.journal)("tools/call refused");
                    return error(id, INVALID_PARAMS, "This tool is not available over a URL");
                };
                if !has_safe_ids(params.get("arguments")) {
                    (self.journal)(&format!("tools/call {tool} refused: instanceId"));
                    return error(id, INVALID_PARAMS, "Invalid instanceId");
                }
                let refused = refused_image(self.custom_images, tool, params.get("arguments"));
                if let Some((field, text)) = refused {
                    (self.journal)(&format!("tools/call {tool} refused: {field}"));
                    return refusal(&id, text);
                }
                (self.journal)(&format!("tools/call {tool}"));
            }
            _ => return error(id, METHOD_NOT_FOUND, "Method not found"),
        }
        let left = deadline.saturating_duration_since(Instant::now());
        let mut answer = match self.bridge.call(method, Value::Object(params), left) {
            Ok(answer) => answer,
            // The assistant reads this. An error of the protocol would make it try again.
            Err(CallError::TimedOut) if method == "tools/call" => {
                refusal(&id, t().web_still_running)
            }
            Err(CallError::TimedOut) => return error(id, INTERNAL_ERROR, "Timed out"),
            Err(CallError::Busy) => {
                return error(
                    id,
                    INTERNAL_ERROR,
                    "The GPUtw MCP server is busy; try again",
                )
            }
            Err(CallError::Gone) => {
                return error(id, INTERNAL_ERROR, "The GPUtw MCP server has stopped")
            }
        };
        if method == "tools/list" {
            if let Some(Value::Array(tools)) = answer.pointer_mut("/result/tools") {
                tools.retain(|tool| TOOLS.iter().any(|allowed| tool["name"] == *allowed));
                for tool in tools {
                    hide_refused(self.custom_images, tool);
                }
            }
        }
        answer["id"] = id;
        answer
    }
}

impl Service for Mcp {
    fn authorize(&self, head: &Head) -> Result<(), Response> {
        if self.is_probe(head) {
            return Ok(());
        }
        let known = {
            let path = self.path.read().unwrap_or_else(PoisonError::into_inner);
            same(&head.path, path.expose())
        };
        // Also for `/.well-known/…`: that is how clients learn that there is no OAuth here.
        if !known {
            return Err(Response::empty(404));
        }
        // A website in a browser on this computer has no business here, even if it somehow
        // knew the secret. Through a tunnel, the secret alone decides, because AI services
        // do not document the origins they send.
        let local = head.header("host").is_some_and(is_loopback);
        let foreign = head.header("origin").is_some_and(|origin| {
            let host = origin.split_once("://").map(|(_, host)| host);
            !host.is_some_and(is_loopback)
        });
        if local && foreign {
            return Err(transport_error(
                403,
                TRANSPORT_ERROR,
                "Invalid Origin header",
            ));
        }
        if head.method != "POST" {
            return Err(
                transport_error(405, TRANSPORT_ERROR, "Method not allowed.").with("Allow", "POST")
            );
        }
        let json = head.header("content-type").is_some_and(|value| {
            let kind = value.split(';').next().unwrap_or_default();
            kind.trim().eq_ignore_ascii_case("application/json")
        });
        if !json {
            return Err(transport_error(
                415,
                TRANSPORT_ERROR,
                "Unsupported Media Type: Content-Type must be application/json",
            ));
        }
        Ok(())
    }

    fn answer(&self, head: &Head, body: &[u8]) -> Response {
        if self.is_probe(head) {
            return Response::json(200, &json!({ "check": self.probe }));
        }
        self.post(head, body)
    }
}

#[cfg(test)]
mod tests {
    use super::super::server::testing::head;
    use super::*;
    use std::io::{self, pipe, BufReader};
    use std::sync::Arc;

    const SECRET: &str = "s3cret";
    const JSON: (&str, &str) = ("content-type", "application/json");

    /// A server that answers every request with `reply`, which may leave it unanswered.
    fn mcp(reply: impl Fn(&Value) -> Option<Value> + Send + 'static) -> Mcp {
        mcp_with(CustomImages::default(), reply)
    }

    fn mcp_with(
        custom_images: CustomImages,
        reply: impl Fn(&Value) -> Option<Value> + Send + 'static,
    ) -> Mcp {
        let (server_input, input) = pipe().unwrap();
        let (output, mut server_output) = pipe().unwrap();
        thread::spawn(move || {
            for line in BufReader::new(server_input).lines() {
                let request: Value = serde_json::from_str(&line.unwrap()).unwrap();
                if let Some(mut answer) = reply(&request) {
                    answer["jsonrpc"] = json!("2.0");
                    if answer.get("id").is_none() {
                        answer["id"] = request["id"].clone();
                    }
                    writeln!(server_output, "{answer}").unwrap();
                }
            }
        });
        let bridge = Arc::new(Bridge::new(input));
        let pump = Arc::clone(&bridge);
        thread::spawn(move || pump.pump(BufReader::new(output)));
        let secret = Secret::new(SECRET.into()).unwrap();
        let mut mcp = Mcp::new(
            bridge,
            &secret,
            custom_images,
            "nonce".into(),
            Box::new(|_| {}),
        );
        mcp.limit = Duration::from_secs(5);
        mcp
    }

    fn echo() -> Mcp {
        mcp(|request| Some(json!({ "result": { "seen": request } })))
    }

    fn post(mcp: &Mcp, headers: &[(&str, &str)], body: &Value) -> (u16, Value) {
        let mut all = vec![JSON];
        all.extend_from_slice(headers);
        let head = head("POST", "/mcp/s3cret", &all);
        let response = match mcp.authorize(&head) {
            Ok(()) => mcp.answer(&head, body.to_string().as_bytes()),
            Err(response) => response,
        };
        let body = serde_json::from_slice(&response.body).unwrap_or(Value::Null);
        (response.status, body)
    }

    #[test]
    fn only_the_exact_secret_path_is_known() {
        let mcp = echo();
        let status = |method: &str, path: &str| {
            mcp.authorize(&head(method, path, &[JSON]))
                .err()
                .map(|response| response.status)
        };
        assert_eq!(status("POST", "/mcp/s3cret"), None);
        for path in [
            "/",
            "/mcp",
            "/mcp/",
            "/mcp/s3cre",
            "/mcp/s3cret/",
            "/mcp/S3cret",
            "/mcp/s3crets",
            "/.well-known/oauth-protected-resource/mcp/s3cret",
            "/.well-known/oauth-authorization-server",
            "/gputw-mcp-check/other",
        ] {
            assert_eq!(status("POST", path), Some(404), "{path}");
            assert_eq!(status("GET", path), Some(404), "{path}");
        }
        assert_eq!(status("GET", "/mcp/s3cret"), Some(405));
        assert_eq!(status("DELETE", "/mcp/s3cret"), Some(405));

        mcp.renew(&Secret::new("other".into()).unwrap());
        assert_eq!(status("POST", "/mcp/s3cret"), Some(404));
        assert_eq!(status("POST", "/mcp/other"), None);
    }

    #[test]
    fn the_probe_needs_no_secret_and_tells_nothing_else() {
        let mcp = echo();
        let probe = head("GET", &probe_path("nonce"), &[]);
        assert!(mcp.authorize(&probe).is_ok());
        assert_eq!(mcp.answer(&probe, b"").body, br#"{"check":"nonce"}"#);
        assert!(mcp
            .authorize(&head("POST", &probe_path("nonce"), &[JSON]))
            .is_err());
    }

    #[test]
    fn websites_cannot_reach_the_local_address() {
        let mcp = echo();
        let status = |host: &str, origin: &str| {
            let head = head(
                "POST",
                "/mcp/s3cret",
                &[JSON, ("host", host), ("origin", origin)],
            );
            mcp.authorize(&head).err().map(|response| response.status)
        };
        for origin in ["https://evil.test", "null", "http://localhost.evil.test"] {
            assert_eq!(status("127.0.0.1:47820", origin), Some(403), "{origin}");
            assert_eq!(status("localhost:47820", origin), Some(403), "{origin}");
        }
        assert_eq!(status("127.0.0.1:47820", "http://localhost:6274"), None);
        assert_eq!(status("[::1]:47820", "http://[::1]:6274"), None);
        // Which origins AI services send is not documented.
        assert_eq!(status("mcp.example.com", "https://claude.ai"), None);
    }

    #[test]
    fn only_json_is_accepted() {
        let mcp = echo();
        for (kind, expected) in [
            ("application/json; charset=utf-8", None),
            ("text/plain; a=application/json", Some(415)),
            ("application/x-www-form-urlencoded", Some(415)),
        ] {
            let head = head("POST", "/mcp/s3cret", &[("content-type", kind)]);
            let status = mcp.authorize(&head).err().map(|response| response.status);
            assert_eq!(status, expected, "{kind}");
        }
    }

    #[test]
    fn requests_travel_under_an_id_of_their_own() {
        let mcp = echo();
        for id in [json!(0), json!("0"), json!(0)] {
            let request = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {
                "name": "list-gpus", "arguments": {"a": 1}, "_meta": {"progressToken": 7, "x": 1},
            }});
            let (status, answer) = post(&mcp, &[], &request);
            assert_eq!((status, &answer["id"]), (200, &id));
            let seen = &answer["result"]["seen"];
            assert!(seen["id"].as_u64().unwrap() > 0);
            assert_eq!(
                seen["params"],
                json!({"name": "list-gpus", "arguments": {"a": 1}})
            );
        }
    }

    #[test]
    fn a_slow_call_holds_up_nobody_and_must_not_be_repeated() {
        let call = |n: u64| {
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": "list-gpus", "arguments": {"n": n}}})
        };
        // Call 1 never gets an answer.
        let mcp = mcp(|request| {
            let n = &request["params"]["arguments"]["n"];
            (*n != json!(1)).then(|| json!({"result": {"n": n}}))
        });
        let mcp = Mcp {
            limit: Duration::from_millis(600),
            ..mcp
        };
        thread::scope(|scope| {
            let slow = scope.spawn(|| post(&mcp, &[], &call(1)));
            thread::sleep(Duration::from_millis(100));
            assert_eq!(post(&mcp, &[], &call(2)).1["result"]["n"], 2);
            assert!(!slow.is_finished());
            let (status, answer) = slow.join().unwrap();
            assert_eq!((status, &answer["id"]), (200, &json!(1)));
            assert_eq!(answer["result"]["isError"], true);
            let told = &answer["result"]["content"][0]["text"];
            assert_eq!(told, t().web_still_running);
        });
    }

    #[test]
    fn dangerous_and_unknown_tools_are_hidden_and_refused() {
        let mcp = mcp(|_| {
            Some(json!({"result": {"tools": [
                {"name": "list-gpus"}, {"name": "upload-to-vault"}, {"name": "exec-in-instance"},
                {"name": "brand-new-tool"}, {"name": "stop-instance"},
            ]}}))
        });
        let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
        let (_, answer) = post(&mcp, &[], &list);
        assert_eq!(
            answer["result"]["tools"],
            json!([{"name": "list-gpus"}, {"name": "stop-instance"}])
        );
        for name in [
            json!("upload-to-vault"),
            json!("exec-in-instance"),
            json!("new"),
            json!(1),
        ] {
            let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": name, "arguments": {}}});
            let (status, answer) = post(&mcp, &[], &call);
            assert_eq!(
                (status, &answer["error"]["code"]),
                (200, &json!(INVALID_PARAMS))
            );
            // In a batch, too.
            let (_, answers) = post(&mcp, &[], &json!([call]));
            assert_eq!(answers[0]["error"]["code"], INVALID_PARAMS);
        }
    }

    #[test]
    fn an_instance_id_cannot_lead_to_other_parts_of_the_api() {
        let mcp = echo();
        let call = |name: &str, id: Value| {
            let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": name, "arguments": {"instanceId": id}}});
            post(&mcp, &[], &call).1["error"]["code"].as_i64()
        };
        for tool in ["get-instance-status", "restart-instance", "rename-instance"] {
            for id in [
                "../api-keys?",
                "..\\x#",
                "%2e%2e/x",
                "a/b",
                "a?b",
                "a#b",
                "..",
                ".",
                "",
                "a b",
                "\u{ff0e}",
            ] {
                assert_eq!(call(tool, json!(id)), Some(INVALID_PARAMS), "{tool} {id}");
            }
            for id in [json!(null), json!(1), json!(["a"]), json!("a".repeat(129))] {
                assert_eq!(call(tool, id.clone()), Some(INVALID_PARAMS), "{tool} {id}");
            }
            assert_eq!(
                call(tool, json!("eb33117c-c69a-4d1c-9cf6-ec11a61b4465")),
                None
            );
        }
    }

    #[test]
    fn custom_images_need_the_users_choice() {
        let plain = json!({"dockerImage": "a/b:1", "args": ["sh"]});
        let private = json!({"dockerImage": "a/b:1", "registryAuth": {"username": "u"}});
        for (choice, create, switch) in [
            (CustomImages::Disabled, false, false),
            (CustomImages::CreateOnly, true, false),
            (CustomImages::CreateAndSwitch, true, true),
        ] {
            let mcp = mcp_with(choice, |request| {
                Some(json!({ "result": { "seen": request } }))
            });
            // `None` when the official server never saw the call.
            let call = |tool: &str, arguments: Value| {
                let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                    "params": {"name": tool, "arguments": arguments}});
                let (_, answer) = post(&mcp, &[], &call);
                assert_eq!(post(&mcp, &[], &json!([call])).1[0]["id"], 1);
                assert_eq!(answer["id"], 1);
                let seen = answer.pointer("/result/seen/params/arguments").cloned();
                let text = answer["result"]["content"][0]["text"].clone();
                assert_eq!(answer["result"]["isError"] == true, seen.is_none());
                seen.ok_or(text)
            };
            let off = Err(json!(t().web_custom_image_refused));
            for (tool, allowed) in [
                ("create-instance", create),
                ("switch-instance-image", switch),
                ("restart-instance", false),
            ] {
                for image in [&plain, &private, &json!({}), &json!(null), &json!("a/b:1")] {
                    let arguments = json!({ "customImage": image });
                    let expected = if !allowed {
                        off.clone()
                    } else if image.get("registryAuth").is_some() {
                        Err(json!(t().web_registry_auth_refused))
                    } else {
                        Ok(arguments.clone())
                    };
                    assert_eq!(call(tool, arguments), expected, "{choice:?} {tool} {image}");
                }
                let template = json!({"templateId": "pytorch"});
                assert_eq!(call(tool, template.clone()), Ok(template), "{tool}");
            }
        }
    }

    #[test]
    fn the_tool_list_leaves_out_what_would_be_refused() {
        let listed = |choice: CustomImages| {
            let mcp = mcp_with(choice, |_| {
                let schema = json!({"type": "object", "properties": {
                    "templateId": {"type": "string"},
                    "customImage": {"type": "object", "properties": {
                        "dockerImage": {"type": "string"}, "registryAuth": {"type": "object"},
                    }},
                }});
                Some(json!({"result": {"tools": [
                    {"name": "create-instance", "description": "A.", "inputSchema": schema},
                    {"name": "switch-instance-image", "description": "B.", "inputSchema": schema},
                    {"name": "list-gpus", "description": "C."},
                ]}}))
            });
            let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
            let tools = post(&mcp, &[], &list).1["result"]["tools"].take();
            assert_eq!(tools[2], json!({"name": "list-gpus", "description": "C."}));
            [0, 1].map(|index| {
                let tool = &tools[index];
                let fields = &tool["inputSchema"]["properties"];
                assert!(fields["templateId"].is_object());
                assert!(!tool.to_string().contains(r#""registryAuth":"#));
                let offered = fields.get("customImage").is_some();
                let said = tool["description"].as_str().unwrap().contains("turned off");
                assert_ne!(offered, said, "{tool}");
                offered
            })
        };
        assert_eq!(listed(CustomImages::Disabled), [false, false]);
        assert_eq!(listed(CustomImages::CreateOnly), [true, false]);
        assert_eq!(listed(CustomImages::CreateAndSwitch), [true, true]);
    }

    #[test]
    fn an_error_for_the_tool_list_stays_an_error() {
        let mcp = mcp(|_| Some(json!({"error": {"code": -32603, "message": "x"}})));
        let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
        let (_, answer) = post(&mcp, &[], &list);
        assert!(
            answer.get("result").is_none() && answer["error"].is_object(),
            "{answer}"
        );
    }

    #[test]
    fn a_server_that_does_not_read_holds_nobody_up() {
        let (_unread, input) = pipe().unwrap();
        let bridge = Bridge::new(input);
        let large = json!({"text": "x".repeat(200_000)});
        let begun = Instant::now();
        let mut last = CallError::TimedOut;
        for _ in 0..MAX_QUEUE + 5 {
            last = bridge
                .call("tools/call", large.clone(), Duration::from_millis(1))
                .unwrap_err();
        }
        assert_eq!(last, CallError::Busy);
        bridge.close();
        assert!(begun.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn capabilities_of_the_client_are_not_announced() {
        let (_, answer) = post(
            &echo(),
            &[("mcp-protocol-version", "2099-01-01")],
            &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
                "protocolVersion": "2099-01-01", "capabilities": {"sampling": {}},
            }}),
        );
        let seen = &answer["result"]["seen"]["params"];
        assert_eq!(seen["capabilities"], json!({}));
        assert_eq!(seen["protocolVersion"], "2099-01-01");
    }

    #[test]
    fn newer_clients_are_told_to_fall_back_at_once() {
        let mcp = echo();
        let discover = json!({"jsonrpc": "2.0", "id": 1, "method": "server/discover"});
        let (status, answer) = post(&mcp, &[("mcp-protocol-version", "2026-07-28")], &discover);
        assert_eq!(
            (status, &answer["error"]["code"]),
            (400, &json!(TRANSPORT_ERROR))
        );
        assert!(answer.get("id").is_none());
        let (status, answer) = post(&mcp, &[], &discover);
        assert_eq!(
            (status, &answer["error"]["code"]),
            (200, &json!(METHOD_NOT_FOUND))
        );
        let ping = json!({"jsonrpc": "2.0", "id": "p", "method": "ping"});
        assert_eq!(
            post(&mcp, &[("mcp-protocol-version", "2025-06-18")], &ping),
            (200, json!({"jsonrpc": "2.0", "id": "p", "result": {}}))
        );
    }

    #[test]
    fn messages_that_need_no_answer_are_accepted() {
        let mcp = echo();
        let ready = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        let cancel = json!({"jsonrpc": "2.0", "method": "notifications/cancelled",
            "params": {"requestId": 1}});
        let answer = json!({"jsonrpc": "2.0", "id": 5, "result": {}});
        for body in [ready.clone(), cancel, answer, json!([ready])] {
            assert_eq!(post(&mcp, &[], &body), (202, Value::Null), "{body}");
        }
    }

    #[test]
    fn invalid_messages_are_refused() {
        let mcp = echo();
        let head = head("POST", "/mcp/s3cret", &[JSON]);
        assert_eq!(mcp.answer(&head, b"{").status, 400);
        for body in [
            json!(1),
            json!([]),
            json!({}),
            json!({"id": null, "method": "ping"}),
            json!({"id": [1], "method": "ping"}),
            json!({"id": 1, "method": 2}),
            Value::Array(vec![json!({"id": 1, "method": "ping"}); MAX_BATCH + 1]),
        ] {
            assert_eq!(post(&mcp, &[], &body).0, 400, "{body}");
        }
        let (status, answer) = post(&mcp, &[], &json!({"id": 1, "method": "ping", "params": []}));
        assert_eq!(
            (status, &answer["error"]["code"]),
            (200, &json!(INVALID_PARAMS))
        );
    }

    #[test]
    fn requests_of_the_server_are_declined() {
        let (sender, asked) = mpsc::channel();
        let mcp = mcp(move |message| {
            if message.get("method").is_some() {
                return Some(json!({"id": 99, "method": "roots/list"}));
            }
            sender.send(message.clone()).unwrap();
            None
        });
        let mcp = Mcp {
            limit: Duration::from_millis(100),
            ..mcp
        };
        post(&mcp, &[], &json!({"id": 1, "method": "tools/list"}));
        let declined = asked.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(
            (&declined["id"], &declined["error"]["code"]),
            (&json!(99), &json!(METHOD_NOT_FOUND))
        );
    }

    #[test]
    fn an_ended_server_fails_requests_at_once() {
        let (_, input) = pipe().unwrap();
        let bridge = Arc::new(Bridge::new(input));
        bridge.pump(io::empty());
        let begun = Instant::now();
        let result = bridge.call("tools/list", json!({}), Duration::from_secs(60));
        assert_eq!(result, Err(CallError::Gone));
        assert!(begun.elapsed() < Duration::from_secs(5));
    }
}
