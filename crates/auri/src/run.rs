//! Starting, running, and stopping the screen reader.

use crate::backend::AnyBackend;
use crate::instance::{claim, other_screen_reader, Claim};
use crate::{Automation, RunArgs, SoundChoice, SpeechChoice};
use auri_atspi::PlatformConfig;
use auri_core::{Core, CoreConfig, EventQueue, Heartbeat, Stats};
use auri_protocol::Tier;
use auri_speech::recording::RecordingBackend;
use auri_speech::ssip::SsipConfig;
use std::io::Write;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

/// Exit codes.
pub const EXIT_OK: u8 = 0;
pub const EXIT_USAGE: u8 = 2;
pub const EXIT_ALREADY_RUNNING: u8 = 3;
pub const EXIT_NO_SPEECH: u8 = 4;
pub const EXIT_NO_PLATFORM: u8 = 5;
pub const EXIT_OTHER_SCREEN_READER: u8 = 6;
pub const EXIT_CONNECTION_LOST: u8 = 7;
/// Those after which a service that is Auri is not to be started again: it would end as before, or another reads the screen.
pub const NOT_STARTED_AGAIN: [u8; 3] = [EXIT_USAGE, EXIT_ALREADY_RUNNING, EXIT_OTHER_SCREEN_READER];

/// Requests from control clients waiting for the state owner; beyond this they are told Auri is busy.
const CONTROL_REQUESTS: usize = 64;
/// Events waiting for the state owner; beyond this the oldest focus events are shed.
const EVENT_QUEUE_CAPACITY: usize = 1024;
/// How long Auri's first words wait for the synthesizer to list its voices.
const FIRST_VOICES: Duration = Duration::from_secs(1);

#[path = "run_parts.rs"]
mod parts;
use parts::*;

