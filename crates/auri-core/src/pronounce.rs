//! What the core tells the pronouncer of speech: NVDA's symbol level, which
//! NVDA+P goes through, and which application has the focus, whose
//! dictionary is applied (Auri's application dictionaries); the
//! configuration profiles are told the application too.

use super::*;

/// The name of Auri's own interface on the accessibility bus.
pub(super) const INTERFACE: &str = "auri-ui";

impl<P: Provider> Core<P> {
    /// NVDA+P: the next symbol level, said and kept.
    pub(super) fn cycle_symbol_level(&mut self, at: Instant) {
        let Some(pronouncer) = self.speech.pronouncer() else { return self.say_result(&self.msg(Message::CommandNotAvailable), Some(at)) };
        let level = {
            let mut p = pronouncer.write().unwrap_or_else(std::sync::PoisonError::into_inner);
            let level = p.level().next();
            p.set_level(level);
            level
        };
        // Said at the new level.
        self.say_result(&self.msg(Message::SymbolLevel { level: level.key() }), Some(at));
        self.keep_setting("speech.symbol_level", auri_control::SettingValue::Text(level.key().to_string()));
    }

    /// NVDA's toggleReportCLDR: the Unicode Consortium's names of emoji and
    /// other characters in force or not, said and kept.
    pub(super) fn toggle_cldr(&mut self, at: Instant) {
        let Some(pronouncer) = self.speech.pronouncer() else { return self.say_result(&self.msg(Message::CommandNotAvailable), Some(at)) };
        let on = {
            let mut p = pronouncer.write().unwrap_or_else(std::sync::PoisonError::into_inner);
            let on = !p.cldr();
            p.set_cldr(on);
            on
        };
        self.say_result(&self.msg(Message::CldrReporting { on }), Some(at));
        let kept = if on { vec!["cldr".to_string()] } else { Vec::new() };
        self.keep_setting("speech.symbol_dictionaries", auri_control::SettingValue::List(kept));
    }

    /// The focus came to `node`: when that is in another application, the
    /// pronouncer and the configuration profiles are told which, by its
    /// name, before anything of it is said.
    pub(super) async fn follow_application(&mut self, node: &NodeId) {
        let pronouncer = self.speech.pronouncer();
        if pronouncer.is_none() && !self.profiles_kept() && !self.addons_kept() && self.agent.is_none() {
            // Nobody wants the name: the one asked for last is not this application's.
            self.pronounce_app = None;
            return;
        }
        if let Some((_, name)) = self.pronounce_app.as_ref().filter(|(bus, _)| *bus == node.app) {
            let name = name.clone();
            return self.agent_follows(name.as_deref());
        }
        let name = self.provider.application_name(node).await.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
        self.agent_follows(name.as_deref());
        if let Some(pronouncer) = pronouncer {
            let mut p = pronouncer.write().unwrap_or_else(std::sync::PoisonError::into_inner);
            p.set_application(name.clone());
            // Auri's own windows are no application of the user's: an
            // application dictionary opened from them is the one of the application before.
            if name.as_deref().is_some_and(|n| n != INTERFACE) {
                p.set_user_application(name.clone());
            }
        }
        // NVDA's application trigger: the application's profile is in force before anything of it is said.
        self.profiles_follow_application(name.as_deref());
        self.pronounce_app = Some((node.app.clone(), name));
    }

    /// The user is in the application `name`: the agent's conversation is
    /// that application's. Auri's own windows are no application of the
    /// user's: with one of them it stays the one before.
    fn agent_follows(&mut self, name: Option<&str>) {
        let name = name.unwrap_or_default();
        let known = matches!(&self.agent_application, Some(AgentApplication::Named(known)) if known == name);
        if self.agent.is_some() && name != INTERFACE && !known {
            self.agent_application = Some(AgentApplication::Named(name.to_string()));
        }
    }
}
