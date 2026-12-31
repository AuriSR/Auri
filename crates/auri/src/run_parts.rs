//! The parts of starting Auri that stand on their own: claiming the
//! session, the state owner's configuration, what it does with the keyboard
//! and with the X server, the Wine bridge, following
//! windows of the X server, the synthesizer that could not start, the
//! control socket, the report at the end, logging.

use super::*;
use crate::debug_log::DebugLog;

/// This session's Auri instance, claimed; one that ran before still runs.
pub(super) struct Claimed {
    session: zbus::Connection,
    runs: bool,
}

/// This session's Auri instance claimed, and no other screen reader running unless asked to run beside it; else the
/// exit code.
pub(super) async fn claim_session(args: &RunArgs) -> Result<Claimed, u8> {
    let claimed = match claim().await {
        Claim::Owned(session) => Claimed { session, runs: false },
        Claim::AlreadyRunning(session) => Claimed { session, runs: true },
        Claim::Failed(e) => {
            eprintln!("auri: cannot claim the instance name: {e}");
            return Err(EXIT_NO_PLATFORM);
        }
    };
    if let Some(other) = other_screen_reader(&claimed.session).await {
        if !args.alongside {
            eprintln!(
                "auri: {other} is running in this session. Two screen readers would speak over each other.\n\
                 Stop {other} first, or start Auri with --alongside to run both."
            );
            return Err(EXIT_OTHER_SCREEN_READER);
        }
        tracing::warn!(other, "another screen reader is running; continuing because --alongside was given");
    }
    Ok(claimed)
}

impl Claimed {
    /// As a new NVDA: the Auri running ends (killed, when it hangs), and this one takes its place. Only once this one
    /// speaks and has the accessibility bus, the two things it ends without: until then the user has an Auri that reads.
    pub(super) async fn take_place(self) -> Result<zbus::Connection, u8> {
        if !self.runs {
            return Ok(self.session);
        }
        crate::instance::replace(self.session).await.map_err(|e| {
            eprintln!("auri: Auri is already running in this session, and could not be stopped: {e}");
            EXIT_ALREADY_RUNNING
        })
    }
}

/// The state owner's configuration, from the settings in force.
pub(super) fn core_config(
    settings: &auri_config::Settings,
    language: auri_i18n::Language,
    session: &crate::session::Session,
    startup_notices: Vec<String>,
    must_hear_notices: Vec<String>,
) -> CoreConfig {
    CoreConfig {
        announce_lifecycle: settings.announce_start_and_exit,
        exit_options: settings.show_exit_options,
        language,
        progress_bars: auri_control::ProgressOutput::from_key(&settings.progress_bar_output),
        dynamic_content: settings.dynamic_content,
        terminal_programs: settings.terminal_programs,
        speak_command_keys: settings.speak_command_keys,
        first_letter: settings.first_letter,
        misspelt_sound: settings.alert_for_spelling_errors,
        read_on_load: settings.read_pages_on_load,
        review_follow_focus: settings.review_follow_focus,
        review_follow_caret: settings.review_follow_caret,
        review_follow_mouse: settings.review_follow_mouse,
        review_simple: settings.review_simple,
        browse: crate::configure::browse_settings(settings),
        braille: crate::configure::braille_settings(settings),
        mouse: crate::configure::mouse_settings(settings),
        screen_curtain: crate::configure::screen_curtain_settings(settings),
        visual_highlight: crate::configure::highlight_settings(settings),
        ocr: crate::configure::ocr_settings(settings),
        math: crate::configure::math_settings(settings),
        controller: crate::configure::controller_settings(settings),
        resources: crate::configure::resource_settings(settings),
        multiple_press_timeout: Duration::from_millis(u64::from(settings.multiple_press_timeout)),
        formatting: crate::configure::formatting_settings(settings),
        speech: crate::configure::speech_settings(settings),
        audio_ducking: auri_control::AudioDucking::from_key(&settings.speech_audio_ducking),
        settings: auri_rules::Settings {
            position: settings.position,
            description: settings.description,
            context: settings.context,
            shortcut: settings.shortcut_keys,
        },
        wayland: session.is_wayland(),
        keep_display_on: settings.keep_display_on,
        startup_notices,
        must_hear_notices,
        echo_characters: matches!(settings.echo, auri_config::Echo::Characters | auri_config::Echo::Both),
        echo_words: matches!(settings.echo, auri_config::Echo::Words | auri_config::Echo::Both),
        spelling: crate::pronounce::spelling(settings),
        said: crate::configure::said_settings(settings),
        ..Default::default()
    }
}

