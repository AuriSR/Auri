//! The commands of Remote Access, as NVDA runs them: none while Remote
//! Access is disabled (but disconnecting from a session that goes on all
//! the same), a question before a controlled computer disconnects, the other
//! computer muted when the keyboard comes back here, and the session joined
//! when Auri starts.

use super::{remote_store, Manager};
use auri_i18n::RemoteMessage;
use auri_protocol::{RemoteConnect, RemoteMode, RemoteServer};
use auri_remote::{message, Action, Mode, Notice};

impl Manager {
    pub(super) async fn command(&mut self, id: &str) {
        let connected = self.live.is_some();
        // NVDA blocks every action of Remote Access while it is disabled.
        if !self.settings.enabled && !connected {
            return self.tell(RemoteMessage::Disabled);
        }
        match id {
            "remote.toggle-connection" | "remote.disconnect" if connected => self.disconnect_asked(),
            "remote.toggle-connection" | "remote.connect" if !connected => self.open("remote-connect"),
            "remote.connect" => self.tell(RemoteMessage::AlreadyConnected),
            "remote.copy-link" if connected => {
                let url = self.live.as_ref().map(|l| l.link.to_url()).unwrap_or_default();
                if self.parts.keyboard.as_ref().is_some_and(|k| k.clipboard_set(&url)) {
                    self.tell(RemoteMessage::CopiedLink);
                }
            }
            "remote.push-clipboard" if connected => {
                let display = self.parts.display.clone();
                let text = tokio::task::spawn_blocking(move || remote_store::clipboard_text(display.as_deref())).await.ok().flatten();
                let actions = self.live.as_ref().map(|l| l.session.push_clipboard(text)).unwrap_or_default();
                self.act(actions);
            }
            "remote.switch-control" if connected => {
                let Some(live) = &mut self.live else { return };
                let mut actions = live.session.switch_control();
                // Back to this computer: NVDA mutes the other one, when the setting says so.
                let back_here = actions.contains(&Action::SendKeys(false));
                if back_here && self.settings.mute_on_local_control && !live.session.is_muted() {
                    actions.extend(live.session.toggle_mute().into_iter().filter(|a| !matches!(a, Action::StopSpeech)));
                }
                self.act(actions);
            }
            "remote.mute" | "remote.send-sas" if connected => {
                let Some(live) = &mut self.live else { return };
                let actions = match id {
                    "remote.mute" => live.session.toggle_mute(),
                    _ if live.session.mode == Mode::Leader && live.session.joined() => vec![Action::Send(message::send_sas())],
                    _ => vec![Action::Tell(Notice::NotControlling)],
                };
                self.act(actions);
            }
            _ => self.tell(RemoteMessage::NotConnected),
        }
    }

    /// Disconnecting was asked for: a controlled computer asks first, when
    /// the setting says so, as NVDA asks.
    fn disconnect_asked(&mut self) {
        let controlled = self.live.as_ref().is_some_and(|l| l.session.mode == Mode::Follower && l.session.joined());
        if controlled && self.settings.confirm_disconnect_as_follower {
            self.open("remote-confirm");
        } else {
            self.end(true);
        }
    }

    /// Join the session of the settings, as NVDA does after it starts:
    /// with Remote Access enabled, the automatic connection on, and what it
    /// needs (a host and a key, or a key for a server hosted here).
    pub(super) async fn autoconnect(&mut self) {
        let s = self.settings.clone();
        if !(s.enabled && s.autoconnect) {
            return;
        }
        let key = s.key.clone().unwrap_or_default();
        let local = s.server == "local";
        let host = s.host.clone().unwrap_or_default();
        if key.trim().is_empty() || (!local && host.trim().is_empty()) {
            tracing::warn!("remote access: the automatic connection lacks its host or its key");
            return;
        }
        let what = RemoteConnect {
            mode: if s.mode == "leader" { RemoteMode::Leader } else { RemoteMode::Follower },
            server: if local { RemoteServer::Local } else { RemoteServer::Existing },
            host,
            port: s.port,
            key,
        };
        if let Err(why) = self.connect(what, false).await {
            tracing::warn!(%why, "remote access: the automatic connection was not made");
        }
    }
}
