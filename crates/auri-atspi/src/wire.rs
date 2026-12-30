//! AT-SPI wire constants.

pub const REGISTRY_BUS: &str = "org.a11y.atspi.Registry";
pub const REGISTRY_PATH: &str = "/org/a11y/atspi/registry";
pub const ROOT_PATH: &str = "/org/a11y/atspi/accessible/root";
pub const NULL_PATH: &str = "/org/a11y/atspi/null";

pub const IFACE_ACCESSIBLE: &str = "org.a11y.atspi.Accessible";
pub const IFACE_APPLICATION: &str = "org.a11y.atspi.Application";
pub const IFACE_VALUE: &str = "org.a11y.atspi.Value";
pub const IFACE_TEXT: &str = "org.a11y.atspi.Text";
pub const IFACE_EDITABLE_TEXT: &str = "org.a11y.atspi.EditableText";
pub const IFACE_SELECTION: &str = "org.a11y.atspi.Selection";
pub const IFACE_HYPERTEXT: &str = "org.a11y.atspi.Hypertext";
pub const IFACE_HYPERLINK: &str = "org.a11y.atspi.Hyperlink";
pub const IFACE_DOCUMENT: &str = "org.a11y.atspi.Document";
/// Text granularities of `GetStringAtOffset`.
pub const GRANULARITY_LINE: u32 = 3;
pub const GRANULARITY_PARAGRAPH: u32 = 4;
/// Boundary type "line start" of the older `GetTextAtOffset`.
pub const BOUNDARY_LINE_START: u32 = 5;
pub const IFACE_REGISTRY: &str = "org.a11y.atspi.Registry";
pub const IFACE_PROPERTIES: &str = "org.freedesktop.DBus.Properties";
pub const IFACE_EVENT_OBJECT: &str = "org.a11y.atspi.Event.Object";
pub const IFACE_EVENT_WINDOW: &str = "org.a11y.atspi.Event.Window";
pub const IFACE_EVENT_DOCUMENT: &str = "org.a11y.atspi.Event.Document";

/// States whose change is reported for the watched object. Everything else
/// about an object's state is either not announced or arrives as its own event.
pub const CHANGE_STATES: &[&str] = &["checked", "pressed", "indeterminate", "expanded", "selected", "sensitive", "enabled", "invalid-entry"];
/// Properties whose change is reported for the watched object.
pub const CHANGE_PROPERTIES: &[&str] = &["accessible-name", "accessible-value", "accessible-description"];

/// Relation type "labelled by".
pub const RELATION_LABELLED_BY: u32 = 2;
/// What holds the details of an object (`aria-details`).
pub const RELATION_DETAILS: u32 = 19;
/// Relation type "described by".
pub const RELATION_DESCRIBED_BY: u32 = 18;
/// What says what is wrong with what was entered (`aria-errormessage`).
pub const RELATION_ERROR_MESSAGE: u32 = 21;
