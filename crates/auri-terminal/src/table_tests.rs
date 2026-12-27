//! What common commands write, and the tables found in it.

use super::*;

/// The table in `text`, from its last line up: its names, and its rows with their cells.
pub(super) fn read(text: &str, hints: &Hints) -> Option<(Vec<String>, Vec<Vec<String>>)> {
    let lines: Vec<&str> = text.split('\n').collect();
    let table = Table::above(&lines, lines.len(), hints)?;
    for row in &table.rows {
        // Each cell starts where it says.
        for cell in row.cells.iter().filter(|c| !c.text.is_empty()) {
            let shown = lines[row.line..row.line + row.lines].join("\n");
            let from: String = shown.chars().skip(cell.start).filter(|c| *c != '\n').collect();
            assert!(from.trim_start_matches('"').starts_with(cell.text.split(['"', ' ']).next().unwrap()), "{from:?} {cell:?}");
        }
    }
    let name = |label: &Label| match label {
        Label::Text(text) => text.clone(),
        Label::Known(column) => format!("{column:?}"),
        Label::None => String::new(),
    };
    Some((table.labels.iter().map(name).collect(), table.rows.iter().map(|r| r.cells.iter().map(|c| c.text.clone()).collect()).collect()))
}

#[track_caller]
pub(super) fn check(text: &str, names: &[&str], first: &[&str], last: &[&str]) {
    let (labels, rows) = read(text, &Hints { prompt: Some("$ "), ..Hints::default() }).expect("a table");
    assert_eq!(labels, names);
    assert_eq!(rows.first().unwrap(), first);
    assert_eq!(rows.last().unwrap(), last);
    assert!(rows.iter().all(|row| row.len() == names.len()));
}

#[test]
fn values_with_blanks_in_them_are_one_value() {
    check(
        "$ docker ps -a\n\
         CONTAINER ID   IMAGE          COMMAND                  CREATED        STATUS                    PORTS                  NAMES\n\
         3f2a1b9c0d1e   nginx:latest   \"/docker-entrypoint.…\"   2 hours ago    Up 2 hours                0.0.0.0:80->80/tcp     web\n\
         9a8b7c6d5e4f   postgres:16    \"docker-entrypoint.s…\"   3 days ago     Exited (0) 5 hours ago                           db\n$ ",
        &["CONTAINER ID", "IMAGE", "COMMAND", "CREATED", "STATUS", "PORTS", "NAMES"],
        &["3f2a1b9c0d1e", "nginx:latest", "\"/docker-entrypoint.…\"", "2 hours ago", "Up 2 hours", "0.0.0.0:80->80/tcp", "web"],
        &["9a8b7c6d5e4f", "postgres:16", "\"docker-entrypoint.s…\"", "3 days ago", "Exited (0) 5 hours ago", "", "db"],
    );
    check(
        "NAME                     READY   STATUS             RESTARTS      AGE\n\
         web-7d4b9c6f5-abcde      1/1     Running            0             5d\n\
         worker-5c8d7f9b4-fghij   0/1     CrashLoopBackOff   12 (3m ago)   2h",
        &["NAME", "READY", "STATUS", "RESTARTS", "AGE"],
        &["web-7d4b9c6f5-abcde", "1/1", "Running", "0", "5d"],
        &["worker-5c8d7f9b4-fghij", "0/1", "CrashLoopBackOff", "12 (3m ago)", "2h"],
    );
}

#[test]
fn names_of_two_words_are_one_name() {
    check(
        "State  Recv-Q Send-Q Local Address:Port  Peer Address:Port\n\
         LISTEN 0      4096         0.0.0.0:5355       0.0.0.0:*\n\
         LISTEN 0      512        127.0.0.1:39403      0.0.0.0:*\n\
         LISTEN 0      4096   127.0.0.53%lo:53         0.0.0.0:*",
        &["State", "Recv-Q", "Send-Q", "Local Address:Port", "Peer Address:Port"],
        &["LISTEN", "0", "4096", "0.0.0.0:5355", "0.0.0.0:*"],
        &["LISTEN", "0", "4096", "127.0.0.53%lo:53", "0.0.0.0:*"],
    );
    // Also where every value is short, and nothing stands under the second word.
    check(
        "Filesystem      Size  Used Avail Use% Mounted on\ndev              47G     0   47G   0% /dev\nrun              47G  2.1M   47G   1% /run\nefivarfs        192K  127K   61K  68% /sys/firmware/efi/efivars",
        &["Filesystem", "Size", "Used", "Avail", "Use%", "Mounted on"],
        &["dev", "47G", "0", "47G", "0%", "/dev"],
        &["efivarfs", "192K", "127K", "61K", "68%", "/sys/firmware/efi/efivars"],
    );
}

