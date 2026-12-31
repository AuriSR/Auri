//! Auri, a screen reader for Linux.
//!
//! `auri` (or `auri run`) starts the screen reader in the current session.
//! The other subcommands talk to the Auri that is running.

mod addons_run;
mod agent;
mod agent_apps;
mod agent_chat;
mod agent_host;
mod agent_keys;
mod agent_screen;
mod awake;
mod backend;
#[cfg(test)]
mod catalogs;
mod cli;
mod cli_addon;
mod cli_update;
mod clipboard_read;
mod compositor;
mod configure;
mod controller;
mod debug_log;
mod desktop_register;
mod doctor;
mod ducking;
mod ducking_pactl;
#[cfg(test)]
mod guide_reference;
mod host;
mod input_help;
mod instance;
mod instance_replace;
mod interface;
mod java;
mod java_access;
mod java_attach;
mod java_discovery;
mod java_mute;
mod java_objects;
mod java_provider;
mod java_setup;
mod java_wire;
mod keyboard;
mod gnome_pointer;
mod kwin_script;
mod layout_compositor;
mod layout_feed;
mod link_pump;
mod login_front;
mod login_gdm;
mod login_greeters;
mod login_screen;
mod login_screen_files;
mod login_session;
mod math;
mod mutter_ramps;
mod ocr;
mod ocr_x11;
mod orca_service;
#[cfg(test)]
mod private_bus;
#[cfg(test)]
mod own_display;
mod pronounce;
mod provider_mux;
mod remote;
mod remote_store;
mod resources;
mod resources_cpu;
mod resources_gpu;
mod resources_storage;
mod resources_wifi;
mod resources_wifi_watch;
mod restart;
mod run;
mod screen;
mod screen_curtain;
mod screen_curtain_guard;
mod screen_curtain_ramps;
mod screen_image;
mod session;
mod session_client;
mod session_lock;
mod session_lock_spells;
mod settings;
mod sign_in;
mod sound_test;
mod speech_test;
mod sway_pointer;
mod systemd_notify;
mod terminal_cells;
mod terminal_front;
mod tray;
mod update;
mod visual_highlight;
mod wayland_curtain;
mod wayland_desktop;
mod wayland_highlight;
mod wayland_overlay;
mod wayland_picture;
mod wayland_pointer;
mod wayland_screen;
mod wine;
mod wine_access;
mod wine_acts;
mod wine_client;
mod wine_container;
mod wine_discovery;
mod wine_document;
mod wine_ia2;
mod wine_launchers;
mod wine_objects;
mod wine_pieces;
mod wine_prefix_files;
mod wine_records;
mod wine_runner;
mod wine_runs;
mod wine_setup;
mod wine_window;
mod x11_pointer;
mod x11_ramps;
mod x11_windows;

use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
// Options of `auri run` may be written without `run`, but not in front of a
// subcommand: there they would be accepted and then belong to nothing.
#[command(name = "auri", version, about = "Auri, a screen reader for Linux", args_conflicts_with_subcommands = true)]
struct Cli {
    #[command(subcommand)]
    command: Option<Action>,
    #[command(flatten)]
    run: RunArgs,
}