/// What the state owner does with the keyboard: its layers of keys, typed characters, keys passed on and typed
/// (braille input types as the keyboard would), and the clipboard.
pub(super) fn with_keyboard<P: auri_ax::Provider>(core: Core<P>, keyboard: Option<&crate::keyboard::Keyboard>) -> Core<P> {
    let Some(keyboard) = keyboard else { return core };
    let (clipboard, types) = (keyboard.clone(), keyboard.clone());
    core.with_layers(keyboard.layer_switch())
        .with_typed_characters(keyboard.typed_switch())
        .with_key_passing(keyboard.key_passer())
        .with_clipboard(move |text| clipboard.clipboard_set(text))
        .with_typing(move |typing| types.typing(typing))
}

/// NVDA's mouse tracking: what is under the pointer is said as it moves, where the session tells of it.
/// `missing` gets the settings that do nothing without.
pub(super) async fn with_pointer<P: auri_ax::Provider>(
    core: Core<P>,
    session: &crate::session::Session,
    missing: &mut Vec<&'static str>,
) -> Core<P> {
    let moves = match &session.display {
        crate::session::Display::X11(_) => {
            let (pointer, moves) = mpsc::unbounded_channel();
            crate::x11_pointer::follow(pointer);
            Some(moves)
        }
        crate::session::Display::Wayland => crate::wayland_pointer::follow(session.desktop).await,
        crate::session::Display::None => return core,
    };
    match moves {
        Some(moves) => core.with_pointer(moves),
        None => {
            missing.push("mouse.");
            core
        }
    }
}

type MayHighlight = Option<Arc<dyn auri_core::Highlighter>>;
type MayCurtain = Option<Arc<dyn auri_core::Curtain>>;

/// NVDA's Screen Curtain and its Visual Highlight, in the ways the session has for them (under gamescope the X
/// server's screen is not the one that is seen). `covered` is set while a picture of the screen shows the curtain
/// alone, and `missing` gets the settings that do nothing here.
pub(super) async fn with_screen<P: auri_ax::Provider>(
    core: Core<P>,
    session: &crate::session::Session,
    covered: &Arc<std::sync::atomic::AtomicBool>,
    news: &mpsc::UnboundedSender<auri_core::HostNews>,
    missing: &mut Vec<&'static str>,
) -> Core<P> {
    use crate::session::{Desktop, Display};
    use crate::visual_highlight::X11Highlighter;
    let (highlighter, curtain): (MayHighlight, MayCurtain) = match &session.display {
        Display::X11(_) if std::env::var_os("GAMESCOPE_WAYLAND_DISPLAY").is_some() => return core,
        Display::X11(display) => (Some(Arc::new(X11Highlighter::new(display))), ramp_curtain(display, news).await),
        Display::Wayland => {
            let asked = tokio::task::spawn_blocking(crate::wayland_overlay::offers);
            // One that is busy, as at login, is taken to have what most have. What is not there is found out when it is used.
            let late = crate::wayland_overlay::Offers { sheets: session.desktop != Desktop::Gnome, gamma: false };
            let offers = tokio::time::timeout(COMPOSITOR, asked).await.map_or(late, Result::unwrap_or_default);
            if offers.sheets || offers.gamma {
                let highlighter = offers.sheets.then(|| Arc::new(crate::wayland_highlight::LayerHighlighter::default()) as _);
                (highlighter, Some(Arc::new(crate::wayland_curtain::WaylandCurtain::new(session.desktop, covered.clone(), news.clone()))))
            } else if session.desktop == Desktop::Gnome {
                // GNOME draws the windows of old programs above the others when they manage themselves.
                let old = std::env::var("DISPLAY").ok().filter(|display| !display.is_empty());
                let highlighter = old.map(|display| Arc::new(X11Highlighter::above_wayland(&display)) as _);
                let tints = async { crate::mutter_ramps::is_offered(&zbus::Connection::session().await.ok()?).await.then_some(()) };
                let curtain = match tokio::time::timeout(COMPOSITOR, tints).await {
                    Ok(None) => None,
                    _ => ramp_curtain(crate::mutter_ramps::NAME, news).await,
                };
                (highlighter, curtain)
            } else {
                (None, None)
            }
        }
        Display::None => return core,
    };
    let core = match highlighter {
        Some(highlighter) => core.with_highlighter(highlighter),
        None => {
            missing.push("visual_highlight.");
            core
        }
    };
    match curtain {
        Some(curtain) => core.with_curtain(curtain),
        None => {
            missing.push("screen_curtain.");
            core
        }
    }
}

/// How long the compositor may take to say what it offers.
const COMPOSITOR: std::time::Duration = std::time::Duration::from_secs(3);

/// The Screen Curtain of a display with gamma ramps. One an Auri left up when it ended, with its guard, is lifted first.
async fn ramp_curtain(display: &str, news: &mpsc::UnboundedSender<auri_core::HostNews>) -> MayCurtain {
    let stale = display.to_string();
    let _ = tokio::task::spawn_blocking(move || crate::screen_curtain::lift_stale(&stale)).await;
    Some(Arc::new(crate::screen_curtain::RampCurtain::new(display, news.clone())?))
}

