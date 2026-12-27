//! Recordings of real programs (`e2e/harness/tui_record.py`), replayed.
#![allow(dead_code)]

use std::path::PathBuf;

/// What a recording holds, in order.
#[derive(Debug, Clone)]
pub enum Step {
    /// A key was sent to the program: its name as the recorder was given it.
    Key(String),
    /// What the program wrote.
    Out(Vec<u8>),
}

pub struct Cast {
    pub columns: usize,
    pub rows: usize,
    pub steps: Vec<Step>,
    /// When each step happened: seconds since the recording began.
    pub at: Vec<f64>,
}

fn decode(text: &str) -> Vec<u8> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let mut out = Vec::new();
    for chunk in text.trim_end_matches('=').as_bytes().chunks(4) {
        let n = chunk.iter().fold(0u32, |n, c| (n << 6) | u32::from(value(*c))) << (6 * (4 - chunk.len()));
        out.extend_from_slice(&n.to_be_bytes()[1..chunk.len()]);
    }
    out
}

pub fn casts() -> PathBuf {
    // From whichever crate's tests replay them.
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../auri-terminal/tests/casts")
}

pub fn load(name: &str) -> Cast {
    let text = std::fs::read_to_string(casts().join(format!("{name}.cast"))).expect("the recording");
    let mut cast = Cast { columns: 80, rows: 24, steps: Vec::new(), at: Vec::new() };
    for line in text.lines() {
        let value: serde_json::Value = serde_json::from_str(line).expect("a line of a recording");
        if let Some(size) = value.get("size") {
            cast.columns = size[0].as_u64().expect("columns") as usize;
            cast.rows = size[1].as_u64().expect("rows") as usize;
        } else if let Some(key) = value.get("key") {
            cast.steps.push(Step::Key(key.as_str().expect("a key").to_string()));
        } else if let Some(out) = value.get("out") {
            cast.steps.push(Step::Out(decode(out.as_str().expect("what was written"))));
        }
        if cast.at.len() < cast.steps.len() {
            let before = cast.at.last().copied().unwrap_or(0.0);
            cast.at.push(value.get("at").and_then(|at| at.as_f64()).unwrap_or(before + 0.1));
        }
    }
    cast
}

/// Every recording there is, by name.
pub fn all() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(casts())
        .expect("the recordings")
        .filter_map(|e| e.ok()?.file_name().to_str()?.strip_suffix(".cast").map(str::to_string))
        .collect();
    names.sort();
    names
}
