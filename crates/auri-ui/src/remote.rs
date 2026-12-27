//! The windows of Remote Access: NVDA's Connect dialog (the mode, the
//! server, its host or port, the key), and its question about a server's
//! certificate that could not be verified.

use crate::drop_down::drop_down;
use crate::{dialogs, Ctx};
use auri_i18n::{remote_ui, RemoteUi, Ui};
use auri_protocol::{RemoteConnect, RemoteDescription, RemoteMode, RemoteServer};
use gtk::prelude::*;
use gtk::{gdk, glib};
use serde_json::json;
use std::rc::Rc;
use std::time::Duration;

fn words(ctx: &Ctx, text: RemoteUi<'_>) -> String {
    remote_ui(ctx.language.get(), text)
}

/// A row: the label, with its mnemonic, and what it labels.
fn row(panel: &gtk::Box, text: &str, control: &(impl IsA<gtk::Widget> + IsA<gtk::Accessible>)) -> gtk::Box {
    let line = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(12).build();
    let label = gtk::Label::with_mnemonic(text);
    label.set_xalign(0.0);
    label.set_mnemonic_widget(Some(control));
    control.update_property(&[gtk::accessible::Property::Label(&text.replace('_', ""))]);
    control.update_relation(&[gtk::accessible::Relation::LabelledBy(&[label.upcast_ref()])]);
    line.append(&label);
    control.set_hexpand(true);
    line.append(control);
    panel.append(&line);
    line
}

/// A key for a server hosted here, as NVDA makes one (and as
/// `auri_remote::protocol::local_key`, which the interface does not link):
/// seven digits, the first not 0, from the system's randomness. `None` when
/// that cannot be read: a key that can be guessed is never made.
fn local_key() -> Option<String> {
    key_digits(random_bytes())
}

/// Seven digits of a key from random bytes, as NVDA makes one: the first 1
/// to 8, the others 0 to 8. Each digit is as likely as any other: a byte
/// past the last whole run of the digits' range is passed by. `None` when
/// the bytes run out, or too many are passed by.
fn key_digits(mut next: impl FnMut() -> Option<u8>) -> Option<String> {
    let mut key = String::with_capacity(7);
    for _ in 0..1000 {
        if key.len() == 7 {
            return Some(key);
        }
        let (first, range) = if key.is_empty() { (b'1', 8u16) } else { (b'0', 9u16) };
        let byte = u16::from(next()?);
        if byte < 256 - 256 % range {
            key.push(char::from(first + (byte % range) as u8));
        }
    }
    (key.len() == 7).then_some(key)
}

/// The system's random bytes, read as they are needed. `None` once they cannot be.
fn random_bytes() -> impl FnMut() -> Option<u8> {
    use std::io::Read;
    let mut random = std::fs::File::open("/dev/urandom").ok();
    let mut bytes = [0u8; 16];
    let mut at = bytes.len();
    move || {
        if at == bytes.len() {
            random.as_mut()?.read_exact(&mut bytes).ok()?;
            at = 0;
        }
        at += 1;
        Some(bytes[at - 1])
    }
}

/// Open the Connect dialog, filled with the connection made last.
pub fn open_connect(ctx: &Rc<Ctx>) {
    let for_answer = ctx.clone();
    ctx.link.call("remote.describe", serde_json::Value::Null, move |described: Result<RemoteDescription, _>| match described {
        Ok(d) => connect_window(&for_answer, d.last),
        Err(failure) => for_answer.failed(None, failure),
    });
}