pub async fn run(mut args: RunArgs) -> u8 {
    init_logging(&args.log_level);
    if is_root() {
        eprintln!("auri: refusing to run as root. Auri is a user-session program.");
        return EXIT_USAGE;
    }

    // On the login screen, or asked for: NVDA's secure mode, with the settings copied for the login screen, only read.
    let secure = crate::login_screen::secure_mode(&mut args);
    // GDM's, where no key reaches Auri, or nothing different.
    let mut login = match crate::login_session::Login::here().await {
        Ok(login) => login,
        Err(code) => return code,
    };
    let (loaded, secure_keymap) = if secure && !args.safe_mode {
        let (mut loaded, keymap) = crate::login_screen::read_settings(args.config.as_deref());
        if login.keyless {
            crate::login_session::speak_alone(&mut loaded);
        }
        (loaded, Some(keymap))
    } else {
        (crate::settings::read(args.config.as_deref(), args.safe_mode), None)
    };
    for p in &loaded.problems {
        tracing::warn!(key = %p.key, "configuration: {}", p.message);
    }
    // Where what the user changes while Auri runs is written. In safe mode and in secure mode: nowhere.
    let config_path = if loaded.safe_mode || secure { None } else { args.config.clone().or_else(auri_config::config_path) };
    // Before anything is said: a translation being worked on is heard instead of the built-in one.
    if let Some(folder) = config_path.as_deref().map(crate::settings::translations) {
        for (file, faults) in auri_i18n::faults(&folder) {
            tracing::warn!(file = %file.display(), faults = faults.len(), "a translation of the user's own is in use; auri config check says what is wrong in it");
        }
        auri_i18n::use_translations(&folder);
    }
    let language = crate::settings::language(&loaded.settings);
    let mut configuration_notice = crate::settings::start_notice(&loaded, language);
    let keymap_path = crate::settings::keymap_path(config_path.as_deref(), args.config.is_some());
    let (user_keymap, keymap_problems) = match keymap_path.as_ref().or(secure_keymap.as_ref()) {
        Some(path) => crate::configure::load_user_keymap(path, secure),
        None => Default::default(),
    };
    for problem in &keymap_problems {
        tracing::warn!("shortcuts file: {problem}");
    }
    if configuration_notice.is_none() && !keymap_problems.is_empty() {
        configuration_notice = Some(auri_i18n::text(language, &auri_i18n::Message::ConfigurationProblems { count: keymap_problems.len() }));
    }
    let file_settings = loaded.settings.clone();
    let settings = crate::settings::effective(loaded.settings, crate::settings::Overrides::of(&args));

    let claimed = match claim_session(&args).await {
        Ok(claimed) => claimed,
        Err(code) => return code,
    };

    let mut ssip = None;
    let speaks = crate::backend::Speaks::default();
    // A synthesizer the settings change to that cannot start, said once the core is there.
    let (synthesizer_failed, synthesizers_failed) = mpsc::unbounded_channel();
    auri_sound::choose_output(settings.speech_output_device.as_deref());
    let backend = match args.speech {
        SpeechChoice::Recording => AnyBackend::Recording(RecordingBackend::new(Duration::from_millis(150)).0),
        SpeechChoice::Speechd => {
            let cfg = SsipConfig {
                socket: args.speech_socket.clone(),
                autospawn: !args.no_autospawn,
                // A rate of zero is "as the speech server is set up", not "its middle rate".
                settings: crate::configure::speech_settings(&settings),
            };
            // For asking the server what it offers: it runs by then, or it is not asked.
            ssip = Some(SsipConfig { autospawn: false, ..cfg.clone() });
            // The speech server, or a synthesizer in Auri itself, where the settings choose one or the server cannot be reached.
            let dictionaries = config_path.as_deref().and_then(std::path::Path::parent).map(|dir| dir.join("dictionaries/eloquence"));
            let own = crate::backend::Own { language: language.code().to_string(), dictionaries };
            match crate::backend::Live::start(cfg, own, speaks.clone(), synthesizer_failed).await {
                Ok(b) => AnyBackend::Live(Box::new(b)),
                Err(e) => {
                    eprintln!("auri: cannot reach the speech server: {e}\nIs Speech Dispatcher installed and able to start?");
                    return EXIT_NO_SPEECH;
                }
            }
        }
    };
    let (speech_tx, speech_rx) = mpsc::unbounded_channel();
    // NVDA's symbols and speech dictionaries, with the user's files beside the configuration file.
    let pronounce_dir = config_path.as_deref().and_then(std::path::Path::parent).map(std::path::Path::to_path_buf);
    let symbol_language = crate::pronounce::symbol_language(&settings, None, language.code());
    let mut pronouncer = crate::pronounce::load(pronounce_dir.as_deref(), crate::pronounce::level(&settings.speech_symbol_level), &symbol_language);
    pronouncer.set_cldr(crate::pronounce::cldr(&settings));
    pronouncer.set_normalization(settings.speech_unicode_normalization);
    pronouncer.set_voice(Some(auri_speech::voice_key(&crate::configure::speech_settings(&settings))));
    // The symbols are made ready now, not when the first words are said; those of a voice's
    // language once its synthesizer has told that language (`voices_speak`).
    let by_voice = crate::pronounce::by_voice(&settings);
    if !by_voice {
        pronouncer.process(" ", None);
    }
    let speech = auri_speech::spawn(backend, speech_tx).with_pronouncer(Arc::new(std::sync::RwLock::new(pronouncer)));
    let speech_for_settings = speech.clone();
    let speech_for_wine = speech.clone();
    let speech_for_login = speech.clone();

    let queue = Arc::new(EventQueue::new(EVENT_QUEUE_CAPACITY));
    let platform_cfg = PlatformConfig {
        call_timeout: Duration::from_millis(args.call_timeout_ms.clamp(50, 10_000)),
        subscribe_all: args.subscribe_all_events,
        // Who was on the accessibility bus when Auri's connection to it was
        // lost is written down there (in safe mode and secure mode: nowhere).
        report_dir: if loaded.safe_mode || secure { None } else { auri_config::state_dir() },
        hide_fields: login.hides_fields,
        ..Default::default()
    };
    // Windows programs under Wine, read through their hosts (wine_access.rs) beside the accessibility bus.
    let wine_access = crate::wine_access::WineAccess::new(queue.clone());
    // Java programs, read through Auri's agent in them (java_access.rs).
    let java_access = crate::java_access::JavaAccess::new(queue.clone());
    let (sink_queue, sink_wine, sink_java) = (queue.clone(), wine_access.clone(), java_access.clone());
    let platform = match auri_atspi::start(platform_cfg, move |ev| {
        // A window of the bus came to the front: a Windows program's no longer is.
        // A Java program read through Auri's agent is not read a second time through the Java ATK Wrapper.
        if sink_java.silences(&ev) {
            return;
        }
        if matches!(ev.kind, auri_ax::EventKind::WindowActivated(_)) {
            sink_wine.other_in_front();
            sink_java.other_in_front();
        }
        sink_queue.push(ev)
    })
    .await
    {
        Ok(p) => p,
        Err(e) => {
            eprintln!("auri: {e}");
            speech.shutdown(Duration::from_millis(200)).await;
            return EXIT_NO_PLATFORM;
        }
    };

    // Held to the end: the session's Auri instance is this one while it is.
    let _instance = match claimed.take_place().await {
        Ok(instance) => instance,
        Err(code) => {
            speech.shutdown(Duration::from_millis(200)).await;
            return code;
        }
    };

    // Tell the user about windows Auri cannot read, and why.
    let session = crate::session::Session::detect();
    tracing::info!(display = ?session.display, desktop = ?session.desktop, "session");
    let findings = crate::doctor::inaccessible_windows(&platform, &session).await;
    for f in &findings {
        // Without the title of the window: titles are text from applications
        // (file names, command lines) and the log holds no content.
        tracing::warn!(pid = f.pid, chromium_family = f.chromium_family, "a window provides no accessibility information");
    }
    let mut startup_notices: Vec<String> = configuration_notice.into_iter().collect();
    startup_notices.extend(findings.iter().filter(|f| f.chromium_family).map(|f| f.message(language)));
    // Whoever sits at this computer hears that programs may listen in or
    // drive: this is said to the end, whatever key is pressed meanwhile.
    let must_hear_notices: Vec<String> = match args.automation {
        Automation::Off => Vec::new(),
        Automation::Observe => vec![auri_i18n::text(language, &auri_i18n::Message::AutomationObserve)],
        Automation::Control => vec![auri_i18n::text(language, &auri_i18n::Message::AutomationControl)],
    };

    // Keyboard: commands go to the state owner; "a key was pressed" silences
    // speech directly, without waiting for it.
    let (input_tx, input_rx) = mpsc::unbounded_channel();
    if auri_input::Layout::parse(&settings.layout).is_none() {
        eprintln!("auri: unknown layout {:?}; using desktop.", settings.layout);
    }
    let keyboard = if login.keyless { None } else { crate::keyboard::Keyboard::open(&session, speech.clone(), input_tx.clone()) };
    // Where no X server says what a key types, the desktop does: asked
    // before keys are captured, and followed from then on.
    if let Some(k) = keyboard.as_ref().filter(|k| k.by_helper()) {
        let feed = crate::layout_feed::Feed::open(session.desktop).await;
        let told = k.clone();
        let tell = move |keyboard: &crate::layout_feed::Keyboard| {
            told.set_layout(keyboard.layout.clone());
            if let Some((delay, interval)) = keyboard.repeat {
                told.set_repeat(delay, interval);
            }
        };
        tell(&feed.now);
        feed.follow(tell);
    }
    if settings.keyboard_enabled && !login.keyless {
        match &keyboard {
            None => {
                tracing::warn!("no display; Auri commands are not available");
                startup_notices.push(auri_i18n::text(language, &auri_i18n::Message::KeyboardUnavailableInSession));
            }
            Some(k) => {
                let setup = crate::configure::keyboard_setup(&settings, &user_keymap);
                let started = k.clone();
                // Starting the backend waits for a thread, or for the key helper: not on a thread that serves others.
                match tokio::task::spawn_blocking(move || started.start(&setup)).await {
                    Ok(Ok(warnings)) => startup_notices.extend(warnings),
                    Ok(Err(e)) => {
                        tracing::warn!(error = %e, "keyboard capture is not available");
                        // The key helper is asked again from now on: its keys may come later.
                        startup_notices.push(k.unavailable(language, &e));
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, "keyboard capture is not available");
                        startup_notices.push(auri_i18n::text(language, &auri_i18n::Message::KeyboardUnavailable));
                    }
                }
            }
        }
    }
    let capturing = keyboard.as_ref().is_some_and(|k| k.is_running());
    // Sounds: a run that records its speech is silent unless asked otherwise.
    let sounds = match args.sound.unwrap_or(if args.speech == SpeechChoice::Recording { SoundChoice::Recording } else { SoundChoice::Output }) {
        SoundChoice::Recording => auri_sound::Sounds::silent(),
        // Opening the output may take a moment: not on a thread that serves others.
        SoundChoice::Output => tokio::task::spawn_blocking(auri_sound::Sounds::start).await.unwrap_or_else(|_| auri_sound::Sounds::none()),
    };
    // Without a display there is no input layer to lose, or to switch on later.
    let input_rx = keyboard.is_some().then_some(input_rx);
    let heartbeat = Arc::new(Heartbeat::default());
    // Remote Access: its session is a task of its own beside the state owner.
    let remote_cues: crate::remote::CueMirror = Default::default();
    let played = remote_cues.clone();
    let (remote_requests, remote_asked) = mpsc::unbounded_channel();
    let (remote_outputs, remote_said) = mpsc::channel(auri_core::REMOTE_OUTPUTS);
    let remote = crate::remote::spawn(
        crate::remote::Parts {
            keyboard: keyboard.clone(),
            speech: speech.clone(),
            cues: remote_cues,
            dir: if loaded.safe_mode || secure { None } else { auri_config::state_dir().map(|d| d.join("remote")) },
            display: match &session.display {
                crate::session::Display::X11(name) => Some(name.clone()),
                _ => None,
            },
            settings: settings.remote.clone(),
        },
        remote_asked,
        remote_outputs,
    );

    // Text recognized from the screen, and the pointer.
    let screen = crate::screen::OnScreen::new(&session, &platform.provider, crate::wayland_desktop::Hand(keyboard.clone()));

    let core = Core::new(
        Arc::new(crate::java_provider::Sources::new(
            crate::provider_mux::Mux::new(platform.provider.clone(), wine_access.clone()),
            java_access.clone(),
            wine_access.clone(),
        )),
        queue,
        speech,
        speech_rx,
        CoreConfig { keyless: login.keyless, away: login.away(), ..core_config(&settings, language, &session, startup_notices, must_hear_notices) },
    )
    .with_heartbeat(heartbeat.clone())
    .with_sounds(move |cue| {
        // A computer that controls this one hears Auri's sounds too.
        let mirror = played.read().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        if let Some(mirror) = mirror {
            mirror(cue);
        }
        sounds.play(cue)
    });
    let core = match input_rx {
        Some(rx) if capturing => core.with_input(rx),
        Some(rx) => core.with_input(rx).with_keyboard_off(),
        None => core,
    };
    let core = match keyboard.as_ref().map(|k| k.layer_switch()) {
        Some(switch) => core.with_layers(switch),
        None => core,
    };
    let core = match keyboard.as_ref().map(|k| k.typed_switch()) {
        Some(switch) => core.with_typed_characters(switch),
        None => core,
    };
    let core = match keyboard.as_ref().map(|k| k.key_passer()) {
        Some(pass) => core.with_key_passing(pass),
        None => core,
    };
    let core = match keyboard.clone() {
        Some(k) => core.with_clipboard(move |text| k.clipboard_set(text)),
        None => core,
    };
    // Braille input types through the keyboard, as it would type.
    let core = match keyboard.clone() {
        Some(k) => core.with_typing(move |typing| k.typing(typing)),
        None => core,
    };
    let core = core.with_remote(remote_requests, remote_said);
    // Where the links of an office document lead; nowhere from the login screen.
    let core = if secure { core } else { core.with_addresses(|address| crate::configure::open_outside(address)) };
    // Auri Agent: its task beside the state owner. None on the login screen.
    let (core, agent) = crate::agent::attach(core, &settings, language, screen.clone(), secure);
    // The battery and the clipboard of this computer (NVDA+Shift+B, NVDA+C),
    // and the charger plugged in or pulled out.
    let (power_news, host_news) = tokio::sync::mpsc::unbounded_channel();
    // What becomes of the key helper and its keyboards while Auri runs.
    if let Some(k) = &keyboard {
        k.tell_through(power_news.clone(), language, if loaded.safe_mode || secure { None } else { auri_config::state_dir() });
    }
    // Programs written for Orca speak through Auri (its PresentMessage).
    let alongside = session.is_wayland().then_some(match session.desktop {
        crate::session::Desktop::Gnome => Some("Super+Alt+S"),
        crate::session::Desktop::Kde => Some("Meta+Alt+S"),
        crate::session::Desktop::Other => None,
    });
    tokio::spawn(crate::orca_service::serve(power_news.clone(), alongside));
    // Programs written for NVDA under Wine speak through Auri: the bridge
    // their host talks to, and the host started in each prefix in use.
    // AURI_WINE=off leaves them alone.
    let _wine = serve_wine(power_news.clone(), speech_for_wine, &wine_access).await;
    // Java programs are read through Auri's agent: the bridge it connects to, and the programs that run given it.
    // AURI_JAVA=off leaves them alone.
    java_access.beside(platform.provider.clone());
    let (_java, java_finder) = serve_java(&java_access).await;
    // A window that offers nothing through the accessibility bus (mpv, a game) has the focus itself, and its title is said.
    if matches!(session.display, crate::session::Display::X11(_)) {
        follow_windows(power_news.clone(), platform.provider.clone(), wine_access.clone(), java_access.clone(), java_finder);
    }
    // NVDA's mouse tracking: what is under the pointer is said as it moves (an X11 session).
    let core = if matches!(session.display, crate::session::Display::X11(_)) {
        let (pointer, pointer_news) = tokio::sync::mpsc::unbounded_channel();
        crate::x11_pointer::follow(pointer);
        core.with_pointer(pointer_news)
    } else {
        core
    };
    // NVDA's Screen Curtain: the screen made black through the X server's gamma
    // ramps (an X11 session; under gamescope they are not the screen's). One an
    // Auri left up when it ended, with its guard, is lifted first. NVDA's Visual
    // Highlight: frames drawn as windows of the X server.
    let core = match &session.display {
        crate::session::Display::X11(display) if std::env::var_os("GAMESCOPE_WAYLAND_DISPLAY").is_none() => {
            let stale = display.clone();
            let _ = tokio::task::spawn_blocking(move || crate::screen_curtain::lift_stale(&stale)).await;
            let core = core
                .with_highlighter(Arc::new(crate::visual_highlight::X11Highlighter::new(display)));
            match crate::screen_curtain::X11Curtain::new(display, power_news.clone()) {
                Some(curtain) => core.with_curtain(Arc::new(curtain)),
                None => core,
            }
        }
        _ => core,
    };
    let core = match screen.recognizer {
        Some(recognizer) => core.with_recognizer(recognizer),
        None => core,
    };
    // Formulas in words and braille, with MathCAT, which is loaded for the first one read.
    let core = core.with_math_reader(Arc::new(crate::math::MathCat::default()));
    // While the session is locked only its lock screen is read (NVDA's lock screen mode).
    // A login screen has none, and is silent while another session is in front.
    if login.keyless {
        login.follow(power_news.clone());
    } else {
        crate::session_lock::watch(platform.provider.lock_screen(), power_news.clone());
    }
    let controllers = Arc::new(crate::controller::Controllers::new(power_news.clone()));
    tokio::spawn(crate::resources_wifi_watch::watch(power_news.clone()));
    tokio::spawn(crate::host::watch_power(power_news));
    // Where windows are on the screen is known in an X session (under gamescope its display is not the screen's).
    let x_display = match &session.display {
        crate::session::Display::X11(display) if std::env::var_os("GAMESCOPE_WAYLAND_DISPLAY").is_none() => Some(display.clone()),
        _ => None,
    };
    let core = core.with_host(Arc::new(crate::host::Computer::new(controllers, x_display, &session.display, secure)), host_news);
    // A braille display BRLTTY drives, whenever there is one (BrlAPI, as
    // NVDA's BRLTTY driver uses it). AURI_BRAILLE=off leaves BRLTTY's display alone.
    // Its keys run the commands the user's shortcuts give them (NVDA's by default).
    let display_keys = auri_braille::DisplayKeys::default();
    display_keys.set(crate::configure::bindings_of(&settings, &user_keymap).display);
    let core = core.with_display_keys(display_keys.clone());
    let core = match std::env::var("AURI_BRAILLE").as_deref() {
        Ok("off") => core,
        _ => {
            let (out, news) = auri_braille::device::spawn(login.braille_source());
            display_keys.drive(out.clone());
            core.with_braille(out, news)
        }
    };
    // NVDA's audio ducking: other programs are made quieter on the desktop's sound server.
    let speaking = speech_for_settings.speaking_changes();
    let ducker = crate::ducking::Ducker::start(Arc::new(crate::ducking_pactl::Pactl), speaking, crate::ducking::record_path());
    let core = core.with_ducking(ducker.clone());
    if let Some(from) = args.remote_link_file.clone() {
        let joining = remote.clone();
        tokio::spawn(async move {
            // Standard input may wait for its line: not on a thread of the runtime.
            let read = tokio::task::spawn_blocking(move || crate::remote::read_link(&from)).await;
            let joined = match read {
                Ok(Ok(url)) => joining.open_link(&url).await,
                Ok(Err(why)) => Err(why.to_string()),
                Err(why) => Err(why.to_string()),
            };
            if let Err(why) = joined {
                tracing::warn!(%why, "the Remote Access link given at start was not joined");
            }
        });
    }
    // The desktop is kept awake while Auri reads on by itself.
    let core = core.with_reading_on(crate::awake::keeper());
    // The Auri Cursor starts where the pointer is (an X11 session).
    let core = match keyboard.clone() {
        Some(k) => core.with_pointer_position(move || k.pointer_position()),
        None => core,
    };
    // NVDA's reports of locations are in percent of the screen (an X11 session).
    let core = match keyboard.clone() {
        Some(k) => core.with_screen_size(move || k.screen_size()),
        None => core,
    };
    // Auri's own windows are a program of its own, started when a command asks for one.
    let key_time = keyboard.clone();
    let interface = crate::interface::Interface::new(auri_protocol::socket_path(), move || key_time.as_ref().and_then(|k| k.key_time()));
    let opener = interface.clone();
    let core = core.with_interface(move |what| opener.open(what));
    let core = if secure { core.with_secure_mode() } else { core };
    // The control socket. Auri reads the screen without it just the same.
    let (link, control_requests) = auri_control::link(CONTROL_REQUESTS);
    tell_synthesizer_failures(synthesizers_failed, link.clone());
    let core = core.with_restart(crate::restart::restarter(link.clone()));
    // NVDA's configuration profiles give the settings in force (in safe mode there are none, and nothing triggers them).
    let (profiles, later) = crate::configure::Profiles::open(config_path.as_deref(), file_settings, crate::settings::Overrides::of(&args));
    let triggered = config_path.is_some();
    // The add-ons, kept beside the configuration file: programs of their own (docs/developer/add-ons.md).
    let (addons, addon_asks) = crate::addons_run::open(config_path.as_deref(), &settings, args.disable_addons).unzip();
    let core = match (addons.clone(), addon_asks) {
        (Some(host), Some(asks)) => core.with_addons(Arc::new(host), asks),
        _ => core,
    };
    // Newer versions, looked for as NVDA does; never from the login screen or in safe mode.
    let updates = if triggered { crate::update::Updates::open(&settings) } else { None };
    let configure = Arc::new(crate::configure::Configure {
        state: tokio::sync::Mutex::new(crate::configure::State { config_path, user: user_keymap, keymap_path }),
        secure,
        wayland: session.is_wayland(),
        profiles,
        speech: speech_for_settings,
        ssip,
        speaks,
        listed: Default::default(),
        voice_languages: Default::default(),
        core: link.clone(),
        keyboard: keyboard.clone(),
        remote: Some(remote),
        agent,
        pending: Default::default(),
        display_keys,
        tray: crate::tray::Tray::new(!session.is_wayland()),
        addons: addons.clone(),
        interface: Some(interface.clone()),
        updates: updates.clone(),
        addon_pending: Default::default(),
    });
    crate::addons_run::start(addons.clone(), &configure);
    // What a command changes (Auri+V, the layout tables switch) goes into
    // the profile edited then, and is written to the file one change after
    // another, in the order it was made; the state owner does not wait for it.
    let core = core.with_saving(configure.keep_while_running(later));
    let core = if triggered { core.with_profiles(configure.clone()) } else { core };
    // Input help holds the keyboard itself, one key after another.
    let core = match keyboard.clone() {
        Some(k) => core.with_input_help(crate::input_help::switch(k, configure.clone(), input_tx.clone())),
        None => core,
    };
    // The voices of the synthesizer, for the synth settings ring and for the
    // language of the symbols: asked once the speech server runs, while the rest starts.
    let asker = configure.clone();
    let voices = tokio::spawn(async move { asker.tell_voices().await });
    let ours = interface.clone();
    let control = serve_control(&args, configure, ours, core.speech_viewer(), link, core.log());
    // Without the socket the requests from within Auri are still answered.
    let core = if control.is_some() { core.with_control(control_requests) } else { core.with_requests(control_requests) };
    // The interface is started now and waits unseen: the first menu then
    // opens as fast as every later one. Without the socket it has nobody to talk to.
    // With NVDA's speech viewer, when it is to be shown from the start: it
    // shows all that is said from then on, as NVDA's does.
    // Where no key reaches Auri nothing opens a menu.
    let starts = control.is_some() && !args.no_interface && !login.keyless;
    let viewer = (starts && settings.speech_viewer_at_startup && !secure).then(|| core.speech_viewer());
    if let Some(viewer) = &viewer {
        viewer.show(0);
    }
    if starts && !interface.open(if viewer.is_some() { "speech-viewer" } else { "idle" }) {
        tracing::warn!("Auri's interface could not be started; the menu will not open");
        if let Some(viewer) = &viewer {
            viewer.hide();
        }
    }
    // The windows that tell of one ask Auri through the control socket.
    if let Some(updates) = updates.filter(|_| control.is_some()) {
        updates.follow(interface.clone());
    }
    if let Some(path) = &args.transcript {
        match std::fs::File::create(path) {
            Ok(f) => core.log().lock().unwrap_or_else(std::sync::PoisonError::into_inner).set_transcript(Box::new(f)),
            Err(e) => {
                eprintln!("auri: cannot write the transcript to {}: {e}", path.display());
                if let Some(k) = &keyboard {
                    k.stop();
                }
                ducker.close().await;
                platform.shutdown().await;
                return EXIT_USAGE;
            }
        }
    }

    // The first words are said with the symbols of the voice's language too. They would
    // wait in any case: nothing is handed to a synthesizer while it lists its voices.
    if by_voice && tokio::time::timeout(FIRST_VOICES, voices).await.is_err() {
        tracing::warn!("the synthesizer did not list its voices in time: the symbols are said in their language once it has");
    }

    let call_timeout = Duration::from_millis(args.call_timeout_ms.clamp(50, 10_000));
    let guardian = keyboard.clone().map(|k| crate::keyboard::Guardian::spawn(heartbeat.clone(), k, call_timeout, input_tx));
    // The desktop's session manager and systemd, when either started Auri, hear what they wait for.
    let (stop, service) = (Arc::new(tokio::sync::Notify::new()), crate::systemd_notify::notifier());
    login.give_way_to_orca(speech_for_login, stop.clone());
    let registered = crate::session_client::register(stop.clone());
    let signals = crate::systemd_notify::Signals::catch();
    service.keep_alive(heartbeat);
    service.ready();
    let stats = core.run(crate::systemd_notify::until_asked_to_stop(signals, stop)).await;
    service.stopping();
    if let Some(r) = registered {
        r.unregister().await;
    }
    // Sessions end with Auri, and so do its windows and its add-ons.
    if let Some(host) = addons {
        host.stop().await;
    }
    drop(control);
    interface.stop();
    if let Some(g) = guardian {
        g.stop();
    }
    if let Some(k) = keyboard {
        k.stop();
    }
    // Other programs get their volumes back.
    ducker.close().await;
    let counters = platform.counters.clone();
    let calls = (
        platform.provider_calls(),
        counters.signals.load(Ordering::Relaxed),
        counters.forwarded.load(Ordering::Relaxed),
        counters.discarded.load(Ordering::Relaxed),
    );
    platform.shutdown().await;
    drop(session);
    report(&args, &stats, calls);
    if login.gave_way() {
        EXIT_OTHER_SCREEN_READER
    } else if stats.clean_exit {
        EXIT_OK
    } else {
        EXIT_CONNECTION_LOST
    }
}
