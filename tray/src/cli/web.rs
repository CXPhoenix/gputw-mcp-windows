//! `web …`: web access without the manager window.

use super::keys::{extra_argument, key_name, no_positional};
use super::{parse, usage, Context, Exit, Failure, Report};
use crate::text::{fill, t};
use crate::web::cloudflared::{self, Pin};
use crate::web::control;
use crate::web::secrets;
use crate::web::settings::{parse_hostname, parse_port, CustomImages, Mode, Protocol, Settings};
use crate::web::state::{self, Phase, Status};
use crate::web::Ended;
use serde_json::{json, Value};
use std::sync::atomic::AtomicBool;
use std::thread;
use std::time::{Duration, Instant};

/// Longer than the host waits for its first connection.
const START_LIMIT: Duration = Duration::from_secs(150);
/// How long a connected tunnel gets until its URL works.
const CHECK_LIMIT: Duration = Duration::from_secs(75);

pub fn run(args: &[String], cx: &mut Context) -> Result<Report, Failure> {
    let Some((command, rest)) = args.split_first() else {
        return Err(Failure::usage(usage()));
    };
    if command == "token" {
        return token(rest, cx);
    }
    if command == "set" {
        return set(rest, cx);
    }
    no_positional(&parse(rest, &[], &[])?)?;
    match command.as_str() {
        "status" => status(cx),
        "start" => start(cx),
        "stop" => stop(),
        "url" => url(cx),
        "renew" => renew(cx),
        "download" => download(),
        _ => Err(Failure::usage(usage())),
    }
}

fn load(cx: &Context) -> Result<Settings, Failure> {
    Settings::load(cx.dir).map_err(Failure::io)
}

fn ended(reason: Ended) -> Failure {
    Failure::error(reason.as_str(), reason.message())
}

/// Never contains the secret part of the URL. `web url` is the one command that shows it.
fn describe(status: Option<&Status>, cx: &Context) -> Result<(Value, String), Failure> {
    let text = t();
    let settings = load(cx)?;
    let secret = secrets::existing_url_secret(cx.web_vault).map_err(Failure::io)?;
    let masked = status
        .zip(secret.as_ref())
        .and_then(|(status, secret)| status.masked_url(secret));
    let state = status.map_or("off", |status| status.phase.as_str());
    let json = json!({
        "state": state,
        "mode": status.map(|status| status.mode.as_str()),
        // A temporary URL can use another port than the settings.
        "port": status.map(|status| status.port),
        "url": masked,
        "urlIsTemporary": status.is_some_and(|status| status.mode == Mode::Temporary),
        "settings": settings.to_json(),
        "tunnelToken": secrets::tunnel_token(cx.web_vault).map_err(Failure::io)?.is_some(),
        "cloudflared": cloudflared::is_present(),
    });
    let mut lines = vec![state::status_text(status)];
    if let Some(url) = masked {
        lines.push(url);
        lines.push(text.cli_web_url_hint.to_owned());
    }
    Ok((json, lines.join("\n")))
}

fn with_reminder(report: Report, status: Option<&Status>) -> Report {
    match status {
        Some(status) if status.mode == Mode::Temporary && status.origin.is_some() => {
            report.warn(t().web_temporary_warning)
        }
        _ => report,
    }
}

fn status(cx: &Context) -> Result<Report, Failure> {
    let status = state::current();
    let (json, text) = describe(status.as_ref(), cx)?;
    Ok(with_reminder(Report::new(json, text), status.as_ref()))
}

fn start(cx: &Context) -> Result<Report, Failure> {
    let settings = load(cx)?;
    if control::is_running().map_err(Failure::io)? {
        return Err(ended(Ended::AlreadyRunning));
    }
    if settings.mode.needs_tunnel() && !cloudflared::is_present() {
        return Err(Failure::error(
            Ended::NoCloudflared.as_str(),
            t().cli_web_needs_download,
        ));
    }
    let running = control::start(&cx.launcher).map_err(Failure::io)?;
    let begun = Instant::now();
    let mut checking = None;
    loop {
        if let Some(reason) = running.ended() {
            return Err(Failure::error(reason.as_str(), reason.explain(&settings)));
        }
        // An AI tool that is given the URL before it works can remember the failure. A fixed
        // URL may never work until something is changed in Cloudflare, so do not wait forever.
        let status = state::current();
        let phase = status.as_ref().map(|status| status.phase);
        if phase == Some(Phase::Checking) {
            checking.get_or_insert_with(Instant::now);
        }
        // A fixed tunnel can also fall back to starting.
        let done = phase == Some(Phase::Ready)
            || checking.is_some_and(|since| since.elapsed() >= CHECK_LIMIT);
        if done {
            let (json, text) = describe(status.as_ref(), cx)?;
            return Ok(with_reminder(Report::new(json, text), status.as_ref()));
        }
        if checking.is_none() && begun.elapsed() >= START_LIMIT {
            let (mut json, _) = describe(status.as_ref(), cx)?;
            json["state"] = json!(Phase::Starting.as_str());
            return Ok(Report::new(json, t().cli_web_slow).with_exit(Exit::Unreachable));
        }
        thread::sleep(Duration::from_millis(200));
    }
}

