//! The subcommands that talk to the running Auri.
//!
//! Each is a thin wrapper over the control protocol: it connects, asks, and
//! prints. Output without `--json` is plain sentences and lines, meant to be
//! read by a screen reader; with `--json` it is what the protocol returned.

use auri_protocol::{
    method, AutomationStatus, Client, ClientError, CommandId, CommandInfo, CommandList, ErrorKind, OutputEntry, OutputGet, OutputKind, OutputPage,
    Run, RunResult, Settled, SpeechSettled, Status, Tier, WaitSettled,
};
use clap::Subcommand;
use serde_json::{json, Value};
use std::time::Duration;

/// Exit codes of the subcommands that talk to the running Auri.
pub const EXIT_OK: u8 = 0;
pub const EXIT_FAILURE: u8 = 1;
pub const EXIT_USAGE: u8 = 2;
pub const EXIT_NOT_RUNNING: u8 = 8;
pub const EXIT_DENIED: u8 = 9;
pub const EXIT_TIMEOUT: u8 = 10;
pub const EXIT_UNAVAILABLE: u8 = 11;

#[derive(Subcommand)]
pub enum CommandAction {
    /// List every command.
    List {
        #[arg(long)]
        json: bool,
    },
    /// Describe one command.
    Describe {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// Run a command as if its key had been pressed, and print what Auri said.
    Run {
        id: String,
        /// As if the key were pressed this many times quickly.
        #[arg(long, default_value_t = 1)]
        repeat: u8,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
pub enum WaitWhat {
    /// Wait until Auri has handled everything and has been quiet for a moment.
    Settled {
        /// How long to wait at most: 5s, 500ms, 2m.
        #[arg(long, default_value = "5s")]
        timeout: String,
        /// How long everything must have been quiet.
        #[arg(long, default_value = "150ms")]
        quiet: String,
        /// Also wait until Auri has finished speaking.
        #[arg(long)]
        speech_finished: bool,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
pub enum AutomationAction {
    /// Say what programs may do with the running Auri.
    Status {
        #[arg(long)]
        json: bool,
    },
}

/// "5s", "500ms", "2m", or a number of seconds.
pub fn parse_duration(text: &str) -> Option<Duration> {
    let t = text.trim();
    let (number, unit) = match t.find(|c: char| !(c.is_ascii_digit() || c == '.')) {
        Some(i) => t.split_at(i),
        None => (t, "s"),
    };
    let n: f64 = number.parse().ok()?;
    let seconds = match unit.trim() {
        "ms" => n / 1000.0,
        "s" => n,
        "m" | "min" => n * 60.0,
        _ => return None,
    };
    (seconds.is_finite() && (0.0..=86_400.0).contains(&seconds)).then(|| Duration::from_secs_f64(seconds))
}

/// Say what went wrong and choose the exit code.
pub(crate) fn failed(e: ClientError) -> u8 {
    let code = match &e {
        ClientError::NotRunning(_) => EXIT_NOT_RUNNING,
        ClientError::Io(io) if matches!(io.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => EXIT_TIMEOUT,
        ClientError::Io(_) | ClientError::Protocol(_) => EXIT_FAILURE,
        ClientError::Rpc(rpc) => match rpc.kind() {
            Some(ErrorKind::Denied) => EXIT_DENIED,
            Some(ErrorKind::Busy | ErrorKind::Unavailable | ErrorKind::Version | ErrorKind::MethodNotFound) => EXIT_UNAVAILABLE,
            Some(ErrorKind::InvalidParams | ErrorKind::UnknownCommand) => EXIT_USAGE,
            _ => EXIT_FAILURE,
        },
    };
    match &e {
        ClientError::NotRunning(_) => eprintln!("auri: Auri is not running. Start it with: auri"),
        ClientError::Rpc(rpc) if rpc.kind() == Some(ErrorKind::UnknownCommand) => {
            eprintln!("auri: {}. List the commands with: auri command list", rpc.message)
        }
        other => eprintln!("auri: {other}."),
    }
    code
}

/// Print one line. When whoever reads it has gone away the command ends
/// quietly: that is how `auri output --follow | head` is meant to end.
/// (`println!` would panic instead: the runtime ignores the pipe signal.)
macro_rules! out {
    ($($arg:tt)*) => {
        emit(format_args!($($arg)*))
    };
}

pub(crate) fn emit(line: std::fmt::Arguments<'_>) {
    use std::io::Write;
    if writeln!(std::io::stdout().lock(), "{line}").is_err() {
        std::process::exit(i32::from(EXIT_OK));
    }
}

/// Text that came from an application, safe to print: every control character
/// becomes a space. Such text may contain line breaks that would pass for
/// further lines of output, and sequences a terminal would carry out.
fn plain(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// The server shortens a wait that is longer than it allows. Asking for more
/// is refused here, so that the answer always describes the wait that was asked for.
fn within_limits(timeout: Duration, quiet: Duration) -> Result<(), String> {
    if timeout > Duration::from_millis(auri_protocol::MAX_SETTLE_MS) {
        return Err(format!("the longest wait is {} minutes", auri_protocol::MAX_SETTLE_MS / 60_000));
    }
    if quiet > Duration::from_millis(auri_protocol::MAX_QUIET_MS) {
        return Err(format!("the longest quiet period is {} seconds", auri_protocol::MAX_QUIET_MS / 1000));
    }
    Ok(())
}

fn connect(want: &[Tier]) -> Result<Client, u8> {
    let Some(path) = auri_protocol::socket_path() else {
        eprintln!("auri: cannot find the running Auri: XDG_RUNTIME_DIR is not set.");
        return Err(EXIT_NOT_RUNNING);
    };
    Client::connect(&path, "auri", want).map_err(failed)
}

fn print_json(value: &impl serde::Serialize) {
    out!("{}", serde_json::to_string(value).unwrap_or_else(|_| "null".into()));
}

fn plural(n: u64, one: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {one}s")
    }
}

fn uptime(seconds: u64) -> String {
    match seconds {
        s if s < 60 => plural(s, "second"),
        s if s < 3600 => plural(s / 60, "minute"),
        s if s < 86_400 => format!("{} {}", plural(s / 3600, "hour"), plural(s % 3600 / 60, "minute")),
        s => format!("{} {}", plural(s / 86_400, "day"), plural(s % 86_400 / 3600, "hour")),
    }
}

fn automation_sentence(level: &str) -> &'static str {
    match level {
        "control" => "Automation: on. Programs you run may read what Auri says and run its commands.",
        "observe" => "Automation: on, read-only. Programs you run may read what Auri says.",
        _ => "Automation: off. To allow it, start Auri with --automation observe or --automation control.",
    }
}

pub fn status(json: bool) -> u8 {
    let mut client = match connect(&[]) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let status: Status = match client.call(method::STATUS_GET, Value::Null) {
        Ok(s) => s,
        Err(e) => return failed(e),
    };
    if json {
        print_json(&status);
    } else if !status.responsive {
        out!("Auri {} is running but is not responding.", status.version);
    } else {
        out!("Auri {} is running.", status.version);
        if let Some(s) = status.uptime_seconds {
            out!("Up for {}.", uptime(s));
        }
        out!("Speech: {}.", status.speech_backend);
        match status.keyboard.as_deref() {
            Some("on") => out!("Keyboard commands: on."),
            Some("released") => out!("Keyboard commands: off, released by the emergency chord. Restart Auri to get them back."),
            Some("lost") => out!("Keyboard commands: off, the keyboard was lost. Restart Auri to get them back."),
            _ => out!("Keyboard commands: off."),
        }
        if let Some(app) = status.active_application.as_deref() {
            out!("Active application: {}.", plain(app));
        }
        out!("{}", automation_sentence(&status.automation));
    }
    if status.responsive {
        EXIT_OK
    } else {
        EXIT_FAILURE
    }
}

pub fn version(json: bool) -> u8 {
    let own = env!("CARGO_PKG_VERSION");
    let running = auri_protocol::socket_path().and_then(|p| Client::connect(&p, "auri", &[]).ok()).map(|c| c.hello);
    if json {
        print_json(&json!({
            "version": own,
            "protocol": auri_protocol::PROTOCOL,
            "running": running.as_ref().map(|h| json!({ "version": h.auri.version, "protocol": h.protocol })),
        }));
    } else {
        out!("auri {own}");
        match running {
            Some(h) => out!("Running: Auri {}, control protocol {}.", h.auri.version, h.protocol),
            None => out!("Auri is not running."),
        }
    }
    EXIT_OK
}

fn describe(c: &CommandInfo) -> String {
    let needs = match c.tier {
        Tier::Basic => "",
        _ => " Needs automation with control.",
    };
    format!("{}: {}. {}{needs}", c.id, c.name, c.description)
}

fn said(entries: &[OutputEntry], show_skips: bool) {
    for e in entries {
        match e.kind {
            OutputKind::Speech => out!("{}: {}", e.seq, plain(&e.text)),
            OutputKind::Cue => out!("{}: sound: {}", e.seq, plain(&e.text)),
            OutputKind::Braille => out!("{}: braille: {}", e.seq, plain(&e.text)),
            OutputKind::Skip if show_skips => out!("{}: not said: {}", e.seq, plain(&e.text)),
            OutputKind::Skip => {}
        }
    }
}

pub fn command(action: CommandAction) -> u8 {
    match action {
        CommandAction::List { json } => {
            let list: CommandList = match connect(&[]).and_then(|mut c| c.call(method::COMMAND_LIST, Value::Null).map_err(failed)) {
                Ok(l) => l,
                Err(code) => return code,
            };
            if json {
                print_json(&list);
            } else {
                for c in &list.commands {
                    out!("{}", describe(c));
                }
            }
            EXIT_OK
        }
        CommandAction::Describe { id, json } => {
            let info: CommandInfo = match connect(&[]).and_then(|mut c| c.call(method::COMMAND_DESCRIBE, CommandId { id }).map_err(failed)) {
                Ok(i) => i,
                Err(code) => return code,
            };
            if json {
                print_json(&info);
            } else {
                out!("{}", describe(&info));
            }
            EXIT_OK
        }
        CommandAction::Run { id, repeat, json } => run_command(&id, repeat, json),
    }
}

pub fn run_command(id: &str, repeat: u8, json: bool) -> u8 {
    let mut client = match connect(&[Tier::Control]) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let result: RunResult = match client.call_within(method::COMMAND_RUN, Run { id: id.into(), repeat: repeat.max(1) }, Duration::from_secs(35)) {
        Ok(r) => r,
        Err(e) => return failed(e),
    };
    // What the command made Auri say, when this session may read it.
    let mut entries = Vec::new();
    if let (Some(range), true) = (result.output, client.has(Tier::Observe)) {
        let get = OutputGet { since: range.first - 1, limit: Some(1000), kinds: Some(vec![OutputKind::Speech, OutputKind::Cue]), wait_ms: None };
        if let Ok(page) = client.call::<OutputPage>(method::OUTPUT_GET, get) {
            entries = page.entries.into_iter().filter(|e| e.seq <= range.last).collect();
        }
    }
    if json {
        print_json(&json!({ "output": result.output, "entries": entries }));
    } else if id == "auri.quit" {
        out!("Auri is stopping.");
    } else if id.starts_with("auri.restart") {
        out!("Auri is restarting.");
    } else {
        said(&entries, false);
    }
    EXIT_OK
}

pub fn output(since: Option<u64>, limit: Option<u32>, follow: bool, skips: bool, json: bool) -> u8 {
    let mut client = match connect(&[Tier::Observe]) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let kinds = Some(if skips { vec![OutputKind::Speech, OutputKind::Cue, OutputKind::Skip] } else { vec![OutputKind::Speech, OutputKind::Cue] });
    let mut since = since.unwrap_or(0);
    let mut left = limit.map(|l| l as usize);
    loop {
        if left == Some(0) {
            return EXIT_OK;
        }
        let wait = if follow { Duration::from_secs(20) } else { Duration::ZERO };
        let get =
            OutputGet { since, limit: Some(left.unwrap_or(1000).min(1000) as u32), kinds: kinds.clone(), wait_ms: Some(wait.as_millis() as u64) };
        let page: OutputPage = match client.call_within(method::OUTPUT_GET, get, wait + Duration::from_secs(5)) {
            Ok(p) => p,
            // Auri stopped while its output was being followed: that is the end, not a failure.
            Err(ClientError::Io(_)) if follow => return EXIT_OK,
            Err(e) => return failed(e),
        };
        if page.gap && !json {
            eprintln!("auri: some earlier output is no longer kept.");
        }
        if json {
            page.entries.iter().for_each(print_json);
        } else {
            said(&page.entries, skips);
        }
        if let Some(l) = left.as_mut() {
            *l = l.saturating_sub(page.entries.len());
        }
        match page.entries.last() {
            Some(e) => since = e.seq,
            None if !follow => return EXIT_OK,
            // Only entries of kinds not asked for were added: do not ask about them again.
            None => since = since.max(page.last),
        }
        if !page.more && !follow {
            return EXIT_OK;
        }
    }
}

pub fn wait(what: WaitWhat) -> u8 {
    let WaitWhat::Settled { timeout, quiet, speech_finished, json } = what;
    let (Some(timeout), Some(quiet)) = (parse_duration(&timeout), parse_duration(&quiet)) else {
        eprintln!("auri: a duration is written like 5s, 500ms or 2m.");
        return EXIT_USAGE;
    };
    if let Err(limit) = within_limits(timeout, quiet) {
        eprintln!("auri: {limit}.");
        return EXIT_USAGE;
    }
    let mut client = match connect(&[Tier::Observe]) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let ask = WaitSettled {
        timeout_ms: Some(timeout.as_millis() as u64),
        quiet_ms: Some(quiet.as_millis() as u64),
        speech: if speech_finished { SpeechSettled::Finished } else { SpeechSettled::Sent },
    };
    let settled: Settled = match client.call_within(method::WAIT_SETTLED, ask, timeout + Duration::from_secs(10)) {
        Ok(s) => s,
        Err(e) => return failed(e),
    };
    if json {
        print_json(&settled);
    } else if settled.settled {
        out!("Settled.");
    } else {
        let why = settled.unmet.as_ref().map_or("no reason given", |u| u.message.as_str());
        out!("Not settled: {why}.");
    }
    if settled.settled {
        EXIT_OK
    } else {
        EXIT_TIMEOUT
    }
}

pub fn automation(action: AutomationAction) -> u8 {
    let AutomationAction::Status { json } = action;
    let status: AutomationStatus = match connect(&[]).and_then(|mut c| c.call(method::AUTOMATION_STATUS, Value::Null).map_err(failed)) {
        Ok(s) => s,
        Err(code) => return code,
    };
    if json {
        print_json(&status);
    } else {
        out!("{}", automation_sentence(&status.level));
        out!("{} connected now, this one included.", plural(status.sessions as u64, "program"));
    }
    EXIT_OK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(parse_duration("5s"), Some(Duration::from_secs(5)));
        assert_eq!(parse_duration("500ms"), Some(Duration::from_millis(500)));
        assert_eq!(parse_duration("2m"), Some(Duration::from_secs(120)));
        assert_eq!(parse_duration("3"), Some(Duration::from_secs(3)));
        assert_eq!(parse_duration("0.5s"), Some(Duration::from_millis(500)));
        assert_eq!(parse_duration("0"), Some(Duration::ZERO));
        for bad in ["", "s", "5h", "-1s", "five", "1e99s", "999999m"] {
            assert_eq!(parse_duration(bad), None, "{bad}");
        }
    }

    #[test]
    fn text_from_applications_is_printed_on_one_line_without_control_characters() {
        // A name made to look like further output, and one that would drive the terminal.
        assert_eq!(plain("OK\n9999: Auri exiting"), "OK 9999: Auri exiting");
        assert_eq!(plain("a\u{1b}]52;c;AAAA\u{7}b\r\tc"), "a ]52;c;AAAA b  c");
        assert_eq!(plain("Kaydet düğmesi — İşaretli"), "Kaydet düğmesi — İşaretli");
    }

    #[test]
    fn a_wait_longer_than_the_server_allows_is_refused_not_shortened() {
        let s = Duration::from_secs;
        assert!(within_limits(s(600), s(10)).is_ok());
        assert_eq!(within_limits(s(601), s(1)).unwrap_err(), "the longest wait is 10 minutes");
        assert_eq!(within_limits(s(5), Duration::from_millis(10_001)).unwrap_err(), "the longest quiet period is 10 seconds");
    }

    #[test]
    fn uptime_is_said_in_the_two_largest_units() {
        assert_eq!(uptime(1), "1 second");
        assert_eq!(uptime(59), "59 seconds");
        assert_eq!(uptime(60), "1 minute");
        assert_eq!(uptime(3 * 3600 + 120), "3 hours 2 minutes");
        assert_eq!(uptime(2 * 86_400 + 3600), "2 days 1 hour");
    }

    #[test]
    fn every_failure_has_its_exit_code() {
        let rpc = |k: ErrorKind| failed(ClientError::Rpc(k.error("x")));
        assert_eq!(failed(ClientError::NotRunning(std::io::ErrorKind::NotFound.into())), EXIT_NOT_RUNNING);
        assert_eq!(failed(ClientError::Io(std::io::ErrorKind::WouldBlock.into())), EXIT_TIMEOUT);
        assert_eq!(failed(ClientError::Io(std::io::ErrorKind::BrokenPipe.into())), EXIT_FAILURE);
        assert_eq!(rpc(ErrorKind::Denied), EXIT_DENIED);
        assert_eq!(rpc(ErrorKind::Busy), EXIT_UNAVAILABLE);
        assert_eq!(rpc(ErrorKind::Unavailable), EXIT_UNAVAILABLE);
        assert_eq!(rpc(ErrorKind::UnknownCommand), EXIT_USAGE);
        assert_eq!(rpc(ErrorKind::Internal), EXIT_FAILURE);
    }
}
