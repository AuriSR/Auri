//! The keys for going back through what Auri said that need no Auri
//! modifier: those of the add-on NVDA users have for it. They are a group of
//! their own that is on whatever has focus, and beside Auri's own prompts too.

/// What was said, copied; the one before it, and the one after it.
pub const SAID_BINDINGS: &[(&str, &str)] = &[("f12", "said.copy"), ("shift+f11", "said.before"), ("shift+f12", "said.after")];