#[derive(Subcommand)]
enum Action {
    /// Start the screen reader (the default when no command is given).
    Run(RunArgs),
    /// Speak one sentence through the speech server and report timings.
    /// Makes sound; does not touch any running screen reader.
    SpeechTest(speech_test::SpeechTestArgs),
    /// Play Auri's sounds through the audio output, one after the other.
    /// Makes sound; does not touch any running screen reader.
    SoundTest(sound_test::SoundTestArgs),
    /// Undo a keyboard change left behind by an Auri that did not exit cleanly.
    Recover,
    /// Say whether Auri is running, and how it is.
    Status {
        #[arg(long)]
        json: bool,
    },
    /// Stop the running Auri.
    Quit,
    /// Stop the running Auri and start it again, as it was started.
    Restart {
        /// In debug mode: what Auri does is written into a file.
        #[arg(long)]
        debug: bool,
    },
    /// Open the Auri menu.
    Menu,
    /// Open the window in which Auri's settings are changed.
    Settings,
    /// Open the window in which the keyboard shortcuts of Auri's commands are changed.
    Shortcuts,
    /// List, describe, or run Auri's commands.
    Command {
        #[command(subcommand)]
        action: cli::CommandAction,
    },
    /// Print what Auri has said, oldest first, each line with its number.
    Output {
        /// Only what came after this number.
        #[arg(long)]
        since: Option<u64>,
        /// At most this many.
        #[arg(long)]
        limit: Option<u32>,
        /// Keep printing as Auri speaks, until interrupted or Auri stops.
        #[arg(long)]
        follow: bool,
        /// Also print what Auri decided not to say, and why.
        #[arg(long)]
        skips: bool,
        /// One JSON object per line.
        #[arg(long)]
        json: bool,
    },
    /// Wait for the running Auri.
    Wait {
        #[command(subcommand)]
        what: cli::WaitWhat,
    },
    /// What programs may do with the running Auri.
    Automation {
        #[command(subcommand)]
        action: cli::AutomationAction,
    },
    /// Show or check the configuration file. Needs no running Auri.
    Config {
        #[command(subcommand)]
        action: settings::ConfigAction,
    },
    /// Add-ons: list, install and remove them, and write your own.
    Addon {
        #[command(subcommand)]
        action: cli_addon::AddonAction,
    },
    /// Look for a newer version of Auri, download it and install it.
    Update {
        #[command(subcommand)]
        action: cli_update::UpdateAction,
    },
    /// Print the version of this program and of the running Auri.
    Version {
        #[arg(long)]
        json: bool,
    },
    /// Java programs: one started with Auri's agent in it, those that run and whether Auri reads them.
    Java {
        #[command(subcommand)]
        action: java_setup::JavaAction,
    },
    /// Programs written for NVDA, under Wine: a prefix Auri serves, a game run from Steam.
    Wine {
        #[command(subcommand)]
        action: wine_setup::WineAction,
    },
    /// The desktop's own choice of screen reader (MATE's): Auri, or its default again.
    Desktop {
        #[command(subcommand)]
        action: desktop_register::DesktopAction,
    },
    /// Whether the login screen (GDM's, or LightDM's GTK greeter) starts Auri, and with which settings.
    LoginScreen {
        #[command(subcommand)]
        action: login_screen::LoginScreenAction,
    },
    /// Internal: restores the keyboard when the Auri that started it disappears.
    #[command(hide = true)]
    KeymapGuardian { display: String, owner: u32 },
    /// Internal: shows the screen again when the Auri that made it black disappears.
    #[command(hide = true)]
    CurtainGuard { display: String, record: PathBuf, token: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum SpeechChoice {
    /// Speech Dispatcher.
    Speechd,
    /// No audio: record what would be spoken (for tests and silent runs).
    Recording,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum SoundChoice {
    /// The default audio output; while there is none, sounds are said in words.
    Output,
    /// No audio: record the sounds as played, without playing them (for tests and silent runs).
    Recording,
}

/// What programs connected to the control socket may do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Automation {
    /// Ask whether Auri runs, open its menu, stop it. Nothing else.
    Off,
    /// Also read what Auri says.
    Observe,
    /// Also run Auri's commands.
    Control,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Echo {
    Characters,
    Words,
    Both,
    None,
}

#[derive(Args, Clone, Debug)]
pub struct RunArgs {
    /// Read this configuration file instead of the one in the configuration directory.
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,
    /// Start with the default settings: no configuration file is read.
    #[arg(long)]
    safe_mode: bool,
    /// Secure mode, as on the login screen (where Auri is in it by itself): the
    /// settings for the login screen are read and nothing is saved, and what
    /// NVDA does not do on a secure screen is not done.
    #[arg(long)]
    secure: bool,
    /// Run no add-on (NVDA's --disable-addons): they stay installed, and
    /// the Add-ons window can still remove or disable them.
    #[arg(long)]
    disable_addons: bool,
    /// Speech backend.
    #[arg(long, value_enum, default_value_t = SpeechChoice::Speechd)]
    speech: SpeechChoice,
    /// Where Auri's sounds are played. Default: recording with --speech
    /// recording, the audio output otherwise.
    #[arg(long, value_enum)]
    sound: Option<SoundChoice>,
    /// Speech Dispatcher socket path (default: SPEECHD_ADDRESS, then the per-user socket).
    #[arg(long)]
    speech_socket: Option<PathBuf>,
    /// Speech Dispatcher output module. (This and the options below that have a
    /// setting in the configuration file win over the file.)
    #[arg(long)]
    speech_module: Option<String>,
    /// Speech language (for example en, tr).
    #[arg(long)]
    speech_language: Option<String>,
    /// Speech rate, -100 to 100.
    #[arg(long, allow_hyphen_values = true)]
    speech_rate: Option<i8>,
    /// Do not start the speech server when it is not running.
    #[arg(long)]
    no_autospawn: bool,
    /// Start even when another screen reader is running in this session.
    #[arg(long)]
    alongside: bool,
    /// Join a Remote Access session at start, by the link NVDA gives
    /// (`nvdaremote://host:port?key=…&mode=master|slave`), read from this
    /// file, or from standard input for `-`. Never the link itself: every
    /// user of the computer can read a command line, and the key in the
    /// link lets one into the session.
    #[arg(long, value_name = "FILE", value_parser = remote::link_file)]
    remote_link_file: Option<PathBuf>,
    /// Write a transcript of what is presented, and what is deliberately not, to this file.
    #[arg(long)]
    transcript: Option<PathBuf>,
    /// Write counters and latency measurements to this file on exit.
    #[arg(long)]
    stats_file: Option<PathBuf>,
    /// Deadline of one accessibility call, in milliseconds.
    #[arg(long, default_value_t = 800)]
    call_timeout_ms: u64,
    /// Diagnostic: subscribe to every object event class (they are counted and discarded).
    #[arg(long)]
    subscribe_all_events: bool,
    /// Do not start Auri's interface (menu, settings, shortcuts) together with Auri; it is then started when it is first asked for.
    #[arg(long)]
    no_interface: bool,
    /// Do not speak "Auri ready" and "Auri exiting".
    #[arg(long)]
    quiet_lifecycle: bool,
    /// Do not capture the keyboard: no Auri commands, focus is still announced.
    #[arg(long)]
    no_keyboard: bool,
    /// Key used as the Auri modifier: insert, kp-insert, capslock. May be given more than once.
    /// capslock changes the keyboard description for as long as Auri runs.
    /// Default: insert and kp-insert.
    #[arg(long = "auri-key", value_name = "KEY")]
    auri_keys: Vec<String>,
    /// Keyboard layout the default key bindings are chosen for: desktop (with a numeric keypad) or laptop.
    /// Default: desktop.
    #[arg(long)]
    layout: Option<String>,
    /// What is spoken while typing: characters, words, both, or none.
    /// Password fields never echo more than "star". Default: characters.
    #[arg(long, value_enum)]
    echo: Option<Echo>,
    /// What programs run by you may do with Auri through its control socket.
    /// Off by default: they can then only ask whether Auri runs, and stop it.
    #[arg(long, value_enum, default_value_t = Automation::Off)]
    automation: Automation,
    /// Debug mode: write what Auri does into a file, `auri-debug.log`, in
    /// the folder the settings name. No text of an application is in it.
    #[arg(long)]
    debug_logging: bool,
    /// Log level: error, warn, info, debug, trace.
    #[arg(long, default_value = "warn")]
    log_level: String,
}

fn main() -> ExitCode {
    // What started Auri left word for it in the environment, which no program Auri starts is to inherit.
    systemd_notify::take_environment();
    session_client::take_startup_id();
    restart::take_environment();
    let cli = Cli::parse();
    // None of these needs a runtime.
    let command = match cli.command {
        Some(Action::Recover) => return ExitCode::from(keyboard::recover()),
        Some(Action::SoundTest(a)) => return ExitCode::from(sound_test::sound_test(a)),
        Some(Action::KeymapGuardian { display, owner }) => return ExitCode::from(keyboard::keymap_guardian(&display, owner)),
        Some(Action::CurtainGuard { display, record, token }) => return ExitCode::from(screen_curtain_guard::guard(&display, &record, &token)),
        Some(Action::Status { json }) => return ExitCode::from(cli::status(json)),
        Some(Action::Quit) => return ExitCode::from(cli::run_command("auri.quit", 1, false)),
        Some(Action::Restart { debug }) => {
            return ExitCode::from(cli::run_command(if debug { "auri.restart-debug" } else { "auri.restart" }, 1, false))
        }
        Some(Action::Menu) => return ExitCode::from(cli::run_command("menu.open", 1, false)),
        Some(Action::Settings) => return ExitCode::from(cli::run_command("settings.open", 1, false)),
        Some(Action::Shortcuts) => return ExitCode::from(cli::run_command("shortcuts.open", 1, false)),
        Some(Action::Command { action }) => return ExitCode::from(cli::command(action)),
        Some(Action::Output { since, limit, follow, skips, json }) => return ExitCode::from(cli::output(since, limit, follow, skips, json)),
        Some(Action::Wait { what }) => return ExitCode::from(cli::wait(what)),
        Some(Action::Automation { action }) => return ExitCode::from(cli::automation(action)),
        Some(Action::Version { json }) => return ExitCode::from(cli::version(json)),
        Some(Action::Config { action }) => return ExitCode::from(settings::command(action)),
        Some(Action::Addon { action }) => return ExitCode::from(cli_addon::command(action)),
        Some(Action::Update { action }) => return ExitCode::from(cli_update::command(action)),
        Some(Action::Java { action }) => return ExitCode::from(java_setup::command(action)),
        Some(Action::Wine { action }) => return ExitCode::from(wine_setup::command(action)),
        Some(Action::Desktop { action }) => return ExitCode::from(desktop_register::command(action)),
        Some(Action::LoginScreen { action }) => return ExitCode::from(login_screen::command(action)),
        other => other,
    };
    let runtime = match tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().thread_name("auri").build() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("auri: cannot start the runtime: {e}");
            return ExitCode::from(1);
        }
    };
    let code = match command {
        Some(Action::SpeechTest(a)) => runtime.block_on(speech_test::speech_test(a)),
        Some(Action::Run(a)) => runtime.block_on(run::run(a)),
        Some(_) => unreachable!("handled above"),
        None => runtime.block_on(run::run(cli.run)),
    };
    // Do not wait for tasks blocked on a peer that will never answer.
    runtime.shutdown_timeout(std::time::Duration::from_millis(500));
    ExitCode::from(code)
}