#[test]
fn names_a_blank_apart_are_two_names() {
    check(
        "USER         PID %CPU %MEM    VSZ   RSS TTY      STAT START   TIME COMMAND\n\
         root           1  0.0  0.0  21504 13484 ?        Ss   Dec22   0:03 /sbin/init splash\n\
         root           2  0.0  0.0      0     0 ?        S    Dec22   0:00 [kthreadd]\n\
         tester      4242  1.5  2.0 1234567890 987654 pts/1 Sl+ 10:01   0:12 firefox -P one",
        &["USER", "PID", "%CPU", "%MEM", "VSZ", "RSS", "TTY", "STAT", "START", "TIME", "COMMAND"],
        &["root", "1", "0.0", "0.0", "21504", "13484", "?", "Ss", "Dec22", "0:03", "/sbin/init splash"],
        // Values longer than their columns push the rest aside.
        &["tester", "4242", "1.5", "2.0", "1234567890", "987654", "pts/1", "Sl+", "10:01", "0:12", "firefox -P one"],
    );
    check(
        "  UNIT                    LOAD   ACTIVE SUB     DESCRIPTION\n\
         \u{20}\u{20}acpid.service           loaded active running ACPI event daemon\n\
         ● colord.service          loaded failed failed  Manage, Install and Generate Color Profile\n\
         \u{20}\u{20}containerd.service      loaded active running containerd container runtime",
        &["UNIT", "LOAD", "ACTIVE", "SUB", "DESCRIPTION"],
        &["acpid.service", "loaded", "active", "running", "ACPI event daemon"],
        &["containerd.service", "loaded", "active", "running", "containerd container runtime"],
    );
}

#[test]
fn dates_are_one_value_and_not_cut() {
    check(
        "NEXT                                LEFT LAST                           PASSED UNIT                         ACTIVATES\n\
         Wed 2026-12-23 22:53:00 +03        17min Wed 2026-12-23 21:53:00 +03 42min ago snapper-cleanup.timer        snapper-cleanup.service\n\
         Wed 2026-12-23 23:52:10 +03     1h 16min Tue 2026-12-22 23:52:10 +03   22h ago systemd-tmpfiles-clean.timer systemd-tmpfiles-clean.service",
        &["NEXT", "LEFT", "LAST", "PASSED", "UNIT", "ACTIVATES"],
        &["Wed 2026-12-23 22:53:00 +03", "17min", "Wed 2026-12-23 21:53:00 +03", "42min ago", "snapper-cleanup.timer", "snapper-cleanup.service"],
        &[
            "Wed 2026-12-23 23:52:10 +03",
            "1h 16min",
            "Tue 2026-12-22 23:52:10 +03",
            "22h ago",
            "systemd-tmpfiles-clean.timer",
            "systemd-tmpfiles-clean.service",
        ],
    );
}

#[test]
fn a_value_that_reaches_out_to_the_left_is_whole() {
    let text = "NEXT                                 LEFT LAST\n\
                Wed 2026-12-23 22:53:00 +03         17min Wed 2026-12-23 21:53:00 +03\n\
                Thu 2026-12-31 23:04:27 +03 1 week 0 days Mon 2026-12-21 05:02:07 +03";
    let (_, rows) = read(text, &Hints::default()).unwrap();
    assert_eq!(rows[1], ["Thu 2026-12-31 23:04:27 +03", "1 week 0 days", "Mon 2026-12-21 05:02:07 +03"]);
}

