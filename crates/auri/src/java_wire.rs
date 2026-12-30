//! What Auri's agent in a Java program says, read (`java/impl/auri/java`):
//! the numbers of its questions and of what it tells, its names for
//! objects, and an object as it describes one. Whatever the agent sends is
//! read with every length checked: a program is not trusted to be well.

use auri_ax::{NameSource, NodeId, Outline, Protection, Rect, Role, Snapshot, StateSet, Toolkit, Value};

/// What is asked of the agent (`Ask.java`, whose numbers these are; it answers a few more that Auri does not ask).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Ask {
    Snapshot = 1,
    Ancestors = 2,
    Children = 3,
    Outline = 4,
    FocusedWithin = 6,
    FindRole = 7,
    ContentText = 8,
    DialogText = 9,
    TextState = 10,
    TextUnit = 11,
    TextRange = 12,
    SetCaret = 13,
    InsertText = 14,
    CharacterExtents = 15,
    RangeExtents = 16,
    OffsetAtPoint = 17,
    TextFormat = 18,
    Activate = 19,
    GrabFocus = 20,
    ContextMenu = 21,
    ScrollIntoView = 22,
    SelectionCount = 24,
    CellOf = 25,
    CellAt = 26,
    TableSize = 27,
    Location = 28,
    ObjectAt = 29,
    ScreenOffset = 30,
    Windows = 31,
    Watch = 32,
    IndexInParent = 34,
    SelectedRow = 36,
}

/// What an object is followed for (`Ask.WATCH`): each has a place of its own in the agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Watched {
    Text = 0,
    Changes = 1,
    Toggles = 2,
}

/// The most objects above or inside one that are read from one answer.
const MOST_LISTED: usize = 512;

/// The application a link's objects are of.
pub fn app(link: u32) -> String {
    format!("java:{link}")
}

/// Whether a node is a Java program's, read through Auri's agent in it.
pub fn is_java(node: &NodeId) -> bool {
    node.app.starts_with("java:")
}

/// The link of a node of ours.
pub fn link_of(node: &NodeId) -> Option<u32> {
    node.app.strip_prefix("java:")?.parse().ok()
}

/// The node of the program itself: what its windows are in.
pub fn application(link: u32) -> NodeId {
    NodeId::new(app(link), "0", 0)
}

/// An object as the agent names it, written: the component's number, then its place below it.
pub fn object(node: &NodeId) -> Option<Vec<u8>> {
    let mut parts = node.path.split('/');
    let component: i32 = parts.next()?.parse().ok()?;
    let place: Vec<i32> = parts.map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let depth = u8::try_from(place.len()).ok()?;
    let mut written = Vec::with_capacity(5 + 4 * place.len());
    written.extend_from_slice(&component.to_le_bytes());
    written.push(depth);
    for index in place {
        written.extend_from_slice(&index.to_le_bytes());
    }
    Some(written)
}

/// What is sent after a question, built up.
#[derive(Default)]
pub struct Writer(pub Vec<u8>);