fn connect_window(ctx: &Rc<Ctx>, last: RemoteConnect) {
    let title = words(ctx, RemoteUi::ConnectTitle);
    let window = gtk::Window::builder().application(&ctx.app).title(title.as_str()).resizable(false).build();
    let panel = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).margin_top(16).margin_bottom(16).margin_start(16).margin_end(16).build();
    let (follower, leader) = (words(ctx, RemoteUi::ModeFollower), words(ctx, RemoteUi::ModeLeader));
    let mode = drop_down(&[follower.as_str(), leader.as_str()]);
    mode.set_selected(u32::from(last.mode == RemoteMode::Leader));
    row(&panel, &words(ctx, RemoteUi::Mode), &mode);
    let (existing, local) = (words(ctx, RemoteUi::UseExisting), words(ctx, RemoteUi::HostLocally));
    let server = drop_down(&[existing.as_str(), local.as_str()]);
    server.set_selected(u32::from(last.server == RemoteServer::Local));
    row(&panel, &words(ctx, RemoteUi::Server), &server);
    let host = gtk::Entry::builder().text(last.host.as_str()).activates_default(true).build();
    let host_row = row(&panel, &words(ctx, RemoteUi::Host), &host);
    let port = gtk::Entry::builder().text(if last.port == 0 { "6837".to_string() } else { last.port.to_string() }).activates_default(true).build();
    let port_row = row(&panel, &words(ctx, RemoteUi::Port), &port);
    let key = gtk::Entry::builder().text(last.key.as_str()).activates_default(true).build();
    row(&panel, &words(ctx, RemoteUi::Key), &key);
    let generate = gtk::Button::with_mnemonic(&words(ctx, RemoteUi::GenerateKey));
    panel.append(&generate);
    // The fields of the server chosen: a host to reach, or a port to listen on.
    // Every handler holds the dialog and its fields weakly: a closed dialog is let go.
    let show = {
        let (host_row, port_row) = (host_row.downgrade(), port_row.downgrade());
        move |server: &gtk::DropDown| {
            let here = server.selected() == 1;
            if let (Some(host_row), Some(port_row)) = (host_row.upgrade(), port_row.upgrade()) {
                host_row.set_visible(!here);
                port_row.set_visible(here);
            }
        }
    };
    show(&server);
    server.connect_selected_notify(move |server| show(server));
    {
        let (ctx, weak) = (Rc::downgrade(ctx), (server.downgrade(), host.downgrade(), key.downgrade(), window.downgrade()));
        generate.connect_clicked(move |_| {
            let (Some(ctx), Some(server), Some(host), Some(key), Some(window)) = (ctx.upgrade(), weak.0.upgrade(), weak.1.upgrade(), weak.2.upgrade(), weak.3.upgrade())
            else {
                return;
            };
            if server.selected() == 1 {
                // Without randomness the field keeps what it had.
                if let Some(made) = local_key() {
                    key.set_text(&made);
                }
                key.grab_focus();
                return;
            }
            let (key, window, ctx_for) = (key.downgrade(), window.downgrade(), ctx.clone());
            let asked = host.text().to_string();
            ctx.link.call_within("remote.generate-key", json!({ "host": asked }), Duration::from_secs(20), move |made: Result<String, _>| match made {
                Ok(made) => {
                    if let Some(key) = key.upgrade() {
                        key.set_text(&made);
                        key.grab_focus();
                    }
                }
                Err(_) => dialogs::tell(
                    &ctx_for.app,
                    window.upgrade().as_ref(),
                    &words(&ctx_for, RemoteUi::ErrorTitle),
                    &words(&ctx_for, RemoteUi::CannotConnect { host: &asked }),
                    &ctx_for.text(Ui::Ok),
                    || {},
                ),
            });
        });
    }
    let buttons = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(8).halign(gtk::Align::End).build();
    let ok = gtk::Button::with_label(&ctx.text(Ui::Ok));
    let cancel = gtk::Button::with_label(&ctx.text(Ui::Cancel));
    buttons.append(&ok);
    buttons.append(&cancel);
    panel.append(&buttons);
    window.set_child(Some(&panel));
    window.set_default_widget(Some(&ok));
    dialogs::destroys(&cancel, &window);
    {
        let ctx = Rc::downgrade(ctx);
        let fields = (window.downgrade(), mode.downgrade(), server.downgrade(), host.downgrade(), port.downgrade(), key.downgrade());
        ok.connect_clicked(move |_| {
            let (Some(ctx), Some(window), Some(mode), Some(server), Some(host), Some(port), Some(key)) =
                (ctx.upgrade(), fields.0.upgrade(), fields.1.upgrade(), fields.2.upgrade(), fields.3.upgrade(), fields.4.upgrade(), fields.5.upgrade())
            else {
                return;
            };
            let asked = RemoteConnect {
                mode: if mode.selected() == 1 { RemoteMode::Leader } else { RemoteMode::Follower },
                server: if server.selected() == 1 { RemoteServer::Local } else { RemoteServer::Existing },
                host: host.text().trim().to_string(),
                port: port.text().trim().parse().unwrap_or(6837),
                key: key.text().trim().to_string(),
            };
            // NVDA does not go on without a host to reach and a key.
            if asked.key.is_empty() {
                key.grab_focus();
                return;
            }
            if asked.server == RemoteServer::Existing && asked.host.is_empty() {
                host.grab_focus();
                return;
            }
            let (ctx_for, window_for) = (ctx.clone(), window.downgrade());
            let host_text = asked.host.clone();
            ctx.link.call("remote.connect", json!(asked), move |done: Result<serde_json::Value, _>| match done {
                Ok(_) => {
                    if let Some(window) = window_for.upgrade() {
                        window.destroy();
                    }
                }
                Err(_) => dialogs::tell(
                    &ctx_for.app,
                    window_for.upgrade().as_ref(),
                    &words(&ctx_for, RemoteUi::ErrorTitle),
                    &words(&ctx_for, RemoteUi::CannotConnect { host: &host_text }),
                    &ctx_for.text(Ui::Ok),
                    || {},
                ),
            });
        });
    }
    let keys = gtk::EventControllerKey::new();
    {
        let window = window.downgrade();
        keys.connect_key_pressed(move |_, key, _, _| match (key, window.upgrade()) {
            (gdk::Key::Escape, Some(window)) => {
                window.destroy();
                glib::Propagation::Stop
            }
            _ => glib::Propagation::Proceed,
        });
    }
    window.add_controller(keys);
    // Opened by a key of Auri's, as the windows of browse mode are: its focus is said once it is active.
    crate::opened_by_a_key(&window);
    window.present();
    mode.grab_focus();
    crate::shown(&window);
}

