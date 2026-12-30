//! The event drain: reads every message off the connection, turns the ones
//! that matter into events, and holds back what comes too often.

use super::*;

use crate::provider::live::LiveChange;
#[path = "drain_budget.rs"]
mod budget;
use budget::{Budget, Valued, MAX_VALUED, PROGRESS_SPACING, ROLE_QUESTIONS_PER_SECOND};
#[path = "drain_window.rs"]
mod window;

pub(crate) type Sink = Arc<dyn Fn(AxEvent) + Send + Sync>;

/// An announcement longer than this is cut here, before it is passed on.
const MAX_ANNOUNCEMENT_CHARS: usize = 2000;

/// The name, and the interface, of the bus itself.
const BUS_NAME: &str = "org.freedesktop.DBus";

/// The first number an event carries (a caret's offset), as either shape of its body has it.
fn first_number(msg: &zbus::Message) -> zbus::Result<i32> {
    let body = msg.body();
    body.deserialize::<(&str, i32, i32, Variant<'_>, HashMap<&str, Variant<'_>>)>()
        .map(|(_, n, ..)| n)
        .or_else(|_| body.deserialize::<(&str, i32, i32, Variant<'_>, ObjRef)>().map(|(_, n, ..)| n))
}

/// The object reference (bus name, path) an event carries as its data.
fn object_in(any: &Variant<'_>) -> Option<(String, String)> {
    let Variant::Structure(s) = any else { return None };
    match s.fields() {
        [Variant::Str(bus), Variant::ObjectPath(path)] => Some((bus.to_string(), path.to_string())),
        _ => None,
    }
}

/// Drain the connection. Never queries an application; never blocks.
pub(crate) async fn drain(mut stream: zbus::MessageStream, provider: Arc<AtspiProvider>, counters: Arc<PlatformCounters>, sink: Sink) {
    // What changes of live regions say is read beside the drain, in order.
    let live = crate::provider::live::spawn_reader(provider.clone(), sink.clone(), counters.clone());
    // What a rich text editor's paragraphs report is the editor's, said as its own beside the drain.
    let editor = crate::provider::editor::spawn_follower(provider.clone(), sink.clone(), counters.clone());
    let shell = crate::provider::shell::spawn_follower(provider.clone(), sink.clone(), counters.clone());
    let switcher = crate::provider::switcher::spawn_follower(provider.clone(), sink.clone(), counters.clone());
    // A change that may be a live region's, or a message of a chat program. Decided without any question.
    let maybe_live = |sender: &str, path: &str| {
        provider.watches_application(sender)
            && (provider.is_chat_program(sender) || provider.is_web_app(sender) && !provider.page_says_not_live(sender, path))
    };
    let forward = |kind: EventKind| {
        counters.forwarded.fetch_add(1, Ordering::Relaxed);
        sink(AxEvent::now(kind));
    };
    // Events whose worth depends on the role of what sent them cost one
    // question each. Their number is bounded: beyond it they are dropped.
    // Each kind by itself, so that none uses up what another is asked with.
    let [mut shown, mut chosen, mut values, mut carets, mut windows, mut notices, mut stages] =
        [(); 7].map(|()| Budget::new(ROLE_QUESTIONS_PER_SECOND));
    // Objects of the application the user is in whose value changes were
    // asked about: whether each is a progress bar, and when it was last passed on.
    let mut valued: HashMap<(String, String), Valued> = HashMap::new();
    let (answers_tx, mut answers) = tokio::sync::mpsc::unbounded_channel::<((String, String), bool)>();
    while let Some(msg) = stream.next().await {
        while let Ok((key, is_progress)) = answers.try_recv() {
            if valued.len() >= MAX_VALUED {
                valued.clear();
            }
            // Either the answer to the question, or word that a held-back change was passed on.
            let entry = valued.entry(key).or_default();
            entry.is_progress = is_progress;
            entry.held_back = false;
        }
        let Ok(msg) = msg else { continue };
        let header = msg.header();
        if header.message_type() != zbus::message::Type::Signal {
            continue;
        }
        let (Some(iface), Some(member)) = (header.interface(), header.member()) else { continue };
        if member.as_str() == "NameOwnerChanged" {
            // Only the bus itself says who came and went. A signal of this
            // name from anyone else is not believed: it would make Auri forget
            // an application that is still there.
            let from_the_bus = iface.as_str() == BUS_NAME && header.sender().is_some_and(|s| s.as_str() == BUS_NAME);
            if !from_the_bus {
                counters.discarded.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            if let Ok((name, old, new)) = msg.body().deserialize::<(&str, &str, &str)>() {
                if !name.starts_with(':') {
                    continue;
                }
                if new.is_empty() {
                    if provider.forget_application(name) {
                        forward(EventKind::ApplicationGone(name.into()));
                    }
                } else if old.is_empty() {
                    // A new connection: if it turns out to be an accessible
                    // application, learn it (and wake a Chromium-family tree).
                    let (p, bus) = (provider.clone(), name.to_string());
                    tokio::spawn(async move {
                        for delay in [400u64, 1500, 4000] {
                            tokio::time::sleep(Duration::from_millis(delay)).await;
                            if p.knows(&bus) {
                                return;
                            }
                            p.probe_application(&bus).await;
                        }
                    });
                }
            }
            continue;
        }
        counters.signals.fetch_add(1, Ordering::Relaxed);
        let (Some(sender), Some(path)) = (header.sender(), header.path()) else { continue };
        let (sender, path) = (sender.as_str(), path.as_str());
        provider.caller.heard_from(sender);
        // The frames Mutter draws around X windows say nothing of what the user is in: a Windows program's window
        // coming to the front would otherwise be taken for a window of the bus that ends its being in front.
        if provider.draws_x11_frames(sender) {
            counters.discarded.fetch_add(1, Ordering::Relaxed);
            continue;
        }
        match (iface.as_str(), member.as_str()) {
            (IFACE_EVENT_OBJECT, "StateChanged") => {
                let body = msg.body();
                let parsed = body
                    .deserialize::<(&str, i32, i32, Variant<'_>, HashMap<&str, Variant<'_>>)>()
                    .map(|(d, on, ..)| (d.to_string(), on))
                    .or_else(|_| body.deserialize::<(&str, i32, i32, Variant<'_>, ObjRef)>().map(|(d, on, ..)| (d.to_string(), on)));
                // Before anything is passed on: whoever is told reads the
                // object from the application, not from the copy of the page.
                match parsed.as_ref().map(|(d, on)| (d.as_str(), *on)) {
                    Ok(("defunct", 1)) => provider.page_gone(sender, path),
                    // A live region done being busy is said whole.
                    Ok(("busy", 0)) if maybe_live(sender, path) => {
                        let _ = live.try_send(LiveChange::Settled(provider.node(sender, path)));
                        provider.page_state_changed(sender, path, "busy", false)
                    }
                    Ok((state, on)) => provider.page_state_changed(sender, path, state, on == 1),
                    Err(_) => provider.page_changed(sender, path, true),
                }
                parsed.iter().for_each(|(state, on)| shell.state(sender, path, state, *on == 1));
                match parsed.as_ref().map(|(d, on)| (d.as_str(), *on)) {
                    // Beyond the budget it is believed, as any other object is.
                    Ok(("focused", 1)) if provider.is_stage(sender, path) && stages.take() => {
                        let (p, sink, counters) = (provider.clone(), sink.clone(), counters.clone());
                        let stage = provider.node(sender, path);
                        tokio::spawn(async move {
                            if p.stage_keeps_focus(&stage).await {
                                counters.forwarded.fetch_add(1, Ordering::Relaxed);
                                sink(AxEvent::now(EventKind::FocusGained(stage)));
                            } else {
                                counters.discarded.fetch_add(1, Ordering::Relaxed);
                            }
                        });
                    }
                    Ok(("focused", 1)) => forward(EventKind::FocusGained(provider.node(sender, path))),
                    Ok(("focused", _)) if !provider.body_named(sender, path) => forward(EventKind::FocusLost(provider.node(sender, path))),
                    Ok(("defunct", 1)) => {
                        // Every object that goes away is retired here. Only the
                        // ones the state owner holds are worth its attention
                        // (the object it watches for changes and the one whose
                        // text it follows): a closing page reports thousands.
                        let held = provider.watches_changes(sender, path) || provider.watches_text(sender, path);
                        let node = provider.retire(sender, path);
                        if held {
                            forward(EventKind::Defunct(node));
                        } else {
                            counters.discarded.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                    // The menus of Chromium's own window say which item is
                    // chosen, and not that it took the focus, which it has.
                    Ok(("selected", 1)) if provider.draws_chromium_menus(sender) && chosen.take() => {
                        let (p, sink, counters) = (provider.clone(), sink.clone(), counters.clone());
                        let node = provider.node(sender, path);
                        tokio::spawn(async move {
                            if p.is_focused_menu_item(&node).await {
                                counters.forwarded.fetch_add(1, Ordering::Relaxed);
                                sink(AxEvent::now(EventKind::FocusGained(node)));
                            } else {
                                counters.discarded.fetch_add(1, Ordering::Relaxed);
                            }
                        });
                    }
                    // Something came on screen. Alerts and notifications are
                    // worth saying, and a menu may be where the keys go now
                    // (Firefox reports its context menu in no other way);
                    // which this is, only the object can tell.
                    Ok(("showing", 1)) if shown.take() => {
                        let (p, sink, counters) = (provider.clone(), sink.clone(), counters.clone());
                        let (bus, path) = (sender.to_string(), path.to_string());
                        tokio::spawn(async move {
                            if matches!(p.role_of(&bus, &path).await, Some(Role::Alert | Role::Notification | Role::Tooltip | Role::Menu)) {
                                counters.forwarded.fetch_add(1, Ordering::Relaxed);
                                sink(AxEvent::now(EventKind::Appeared(p.node(&bus, &path))));
                            } else {
                                counters.discarded.fetch_add(1, Ordering::Relaxed);
                            }
                        });
                    }
                    // Only the one watched object, decided without any query, and read anew.
                    Ok((state, _)) if CHANGE_STATES.contains(&state) && provider.watches_changes(sender, path) => {
                        forward(EventKind::Changed(provider.node(sender, path)))
                    }
                    // A button of the application whose buttons are watched for a
                    // moment (a key that makes text bold was pressed): whether it
                    // went on is passed on, as the button may be gone when it is read.
                    Ok(("checked" | "pressed", on)) if provider.watches_toggles(sender) => {
                        forward(EventKind::Toggled { node: provider.node(sender, path), on: on == 1 })
                    }
                    _ => {
                        counters.discarded.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
            (IFACE_EVENT_OBJECT, "PropertyChange") => {
                shell.property(sender, path, &msg);
                switcher.property(sender, path, &msg);
                provider.page_changed(sender, path, false);
                // A name that changes in a live region is said, as NVDA says it.
                if maybe_live(sender, path) {
                    let named = msg
                        .body()
                        .deserialize::<(&str, i32, i32, Variant<'_>, HashMap<&str, Variant<'_>>)>()
                        .is_ok_and(|(p, ..)| p == "accessible-name" || p == "accessible-description");
                    if named {
                        let _ = live.try_send(LiveChange::Named(provider.node(sender, path)));
                    }
                }
                // The window the user is in: its name is its title.
                if provider.watches_window(sender, path) {
                    let named =
                        msg.body().deserialize::<(&str, i32, i32, Variant<'_>, HashMap<&str, Variant<'_>>)>().is_ok_and(|(p, ..)| p == "accessible-name");
                    if named {
                        forward(EventKind::Changed(provider.node(sender, path)));
                        continue;
                    }
                }
                // Only the one watched object, decided before the message is even parsed.
                if !provider.watches_changes(sender, path) {
                    // A progress bar of the application the user is in is the
                    // one exception: its value is worth a word now and then.
                    let progress = provider.watches_application(sender)
                        && msg
                            .body()
                            .deserialize::<(&str, i32, i32, Variant<'_>, HashMap<&str, Variant<'_>>)>()
                            .is_ok_and(|(p, ..)| p == "accessible-value");
                    if !progress {
                        counters.discarded.fetch_add(1, Ordering::Relaxed);
                        continue;
                    }
                    let key = (sender.to_string(), path.to_string());
                    match valued.get_mut(&key) {
                        Some(v) if v.is_progress && v.last.is_none_or(|t| t.elapsed() >= PROGRESS_SPACING) => {
                            v.last = Some(Instant::now());
                            forward(EventKind::ProgressChanged(provider.node(sender, path)));
                        }
                        // Too soon after the one before. It may be the last one
                        // there will be (the end of the progress): it is passed
                        // on a moment later, once for all that come meanwhile.
                        Some(v) if v.is_progress && !v.held_back => {
                            (v.held_back, v.last) = (true, Some(Instant::now() + PROGRESS_SPACING));
                            let (p, sink, counters, answers_tx) = (provider.clone(), sink.clone(), counters.clone(), answers_tx.clone());
                            tokio::spawn(async move {
                                tokio::time::sleep(PROGRESS_SPACING).await;
                                counters.forwarded.fetch_add(1, Ordering::Relaxed);
                                sink(AxEvent::now(EventKind::ProgressChanged(p.node(&key.0, &key.1))));
                                let _ = answers_tx.send((key, true));
                            });
                        }
                        Some(_) => {
                            counters.discarded.fetch_add(1, Ordering::Relaxed);
                        }
                        None if values.take() => {
                            // Not asked twice while the answer is on its way.
                            valued.insert(key.clone(), Valued::default());
                            let (p, answers_tx) = (provider.clone(), answers_tx.clone());
                            tokio::spawn(async move {
                                let is_progress = p.role_of(&key.0, &key.1).await == Some(Role::ProgressBar);
                                let _ = answers_tx.send((key, is_progress));
                            });
                        }
                        None => {
                            counters.discarded.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                    continue;
                }
                // The new name or value travels in the fourth field; it is dropped here.
                let body = msg.body();
                let property = body
                    .deserialize::<(&str, i32, i32, Variant<'_>, HashMap<&str, Variant<'_>>)>()
                    .map(|(d, ..)| d.to_string())
                    .or_else(|_| body.deserialize::<(&str, i32, i32, Variant<'_>, ObjRef)>().map(|(d, ..)| d.to_string()));
                match property {
                    Ok(p) if CHANGE_PROPERTIES.contains(&p.as_str()) => forward(EventKind::Changed(provider.node(sender, path))),
                    _ => {
                        counters.discarded.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
            (IFACE_EVENT_OBJECT, "TextCaretMoved" | "TextChanged" | "TextSelectionChanged") => {
                if member.as_str() == "TextChanged" {
                    provider.page_changed(sender, path, false);
                    provider.editor_changed(sender, path);
                }
                if provider.inside_followed_editor(sender, path) {
                    let sent = crate::provider::editor::inside(member.as_str(), path, &msg.body()).is_some_and(|r| editor.try_send(r).is_ok());
                    if !sent {
                        counters.discarded.fetch_add(1, Ordering::Relaxed);
                    }
                    continue;
                }
                // Only the one watched object, decided without any query.
                if !provider.watches_text(sender, path) {
                    // While a key typed may be said from the keyboard: that another object took it.
                    if member.as_str() != "TextSelectionChanged" && provider.watches_typing() {
                        forward(EventKind::TextElsewhere(provider.node(sender, path)));
                    }
                    // The browser put its caret in a page of the application
                    // browse mode is in: a link to a place in the page was
                    // followed, a script or the find bar moved it.
                    if member.as_str() == "TextCaretMoved" && provider.is_page_application(sender) {
                        match first_number(&msg) {
                            Ok(offset) => forward(EventKind::PageCaretMoved { node: provider.node(sender, path), offset }),
                            Err(_) => {
                                counters.discarded.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                        continue;
                    }
                    // LibreOffice moves its caret into another paragraph (into
                    // another cell of a table, with Control+End) without moving
                    // the focus there: where the paragraph says it has the
                    // focus, the user is there. It reports the caret of the
                    // document's paragraph also while its Find bar or a dialog
                    // has the focus: those say they do not (Orca passes them
                    // over too). A place of -1 is no place.
                    if member.as_str() == "TextCaretMoved" && provider.follows_carets_of(sender) {
                        if first_number(&msg).is_ok_and(|o| o >= 0) && carets.take() {
                            let (p, sink, counters, node) = (provider.clone(), sink.clone(), counters.clone(), provider.node(sender, path));
                            tokio::spawn(async move {
                                let focused = p.focused_now(&node).await;
                                let counter = if focused { &counters.forwarded } else { &counters.discarded };
                                counter.fetch_add(1, Ordering::Relaxed);
                                if focused {
                                    sink(AxEvent::now(EventKind::FocusGained(node)));
                                }
                            });
                        } else {
                            counters.discarded.fetch_add(1, Ordering::Relaxed);
                        }
                        continue;
                    }
                    // The caret of a text that is being read, before it is watched.
                    if let ("TextCaretMoved", true, Ok(offset)) = (member.as_str(), provider.expects_text(sender, path), first_number(&msg)) {
                        forward(EventKind::CaretMoved { node: provider.node(sender, path), offset });
                        continue;
                    }
                    // Text that came into anything else of the application the
                    // user is in may be a live region's: the inserted text, the
                    // fourth field, goes to the reader of live regions, and
                    // nowhere else.
                    let body = msg.body();
                    let inserted = (member.as_str() == "TextChanged" && !provider.caller.hides_fields && maybe_live(sender, path))
                        .then(|| {
                            body.deserialize::<(&str, i32, i32, Variant<'_>, HashMap<&str, Variant<'_>>)>()
                                .map(|(d, a, _, any, _)| (d.starts_with("insert"), a, String::try_from(any).ok()))
                                .or_else(|_| {
                                    body.deserialize::<(&str, i32, i32, Variant<'_>, ObjRef)>()
                                        .map(|(d, a, _, any, _)| (d.starts_with("insert"), a, String::try_from(any).ok()))
                                })
                                .ok()
                        })
                        .flatten();
                    match inserted {
                        Some((true, start, Some(text))) if !text.is_empty() => {
                            let text: String = text.chars().take(crate::provider::live::MAX_CHARS * 4).collect();
                            if live.try_send(LiveChange::Text { node: provider.node(sender, path), start, text }).is_err() {
                                counters.discarded.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                        _ => {
                            counters.discarded.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                    continue;
                }
                let node = provider.node(sender, path);
                if member.as_str() == "TextSelectionChanged" {
                    forward(EventKind::SelectionChanged(node));
                    continue;
                }
                // The fourth field holds the inserted or removed text. A short one is
                // kept: the object no longer has what was removed, and may no longer
                // have what was inserted.
                let body = msg.body();
                let gone = |_detail: &str, length: i32, any: &Variant<'_>| match any {
                    Variant::Str(text) => auri_ax::ChangedText::new(text.as_str(), length),
                    _ => None,
                };
                let parsed = body
                    .deserialize::<(&str, i32, i32, Variant<'_>, HashMap<&str, Variant<'_>>)>()
                    .map(|(d, a, b, any, _)| (d.to_string(), a, b, gone(d, b, &any)))
                    .or_else(|_| {
                        body.deserialize::<(&str, i32, i32, Variant<'_>, ObjRef)>().map(|(d, a, b, any, _)| (d.to_string(), a, b, gone(d, b, &any)))
                    });
                let parsed = parsed.map(|(detail, start, length, changed)| (detail, start, length, provider.caller.told(changed)));
                match (member.as_str(), parsed) {
                    ("TextCaretMoved", Ok((_, offset, ..))) => forward(EventKind::CaretMoved { node, offset }),
                    ("TextChanged", Ok((detail, start, length, inserted))) if detail.starts_with("insert") => {
                        forward(EventKind::TextInserted { node, start, length, inserted })
                    }
                    ("TextChanged", Ok((detail, start, length, removed))) if detail.starts_with("delete") => {
                        forward(EventKind::TextDeleted { node, start, length, removed })
                    }
                    _ => {
                        counters.discarded.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
            (IFACE_EVENT_OBJECT, "Announcement") => {
                // Only of the application the user is in, decided without any query. GNOME Shell's are of
                // what the user did with a key of the desktop ("Workspace 2"), wherever the focus is.
                if !provider.watches_application(sender) && !provider.is_gnome_shell(sender) {
                    counters.discarded.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                // The words are the fourth field; the second says how urgent (2: assertive).
                let body = msg.body();
                let parsed = body
                    .deserialize::<(&str, i32, i32, Variant<'_>, HashMap<&str, Variant<'_>>)>()
                    .map(|(_, level, _, words, _)| (level, String::try_from(words).ok()))
                    .or_else(|_| {
                        body.deserialize::<(&str, i32, i32, Variant<'_>, ObjRef)>().map(|(_, level, _, words, _)| (level, String::try_from(words).ok()))
                    });
                match parsed {
                    Ok((level, Some(words))) => {
                        let text: String = words.chars().take(MAX_ANNOUNCEMENT_CHARS).collect();
                        forward(EventKind::Announcement { node: provider.node(sender, path), text, assertive: level == 2, live: false })
                    }
                    _ => {
                        counters.discarded.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
            (IFACE_EVENT_OBJECT, "ActiveDescendantChanged" | "SelectionChanged") => {
                // A selection changes what the items in the container say.
                provider.page_changed(sender, path, member.as_str() == "SelectionChanged");
                // Only from the application the user is in, decided before the message is parsed.
                if !provider.watches_application(sender) {
                    counters.discarded.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                let node = provider.node(sender, path);
                if member.as_str() == "SelectionChanged" {
                    forward(EventKind::SelectedChildrenChanged(node));
                    continue;
                }
                // The item is named in the fourth field.
                let body = msg.body();
                let child = body
                    .deserialize::<(&str, i32, i32, Variant<'_>, HashMap<&str, Variant<'_>>)>()
                    .map(|(_, _, _, any, _)| object_in(&any))
                    .or_else(|_| body.deserialize::<(&str, i32, i32, Variant<'_>, ObjRef)>().map(|(_, _, _, any, _)| object_in(&any)));
                match child {
                    Ok(Some((bus, child_path))) if bus != REGISTRY_BUS && child_path != NULL_PATH => {
                        // The item is read next, and may have changed along with
                        // the report, which can come before its own: it is asked
                        // of the application, not of the copy of the page.
                        provider.page_changed(&bus, &child_path, false);
                        forward(EventKind::ActiveDescendantChanged { node, child: provider.node(&bus, &child_path) })
                    }
                    _ => {
                        counters.discarded.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
            // Changes that only the copy of the page the user is in has a use
            // for. What the objects in a container say does not change with
            // the list of them: where each is in its set is always asked.
            (IFACE_EVENT_OBJECT, "AttributesChanged") => {
                provider.page_changed(sender, path, false);
                counters.discarded.fetch_add(1, Ordering::Relaxed);
            }
            (IFACE_EVENT_OBJECT, "ChildrenChanged") => {
                // The child that came or went, named in the fourth field: an
                // object moved from one parent to another says nothing itself.
                // One that went is gone from the copy.
                let body = msg.body();
                let child = body
                    .deserialize::<(&str, i32, i32, Variant<'_>, HashMap<&str, Variant<'_>>)>()
                    .map(|(detail, _, _, any, _)| (detail.starts_with("remove"), object_in(&any)))
                    .or_else(|_| {
                        body.deserialize::<(&str, i32, i32, Variant<'_>, ObjRef)>()
                            .map(|(detail, _, _, any, _)| (detail.starts_with("remove"), object_in(&any)))
                    });
                // A page whose structure changes is not quiet yet.
                provider.page_built(sender);
                // All that is inside it: Chromium reports one of the children a
                // script replaced together, and nothing of what it changed
                // deeper inside at the same time.
                provider.page_children_changed(sender, path);
                if provider.editor_changed(sender, path) {
                    let _ = editor.try_send(crate::provider::editor::Inside::Changed(path.into(), Instant::now()));
                }
                match child {
                    Ok((true, Some((bus, child_path)))) => provider.page_gone(&bus, &child_path),
                    Ok((false, Some((bus, child_path)))) => provider.page_changed(&bus, &child_path, false),
                    _ => {}
                }
                counters.discarded.fetch_add(1, Ordering::Relaxed);
            }
            // A page finished loading. Whichever application it is in: the
            // report may come before the focus that makes it the user's
            // application, and whether it matters is decided by who is told.
            (IFACE_EVENT_DOCUMENT, "LoadComplete") => {
                // Before it is passed on: what is read because of it is not read from a copy made while it loaded.
                provider.page_loaded(sender, path);
                forward(EventKind::DocumentLoaded(provider.node(sender, path)))
            }
            (IFACE_EVENT_WINDOW, "Activate") => forward(EventKind::WindowActivated(provider.node(sender, path))),
            (IFACE_EVENT_WINDOW, "Deactivate") => forward(EventKind::WindowDeactivated(provider.node(sender, path))),
            (IFACE_EVENT_WINDOW, "Create") if provider.watches_application(sender) && provider.is_chat_program(sender) => {
                let _ = live.try_send(LiveChange::Opened(provider.node(sender, path)));
            }
            // A window of the program that shows the desktop's notifications.
            (IFACE_EVENT_WINDOW, "Create") => window::created(&provider, &counters, &sink, (sender, path), || windows.take(), || notices.take()),
            _ => {
                counters.discarded.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
    // The stream ended: the connection is gone (the platform's supervisor says so, and makes another).
}
