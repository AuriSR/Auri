//! Auri's core runtime.
//!
//! One task — the state owner — owns all screen reader state. It reads a
//! bounded event queue, runs each event as a cancellable job against an
//! accessibility provider, commits the result, asks the presentation engine
//! what to say, and hands the result to the speech queue. Everything
//! presented is recorded in the output log.
//!
//! The core is generic over [`auri_ax::Provider`], so the same code runs
//! against the platform and against the in-memory provider used in tests.

mod commands;
mod core;
mod log;
mod queue;

pub use crate::core::{layers, agent_runs, AgentAct, AgentApplication, AgentAsk, AgentBlocked, AgentFocus, AgentObject, AgentRequest, AgentWindow, AgentWindowId, AGENT_ASKS, Battery, Cells, ClipboardUnread, CellsAsk, Core, CoreConfig, Curtain, Ducking, Frame, FrameKind, ScreenArea, Highlighter, Host, HostNews, MarkNews, MathReader, MathWords, MouseButton, PlainWindow, PointerNews, PowerStatus, Reached, Recognition, RecognitionError, RecognizedLine, RecognizedWord, Recognizer, RemoteOutput, RemoteRequest, ResourceAsk, Stats, REMOTE_OUTPUTS, REMOTE_SPEECH_WAITING, TerminalAsk, TerminalFront, Typing, WifiNews, CHANGE_GROUP, COMMAND_GROUP, FOCUS_GROUP, TEXT_GROUP};
pub use commands::{
    command_infos, lookup as lookup_command, profile_of, Category, CommandSpec, FormatKey, Heartbeat, KeyCause, KeyPass, MoveUnit, UserInput,
    COMMANDS, PROFILE_COMMAND,
};
pub use log::{Entry, EntryKind, LogView, OutputLog, SharedLog};
pub use queue::EventQueue;