/// The bridge programs written for NVDA under Wine speak through, and the hosts of their prefixes found as they start.
pub(super) async fn serve_wine(
    news: mpsc::UnboundedSender<auri_core::HostNews>,
    speech: auri_speech::SpeechHandle,
    wine_access: &Arc<crate::wine_access::WineAccess>,
) -> Option<crate::wine::Bridge> {
    match (std::env::var("AURI_WINE").as_deref(), crate::wine::info_path()) {
        (Ok("off"), _) | (_, None) => None,
        (_, Some(info)) => match crate::wine::serve(info.clone(), news, speech, Some(wine_access.clone())).await {
            Ok(mut bridge) => {
                bridge.mirror();
                crate::wine_discovery::watch(info);
                Some(bridge)
            }
            Err(e) => {
                tracing::warn!(error = %e, "no bridge for programs under Wine");
                None
            }
        },
    }
}

/// The bridge Auri's agents in Java programs connect to, and the Java programs that run found and given the agent.
/// `AURI_JAVA=off` leaves them alone; `AURI_JAVA=started` reads only the programs started with the agent.
pub(super) async fn serve_java(java_access: &Arc<crate::java_access::JavaAccess>) -> (Option<crate::java::Bridge>, Option<Arc<crate::java_discovery::Finder>>) {
    let mode = std::env::var("AURI_JAVA").unwrap_or_default();
    let Some(info) = crate::java::info_path().filter(|_| mode != "off") else { return (None, None) };
    let bridge = match crate::java::serve(info, java_access.clone()).await {
        Ok(bridge) => bridge,
        Err(e) => {
            tracing::warn!(error = %e, "no bridge for Java programs");
            return (None, None);
        }
    };
    let finder = match crate::java_attach::library() {
        Some(library) if mode != "started" => Some(crate::java_discovery::watch(java_access.clone(), library, bridge.port, bridge.token.clone())),
        Some(_) => None,
        None => {
            tracing::info!("Auri's library for Java programs is not installed: only programs started with it are read");
            None
        }
    };
    (Some(bridge), finder)
}

/// The window in front followed on the X server: one that offers nothing through the accessibility bus is said by its
/// title, and one of a program under Wine that is not served takes the front from Wine's.
pub(super) fn follow_windows(
    news: mpsc::UnboundedSender<auri_core::HostNews>,
    provider: Arc<auri_atspi::AtspiProvider>,
    wine_access: Arc<crate::wine_access::WineAccess>,
    java_access: Arc<crate::java_access::JavaAccess>,
    java_finder: Option<Arc<crate::java_discovery::Finder>>,
) {
    let (provider, wine, front_wine) = (provider, wine_access.clone(), wine_access);
    let (java, front_java, expected, finder) = (java_access.clone(), java_access, java_finder.clone(), java_finder);
    provider.told_in_front(crate::x11_windows::another_in_front);
    crate::x11_windows::follow(
        news,
        Box::new(move || {
            let (provider, wine, java, expected) = (provider.clone(), wine.clone(), java.clone(), expected.clone());
            Box::pin(async move {
                let mut applications = provider.application_pids().await;
                // A Windows program is read through its host, while one that serves its prefix is linked.
                if wine.linked() {
                    let served = tokio::task::spawn_blocking(move || crate::wine_access::served_processes(&wine)).await;
                    applications.extend(served.unwrap_or_default());
                }
                // A Java program is read through Auri's agent in it: one that is linked, or about to be.
                applications.extend(java.processes());
                applications.extend(expected.map(|f| f.expected()).unwrap_or_default());
                applications
            })
        }),
        Box::new(move |pid| {
            // A Java program's window is said in front by its agent; any other window takes the front from one.
            match pid.filter(|pid| front_java.serves(*pid)) {
                Some(_) => {}
                None => {
                    front_java.other_in_front();
                    if let (Some(finder), Some(pid)) = (&finder, pid) {
                        finder.noticed(pid);
                    }
                }
            }
            match pid.filter(|pid| front_wine.serves(*pid)) {
                // A Windows program's: of the host that serves its prefix, which may not be the one in front.
                Some(pid) => {
                    let wine = front_wine.clone();
                    tokio::spawn(async move { wine.x_front(pid).await });
                }
                None => front_wine.other_in_front(),
            }
        }),
    );
}

/// A synthesizer the settings changed to that could not start: told to the state owner, which says so.
pub(super) fn tell_synthesizer_failures(mut failed: mpsc::UnboundedReceiver<auri_speech::Synthesizer>, link: auri_control::CoreLink) {
    tokio::spawn(async move {
        while let Some(which) = failed.recv().await {
            let _ = link.try_send(auri_control::CoreRequest::SynthesizerFailed(which.key().into()));
        }
    });
}

