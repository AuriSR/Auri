//! auri-eloquence-voice, started as it is not meant to be. How it speaks is
//! tested in `src/program_tests.rs`; for those, too, Cargo builds the program
//! because this file names it.

use std::process::{Command, Output};

fn ran(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_auri-eloquence-voice")).args(args).stdin(std::process::Stdio::null()).output().unwrap()
}

#[test]
fn a_folder_without_languages_says_why() {
    for args in [&["/dev/null", "list"][..], &["/dev/null", "speak", "65536"]] {
        let done = ran(args);
        assert_eq!(done.status.code(), Some(1), "{args:?}");
        assert!(!done.stderr.is_empty() && done.stdout.is_empty(), "{args:?}");
    }
}

#[test]
fn it_is_started_with_a_folder_and_what_to_do() {
    for args in [&[][..], &["/dev/null"], &["/dev/null", "sing"], &["/dev/null", "speak"], &["/dev/null", "speak", "Turkish"]] {
        assert_eq!(ran(args).status.code(), Some(64), "{args:?}");
    }
}
