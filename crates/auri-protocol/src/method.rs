//! Method names.

pub const HELLO: &str = "hello";
pub const SESSION_INFO: &str = "session.info";
pub const SESSION_ELEVATE: &str = "session.elevate";
pub const SESSION_CLOSE: &str = "session.close";
pub const STATUS_GET: &str = "status.get";
pub const COMMAND_LIST: &str = "command.list";
pub const COMMAND_DESCRIBE: &str = "command.describe";
pub const COMMAND_RUN: &str = "command.run";
pub const OUTPUT_GET: &str = "output.get";
pub const OUTPUT_LAST: &str = "output.last";
pub const WAIT_SETTLED: &str = "wait.settled";
pub const BARRIER: &str = "barrier";
pub const AUTOMATION_STATUS: &str = "automation.status";
pub const AUTOMATION_ENABLE: &str = "automation.enable";
pub const AUTOMATION_DISABLE: &str = "automation.disable";
pub const CONFIG_DESCRIBE: &str = "config.describe";
pub const CONFIG_CHOICES: &str = "config.choices";
pub const CONFIG_SET: &str = "config.set";
pub const CONFIG_RESET: &str = "config.reset";
/// NVDA's Select Synthesizer dialog: `config.set`, answered once the synthesizer speaks or cannot.
pub const SYNTHESIZER_CHOOSE: &str = "synthesizer.choose";
pub const KEYMAP_DESCRIBE: &str = "keymap.describe";
pub const KEYMAP_PREVIEW: &str = "keymap.preview";
pub const KEYMAP_SET: &str = "keymap.set";
pub const KEYMAP_RESET: &str = "keymap.reset";
pub const KEYMAP_CAPTURE: &str = "keymap.capture";
pub const REMOTE_DESCRIBE: &str = "remote.describe";
pub const REMOTE_CONNECT: &str = "remote.connect";
pub const REMOTE_GENERATE_KEY: &str = "remote.generate-key";
pub const REMOTE_TRUST: &str = "remote.trust";
pub const REMOTE_DISCONNECT: &str = "remote.disconnect";
pub const REMOTE_FORGET: &str = "remote.forget-trusted";
pub const ELEMENTS_LIST: &str = "elements.list";
pub const ELEMENTS_ACT: &str = "elements.act";
pub const FIND_DESCRIBE: &str = "find.describe";
pub const FIND_RUN: &str = "find.run";
pub const MESSAGE_DESCRIBE: &str = "message.describe";
pub const MESSAGE_COPY: &str = "message.copy";
/// The notifications Auri said (Orca's notification list).
pub const NOTIFICATIONS_DESCRIBE: &str = "notifications.describe";
pub const NOTIFICATIONS_CLEAR: &str = "notifications.clear";
pub const DICTIONARY_DESCRIBE: &str = "dictionary.describe";
pub const DICTIONARY_SET: &str = "dictionary.set";
pub const SYMBOLS_DESCRIBE: &str = "symbols.describe";
pub const SYMBOLS_SET: &str = "symbols.set";
pub const PROFILES_DESCRIBE: &str = "profiles.describe";
pub const PROFILES_ACTIVATE: &str = "profiles.activate";
pub const PROFILES_CREATE: &str = "profiles.create";
pub const PROFILES_RENAME: &str = "profiles.rename";
pub const PROFILES_DELETE: &str = "profiles.delete";
pub const PROFILES_SET_TRIGGERS: &str = "profiles.set-triggers";
pub const PROFILES_DISABLE_TRIGGERS: &str = "profiles.disable-triggers";
pub const PROFILES_SAY_EDITING: &str = "profiles.say-editing";
pub const ADDONS_DESCRIBE: &str = "addons.describe";
pub const ADDONS_INSPECT: &str = "addons.inspect";
pub const ADDONS_INSTALL: &str = "addons.install";
pub const ADDONS_REMOVE: &str = "addons.remove";
pub const ADDONS_SET_ENABLED: &str = "addons.set-enabled";
pub const ADDONS_SETTINGS_DESCRIBE: &str = "addons.settings-describe";
pub const ADDONS_SETTINGS_SET: &str = "addons.settings-set";
pub const ADDONS_HELP: &str = "addons.help";
/// What an add-on asks the user in a window: the question that waits longest.
pub const ADDONS_DIALOG: &str = "addons.dialog";
/// What the user answered to it.
pub const ADDONS_DIALOG_ANSWER: &str = "addons.dialog-answer";
/// What is installed changed on the disk: start and end add-ons to match.
pub const ADDONS_RESCAN: &str = "addons.rescan";
/// Bring up the window that asks whether to install the bundle named.
pub const ADDONS_OPEN: &str = "addons.open";
/// Auri Agent: the chat as it stands, waited for.
pub const AGENT_STATE: &str = "agent.state";
pub const AGENT_SEND: &str = "agent.send";
pub const AGENT_STOP: &str = "agent.stop";
pub const AGENT_NEW: &str = "agent.new";
/// Open the chat as its key does: with the conversation of the application the user is in.
pub const AGENT_OPEN: &str = "agent.open";
pub const AGENT_ANSWER: &str = "agent.answer";
pub const AGENT_DESCRIBE: &str = "agent.describe";
pub const AGENT_KEY_SET: &str = "agent.key-set";
pub const AGENT_MODELS: &str = "agent.models";
pub const INTERFACE_DIALOG_PENDING: &str = "interface.dialog-pending";
/// A window of the interface came up behind the others: the desktop did not give it the keyboard.
pub const INTERFACE_WINDOW_BEHIND: &str = "interface.window-behind";
/// An update was installed: Auri starts the new one, which takes its place.
pub const INTERFACE_RESTART: &str = "interface.restart";
/// NVDA's exit dialog is shown: Auri does not end without it.
pub const INTERFACE_EXIT_SHOWN: &str = "interface.exit-shown";
/// The answer to the warning before the screen is made black: `{"yes": bool}`.
pub const INTERFACE_CURTAIN_ANSWER: &str = "interface.curtain-answer";
/// The icons in the system tray, and what is done with one.
pub const TRAY_DESCRIBE: &str = "tray.describe";
pub const TRAY_PRESS: &str = "tray.press";
pub const TRAY_MENU: &str = "tray.menu";
pub const TRAY_CHOOSE: &str = "tray.choose";
pub const TRAY_MENU_CLOSED: &str = "tray.menu-closed";
/// The open windows, as a taskbar shows them.
pub const WINDOWS_DESCRIBE: &str = "windows.describe";
pub const WINDOWS_ACTIVATE: &str = "windows.activate";
/// What the speech viewer shows, waited for.
pub const SPEECH_VIEWER_GET: &str = "speech-viewer.get";
pub const SPEECH_VIEWER_SET: &str = "speech-viewer.set";
