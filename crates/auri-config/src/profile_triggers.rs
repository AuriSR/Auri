//! Triggers: what activates a profile by itself, as NVDA has them.
//!
//! A trigger is entered when it begins to apply (the focus came into an
//! application, a say all began) and exited when it ends. Entering one
//! puts the profile it is mapped to on the stack, below a profile
//! activated by hand; exiting it takes the lowest copy of that profile off.
//! While Auri's own windows have the focus, triggers are suspended: what is
//! active stays active, and enters and exits wait in order until the focus
//! leaves, an exit cancelling the enter of the same trigger that still
//! waits. Triggers can also be disabled for as long as Auri runs.

use super::{application_trigger, Occurrence, Profiles, Queued, INTERFACE, SAY_ALL};

impl Profiles {
    /// The trigger `spec` begins to apply. Returns whether the settings in force changed.
    pub fn enter(&mut self, spec: &str) -> bool {
        self.enter_trigger(spec);
        self.settle()
    }

    /// The trigger `spec` applies no more: its latest enter is undone.
    /// Returns whether the settings in force changed.
    pub fn exit(&mut self, spec: &str) -> bool {
        self.exit_trigger(spec);
        self.settle()
    }

    /// A say all began (`true`) or ended (`false`): the say all trigger.
    /// Returns whether the settings in force changed.
    pub fn say_all(&mut self, on: bool) -> bool {
        if on {
            self.enter(SAY_ALL)
        } else {
            self.exit(SAY_ALL)
        }
    }

    /// The focus is in the application `name` now (its AT-SPI name;
    /// [`INTERFACE`] for Auri's own windows; empty when it has none), as
    /// NVDA's `handleAppSwitch` takes an application switch: when the focus
    /// comes into Auri's own windows, triggers are suspended first; the
    /// trigger of the application left is exited, that of the new one
    /// entered; when the focus leaves Auri's windows, what waited is
    /// replayed. All of it is one switch. Returns whether the settings in
    /// force changed; nothing changes while the application is the same.
    pub fn application(&mut self, name: &str) -> bool {
        let new = Some(name.trim()).filter(|n| !n.is_empty()).map(str::to_string);
        if new == self.application {
            return false;
        }
        let old = std::mem::replace(&mut self.application, new.clone());
        let into_interface = new.as_deref() == Some(INTERFACE);
        if into_interface {
            self.suspended = true;
        }
        if let Some(old) = &old {
            self.exit_trigger(&application_trigger(old));
        }
        if let Some(new) = &new {
            self.enter_trigger(&application_trigger(new));
        }
        if old.as_deref() == Some(INTERFACE) {
            self.resume_triggers();
        }
        if !into_interface {
            self.outside = new;
        }
        self.settle()
    }

    /// The application the focus is in, as [`Profiles::application`] was last told.
    pub fn current_application(&self) -> Option<&str> {
        self.application.as_deref()
    }

    /// Suspend triggers: what is active stays active, and enters and exits
    /// wait until [`Profiles::resume`]. Suspending again changes nothing.
    pub fn suspend(&mut self) {
        self.suspended = true;
    }

    /// Replay, in order and as one switch, what waited while triggers were
    /// suspended. Returns whether the settings in force changed.
    pub fn resume(&mut self) -> bool {
        self.resume_triggers();
        self.settle()
    }

    /// Whether triggers are suspended (an Auri window has the focus).
    pub fn suspended(&self) -> bool {
        self.suspended
    }

    /// Whether triggers are enabled (not disabled until Auri exits).
    pub fn triggers_enabled(&self) -> bool {
        self.triggers_enabled
    }

    /// Disable every trigger (NVDA's `disableProfileTriggers`): each
    /// triggered profile leaves the stack, the profile activated by hand
    /// stays, nothing waits any more, and enters and exits are ignored
    /// until triggers are enabled again. Returns whether the settings in
    /// force changed.
    pub fn disable_triggers(&mut self) -> bool {
        if !self.triggers_enabled {
            return false;
        }
        self.triggers_enabled = false;
        for name in &self.stack {
            if let Some(profile) = self.profiles.get_mut(name) {
                profile.triggered = false;
            }
        }
        let manual = if self.top_is_manual() { self.stack.pop() } else { None };
        self.stack.clear();
        self.stack.extend(manual);
        self.queue.clear();
        // What they entered is gone: their exits have nothing to take away.
        for occurrence in &mut self.live {
            occurrence.entered = None;
        }
        self.settle()
    }

    /// Enable triggers again (NVDA's `enableProfileTriggers`). Nothing is
    /// entered until the next trigger begins to apply.
    pub fn enable_triggers(&mut self) {
        self.triggers_enabled = true;
    }