impl Writer {
    pub fn u8(mut self, v: u8) -> Writer {
        self.0.push(v);
        self
    }
    pub fn i32(mut self, v: i32) -> Writer {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub fn text(mut self, v: &str) -> Writer {
        self.0.extend_from_slice(&(v.len() as u32).to_le_bytes());
        self.0.extend_from_slice(v.as_bytes());
        self
    }
}

/// What the agent said, read in order; everything of link `link`.
pub struct Reader<'a> {
    bytes: &'a [u8],
    link: u32,
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8], link: u32) -> Reader<'a> {
        Reader { bytes, link }
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (taken, rest) = (self.bytes.get(..n)?, self.bytes.get(n..)?);
        self.bytes = rest;
        Some(taken)
    }
    pub fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
    pub fn bool(&mut self) -> Option<bool> {
        self.u8().map(|b| b != 0)
    }
    pub fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|b| u16::from_le_bytes([b[0], b[1]]))
    }
    pub fn i32(&mut self) -> Option<i32> {
        self.take(4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    pub fn u64(&mut self) -> Option<u64> {
        self.take(8).map(|b| u64::from_le_bytes(b.try_into().unwrap_or_default()))
    }
    pub fn f64(&mut self) -> Option<f64> {
        self.u64().map(f64::from_bits).filter(|v| v.is_finite())
    }
    pub fn text(&mut self) -> Option<String> {
        let n = usize::try_from(self.i32()?).ok()?;
        self.take(n).map(|b| String::from_utf8_lossy(b).into_owned())
    }
    pub fn rect(&mut self) -> Option<Rect> {
        Some(Rect::new(self.i32()?, self.i32()?, self.i32()?, self.i32()?))
    }

    /// An object: `Some(None)` where the agent says there is none.
    pub fn object(&mut self) -> Option<Option<NodeId>> {
        let component = self.i32()?;
        let depth = self.u8()?;
        let mut path = component.to_string();
        for _ in 0..depth {
            path.push('/');
            path.push_str(&self.i32()?.to_string());
        }
        Some((component >= 0).then(|| NodeId::new(app(self.link), path, 0)))
    }

    /// A list of objects, its length before it.
    pub fn objects(&mut self) -> Option<Vec<NodeId>> {
        let n = usize::from(self.u16()?);
        if n > MOST_LISTED {
            return None;
        }
        let mut listed = Vec::with_capacity(n);
        for _ in 0..n {
            listed.extend(self.object()?);
        }
        Some(listed)
    }

    /// An object as the agent describes one (`swing/Snap.java`).
    pub fn snapshot(&mut self) -> Option<Snapshot> {
        let node = self.object()??;
        let role = role(self.u8()?);
        let bits = self.u64()?;
        let states = StateSet::from_words(&[bits as u32, (bits >> 32) as u32]);
        let role = role.with_states(states);
        let name = self.text()?;
        let name_source = match self.u8()? {
            1 => NameSource::LabelledBy,
            2 => NameSource::Content,
            3 => NameSource::None,
            _ => NameSource::Own,
        };
        let description = self.text()?;
        let value = self.value()?;
        let level = self.u16()?;
        let (position, size) = (self.i32()?, self.i32()?);
        let child_count = self.i32()?.max(0);
        let parent = self.object()?;
        let flags = self.u8()?;
        let shortcut = self.text()?;
        let placeholder = self.text()?;
        Some(Snapshot {
            node: Some(node),
            role: Some(role),
            name,
            name_source,
            description,
            states: states.normalized(role),
            value,
            level: (level > 0).then_some(u32::from(level)),
            position: (position > 0 && size >= position).then_some((position as u32, size as u32)),
            child_count,
            parent,
            top_level: flags & 1 != 0,
            in_multiselect: flags & 2 != 0,
            shortcut: Some(shortcut).filter(|s| !s.is_empty()),
            placeholder: Some(placeholder).filter(|s| !s.is_empty()),
            toolkit: Toolkit::Java,
            protection: if flags & 8 != 0 { Protection::Protected } else { Protection::None },
            ..Snapshot::default()
        })
    }

    /// A value: whether it has a number and a text, then those it has.
    fn value(&mut self) -> Option<Option<Value>> {
        let has = self.u8()?;
        let mut value = Value::default();
        if has & 1 != 0 {
            (value.current, value.minimum, value.maximum) = (self.f64()?, self.f64()?, self.f64()?);
        }
        if has & 2 != 0 {
            value.text = Some(self.text()?);
        }
        Some((has & 3 != 0).then_some(value))
    }

    /// The objects above one, nearest first.
    pub fn snapshots(&mut self) -> Option<Vec<Snapshot>> {
        let n = usize::from(self.u16()?);
        if n > MOST_LISTED {
            return None;
        }
        (0..n).map(|_| self.snapshot()).collect()
    }

    /// An object as flat review walks it (`swing/Reads.java`).
    pub fn outline(&mut self) -> Option<Outline> {
        let node = self.object()??;
        let role = role(self.u8()?);
        let bits = self.u64()?;
        let states = StateSet::from_words(&[bits as u32, (bits >> 32) as u32]);
        let role = role.with_states(states);
        let mut outline = Outline::new(node, role);
        outline.states = states.normalized(role);
        outline.name = self.text()?;
        let placed = self.bool()?;
        let rect = self.rect()?;
        outline.rect = (placed && rect.has_area()).then_some(rect);
        let total = self.i32()?;
        outline.children = self.objects()?;
        outline.more_children = usize::try_from(total).is_ok_and(|t| t > outline.children.len());
        let flags = self.u8()?;
        (outline.has_text, outline.clips) = (flags & 1 != 0, flags & 2 != 0);
        outline.label_for = self.object()?.into_iter().collect();
        outline.value = self.value()?;
        Some(outline)
    }
}

/// The agent's number for a kind of object (`Kind.java`), as Auri's role.
pub fn role(number: u8) -> Role {
    use Role::*;
    const ROLES: [Role; 48] = [
        Application,
        Window,
        Dialog,
        Alert,
        Button,
        ToggleButton,
        CheckBox,
        RadioButton,
        Switch,
        Slider,
        SpinButton,
        ComboBox,
        Entry,
        PasswordEntry,
        Text,
        Label,
        Link,
        Heading,
        List,
        ListItem,
        Menu,
        MenuBar,
        MenuItem,
        CheckMenuItem,
        RadioMenuItem,
        Tab,
        TabList,
        Tree,
        TreeItem,
        Table,
        Cell,
        ColumnHeader,
        RowHeader,
        ToolBar,
        StatusBar,
        ProgressBar,
        ScrollBar,
        Separator,
        Image,
        Document,
        Paragraph,
        Grouping,
        Panel,
        Filler,
        Tooltip,
        Notification,
        Terminal,
        LevelBar,
    ];
    number.checked_sub(1).and_then(|n| ROLES.get(usize::from(n)).copied()).unwrap_or(Unknown(0))
}

/// Auri's role as the agent's number; none for a role no Java object has.
pub fn role_number(wanted: Role) -> Option<u8> {
    (1..=48u8).find(|n| role(*n) == wanted)
}

#[cfg(test)]
#[path = "java_wire_tests.rs"]
mod tests;
