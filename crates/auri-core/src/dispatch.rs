//! Where an event, a key, or a command goes: each is handed to the part of
//! the core that deals with it.

use super::*;

impl<P: Provider> Core<P> {
    /// Returns false when the core must stop.
    pub(super) async fn on_event(&mut self, ev: AxEvent) -> bool {
        tracing::debug!(event = ?ev.kind.without_text(), waited_ms = ev.arrival.elapsed().as_millis(), "event");
        if self.event_while_away(&ev.kind) || self.withheld_event(&ev.kind).await {
            return true;
        }
        // Another object's text, told only while a key may be said from the keyboard: nothing Auri reads changed.
        if let EventKind::TextElsewhere(node) = ev.kind {
            self.on_text_elsewhere(node, ev.arrival).await;
            return true;
        }
        self.review_saw_change();
        // An application in sleep mode is not read (NVDA's `sleepMode`):
        // where its focus is, is only noted.
        if self.asleep_event(&ev.kind) {
            return true;
        }
        if matches!(ev.kind, EventKind::FocusGained(_) | EventKind::WindowActivated(_)) {
            self.accessible_since = Some(ev.arrival);
            self.keyboard_holder_may_have_changed();
        }
        match ev.kind {
            EventKind::FocusGained(node) => {
                self.awaited = None;
                if self.own_key_caused(ev.arrival) && self.tracker.reported.as_ref() == Some(&node) {
                    self.skip("focus report caused by Auri's own key", Some(node));
                } else {
                    self.on_focus(node, ev.arrival, false).await;
                }
            }
            // Focus lost is never announced; the next focus-gained event says where focus went, when it comes.
            EventKind::FocusLost(node) => self.on_focus_lost(node, ev.arrival),
            EventKind::WindowActivated(w) | EventKind::WindowDeactivated(w) if self.own_key_caused(ev.arrival) && self.tracker.chain.contains(&w) => {
                self.skip("window report caused by Auri's own key", Some(w));
            }
            EventKind::WindowActivated(w) => {
                self.awaited = None;
                // A key of the desktop (the volume, under MATE) takes the
                // keyboard for a moment, and the window says it was left and
                // entered. It was not left, unless the user went through the
                // windows and came back to it.
                if self.leaving.take_if(|l| l.0 == w).is_some() && !self.tracker.told_elsewhere {
                    self.tracker.window_left = false;
                }
                self.pending_window = Some((w, Tick::now() + self.cfg.window_grace));
            }
            EventKind::WindowDeactivated(w) => {
                self.awaited = None;
                if self.tracker.chain.contains(&w) {
                    self.tracker.window_left = true;
                    self.tracker.told_elsewhere = false;
                    // Popovers and popups make toolkits report the window as left
                    // while the user stays in it: wait a moment before believing it.
                    self.leaving = Some((w.clone(), Tick::now() + self.cfg.leave_grace, ev.arrival));
                }
                if self.pending_window.as_ref().is_some_and(|p| p.0 == w) {
                    self.pending_window = None;
                }
            }
            EventKind::CaretMoved { node, offset } => self.on_caret_moved(node, offset, ev.arrival).await,
            EventKind::TextInserted { node, start, length, inserted } => {
                self.braille_text_changed();
                self.on_text_inserted(node, start, length, inserted, ev.arrival).await
            }
            EventKind::TextDeleted { node, start, length, removed } => {
                self.braille_text_changed();
                self.on_text_deleted(node, start, length, removed, ev.arrival).await
            }
            EventKind::SelectionChanged(node) => self.on_selection_changed(node, ev.arrival).await,
            EventKind::TextElsewhere(_) => {}
            EventKind::Changed(node) => {
                self.braille_object_changed(&node);
                self.on_changed(node, ev.arrival).await
            }
            EventKind::ActiveDescendantChanged { node, child } => self.on_active_descendant(node, child, ev.arrival).await,
            EventKind::SelectedChildrenChanged(node) => self.on_selected_children(node, ev.arrival).await,
            // A live region of a page is dynamic content (NVDA+5).
            EventKind::Announcement { node, live: true, .. } if !self.cfg.dynamic_content => {
                self.skip("live region with dynamic content changes off", Some(node));
            }
            EventKind::Announcement { node, text, assertive, .. } => {
                self.tracker.told_elsewhere |= self.leaving.as_ref().is_some_and(|l| l.0.app != node.app);
                self.on_announcement(node, &text, assertive, ev.arrival)
            }
            // As NVDA cancels speech for a message that takes the place of the one before; a say all goes on.
            EventKind::StopSpeech(_) if self.reads_on() => {}
            EventKind::StopSpeech(_) => self.speech.cancel_all(),
            EventKind::Appeared(node) => self.on_appeared(node, ev.arrival, false).await,
            EventKind::Notified(node) => self.on_notified(node, ev.arrival).await,
            EventKind::ProgressChanged(node) => self.on_progress(node, ev.arrival).await,
            EventKind::DocumentLoaded(node) => self.on_document_loaded(node),
            EventKind::PageCaretMoved { node, .. } => self.on_page_caret(node, ev.arrival).await,
            EventKind::Toggled { node, on } => self.on_toggled(node, on, ev.arrival).await,
            EventKind::Defunct(n) => {
                if self.tracker.focus.as_ref() == Some(&n) || self.tracker.reported.as_ref() == Some(&n) {
                    self.focused_object_gone(&n).await;
                }
                if self.text.as_ref().is_some_and(|t| t.node == n) {
                    self.drop_text();
                }
                self.highlight_gone(|framed| *framed == n);
            }
            EventKind::ApplicationGone(app) => {
                self.highlight_gone(|framed| framed.app == app);
                if self.tracker.chain.iter().any(|n| n.app == app) {
                    self.forget_focus();
                }
                if self.pending_window.as_ref().is_some_and(|p| p.0.app == app) {
                    self.pending_window = None;
                }
                if self.text.as_ref().is_some_and(|t| t.node.app == app) {
                    self.drop_text();
                }
                if self.office.browsing.document().is_some_and(|d| d.app == app) {
                    self.office.browsing.left();
                    self.apply_layers();
                }
                self.unresponsive_noticed.remove(&app);
            }
            // Nothing from before is valid; Auri goes on, and is given
            // another connection as soon as the platform takes one.
            EventKind::Disconnected => {
                if !std::mem::replace(&mut self.disconnected, true) {
                    self.say_message(&self.msg(Message::ConnectionLost), Priority::Interrupt, true);
                }
                self.forget_everything();
                self.highlight_gone(|_| true);
            }
            EventKind::Reconnected => {
                if std::mem::take(&mut self.disconnected) {
                    self.say_message(&self.msg(Message::ConnectionRestored), Priority::Normal, true);
                }
                self.forget_everything();
                // What is active now is presented, as when Auri starts.
                self.look_at_active_window().await;
            }
        }
        true
    }