    /// The command that toggles triggers, as NVDA's does: disables them,
    /// or enables them and enters the trigger of the application the focus
    /// is in anew. Returns whether triggers are enabled now and whether the
    /// settings in force changed.
    pub fn toggle_triggers(&mut self) -> (bool, bool) {
        if self.triggers_enabled {
            return (false, self.disable_triggers());
        }
        self.triggers_enabled = true;
        if let Some(name) = self.application.clone() {
            let spec = application_trigger(&name);
            // The new trigger of the application takes the place of the one entered while triggers were disabled.
            if let Some(at) = self.live.iter().rposition(|o| o.spec == spec) {
                let old = self.live.remove(at);
                self.queue.retain(|q| !matches!(q, Queued::Enter(id) if *id == old.id));
            }
            self.enter_trigger(&spec);
        }
        (true, self.settle())
    }

    /// NVDA's `ProfileTrigger.enter`: the profile is looked up now; while
    /// triggers are suspended the enter waits.
    fn enter_trigger(&mut self, spec: &str) {
        let id = self.next_id;
        self.next_id += 1;
        let mut occurrence = Occurrence { id, spec: spec.to_string(), profile: self.mapped(spec), entered: None };
        if occurrence.profile.is_some() && self.triggers_enabled {
            if self.suspended {
                self.queue.push(Queued::Enter(id));
            } else {
                self.apply_enter(&mut occurrence);
            }
        }
        self.live.push(occurrence);
    }

    /// NVDA's `ProfileTrigger.exit`, of the latest enter of `spec`.
    fn exit_trigger(&mut self, spec: &str) {
        let Some(at) = self.live.iter().rposition(|o| o.spec == spec) else { return };
        let occurrence = self.live.remove(at);
        if occurrence.profile.is_none() || !self.triggers_enabled {
            return;
        }
        if self.suspended {
            // An enter that still waits and its exit cancel each other out.
            match self.queue.iter().position(|q| matches!(q, Queued::Enter(id) if *id == occurrence.id)) {
                Some(waiting) => {
                    self.queue.remove(waiting);
                }
                None => self.queue.push(Queued::Exit(occurrence)),
            }
            return;
        }
        self.apply_exit(&occurrence);
    }

    /// NVDA's `_triggerProfileEnter` (with the look-up its `enter` makes
    /// first): the profile goes on top, or just below the one activated by hand.
    fn apply_enter(&mut self, occurrence: &mut Occurrence) {
        occurrence.profile = self.mapped(&occurrence.spec);
        let Some(name) = occurrence.profile.clone() else { return };
        if !self.triggers_enabled {
            return;
        }
        let below_manual = self.top_is_manual();
        match self.profiles.get_mut(&name) {
            Some(profile) if profile.overlay.is_some() => profile.triggered = true,
            found => {
                let why = if found.is_some() { "could not be read" } else { "is not there" };
                self.problems.push(format!("The trigger {} activates the profile {name}, which {why}.", occurrence.spec));
                occurrence.entered = None;
                return;
            }
        }
        if below_manual {
            let at = self.stack.len() - 1;
            self.stack.insert(at, name.clone());
        } else {
            self.stack.push(name.clone());
        }
        occurrence.entered = Some(name);
    }

    /// NVDA's `_triggerProfileExit`: the lowest copy of the profile the
    /// trigger entered leaves the stack.
    fn apply_exit(&mut self, occurrence: &Occurrence) {
        if occurrence.profile.is_none() || !self.triggers_enabled {
            return;
        }
        let Some(name) = &occurrence.entered else { return };
        if let Some(profile) = self.profiles.get_mut(name) {
            profile.triggered = false;
        }
        if let Some(at) = self.stack.iter().position(|n| n == name) {
            self.stack.remove(at);
        }
    }

    /// NVDA's `resumeProfileTriggers`, without laying the stack together.
    fn resume_triggers(&mut self) {
        if !self.suspended {
            return;
        }
        self.suspended = false;
        for queued in std::mem::take(&mut self.queue) {
            match queued {
                Queued::Enter(id) => {
                    let Some(at) = self.live.iter().position(|o| o.id == id) else { continue };
                    let mut occurrence = self.live[at].clone();
                    self.apply_enter(&mut occurrence);
                    self.live[at] = occurrence;
                }
                Queued::Exit(occurrence) => self.apply_exit(&occurrence),
            }
        }
    }

    /// The profile the trigger `spec` is mapped to.
    fn mapped(&self, spec: &str) -> Option<String> {
        self.triggers.iter().find(|(s, _)| s == spec).map(|(_, profile)| profile.clone())
    }
}