/// Ask whether to trust the certificate that waits, as NVDA asks.
pub fn open_trust(ctx: &Rc<Ctx>) {
    let for_answer = ctx.clone();
    ctx.link.call("remote.describe", serde_json::Value::Null, move |described: Result<RemoteDescription, _>| {
        let ctx = for_answer;
        let Ok(RemoteDescription { untrusted: Some((_, fingerprint)), .. }) = described else { return };
        let answers = [ctx.text(Ui::Yes), ctx.text(Ui::No)];
        let text = words(&ctx, RemoteUi::SecurityWarning { fingerprint: &fingerprint });
        let asker = ctx.clone();
        dialogs::ask(&ctx.app, None, &words(&ctx, RemoteUi::SecurityWarningTitle), &text, &answers, (1, 1), move |answer| {
            asker.link.call("remote.trust", json!({ "accept": answer == 0 }), |_: Result<serde_json::Value, _>| {});
        });
    });
}

/// The button of the Remote Access category of the settings window that
/// forgets every trusted fingerprint, after NVDA's question. It works only
/// while there are some.
pub fn forget_button(ctx: &Rc<Ctx>, window: &gtk::Window, panel: &gtk::Box) {
    let text = words(ctx, RemoteUi::DeleteFingerprints);
    let button = gtk::Button::builder().label(text.as_str()).halign(gtk::Align::Start).sensitive(false).build();
    button.update_property(&[gtk::accessible::Property::Label(text.as_str())]);
    panel.append(&button);
    // Held weakly, by the answer and by the button itself: a closed window is let go.
    let shown = button.downgrade();
    ctx.link.call("remote.describe", serde_json::Value::Null, move |described: Result<RemoteDescription, _>| {
        if let Some(shown) = shown.upgrade() {
            shown.set_sensitive(described.is_ok_and(|d| d.trusted > 0));
        }
    });
    let (ctx, window) = (Rc::downgrade(ctx), window.downgrade());
    button.connect_clicked(move |button| {
        let (Some(ctx), Some(window)) = (ctx.upgrade(), window.upgrade()) else { return };
        let answers = [ctx.text(Ui::Yes), ctx.text(Ui::No)];
        let (asker, button) = (ctx.clone(), button.downgrade());
        let (title, question) = (words(&ctx, RemoteUi::DeleteFingerprintsTitle), words(&ctx, RemoteUi::DeleteFingerprintsQuestion));
        dialogs::ask(&ctx.app, Some(&window), &title, &question, &answers, (1, 1), move |answer| {
            if answer != 0 {
                return;
            }
            asker.link.call("remote.forget-trusted", serde_json::Value::Null, |_: Result<serde_json::Value, _>| {});
            if let Some(button) = button.upgrade() {
                button.set_sensitive(false);
            }
        });
    });
}