#[test]
fn a_letter_may_name_a_column_and_be_a_value_in_it() {
    check(
        "    PID USER      PR  NI S  %CPU COMMAND\n 675784 tester    20   0 R  97.6 MainThread\n     24 root      20   0 S   0.0 cpuhp/0",
        &["PID", "USER", "PR", "NI", "S", "%CPU", "COMMAND"],
        &["675784", "tester", "20", "0", "R", "97.6", "MainThread"],
        &["24", "root", "20", "0", "S", "0.0", "cpuhp/0"],
    );
}

#[test]
fn tabs_part_fields_and_rows_of_alike_words_are_a_table() {
    check("4.0K\t/usr/lib/a b\n12M\t/usr/lib/c", &["", ""], &["4.0K", "/usr/lib/a b"], &["12M", "/usr/lib/c"]);
    check("name\tsize\none\t3\ntwo\t44", &["name", "size"], &["one", "3"], &["two", "44"]);
    check("acl 2.3.2-1\nalsa-lib 1.2.14-2\naom 3.13.1-2", &["", ""], &["acl", "2.3.2-1"], &["aom", "3.13.1-2"]);
}

#[test]
fn a_column_without_a_name_is_one() {
    check(
        "               total        used        free      shared  buff/cache   available\n\
         Mem:            93Gi       9.8Gi        53Gi       4.4Gi        35Gi        83Gi\n\
         Swap:          4.0Gi       4.0Gi       128Ki",
        &["", "total", "used", "free", "shared", "buff/cache", "available"],
        &["Mem:", "93Gi", "9.8Gi", "53Gi", "4.4Gi", "35Gi", "83Gi"],
        &["Swap:", "4.0Gi", "4.0Gi", "128Ki", "", "", ""],
    );
}

#[test]
fn the_long_list_of_files_has_columns_of_known_names() {
    let names = ["Permissions", "Links", "Owner", "Group", "Size", "Modified", "Name"];
    check(
        "$ ls -l\ntotal 17292\n\
         drwxr-xr-x 1 root root      16 Mar 27  2026 boot\n\
         -rwxr-xr-x+ 12 root wheel 2996560 Nov  5 16:36 a file with blanks\n$ ",
        &names,
        &["drwxr-xr-x", "1", "root", "root", "16", "Mar 27  2026", "boot"],
        &["-rwxr-xr-x+", "12", "root", "wheel", "2996560", "Nov  5 16:36", "a file with blanks"],
    );
    check(
        "crw-rw-rw- 1 root root 1, 3 2026-12-23 09:15 null\nlrwxrwxrwx 1 root root 15 2026-12-23 09:15 stdin -> /proc/self/fd/0",
        &names,
        &["crw-rw-rw-", "1", "root", "root", "1, 3", "2026-12-23 09:15", "null"],
        &["lrwxrwxrwx", "1", "root", "root", "15", "2026-12-23 09:15", "stdin -> /proc/self/fd/0"],
    );
}

#[test]
fn drawn_lines_part_the_columns() {
    let names = ["id", "name", "qty"];
    check(
        "┌────┬────────┬─────┐\n│ id │ name   │ qty │\n├────┼────────┼─────┤\n│ 1  │ apple  │ 12  │\n│ 2  │ pear   │     │\n└────┴────────┴─────┘",
        &names,
        &["1", "apple", "12"],
        &["2", "pear", ""],
    );
    check("+----+--------+--------+\n| id | name   | qty    |\n+----+--------+--------+\n|  1 | apple  |     12 |\n|  2 | pear   |        |\n+----+--------+--------+", &names, &["1", "apple", "12"], &["2", "pear", ""]);
    check(
        " id | name  | city    \n----+-------+---------\n  1 | Ayşe  | Ankara  \n  2 | Mehmet| İzmir   \n(2 rows)",
        &["id", "name", "city"],
        &["1", "Ayşe", "Ankara"],
        &["2", "Mehmet", "İzmir"],
    );
    // Not in columns: each row is parted by its own.
    check("| a | long name |\n|---|---|\n| 1 | x |\n| 22 | y |", &["a", "long name"], &["1", "x"], &["22", "y"]);
}

