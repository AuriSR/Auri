//! Auri's configuration.
//!
//! One plain text file, `config.toml`, that holds only what differs from the
//! defaults. This crate knows every setting (its type, default, allowed
//! values, and description), reads the file, and decides what to do with what
//! it finds. One rule governs all of it: **nothing in a configuration file can
//! keep Auri from starting and speaking.** A bad value costs only its own
//! setting; a file that cannot be parsed is moved aside, never deleted, and
//! the defaults are used.
//!
//! The crate does not know what the settings are for: the program that starts
//! Auri maps them onto the subsystems. See docs/developer/configuration-and-localization.md.
//!
//! It also holds NVDA's configuration profiles: files beside the
//! configuration file that hold some settings each, laid over it while a
//! trigger applies or the user activated one ([`Profiles`]).

mod keymap_file;
mod load;
mod profile_files;
mod profiles;
mod schema;
mod sections;
mod settings;
mod trigger_file;
mod write;

pub use keymap_file::{inspect_keymap, keymap_path, load_keymap, parse_keymap, render_keymap, save_keymap, KeymapEntry, LoadedKeymap};
pub use load::{
    check, config_path, default_file, folder, inspect, keep_last_good, load, parse, safe_mode, show, state_dir, without_remote_access, Loaded, ParseError,
    Problem, ProblemKind,
};
pub use profile_files::{
    create_profile, delete_profile, list_profiles, load_profile, open_profiles, parse_profile, profile_name, profile_path, profiles_dir,
    rename_profile, LoadedProfile, OpenedProfiles, MAX_PROFILE_NAME_BYTES,
};
pub use profiles::{application_trigger, Description, Edit, Overlay, ProfileError, ProfileState, Profiles, Toggled, INTERFACE, SAY_ALL};
pub use schema::{base_only_sections, is_base_only, specs, Fixed, Kind, Spec, Value, SCHEMA_VERSION};
pub use sections::{AgentSettings, BrailleSettings, EloquenceSettings, MathSettings, MouseSettings, OcrSettings, RemoteSettings, ResourceMonitorSettings, ScreenCurtainSettings, VisualHighlightSettings};
pub use settings::{Echo, Settings};
pub use trigger_file::{is_trigger, load_triggers, parse_triggers, render_triggers, save_triggers, triggers_path, LoadedTriggers};
pub use write::{render, render_profile, render_profile_keys, save, save_profile, save_profile_keys, write_atomically, SaveError};
