//! The keys of the Resource Monitor: a group in front of the others while
//! its layer is on. They are those of the Resource Monitor add-on for NVDA.

pub const RESOURCE_BINDINGS: &[(&str, &str)] = &[
    ("space", "resources.summary"),
    ("c", "resources.cpu"),
    ("m", "resources.memory"),
    ("d", "resources.storage"),
    ("w", "resources.wifi"),
    ("o", "resources.system"),
    ("u", "resources.uptime"),
    ("g", "resources.gpu"),
    ("shift+g", "resources.gpu-memory"),
    ("escape", "resources.exit"),
];