#[test]
fn fields_are_parted_by_commas_but_not_in_quotes() {
    check(
        "name,address,qty\n\"Smith, John\",Ankara,3\n\"Kaya, Ali\",Bursa,14",
        &["name", "address", "qty"],
        &["Smith, John", "Ankara", "3"],
        &["Kaya, Ali", "Bursa", "14"],
    );
    check(
        "root:x:0:0::/root:/bin/bash\nbin:x:1:1::/:/usr/bin/nologin",
        &[""; 7],
        &["root", "x", "0", "0", "", "/root", "/bin/bash"],
        &["bin", "x", "1", "1", "", "/", "/usr/bin/nologin"],
    );
    // Numbers written with a comma in columns that stand under one another.
    check(
        "  PID USER      %CPU  %MEM     TIME+ COMMAND\n    1 root       0,0   0,1   0:03,14 systemd\n  812 tester     1,3   0,4   1:12,02 bash",
        &["PID", "USER", "%CPU", "%MEM", "TIME+", "COMMAND"],
        &["1", "root", "0,0", "0,1", "0:03,14", "systemd"],
        &["812", "tester", "1,3", "0,4", "1:12,02", "bash"],
    );
}

#[test]
fn without_names_the_columns_are_told_by_where_they_stand() {
    check(
        "lo               UNKNOWN        127.0.0.1/8 ::1/128\nenp3s0           DOWN\nwlp2s0           UP             192.0.2.6/24\nvirbr0           DOWN           192.168.122.1/24",
        &["", "", ""],
        &["lo", "UNKNOWN", "127.0.0.1/8 ::1/128"],
        &["virbr0", "DOWN", "192.168.122.1/24"],
    );
    let (labels, rows) = read("ID    名前      数量\n1     りんご    12\n2     なし      7", &Hints::default()).unwrap();
    assert_eq!((labels, rows[1].clone()), (vec!["ID".into(), "名前".into(), "数量".into()], vec!["2".to_string(), "なし".into(), "7".into()]));
}

#[test]
fn the_user_says_which_line_names_the_columns() {
    let text = "Some words before\nfruit   color    taste\napple   red      sweet\nlemon   yellow   sour\ngrape   purple   sweet";
    let hints = Hints { header: Some("fruit   color    taste"), ..Hints::default() };
    let (labels, rows) = read(text, &hints).unwrap();
    assert_eq!((labels.join(" "), rows.len(), rows[0].join(" ")), ("fruit color taste".into(), 3, "apple red sweet".into()));
    // It went off the top: it still names them.
    let (labels, rows) = read("lemon   yellow   sour\ngrape   purple   sweet", &hints).unwrap();
    assert_eq!((labels.join(" "), rows.len()), ("fruit color taste".into(), 2));
}

#[test]
fn text_is_no_table_and_a_table_above_it_is_found() {
    let prose = "This is a few lines of text that a program\nwrote to tell the user what it did, and of\nwhich no column can be made.";
    assert_eq!(read(prose, &Hints::default()), None);
    let both = format!("$ df\nName  Size\nroot  12G\nhome  80G\n$ help\n{prose}\n$ ");
    let (labels, rows) = read(&both, &Hints { prompt: Some("$ "), ..Hints::default() }).unwrap();
    assert_eq!((labels, rows.len()), (vec!["Name".to_string(), "Size".to_string()], 2));
    // A prompt that names the folder, in another folder now.
    let text = "tester@auri:~/files$ df\nName  Size\nroot  12G\nhome  80G\ntester@auri:~/files$ cd /\ntester@auri:/$ ";
    assert_eq!(read(text, &Hints { prompt: Some("tester@auri:/$ "), ..Hints::default() }).unwrap().1.len(), 2);
}

#[test]
fn rows_that_begin_with_the_name_the_prompt_begins_with_are_no_prompts() {
    let text = "root ~ # ps u\nUSER   PID  %CPU  COMMAND\nroot     1   0.0  init\nroot   312   0.1  sshd\nroot ~ # ";
    let (labels, rows) = read(text, &Hints { prompt: Some("root ~ # "), ..Hints::default() }).expect("a table");
    assert_eq!((labels.join(" "), rows.len()), ("USER PID %CPU COMMAND".into(), 2));
}