    /// Returns false when the user asked Auri to stop.
    pub(super) async fn on_input(&mut self, input: UserInput) -> bool {
        match input {
            UserInput::CommandKey { gesture, at } => self.say_command_key(&gesture, at),
            UserInput::Key { cause, at } => {
                self.key_named.reported();
                // Whatever key it was, it is not one of the Resource Monitor's.
                self.leave_resources();
                self.described.forget();
                // Any key ends a continuous reading (speech was already silenced by the key itself).
                self.stop_say_all();
                self.stop_reading();
                self.last_key = Some(LastKey { cause, pressed: at, released: None });
                self.typing_key(cause, at);
                // What an application says for this key is new, though it be the words it said for
                // the key before: the same letter twice, moved over in a document it reads itself.
                self.keys_unannounced = self.keys_unannounced.saturating_add(1).min(8);
                self.braille_key_pressed();
                self.review_key(at);
                self.terminal_key();
                self.office_key(cause);
                self.spell_key(cause);
                self.typed_key(cause, at);
                if self.tracker.presented.as_ref().is_some_and(|p| p.edited_page) {
                    self.provider.key_pressed();
                }
            }
            UserInput::Silenced => self.silence_resources(),
            UserInput::KeyReleased { at } => {
                if let Some(k) = &mut self.last_key {
                    k.released.get_or_insert(at);
                }
            }
            UserInput::AuriModifier { held, at } => self.held_the_keyboard(held, at),
            UserInput::Command { id, repeat, at } => {
                self.key_named.reported();
                // A command is the newest thing the user did: older keys explain nothing after it.
                self.last_key = None;
                // NVDA counts the presses of all scripts together: a display's key pressed after this is a first press.
                self.forget_display_presses();
                self.braille_key_pressed();
                let before = self.braille_command_starts();
                let done = self.run_command(&id, repeat, at).await;
                self.braille_command_done(&id, before);
                return done;
            }
            UserInput::TypedThrough { character, at } => self.on_typed_through(character, at).await,
            UserInput::Typed { character, at } => {
                self.leave_resources();
                if self.browse.modal.is_some() {
                    self.on_typed(character, at);
                } else if !self.first_letter(character, at).await {
                    // Taken by the letters of browse mode, and no command there.
                    self.trap_key(at);
                }
            }
            UserInput::Unbound => {
                self.key_named.reported();
                self.leave_resources();
                // A key no command is bound to does nothing, and nothing is said of it.
                self.skip("a key without a command", None);
            }
            UserInput::Help { gesture, command, at } => self.input_help_key(&gesture, command.as_deref(), at),
            UserInput::CapsLock { on } => self.say_result(&self.msg(Message::CapsLock { on }), None),
            UserInput::NumLock { on } => self.say_result(&self.msg(Message::NumLock { on }), None),
            UserInput::ScrollLock { on } => self.say_result(&self.msg(Message::ScrollLock { on }), None),
            UserInput::RemoteKey { code, pressed, num_lock, first_level } => self.remote_key(code, pressed, num_lock, first_level),
            UserInput::KeyboardReleased => {
                self.remote_keyboard_released();
                self.keyboard = "released";
                self.leave_resources();
                self.modifier_spans.clear();
                // Starting Auri again replaces this one, in a Wayland session from where Alt+F2 leads.
                let words = if self.cfg.wayland {
                    auri_i18n::key_helper_text(self.cfg.language, auri_i18n::KeyHelperMessage::Released)
                } else {
                    self.msg(Message::KeyboardReleased)
                };
                self.say_result(&words, None);
            }
            UserInput::KeyboardLost => {
                let worked = std::mem::replace(&mut self.keyboard, "lost") == "on";
                // Its keys would be taken again with the keyboard, and nobody would say so.
                self.leave_resources();
                self.modifier_spans.clear();
                // A helper that fails again and again is lost once, until the commands were back.
                if worked {
                    self.say_result(&self.msg(Message::KeyboardLost), None);
                }
            }
            UserInput::KeyboardCaptured => {
                self.keyboard = "on";
                self.modifier_spans.clear();
                self.say_result(&self.msg(Message::KeyboardBack), None);
            }
        }
        true
    }