fn stop() -> Result<Report, Failure> {
    if control::stop().map_err(Failure::io)? {
        Ok(Report::new(
            json!({ "state": "off" }),
            t().web_ended_stopped,
        ))
    } else {
        Err(Failure::error("still-running", t().web_stop_failed))
    }
}

fn url(cx: &Context) -> Result<Report, Failure> {
    let secret = secrets::existing_url_secret(cx.web_vault).map_err(Failure::io)?;
    let status = state::current();
    let url = status
        .as_ref()
        .zip(secret.as_ref())
        .and_then(|(status, secret)| status.url(secret))
        .ok_or_else(|| Failure::error("no-url", t().cli_web_no_url))?;
    let report = Report::new(json!({ "url": url }), url);
    Ok(with_reminder(report, status.as_ref()))
}

fn renew(cx: &Context) -> Result<Report, Failure> {
    secrets::renew_url_secret(cx.web_vault).map_err(Failure::io)?;
    control::announce_new_secret().map_err(|error| {
        let error = error.to_string();
        let message = fill(t().cli_web_not_renewed, &[("error", &error)]);
        Failure::error("not-renewed", message)
    })?;
    Ok(Report::new(json!({ "renewed": true }), t().cli_web_renewed))
}

fn download() -> Result<Report, Failure> {
    let version = Pin::current()
        .map(|pin| pin.version.to_string())
        .unwrap_or_default();
    if cloudflared::installed().is_err() {
        cloudflared::download(&AtomicBool::new(false), &mut |_| {}).map_err(|failure| {
            let error = failure.to_string();
            Failure::error(
                "download",
                fill(t().cloudflared_failed, &[("error", &error)]),
            )
        })?;
    }
    let text = fill(t().cli_web_downloaded, &[("version", &version)]);
    Ok(Report::new(json!({ "cloudflared": version }), text))
}

fn token(args: &[String], cx: &mut Context) -> Result<Report, Failure> {
    // Before anything that repeats an argument: this one may be the token.
    if args
        .iter()
        .any(|arg| !matches!(arg.as_str(), "--stdin" | "--clear"))
    {
        return Err(Failure::usage(t().web_token_argument));
    }
    let text = t();
    if args.iter().any(|arg| arg == "--clear") {
        secrets::remove_tunnel_token(cx.web_vault).map_err(Failure::io)?;
        return Ok(Report::new(
            json!({ "tunnelToken": false }),
            text.cli_web_token_cleared,
        ));
    }
    let from_stdin = args.iter().any(|arg| arg == "--stdin");
    let pasted = match cx.prompt.tunnel_token(from_stdin) {
        Ok(Some(pasted)) => pasted,
        Ok(None) => return Err(Failure::cancelled()),
        Err(error) if error.kind() == std::io::ErrorKind::InvalidData => {
            return Err(Failure::error("invalid-token", text.web_token_invalid))
        }
        Err(error) => return Err(Failure::io(error)),
    };
    let token = secrets::parse_tunnel_token(&pasted)
        .ok_or_else(|| Failure::error("invalid-token", text.web_token_invalid))?;
    secrets::save_tunnel_token(cx.web_vault, &token).map_err(Failure::io)?;
    Ok(Report::new(
        json!({ "tunnelToken": true }),
        text.cli_web_token_saved,
    ))
}

