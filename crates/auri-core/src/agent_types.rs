//! What the agent's task and the state owner say to each other (docs/developer/agent.md).

use auri_ax::{NodeId, Rect};
use tokio::sync::{mpsc, oneshot};

/// What the state owner asks of the agent's task.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentRequest {
    /// A command of the agent (`agent.chat`, `agent.stop`, `agent.new`).
    Command(String),
}

/// Why the agent is told nothing and does nothing now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentBlocked {
    /// A lock screen is up.
    Locked,
    /// The application in front is in sleep mode.
    Asleep,
}

/// An object of the window in front, as the agent is told of it.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentObject {
    pub node: NodeId,
    /// How deep it is among the objects told.
    pub depth: usize,
    /// The role, in English: `push-button`, `check-box`.
    pub role: String,
    pub name: String,
    /// What it holds or is set to. Never what a password field holds.
    pub value: Option<String>,
    pub states: Vec<String>,
    /// A field made for passwords, or one that shows only the characters that stand for hidden ones.
    pub secret: bool,
    /// Where it is in its window.
    pub rect: Option<Rect>,
    pub focused: bool,
}

/// A window that was looked at, as what is done for the agent is bound to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentWindowId {
    /// One that tells a screen reader of itself.
    Accessible(NodeId),
    /// One that tells nothing (a game, a player), by the window system's number.
    Plain(u32),
}

/// The application the user is in: the conversations with the agent are told apart by it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentApplication {
    /// One that tells a screen reader of itself, by its name.
    Named(String),
    /// One whose window tells nothing, by its process.
    Process(u32),
    /// The same, where the window system does not say whose the window is: by the window's number.
    Window(u32),
}

/// The window in front.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AgentWindow {
    /// The window itself: what is done for the agent is done while it is in front. `None`: none is in front.
    pub window: Option<AgentWindowId>,
    pub application: String,
    pub title: String,
    pub objects: Vec<AgentObject>,
    /// Not all of the window could be looked at.
    pub partial: bool,
    /// The width and the height of the window, when the application tells.
    pub size: Option<(i32, i32)>,
    /// The window is one of Auri's own: nothing of it is told.
    pub own: bool,
    /// No window that tells a screen reader anything is in front.
    pub none: bool,
    /// A window that tells a screen reader nothing is in front (a game, a
    /// player); `title` is its title, as the window system has it.
    pub plain: bool,
}

/// What has the focus, as the agent is told of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentFocus {
    pub name: String,
    /// A field made for passwords, or one that shows only the characters that stand for hidden ones.
    pub secret: bool,
}

/// Something the agent does.
#[derive(Clone, Debug, PartialEq)]
pub enum AgentAct {
    /// What Enter or a click does to the object.
    Activate(NodeId),
    Focus(NodeId),
    /// The pointer clicked in the middle of the object.
    Click {
        node: NodeId,
        right: bool,
        double: bool,
    },
    /// These characters typed where the caret is. `secret`: the user
    /// allowed them to go into a password field; without it nothing is
    /// typed into one.
    Type {
        text: String,
        secret: bool,
    },
    /// A key pressed with the keys held with it (`control+s`), so many
    /// times. `secret` as for typing, for a key that types a character.
    Key {
        keys: String,
        times: u8,
        secret: bool,
    },
    /// A command of Auri.
    Command(String),
    /// The pointer is about to be used by the agent's task itself: what comes back of it is Auri's own.
    Pointer,
}

/// What the agent's task asks of the state owner.
#[derive(Debug)]
pub enum AgentAsk {
    /// The window in front and its objects.
    Look(oneshot::Sender<Result<AgentWindow, AgentBlocked>>),
    /// Whether the agent may work now, and if so whether the window in front is one of Auri's own.
    Front(oneshot::Sender<Result<bool, AgentBlocked>>),
    /// The text of an object from its character `from` on, as much as is
    /// given at once and one character more when it goes on; `Err` says why there is none, in English.
    Text { node: NodeId, from: usize, reply: oneshot::Sender<Result<String, String>> },
    /// What has the focus now; `None` when nothing has, or nothing may be told.
    Focused(oneshot::Sender<Option<AgentFocus>>),
    /// Whether the focus is in this object: on it, or on an object inside it.
    FocusIn { node: NodeId, reply: oneshot::Sender<bool> },
    /// Where the object is in its window now; `None` when it is there no
    /// more, the application does not say, or nothing may be told.
    Where { node: NodeId, reply: oneshot::Sender<Option<Rect>> },
    /// Do something, while `window` (the one that was looked at) is still
    /// in front; `Err` says why it was not done, in English.
    Act { act: AgentAct, window: Option<AgentWindowId>, reply: oneshot::Sender<Result<(), String>> },
    /// The commands of Auri whose names or descriptions hold the words of `query`.
    Commands { query: String, reply: oneshot::Sender<Vec<(String, String, String)>> },
    /// Say this to the user; cutting off what is being said when `interrupt`.
    Say { text: String, interrupt: bool },
    /// Open one of Auri's windows (the chat, a question).
    Open(String),
    /// The application the user is in; with one of Auri's own windows in
    /// front, the one before it. `None` when none is known.
    Application(oneshot::Sender<Option<AgentApplication>>),
}

/// The next request of the agent's task; never, without one.
pub(in crate::core) async fn next_ask(asks: &mut Option<mpsc::Receiver<AgentAsk>>) -> AgentAsk {
    match asks {
        Some(rx) => match rx.recv().await {
            Some(ask) => ask,
            None => {
                *asks = None;
                std::future::pending().await
            }
        },
        None => std::future::pending().await,
    }
}