/// The control socket, through which the auri subcommands, Auri's own windows and (with automation on) other
/// programs reach this instance. Auri reads the screen without it just the same.
pub(super) fn serve_control(
    args: &RunArgs,
    configure: Arc<crate::configure::Configure>,
    ours: crate::interface::Interface,
    viewer: auri_control::SpeechViewer,
    link: auri_control::CoreLink,
    log: auri_core::SharedLog,
) -> Option<auri_control::Server> {
    match auri_protocol::socket_path() {
        Some(socket) => {
            let cfg = auri_control::Config {
                socket,
                automation: match args.automation {
                    Automation::Off => Tier::Basic,
                    Automation::Observe => Tier::Observe,
                    Automation::Control => Tier::Control,
                },
                version: env!("CARGO_PKG_VERSION").into(),
                commands: auri_core::command_infos(),
                speech_backend: match args.speech {
                    SpeechChoice::Speechd => "Speech Dispatcher".into(),
                    SpeechChoice::Recording => "recording, no sound".into(),
                },
                configurator: Some(configure),
                // Only the interface this Auri started may change settings.
                interface: auri_control::Interface::new(move |pid| ours.is_ours(pid)),
                speech_viewer: viewer,
            };
            match auri_control::serve(cfg, link, Arc::new(auri_core::LogView(log))) {
                Ok(server) => Some(server),
                Err(e) => {
                    tracing::warn!(error = %e, "no control socket: the auri subcommands cannot reach this instance");
                    None
                }
            }
        }
        None => {
            tracing::warn!("no control socket: XDG_RUNTIME_DIR is not set");
            None
        }
    }
}

pub(super) fn report(args: &RunArgs, s: &Stats, (calls, signals, forwarded, discarded): ((u64, u64, u64), u64, u64, u64)) {
    let num = |v: Option<f64>| v.map(|x| format!("{x:.3}")).unwrap_or_else(|| "null".into());
    let json = format!(
        "{{\"announcements\":{},\"commands_run\":{},\"events_received\":{},\"events_shed\":{},\"signals\":{},\"signals_forwarded\":{},\"signals_discarded\":{},\
         \"accessibility_calls\":{},\"call_timeouts\":{},\"calls_failed_fast\":{},\
         \"event_to_speech_request_ms\":{{\"p50\":{},\"p95\":{},\"max\":{}}},\"event_to_speech_request_samples_ms\":[{}],\"clean_exit\":{}}}",
        s.announcements,
        s.commands_run,
        s.events_received,
        s.events_shed,
        signals,
        forwarded,
        discarded,
        calls.0,
        calls.1,
        calls.2,
        num(s.latency_ms_p50),
        num(s.latency_ms_p95),
        num(s.latency_ms_max),
        s.latency_ms_samples.iter().map(|x| format!("{x:.3}")).collect::<Vec<_>>().join(","),
        s.clean_exit
    );
    tracing::info!(stats = %json, "auri stopped");
    if let Some(path) = &args.stats_file {
        if let Err(e) = std::fs::File::create(path).and_then(|mut f| writeln!(f, "{json}")) {
            eprintln!("auri: cannot write statistics to {}: {e}", path.display());
        }
    }
}

/// Log to standard error, and in debug mode to `file` too, whatever level is asked for elsewhere.
pub(super) fn init_logging(level: &str, file: Option<DebugLog>) {
    use tracing_subscriber::filter::Targets;
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;
    use tracing_subscriber::Layer;
    let level = level.parse::<tracing::Level>().unwrap_or(tracing::Level::WARN);
    // Auri's own code never logs text content. Libraries that can dump the
    // messages they carry are kept at warnings whatever level is asked for:
    // those messages include what applications send, passwords among it.
    let quiet = tracing::Level::WARN;
    let targets = |level| Targets::new().with_default(level).with_target("zbus", quiet).with_target("x11rb", quiet);
    let terminal = tracing_subscriber::fmt::layer().with_writer(std::io::stderr).with_ansi(false).with_filter(targets(level));
    let of_file = crate::debug_log::shared(targets(level.max(tracing::Level::DEBUG)));
    let file = file.map(|file| tracing_subscriber::fmt::layer().with_writer(file).with_ansi(false).with_filter(of_file));
    let _ = tracing_subscriber::registry().with(terminal).with(file).try_init();
}

/// True when the effective user is root, read from the process status the
/// kernel publishes (no unsafe code needed).
pub(super) fn is_root() -> bool {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("Uid:")).and_then(|l| l.split_whitespace().nth(2).map(|euid| euid == "0")))
        .unwrap_or(false)
}
