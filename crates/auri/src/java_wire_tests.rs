use super::*;
use auri_ax::{NameSource, Protection, Role, State, Toolkit};

fn text(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as i32).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn object_bytes(out: &mut Vec<u8>, component: i32, place: &[i32]) {
    out.extend_from_slice(&component.to_le_bytes());
    out.push(place.len() as u8);
    for index in place {
        out.extend_from_slice(&index.to_le_bytes());
    }
}

/// A snapshot as `swing/Snap.java` writes one.
fn snapshot_bytes(role: u8, states: u64, name: &str, value: Option<(f64, &str)>, flags: u8) -> Vec<u8> {
    let mut out = Vec::new();
    object_bytes(&mut out, 17, &[3, 5]);
    out.push(role);
    out.extend_from_slice(&states.to_le_bytes());
    text(&mut out, name);
    out.push(1);
    text(&mut out, "described");
    match value {
        Some((current, shown)) => {
            out.push(3);
            for number in [current, 0.0, 100.0] {
                out.extend_from_slice(&number.to_bits().to_le_bytes());
            }
            text(&mut out, shown);
        }
        None => out.push(0),
    }
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&3i32.to_le_bytes());
    out.extend_from_slice(&7i32.to_le_bytes());
    out.extend_from_slice(&4i32.to_le_bytes());
    object_bytes(&mut out, 17, &[3]);
    out.push(flags);
    text(&mut out, "control+N");
    text(&mut out, "");
    out
}

#[test]
fn a_node_names_its_component_and_its_place_below_it() {
    let node = NodeId::new(app(4), "17/3/5", 0);
    assert!(is_java(&node));
    assert_eq!(link_of(&node), Some(4));
    let mut wanted = Vec::new();
    object_bytes(&mut wanted, 17, &[3, 5]);
    assert_eq!(object(&node), Some(wanted.clone()));
    // What was written reads back as the same node.
    assert_eq!(Reader::new(&wanted, 4).object(), Some(Some(node)));
    // The program itself.
    assert_eq!(&*application(4).path, "0");
    // Nothing of another source's, and nothing that is not numbers.
    assert!(!is_java(&NodeId::new(":1.5", "/org/a11y/atspi/accessible/1", 0)));
    assert_eq!(object(&NodeId::new(app(4), "17/x", 0)), None);
    assert_eq!(object(&NodeId::new(app(4), "", 0)), None);
}

#[test]
fn no_object_is_read_as_none() {
    let mut none = Vec::new();
    object_bytes(&mut none, -1, &[]);
    assert_eq!(Reader::new(&none, 1).object(), Some(None));
}

#[test]
fn a_snapshot_is_read_as_the_agent_wrote_it() {
    let checked = (1u64 << State::Checked as u8) | (1u64 << State::Focusable as u8) | (1u64 << State::Enabled as u8);
    let bytes = snapshot_bytes(7, checked, "Accept", Some((40.0, "forty")), 1 | 2 | 8);
    let read = Reader::new(&bytes, 2).snapshot().expect("a snapshot");
    assert_eq!(read.node, Some(NodeId::new(app(2), "17/3/5", 0)));
    assert_eq!(read.role, Some(Role::CheckBox));
    assert_eq!(read.name, "Accept");
    assert_eq!(read.name_source, NameSource::LabelledBy);
    assert_eq!(read.description, "described");
    assert!(read.states.contains(State::Checked) && read.states.contains(State::Focusable));
    let value = read.value.expect("a value");
    assert_eq!((value.current, value.maximum, value.text.as_deref()), (40.0, 100.0, Some("forty")));
    assert_eq!(read.level, Some(2));
    assert_eq!(read.position, Some((3, 7)));
    assert_eq!(read.child_count, 4);
    assert_eq!(read.parent, Some(NodeId::new(app(2), "17/3", 0)));
    assert!(read.top_level && read.in_multiselect);
    assert_eq!(read.protection, Protection::Protected);
    assert_eq!(read.shortcut.as_deref(), Some("control+N"));
    assert_eq!(read.placeholder, None);
    assert_eq!(read.toolkit, Toolkit::Java);
}

#[test]
fn a_snapshot_cut_short_anywhere_is_not_read() {
    let bytes = snapshot_bytes(5, 0, "Save", None, 0);
    assert!(Reader::new(&bytes, 1).snapshot().is_some());
    for length in 0..bytes.len() {
        assert!(Reader::new(&bytes[..length], 1).snapshot().is_none(), "read from {length} bytes");
    }
}

#[test]
fn a_length_that_reaches_past_the_answer_is_not_read() {
    // A text said to be two thousand million bytes long, and one of a length below nothing.
    for length in [i32::MAX, -1] {
        let mut bytes = length.to_le_bytes().to_vec();
        bytes.extend_from_slice(b"abc");
        assert_eq!(Reader::new(&bytes, 1).text(), None);
    }
}

#[test]
fn a_number_that_is_none_is_no_value() {
    let mut bytes = f64::NAN.to_bits().to_le_bytes().to_vec();
    assert_eq!(Reader::new(&bytes, 1).f64(), None);
    bytes = f64::INFINITY.to_bits().to_le_bytes().to_vec();
    assert_eq!(Reader::new(&bytes, 1).f64(), None);
}

#[test]
fn every_role_the_agent_knows_has_one_of_auris() {
    // The numbers of `Kind.java`.
    assert_eq!(role(1), Role::Application);
    assert_eq!(role(5), Role::Button);
    assert_eq!(role(13), Role::Entry);
    assert_eq!(role(14), Role::PasswordEntry);
    assert_eq!(role(20), Role::ListItem);
    assert_eq!(role(29), Role::TreeItem);
    assert_eq!(role(31), Role::Cell);
    assert_eq!(role(36), Role::ProgressBar);
    assert_eq!(role(37), Role::ScrollBar);
    assert_eq!(role(42), Role::Grouping);
    assert_eq!(role(47), Role::Terminal);
    assert_eq!(role(48), Role::LevelBar);
    assert_eq!(role(0), Role::Unknown(0));
    assert_eq!(role(49), Role::Unknown(0));
    assert_eq!(role(255), Role::Unknown(0));
    for number in 1..=48u8 {
        assert_eq!(role_number(role(number)), Some(number));
    }
    assert_eq!(role_number(Role::Landmark), None);
}

#[test]
fn a_question_is_written_as_the_agent_reads_it() {
    let written = Writer::default().u8(1).i32(-2).text("çay").0;
    assert_eq!(written, [&[1u8][..], &(-2i32).to_le_bytes(), &4u32.to_le_bytes(), "çay".as_bytes()].concat());
}