    /// Run one command. Returns false when Auri must stop.
    pub(super) async fn run_command(&mut self, id: &str, repeat: u8, at: Instant) -> bool {
        if crate::lookup_command(id).is_none() && crate::profile_of(id).is_none() && auri_control::addon_command_parts(id).is_none() {
            tracing::warn!(id, "unknown command");
            self.say_result(&self.msg(Message::UnknownCommand), Some(at));
            return true;
        }
        // While a lock screen is up, a command that is not safe there is none (NVDA's `findScript`).
        if self.lock.up && !lock::safe_while_locked(id) {
            self.skip("a command that does not run on a lock screen", None);
            return true;
        }
        if self.refused_in_secure_mode(id, at) {
            return true;
        }
        self.commands_run += 1;
        tracing::debug!(id, repeat, waited_ms = at.elapsed().as_millis(), "command");
        // A command ends a continuous reading, as any key does: NVDA cancels
        // speech, and with it a say all, before every command (`executeGesture`).
        // Auri's chords come as their command only, with no key told first.
        self.stop_reading();
        self.stop_say_all();
        self.stop_review_say_all();
        self.stop_result_say_all();
        self.resources_before(id);
        // One of Auri's own lists or prompts is open: its keys go to it, and
        // any other command closes it first.
        if self.browse.modal.is_some() {
            if id.starts_with("modal.") {
                self.modal_command(id, at).await;
                return true;
            }
            self.browse.modal = None;
            self.apply_layers();
        }
        let browsing = self.in_browse_mode();
        // In an application in sleep mode only sleep mode itself is a command (NVDA's `allowInSleepMode`).
        if id != "app.sleep" && self.focus_asleep() {
            self.skip("a command in an application in sleep mode", None);
            return true;
        }
        // In on-demand mode only a command that reports something speaks.
        self.on_demand = speech_ring::speaks_on_demand(id);
        let go_on = self.run_known_command(id, repeat, browsing, at).await;
        self.on_demand = false;
        go_on
    }

