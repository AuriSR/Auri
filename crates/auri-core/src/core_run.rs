//! The state owner's loop: what comes in (events, keys, commands, the
//! control server's requests, speech's progress, timers) taken one at a
//! time, until it is told to stop.

use super::*;

impl<P: Provider> Core<P> {
    /// Run until `shutdown` completes (a lost platform connection is waited out).
    pub async fn run(mut self, shutdown: impl Future<Output = ()>) -> Stats {
        tokio::pin!(shutdown);
        if self.cfg.announce_lifecycle {
            self.say_message(&self.msg(Message::Ready), Priority::Normal, false);
        }
        for notice in std::mem::take(&mut self.cfg.must_hear_notices) {
            self.say_message(&notice, Priority::Normal, true);
        }
        for notice in std::mem::take(&mut self.cfg.startup_notices) {
            self.say_message(&notice, Priority::Normal, false);
        }
        self.curtain_at_start().await;
        self.controllers_configured();
        // Present whatever is active when Auri starts.
        if !self.login.away {
            self.look_at_active_window().await;
        }
        // The keys that are Auri's whatever has focus (flat review on the keypad).
        self.apply_layers();
        let queue = self.queue.clone();
        let mut clean = true;
        // A request of a program was just served: everything else gets a turn
        // before the next one. Programs can keep requests waiting without end;
        // strict priority for them would keep events waiting without end too.
        let mut programs_wait = false;
        let mut beat = tokio::time::interval(Duration::from_millis(500));
        beat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            if let Some(h) = &self.heartbeat {
                h.beat();
            }
            let (window, alert) = (self.pending_window.as_ref().map(|p| p.1), self.pending_alert.as_ref().map(|a| a.2));
            let untold = self.focus_untold.as_ref().map(|u| u.look);
            let window_deadline = [window, alert, self.first_look.map(|l| l.0), untold].into_iter().flatten().min();
            let leave_deadline = self.leaving.as_ref().map(|l| l.1);
            let settle_deadline = self.settle_deadline();
            let terminal_deadline = self.terminal_deadline();
            let page_deadline = self.page_deadline();
            let office_deadline = self.office_deadline();
            self.learn_keyboard_holder().await;
            self.ask_for_typed_characters();
            let typed_deadline = self.typed_deadline();
            let description_deadline = self.described.due;
            let misspelt_deadline = self.misspelt.deadline();
            let braille_deadline = self.braille_deadline();
            let shape_deadline = self.mouse.shape_due;
            let recognition_deadline = self.recognition_deadline();
            let resources_deadline = self.resources.off_at();
            let wake = tokio::select! {
                biased;
                _ = &mut shutdown => Wake::Shutdown,
                // The user's commands come before anything applications report,
                // and before anything a program asks.
                i = next_input(&mut self.input) => Wake::Input(i),
                r = next_control(&mut self.control), if !programs_wait => Wake::Control(r),
                Some(ev) = self.speech_events.recv() => Wake::Speech(ev),
                o = remote::next_remote(&mut self.remote_outputs) => Wake::Remote(o),
                n = host::next_news(&mut self.host_news) => Wake::Host(n),
                a = addons::next_ask(&mut self.addons.asks) => Wake::Addon(a),
                a = agent::next_ask(&mut self.agent_asks) => Wake::Agent(a),
                n = braille::next_news(&mut self.braille.news) => Wake::Braille(n),
                n = mouse::next_news(&mut self.mouse.news) => Wake::Pointer(n),
                r = recognition::next_recognized(&mut self.recognition.news) => Wake::Recognized(r),
                g = self.resources.next_gathered() => Wake::Gathered(g),
                _ = sleep_until(leave_deadline), if leave_deadline.is_some() => Wake::LeaveTimer,
                _ = sleep_until(window_deadline), if window_deadline.is_some() => Wake::WindowTimer,
                ev = queue.pop() => Wake::Event(ev),
                _ = sleep_until(settle_deadline), if settle_deadline.is_some() => Wake::Settle,
                _ = sleep_until(terminal_deadline), if terminal_deadline.is_some() => Wake::TerminalLook,
                _ = sleep_until(page_deadline), if page_deadline.is_some() => Wake::PageTimer,
                _ = sleep_until(office_deadline), if office_deadline.is_some() => Wake::OfficeTimer,
                _ = sleep_until(typed_deadline), if typed_deadline.is_some() => Wake::TypedTimer,
                _ = sleep_until(description_deadline), if description_deadline.is_some() => Wake::DescriptionTimer,
                _ = sleep_until(misspelt_deadline), if misspelt_deadline.is_some() => Wake::MisspeltTimer,
                _ = sleep_until(braille_deadline), if braille_deadline.is_some() => Wake::BrailleTimer,
                _ = sleep_until(shape_deadline), if shape_deadline.is_some() => Wake::ShapeTimer,
                _ = sleep_until(recognition_deadline), if recognition_deadline.is_some() => Wake::RecognitionTimer,
                _ = sleep_until(resources_deadline), if resources_deadline.is_some() => Wake::ResourcesTimer,
                _ = beat.tick(), if self.heartbeat.is_some() => Wake::Beat,
                // Last: a long reading never comes before anything else.
                _ = std::future::ready(()), if self.say_all_wants_feed() => Wake::SayAllFeed,
                _ = std::future::ready(()), if programs_wait => Wake::Yielded,
            };
            programs_wait = matches!(wake, Wake::Control(_));
            // What this is, for whoever asks later why Auri was not settled.
            let activity = match &wake {
                Wake::Input(_) | Wake::Braille(auri_braille::DisplayNews::Key(_)) => Some(Activity::Input),
                Wake::Speech(_) | Wake::SayAllFeed | Wake::DescriptionTimer => Some(Activity::Speech),
                Wake::WindowTimer | Wake::LeaveTimer | Wake::OfficeTimer | Wake::TypedTimer | Wake::MisspeltTimer => Some(Activity::Events(None)),
                Wake::Event(ev) => Some(Activity::Events(event_node(&ev.kind))),
                Wake::Shutdown
                | Wake::Beat
                | Wake::Control(_)
                | Wake::Remote(_)
                | Wake::Host(_)
                | Wake::Addon(_)
                | Wake::Agent(_)
                | Wake::Settle
                | Wake::Yielded
                | Wake::TerminalLook
                | Wake::PageTimer
                | Wake::Braille(_)
                | Wake::BrailleTimer => None,
                Wake::Pointer(_) | Wake::ShapeTimer | Wake::Recognized(_) | Wake::RecognitionTimer | Wake::Gathered(_) | Wake::ResourcesTimer => None,
            };
            match wake {
                Wake::Shutdown => break,
                Wake::Beat | Wake::Settle | Wake::Yielded => {}
                Wake::TerminalLook => self.look_at_terminal().await,
                Wake::Remote(o) => {
                    if !self.on_remote(o).await {
                        break;
                    }
                }
                Wake::Host(n) => self.on_host_news(n).await,
                Wake::Addon(a) => {
                    if !self.on_addon_ask(a).await {
                        break;
                    }
                }
                Wake::Agent(a) => {
                    if !self.on_agent_ask(a).await {
                        break;
                    }
                }
                Wake::PageTimer => self.on_page_timer().await,
                Wake::OfficeTimer => self.on_office_timer().await,
                Wake::TypedTimer => self.on_typed_timer().await,
                Wake::DescriptionTimer => self.say_description(),
                Wake::MisspeltTimer => self.look_at_words().await,
                Wake::Braille(n) => {
                    if !self.on_braille_news(n).await {
                        break;
                    }
                }
                Wake::BrailleTimer => self.braille_timer().await,
                Wake::Pointer(n) => self.on_pointer(n).await,
                Wake::ShapeTimer => self.say_shape(),
                Wake::Recognized(r) => self.on_recognized(r),
                Wake::RecognitionTimer => self.recognition_timer(),
                Wake::Gathered(g) => self.on_gathered(g),
                Wake::ResourcesTimer => self.resources_timer(),
                Wake::SayAllFeed => {
                    self.continue_say_all().await;
                    if self.reading_wants_feed() {
                        self.continue_reading().await;
                    }
                }
                Wake::Input(i) => {
                    if !self.on_input(i).await {
                        break;
                    }
                }
                Wake::Control(r) => {
                    if !self.on_control(r).await {
                        break;
                    }
                }
                Wake::Speech(ev) => {
                    self.on_say_all_speech(&ev).await;
                    self.on_reading_speech(&ev).await;
                    self.on_review_speech(&ev);
                    self.on_result_speech(&ev);
                    self.on_table_reading_speech(&ev).await;
                    self.on_speech_event(ev);
                }
                Wake::WindowTimer => self.on_window_timer().await,
                Wake::LeaveTimer => self.on_leave_timer(),
                Wake::Event(ev) => {
                    if !self.on_event(ev).await {
                        clean = false;
                        break;
                    }
                }
            }
            self.after_focus().await;
            self.addons_sync();
            self.recognition_sync();
            self.math_sync();
            self.braille_sync().await;
            self.highlight_sync().await;
            self.tell_reading_on();
            if let Some(a) = activity {
                self.last_activity = (Tick::now(), a);
            }
            self.answer_barriers();
            self.answer_waiters().await;
        }
        self.curtain_at_exit().await;
        // A login screen without keys goes because somebody signed in: whoever that is hears their own session.
        if self.cfg.announce_lifecycle && clean && !self.cfg.keyless {
            self.say_message(&self.msg(Message::Exiting), Priority::Interrupt, true);
        }
        self.speech.shutdown(self.cfg.exit_grace).await;
        while let Ok(ev) = self.speech_events.try_recv() {
            self.on_speech_event(ev);
        }
        self.stats(clean)
    }
}

async fn next_input(input: &mut Option<mpsc::UnboundedReceiver<UserInput>>) -> UserInput {
    match input {
        Some(rx) => match rx.recv().await {
            Some(i) => i,
            None => {
                // The input layer is gone; stop polling it.
                *input = None;
                UserInput::KeyboardLost
            }
        },
        None => std::future::pending().await,
    }
}

async fn next_control(control: &mut Option<mpsc::Receiver<CoreRequest>>) -> CoreRequest {
    match control {
        Some(rx) => match rx.recv().await {
            Some(r) => r,
            None => {
                // The control server is gone; stop polling it.
                *control = None;
                std::future::pending().await
            }
        },
        None => std::future::pending().await,
    }
}

async fn sleep_until(deadline: Option<Tick>) {
    match deadline {
        Some(d) => tokio::time::sleep_until(d).await,
        None => std::future::pending().await,
    }
}