/// Ask whether to disconnect a session in which this computer is
/// controlled, as NVDA asks; No has the focus.
pub fn open_confirm(ctx: &Rc<Ctx>) {
    let answers = [ctx.text(Ui::Yes), ctx.text(Ui::No)];
    let asker = ctx.clone();
    let (title, question) = (words(ctx, RemoteUi::ConfirmDisconnectTitle), words(ctx, RemoteUi::ConfirmDisconnectText));
    dialogs::ask(&ctx.app, None, &title, &question, &answers, (1, 1), move |answer| {
        if answer == 0 {
            asker.link.call("remote.disconnect", serde_json::Value::Null, |_: Result<serde_json::Value, _>| {});
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_dialogs_of_remote_access_leave_nothing_in_memory() {
        crate::testing::with_toolkit(|| {
            let (ctx, asked) = crate::testing::interface();
            let find = |title: &str| ctx.app.windows().into_iter().find(|w| w.title().as_deref() == Some(title));
            connect_window(&ctx, RemoteConnect { host: "example.org".into(), ..RemoteConnect::default() });
            let title = words(&ctx, RemoteUi::ConnectTitle);
            let dialog = find(&title).expect("the Connect dialog");
            let widgets = crate::testing::everything_in(&dialog);
            dialog.close();
            drop(dialog);
            assert_eq!(crate::testing::left_alive(&widgets), Vec::<String>::new(), "what a closed Connect dialog left");
            // The question of a certificate, answered by closing it.
            open_trust(&ctx);
            let waiting = RemoteDescription { untrusted: Some(("example.org:6837".into(), "ab:cd".into())), ..RemoteDescription::default() };
            crate::testing::answer_all(&asked, |_| serde_json::to_value(&waiting).unwrap());
            let warning = find(&words(&ctx, RemoteUi::SecurityWarningTitle)).expect("the question");
            let widgets = crate::testing::everything_in(&warning);
            warning.close();
            drop(warning);
            assert_eq!(crate::testing::left_alive(&widgets), Vec::<String>::new(), "what a closed question left");
        });
    }

    #[test]
    fn a_key_for_a_server_hosted_here_is_seven_digits_favouring_none() {
        let key = local_key().unwrap();
        assert_eq!(key.len(), 7);
        assert!(key.chars().all(|c| ('0'..='8').contains(&c)) && !key.starts_with('0'));
        let mut bytes = [255u8, 255, 0, 9, 17, 251, 252, 1, 2, 3].into_iter();
        assert_eq!(key_digits(|| bytes.next()).as_deref(), Some("8008812"));
        assert_eq!(key_digits(|| None), None);
    }
}