    async fn run_known_command(&mut self, id: &str, repeat: u8, browsing: bool, at: Instant) -> bool {
        match id {
            "auri.quit" => return self.exit_window_asks(),
            "auri.restart" => self.restart_auri(false),
            "auri.restart-debug" => self.restart_auri(true),
            "speech.mode" => self.cycle_speech_mode(at),
            "speech.symbol-level" => self.cycle_symbol_level(at),
            "speech.toggle-cldr" => self.toggle_cldr(at),
            "speech.toggle-delayed-descriptions" => self.toggle_delayed_descriptions(at),
            "formatting.cycle-line-indentation" => self.cycle_line_indentation(at),
            "formatting.toggle-ignore-blank-lines" => self.toggle_ignore_blank_lines(at),
            "read.time" => self.read_time(repeat, at),
            "screen-curtain.toggle" => self.toggle_curtain(u32::from(repeat), at).await,
            "screen-curtain.report" => self.report_curtain(at),
            "read.battery" => self.read_battery(at).await,
            _ if id.starts_with("resources.") => self.resources_command(id, repeat, at),
            "speech.typed-characters" => self.toggle_typed_characters(at),
            "speech.typed-words" => self.toggle_typed_words(at),
            "speech.dynamic-content" => self.toggle_dynamic_content(at),
            "speech.command-keys" => self.toggle_command_keys(at),
            "speech.progress-bars" => self.cycle_progress_output(at),
            "braille.tether" => self.cycle_braille_tether(at),
            "braille.to-focus" => self.braille_to_focus(at).await,
            _ if id.starts_with("braille.") && self.braille_moved(id).await => {}
            _ if id.starts_with("braille.") && (self.braille_scroll_command(id, at) || self.braille_switch(id, at)) => {}
            _ if id.starts_with("braille.") && self.braille_input_command(id).await => {}
            "mouse.tracking" => self.toggle_mouse_tracking(at),
            "mouse.text-unit" => self.cycle_mouse_text_unit(at),
            "mouse.left-lock" => self.toggle_button_lock(crate::core::MouseButton::Left, at).await,
            "mouse.right-lock" => self.toggle_button_lock(crate::core::MouseButton::Right, at).await,
            "mouse.scroll-up" => self.turn_wheel(auri_ax::PointerButton::WheelUp, at).await,
            "mouse.scroll-down" => self.turn_wheel(auri_ax::PointerButton::WheelDown, at).await,
            "mouse.scroll-left" => self.turn_wheel(auri_ax::PointerButton::WheelLeft, at).await,
            "mouse.scroll-right" => self.turn_wheel(auri_ax::PointerButton::WheelRight, at).await,
            "review.follow-caret" => self.toggle_follow_caret(at),
            "review.follow-focus" => self.toggle_follow_focus(at),
            "read.clipboard" => self.read_clipboard(repeat, at).await,
            "read.window-text" => self.show_window_text(at).await,
            "read.link-destination" => self.read_link_destination(repeat, at).await,
            "app.sleep" => self.toggle_sleep(at).await,
            "read.foreground" => self.read_foreground(at).await,
            "help.input" => self.toggle_input_help(at),
            _ if speech_ring::RingMove::of_command(id).is_some() => {
                if let Some(how) = speech_ring::RingMove::of_command(id) {
                    self.ring_command(how, at)
                }
            }
            "speech.stop" => self.speech.cancel_all(),
            _ if id.starts_with("said.") && self.said_command(id, at) => {}
            "speech.repeat-last" => match self.last_said.clone() {
                Some(text) => self.say_result(&text, Some(at)),
                None => self.say_result(&self.msg(Message::NothingToRepeat), Some(at)),
            },
            // The window says itself what it is when it has the focus: nothing is said here.
            "menu.open"
            | "settings.open"
            | "settings.general"
            | "settings.speech"
            | "settings.synthesizer"
            | "settings.braille"
            | "settings.keyboard"
            | "settings.mouse"
            | "settings.presentation"
            | "settings.browse"
            | "settings.formatting"
            | "shortcuts.open"
            | "dictionary.default.open"
            | "dictionary.voice.open"
            | "dictionary.temporary.open"
            | "dictionary.application.open"
            | "symbols.open"
            | "addons.open"
            | "profiles.open" => match &self.interface {
                // The synthesizer is chosen in a dialog of its own, as NVDA's.
                Some(open) if open(&id.trim_end_matches(".open").replace('.', "-").replace("settings-synthesizer", "synthesizer")) => {}
                Some(_) => self.say_result(&self.msg(Message::InterfaceNotStarted), Some(at)),
                None => self.say_result(&self.msg(Message::MenuNotAvailable), Some(at)),
            },
            // The icons in the system tray; pressed twice, the open windows in their place.
            "tray.open" => {
                let failed = match &self.interface {
                    Some(open) if self.windows && open(if repeat >= 2 { "windows" } else { "tray" }) => None,
                    Some(_) => Some(Message::InterfaceNotStarted),
                    None => Some(Message::MenuNotAvailable),
                };
                if let Some(failed) = failed {
                    self.say_result(&self.msg(failed), Some(at));
                }
            }
            "tools.speech-viewer" => self.toggle_speech_viewer(at),
            "speech.cycle-audio-ducking" => self.cycle_audio_ducking(at),
            "profiles.toggle-triggers" => self.profile_command(auri_control::ProfileCommand::ToggleTriggers, at),
            "profiles.report" => self.profile_command(auri_control::ProfileCommand::Report, at),
            _ if crate::profile_of(id).is_some() => {
                let name = crate::profile_of(id).unwrap_or_default().to_string();
                self.profile_command(auri_control::ProfileCommand::Toggle(name), at)
            }
            _ if id.starts_with(auri_control::ADDON_COMMAND) => self.addon_command(id, repeat, at),
            "input.pass-next-key" => self.pass_next_key(at),
            "focus.open-or-close" => self.open_or_close(at).await,
            "read.window-title" => self.read_window_title(repeat, at).await,
            "read.status-bar" => self.read_status_bar(repeat, at).await,
            "read.location" => self.report_caret_location(repeat, at).await,
            "notifications.actions" => self.open_notification_actions(at).await,
            "read.focus" => self.read_focus(repeat, at).await,
            "read.details" => self.read_details(at).await,
            // Going into a formula, and its keys while the user is in one.
            _ if self.math_command(id, at).await => {}
            // Content recognition, and the keys of its result while it is read.
            _ if self.recognition_command(id, at).await => {}
            // Orca's notification presenter.
            _ if self.notification_command(id, at) => {}
            // The tables of terminals, in table mode.
            _ if self.terminal_table_command(id, repeat, at).await => {}
            _ if self.terminal_quiet_command(id, at).await => {}
            _ if self.office_command(id, repeat, at).await => {}
            // The reading commands are about the cursor of Auri's that is on.
            "read.line" if self.touch.is_some() => self.touch_command("touch.current", at).await,
            // While the Touch Cursor is on, the laptop's key of the Auri Cursor's say all goes back to the PC cursor.
            "review.say-all" if self.touch.is_some() => self.cursor_command("cursor.pc", at).await,
            _ if id.starts_with("remote.") => self.remote_command(id, at),
            _ if id.starts_with("agent.") => self.agent_command(id, at),
            _ if id.starts_with("touch.") => self.touch_command(id, at).await,
            _ if id.starts_with("cursor.") => self.cursor_command(id, at).await,
            // In browse mode these are about the document, not about a text field.
            "read.line" if browsing => self.read_document_line(repeat, at).await,
            "read.selection" if browsing => self.read_document_selection(at).await,
            "read.say-all" if browsing => self.start_reading(false, true, Some(at)).await,
            "read.line" => self.read_line(repeat, at).await,
            // In a sheet of a spreadsheet: the cells selected.
            "read.selection" if self.read_sheet_selection(at).await => {}
            "read.selection" => self.read_selection(at).await,
            "read.say-all" => self.start_say_all(at).await,
            _ if id.starts_with("review.") => self.review_command(id, repeat, at).await,
            _ if id.starts_with("object.") => self.object_command(id, at).await,
            _ => {
                if !self.browse_command(id, at).await {
                    self.say_result(&self.msg(Message::CommandNotAvailable), Some(at))
                }
                // In native selection mode the page shows what the command made of the selection.
                self.show_native_selection().await;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use auri_speech::recording::RecordingBackend;
    use auri_testkit::{node, MockProvider};

    /// A core with focus on a button of a window (object 2).
    async fn focused() -> Core<MockProvider> {
        let p = MockProvider::new();
        let app = p.add(node(1), None, Role::Application, "App", &[]);
        let window = p.add(node(2), Some(&app), Role::Window, "Window", &[]);
        p.add(node(3), Some(&window), Role::Button, "OK", &[auri_ax::State::Focusable]);
        let (backend, _) = RecordingBackend::new(Duration::from_millis(10));
        let (tx, rx) = mpsc::unbounded_channel();
        let mut core = Core::new(Arc::new(p), Arc::new(EventQueue::new(8)), auri_speech::spawn(backend, tx), rx, CoreConfig::default());
        core.on_focus(node(3), Instant::now(), true).await;
        core
    }

    #[tokio::test(start_paused = true)]
    async fn a_window_left_is_judged_by_when_it_was_reported_however_late_that_is_looked_at() {
        let now = Instant::now();
        let ago = |ms: u64| now.checked_sub(Duration::from_millis(ms)).expect("clock");
        let left = |ms: u64| AxEvent { kind: EventKind::WindowDeactivated(node(2)), arrival: ago(ms) };
        // Reported two seconds ago; an Auri key was pressed after that, while Auri was busy.
        let mut core = focused().await;
        assert!(core.on_event(left(2000)).await);
        core.on_input(UserInput::AuriModifier { held: true, at: ago(1000) }).await;
        core.on_input(UserInput::AuriModifier { held: false, at: ago(300) }).await;
        core.on_leave_timer();
        assert_eq!(core.tracker.focus, None, "the user left the window");
        // Reported while an Auri key held the keyboard, before Auri knew of the key: the key's doing.
        let mut core = focused().await;
        assert!(core.on_event(left(1500)).await);
        core.on_input(UserInput::AuriModifier { held: true, at: ago(1600) }).await;
        core.on_input(UserInput::AuriModifier { held: false, at: ago(1400) }).await;
        core.on_leave_timer();
        assert_eq!(core.tracker.focus, Some(node(3)), "the user is still in the window");
        assert!(!core.tracker.window_left, "and what has the focus is not said anew when it is reported again");
    }

    #[tokio::test(start_paused = true)]
    async fn what_one_quick_press_made_the_window_report_is_known_after_the_next_presses_too() {
        let now = Instant::now();
        let ago = |ms: u64| now.checked_sub(Duration::from_millis(ms)).expect("clock");
        // Three presses of a review key, 120 ms apart, before Auri came to what the first one made the window report.
        let mut core = focused().await;
        for pressed in [240, 120, 0] {
            core.on_input(UserInput::AuriModifier { held: true, at: ago(pressed) }).await;
            core.on_input(UserInput::AuriModifier { held: false, at: ago(pressed) }).await;
        }
        assert!(core.on_event(AxEvent { kind: EventKind::WindowDeactivated(node(2)), arrival: ago(239) }).await);
        assert!(core.on_event(AxEvent { kind: EventKind::WindowActivated(node(2)), arrival: ago(100) }).await);
        core.on_leave_timer();
        assert_eq!(core.tracker.focus, Some(node(3)), "the user never left the window");
        // What was reported before the first of them is the user's doing.
        assert!(core.on_event(AxEvent { kind: EventKind::WindowDeactivated(node(2)), arrival: ago(900) }).await);
        core.on_leave_timer();
        assert_eq!(core.tracker.focus, None);
    }
}
