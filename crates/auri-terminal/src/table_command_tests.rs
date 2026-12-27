//! What is known of a command from what was typed.

use super::*;

fn columns(line: &str) -> String {
    match of(line) {
        None => "nothing".into(),
        Some(Columns::Header(names)) => names.join(" "),
        Some(Columns::Parted(_, names)) => format!("{names:?}"),
        Some(Columns::Words(parts)) => format!("{:?}", parts.iter().filter_map(|part| part.known()).collect::<Vec<_>>()),
    }
}

#[test]
fn a_command_is_told_by_its_name_its_options_and_what_it_is_piped_into() {
    for (line, expected) in [
        ("wc", "[Lines, Words, Bytes]"),
        ("cat a | wc -lw", "[Lines, Words]"),
        ("wc -c < a", "nothing"),
        ("/usr/bin/wc -m a", "[Characters, File]"),
        ("LANG=C sudo du -h --max-depth=1 / 2>/dev/null | sort -h | tail -20", "[Size, File]"),
        ("du --time", "nothing"),
        ("mount | grep '^/dev|x'", "[Device, MountPoint, Type, Options]"),
        ("mount /dev/sda1 /mnt", "nothing"),
        ("ip -br -c addr", "[Interface, State, Address]"),
        ("ip addr", "nothing"),
        ("git log --oneline -20", "[Commit, Subject]"),
        ("git log", "nothing"),
        ("git status -sb", "[State, File]"),
        ("git -h", "nothing"),
        ("pacman -Qe", "[Package, Version]"),
        ("pacman -Qi bash", "nothing"),
        ("pacman -Qu", "[Package, Version, NewVersion]"),
        ("cut -d: -f7 /etc/passwd | sort | uniq -c | sort -rn", "[Count, Text]"),
        ("grep -rn 'a b' src", "[File, Line, Text]"),
        ("grep -n a file", "[Line, Text]"),
        ("dmesg | grep -n usb", "nothing"),
        ("cat /etc/group", "[Group, Password, GroupId, Members]"),
        ("getent passwd tester", "[User, Password, UserId, GroupId, Comment, HomeFolder, Shell]"),
        ("ps", "PID TTY TIME CMD"),
        ("ps ax", "PID TTY STAT TIME COMMAND"),
        ("ps -ef", "UID PID PPID C STIME TTY TIME CMD"),
        ("ps auxf --sort=-%mem | head", "USER PID %CPU %MEM VSZ RSS TTY STAT START TIME COMMAND"),
        ("ps -o pid,cmd", "nothing"),
        // More than one command, or what another program makes of it.
        ("du -sh a; ls", "nothing"),
        ("du -sh a && du -sh b", "nothing"),
        ("du -sh $(ls)", "nothing"),
        ("du -sh a > b", "nothing"),
        ("du -a | awk '{print $2}'", "nothing"),
        ("ps aux | grep -c x", "nothing"),
        ("", "nothing"),
        ("| du", "nothing"),
    ] {
        assert_eq!(columns(line), expected, "{line}");
    }
}

#[test]
fn a_colon_at_the_end_of_a_value_is_left_there() {
    use crate::table::{Hints, Table};
    let cells = |command: &str, wrote: &str| -> Vec<Vec<String>> {
        let text = format!("$ {command}\n{wrote}\n$ ");
        let lines: Vec<&str> = text.split('\n').collect();
        let table = Table::above(&lines, lines.len() - 1, &Hints { prompt: Some("$ "), ..Hints::default() }).expect(command);
        table.rows.iter().map(|row| row.cells.iter().map(|cell| cell.text.clone()).collect()).collect()
    };
    assert_eq!(cells("git log --oneline", "ac2c030 what is left:\nb05955d fix: it")[0], ["ac2c030", "what is left:"]);
    assert_eq!(cells("du -h", "4.0K\t./a:\n8.0K\t.")[0], ["4.0K", "./a:"]);
    // A folder of another computer.
    let mount = "tester@files: on /mnt type fuse.sshfs (rw)\nproc on /proc type proc (rw)";
    assert_eq!(cells("mount", mount)[0], ["tester@files:", "/mnt", "fuse.sshfs", "(rw)"]);
    // The one after the number of a device is none of it.
    assert_eq!(cells("lsusb", "Bus 001 Device 002: ID 1d6b:0002 Some hub")[0], ["001", "002", "1d6b:0002", "Some hub"]);
}