fn set(args: &[String], cx: &Context) -> Result<Report, Failure> {
    let parsed = parse(
        args,
        &[
            "--mode",
            "--key",
            "--hostname",
            "--protocol",
            "--port",
            "--custom-images",
        ],
        &["--default-key"],
    )?;
    no_positional(&parsed)?;
    if parsed.value("--key").is_some() && parsed.switch("--default-key") {
        return Err(extra_argument("--default-key"));
    }
    fn read<T>(
        parsed: &super::Parsed,
        flag: &str,
        read: impl Fn(&str) -> Option<T>,
        target: &mut T,
    ) -> Result<(), Failure> {
        if let Some(value) = parsed.value(flag) {
            *target = read(value).ok_or_else(|| {
                let values = [("flag", flag), ("value", value)];
                Failure::usage(fill(t().cli_web_invalid, &values))
            })?;
        }
        Ok(())
    }
    // A file that cannot be read is replaced here, which is the way out of that state.
    let mut settings = Settings::load(cx.dir).unwrap_or_default();
    read(&parsed, "--mode", Mode::parse, &mut settings.mode)?;
    read(
        &parsed,
        "--protocol",
        Protocol::parse,
        &mut settings.protocol,
    )?;
    read(&parsed, "--port", parse_port, &mut settings.port)?;
    read(
        &parsed,
        "--custom-images",
        CustomImages::parse,
        &mut settings.custom_images,
    )?;
    read(
        &parsed,
        "--hostname",
        |text| parse_hostname(text).map(Some),
        &mut settings.hostname,
    )?;
    if let Some(name) = parsed.value("--key") {
        let name = key_name(name)?;
        if !cx.manager().exists(&name).map_err(Failure::io)? {
            return Err(Failure::not_found(&name));
        }
        settings.key = Some(name);
    }
    if parsed.switch("--default-key") {
        settings.key = None;
    }
    settings.save(cx.dir).map_err(Failure::io)?;
    let report = Report::new(
        json!({ "settings": settings.to_json() }),
        settings.to_json().to_string(),
    );
    Ok(if state::current().is_some() {
        report.warn(t().cli_web_restart)
    } else {
        report
    })
}

#[cfg(test)]
mod tests {
    use super::super::testing::Harness;
    use super::super::Exit;
    use crate::web::secrets::{self, testing::TOKEN};

    #[test]
    fn settings_are_stored_and_checked() {
        let mut harness = Harness::create();
        harness.add("school", "gputw_live_school1111", &[]);
        let outcome = harness.run(&[
            "web",
            "set",
            "--mode",
            "fixed",
            "--hostname",
            "https://MCP.example.com/",
            "--protocol",
            "http2",
            "--port",
            "50000",
            "--key",
            "school",
            "--custom-images",
            "create-only",
        ]);
        assert_eq!(outcome.exit, Exit::Success, "{}", outcome.stderr);
        let expected = serde_json::json!({
            "mode": "fixed", "port": 50000, "key": "school", "protocol": "http2",
            "hostname": "mcp.example.com", "customImages": "create-only",
        });
        assert_eq!(outcome.json["settings"], expected);
        assert_eq!(harness.run(&["web", "status"]).json["settings"], expected);
        let cleared = harness.run(&["web", "set", "--default-key"]);
        assert!(cleared.json["settings"]["key"].is_null());

        for (flag, value) in [
            ("--mode", "free"),
            ("--protocol", "h2mux"),
            ("--port", "80"),
            ("--hostname", "localhost"),
            ("--custom-images", "true"),
        ] {
            assert_eq!(
                harness.run(&["web", "set", flag, value]).exit,
                Exit::Usage,
                "{flag}"
            );
        }
        assert_eq!(
            harness.run(&["web", "set", "--key", "none"]).exit,
            Exit::NotFound
        );
        assert_eq!(
            harness
                .run(&["web", "set", "--key", "school", "--default-key"])
                .exit,
            Exit::Usage
        );
    }

    #[test]
    fn a_tunnel_token_is_never_an_argument_and_never_repeated() {
        let mut harness = Harness::create();
        let outcome = harness.run(&["web", "token", TOKEN]);
        assert_eq!(outcome.exit, Exit::Usage);
        assert!(!outcome.stderr.contains(TOKEN) && !outcome.json.to_string().contains(TOKEN));

        harness.prompt.secrets.push("not a token".into());
        assert_eq!(
            harness.run(&["web", "token"]).json["error"]["code"],
            "invalid-token"
        );
        assert_eq!(harness.run(&["web", "token"]).exit, Exit::Cancelled);
        harness
            .prompt
            .secrets
            .push(format!("cloudflared.exe service install {TOKEN}"));
        let outcome = harness.run(&["web", "token", "--stdin"]);
        assert_eq!(outcome.exit, Exit::Success, "{}", outcome.stderr);
        assert!(!outcome.json.to_string().contains(TOKEN));
        let saved = secrets::tunnel_token(&harness.web_vault).unwrap().unwrap();
        assert_eq!(saved.expose(), TOKEN);
        assert_eq!(harness.run(&["web", "status"]).json["tunnelToken"], true);
        harness.run(&["web", "token", "--clear"]);
        assert_eq!(harness.run(&["web", "status"]).json["tunnelToken"], false);
    }

    #[test]
    fn commands_take_no_other_arguments() {
        let mut harness = Harness::create();
        assert_eq!(harness.run(&["web"]).exit, Exit::Usage);
        assert_eq!(harness.run(&["web", "open"]).exit, Exit::Usage);
        assert_eq!(harness.run(&["web", "status", "x"]).exit, Exit::Usage);
    }
}
