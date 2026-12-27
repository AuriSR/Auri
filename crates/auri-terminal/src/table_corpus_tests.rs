//! What more commands write, each kind of table that was once read wrongly:
//! their columns, and that text which is no table is none.

use super::tests::{check, read};
use super::Hints;

const VMSTAT: &str = "\
procs -----------memory---------- ---swap-- -----io---- -system-- -------cpu-------
 r  b   swpd   free   buff  cache   si   so    bi    bo   in   cs us sy id wa st gu
 1  2 4194108 57331852  24 34469300  0   46  1452  3364 6121 9075  2  1 88  9  0  0
 0  2 4194108 57332912  24 34467220  0    0     0   120 11528 23603 2 1 89  8  0  0";

#[test]
fn a_name_for_each_word_where_the_values_are_pushed_aside() {
    check(
        VMSTAT,
        &["r", "b", "swpd", "free", "buff", "cache", "si", "so", "bi", "bo", "in", "cs", "us", "sy", "id", "wa", "st", "gu"],
        &["1", "2", "4194108", "57331852", "24", "34469300", "0", "46", "1452", "3364", "6121", "9075", "2", "1", "88", "9", "0", "0"],
        &["0", "2", "4194108", "57332912", "24", "34467220", "0", "0", "0", "120", "11528", "23603", "2", "1", "89", "8", "0", "0"],
    );
    // One row is enough.
    let once = VMSTAT.rsplit_once('\n').unwrap().0;
    assert_eq!(read(once, &Hints::default()).unwrap().0.len(), 18);
    check(
        "Filename                                Type            Size            Used            Priority\n\
         /dev/zram0                              partition       4194300         4194108         100",
        &["Filename", "Type", "Size", "Used", "Priority"],
        &["/dev/zram0", "partition", "4194300", "4194108", "100"],
        &["/dev/zram0", "partition", "4194300", "4194108", "100"],
    );
}

#[test]
fn names_that_are_there_twice_are_told_by_their_group() {
    check(
        "disk- ------------reads------------ ------------writes----------- -----IO------\n       \
         total merged sectors      ms  total merged sectors      ms    cur    sec\n\
         sda    2514283 829591 262255365 1621160 6913352 3521325 599108362 6081357      0   1360\n\
         sdb   3359      0   29120       7 1035881      0 8307488   24070      0     24",
        &[
            "disk",
            "reads total",
            "reads merged",
            "reads sectors",
            "reads ms",
            "writes total",
            "writes merged",
            "writes sectors",
            "writes ms",
            "cur",
            "sec",
        ],
        &["sda", "2514283", "829591", "262255365", "1621160", "6913352", "3521325", "599108362", "6081357", "0", "1360"],
        &["sdb", "3359", "0", "29120", "7", "1035881", "0", "8307488", "24070", "0", "24"],
    );
    check(
        "Inter-|   Receive          |  Transmit\n face |bytes    packets errs|bytes    packets errs\n    \
         lo: 432180128   90973    0 432180128   90973    0\nenp130s0:       0       0    0        0       0    3",
        &["face", "Receive bytes", "Receive packets", "Receive errs", "Transmit bytes", "Transmit packets", "Transmit errs"],
        &["lo:", "432180128", "90973", "0", "432180128", "90973", "0"],
        &["enp130s0:", "0", "0", "0", "0", "0", "3"],
    );
    let (names, rows) = read(
        "    November 2026         December 2026\nSu Mo Tu We Th Fr Sa  Su Mo Tu We Th Fr Sa\n\
         \u{20}1  2  3  4  5  6  7         1  2  3  4  5\n 8  9 10 11 12 13 14   6  7  8  9 10 11 12\n15 16 17 18 19 20 21  13 14 15 16 17 18 19",
        &Hints::default(),
    )
    .unwrap();
    assert_eq!((names[0].as_str(), names[13].as_str()), ("November 2026 Su", "December 2026 Sa"));
    assert_eq!((rows[0][7].as_str(), rows[0][9].as_str(), rows[2][13].as_str()), ("", "1", "19"));
}

#[test]
fn lines_over_the_header_are_no_rows() {
    let names = ["USER", "TTY", "LOGIN@", "IDLE", "JCPU", "PCPU", "WHAT"];
    check(
        " 00:41:29 up 1 day,  1:04,  2 users,  load average: 0.27, 1.59, 4.38\n\
         USER     TTY       LOGIN@   IDLE   JCPU   PCPU  WHAT\n\
         tester   tty7      Tue23    2days  0.00s  0.03s lightdm --session-child 15 22\n\
         root     pts/3     10:01    1.00s  0.02s  0.00s w",
        &names,
        &["tester", "tty7", "Tue23", "2days", "0.00s", "0.03s", "lightdm --session-child 15 22"],
        &["root", "pts/3", "10:01", "1.00s", "0.02s", "0.00s", "w"],
    );
    // A blank line between the header and the rows.
    check(
        "major minor  #blocks  name\n\n 259        0 3907018584 nvme0n1\n 259        1    1048576 nvme0n1p1\n 252        0    4194304 zram0",
        &["major", "minor", "#blocks", "name"],
        &["259", "0", "3907018584", "nvme0n1"],
        &["252", "0", "4194304", "zram0"],
    );
    check(
        "    December 2026\nSu Mo Tu We Th Fr Sa\n       1  2  3  4  5\n 6  7  8  9 10 11 12\n13 14 15 16 17 18 19",
        &["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"],
        &["", "", "1", "2", "3", "4", "5"],
        &["13", "14", "15", "16", "17", "18", "19"],
    );
}

#[test]
fn remarks_are_no_rows_and_may_name_the_columns() {
    let fstab = "\
# Static information about the filesystems.
# See fstab(5) for details.

# <file system> <dir> <type> <options> <dump> <pass>
# /dev/mapper/root
UUID=0a1b\t/         \tbtrfs     \trw,noatime\t0 0

# /dev/sda1
UUID=01A6-687E\t/boot     \tvfat      \trw\t0 2

UUID=0a1b\t/home     \tbtrfs     \trw,noatime\t0 0";
    let (names, rows) = read(fstab, &Hints::default()).unwrap();
    assert_eq!(names, ["file system", "dir", "type", "options", "dump", "pass"]);
    assert_eq!((rows.len(), rows[1].join(" ")), (3, "UUID=01A6-687E /boot vfat rw 0 2".into()));
    // Text in a remark names nothing, also where it has as many words.
    let (names, _) =
        read("# Full data: here\n# See the manual\nip      0  IP\nicmp    1  ICMP\nhopopt  0  HOPOPT\nggp     3  GGP", &Hints::default()).unwrap();
    assert_eq!(names, ["", "", ""]);
}

#[test]
fn the_branches_of_a_tree_are_no_columns_and_no_part_of_a_value() {
    check(
        "TARGET                       SOURCE                FSTYPE      OPTIONS\n\
         /                            /dev/mapper/root[/@]  btrfs       rw,noatime\n\
         ├─/proc                      proc                  proc        rw,nosuid\n\
         │ └─/proc/sys/fs/binfmt_misc systemd-1             autofs      rw,relatime\n\
         └─/boot                      /dev/sda1             vfat        rw",
        &["TARGET", "SOURCE", "FSTYPE", "OPTIONS"],
        &["/", "/dev/mapper/root[/@]", "btrfs", "rw,noatime"],
        &["/boot", "/dev/sda1", "vfat", "rw"],
    );
    let tree = "/usr\n├── bin\n├── include\n├── lib\n├── lib64 -> lib\n├── local\n└── share";
    assert_eq!(read(tree, &Hints::default()), None);
}

#[test]
fn a_header_may_have_figures_in_a_name_or_be_told_by_its_capitals() {
    check(
        "Filesystem        1K-blocks       Used  Available Use% Mounted on\n\
         dev                48929256          0   48929256   0% /dev\n\
         /dev/mapper/root 3905950720 1027204980 2872753932  27% /",
        &["Filesystem", "1K-blocks", "Used", "Available", "Use%", "Mounted on"],
        &["dev", "48929256", "0", "48929256", "0%", "/dev"],
        &["/dev/mapper/root", "3905950720", "1027204980", "2872753932", "27%", "/"],
    );
    check(
        "Limit                     Soft Limit           Hard Limit           Units\n\
         Max cpu time              unlimited            unlimited            seconds\n\
         Max file size             unlimited            unlimited            bytes\n\
         Max open files            1024                 524288               files",
        &["Limit", "Soft Limit", "Hard Limit", "Units"],
        &["Max cpu time", "unlimited", "unlimited", "seconds"],
        &["Max open files", "1024", "524288", "files"],
    );
    // The colons of times part no fields.
    check(
        "IDX  BOOT ID                          FIRST ENTRY                 LAST ENTRY\n\
         \u{20}-1  df5279392f6a4ea6ab4e9bde85f1e441 Wed 2026-03-18 21:07:50 +03 Wed 2026-03-18 21:07:51 +03\n\
         \u{20} 0  211147fa50d049e0b305f912afabcb3d Wed 2026-03-18 22:05:46 +03 Wed 2026-03-18 23:13:48 +03",
        &["IDX", "BOOT ID", "FIRST ENTRY", "LAST ENTRY"],
        &["-1", "df5279392f6a4ea6ab4e9bde85f1e441", "Wed 2026-03-18 21:07:50 +03", "Wed 2026-03-18 21:07:51 +03"],
        &["0", "211147fa50d049e0b305f912afabcb3d", "Wed 2026-03-18 22:05:46 +03", "Wed 2026-03-18 23:13:48 +03"],
    );
}

#[test]
fn names_and_what_they_are_make_two_columns() {
    let names = ["Name", "Value"];
    check(
        "MemTotal:       98252748 kB\nMemFree:        57306700 kB\nHugePages_Free:        0",
        &names,
        &["MemTotal", "98252748 kB"],
        &["HugePages_Free", "0"],
    );
    // With tabs, with blanks before the colon, with none after an equals sign.
    check("processor\t: 0\nvendor_id\t: GenuineIntel\nflags\t\t: fpu vme", &names, &["processor", "0"], &["flags", "fpu vme"]);
    check("LANG=tr_TR.UTF-8\nLC_TIME=\"C\"\nLC_ALL=", &names, &["LANG", "tr_TR.UTF-8"], &["LC_ALL", ""]);
    check("vm.swappiness = 60\nvm.laptop_mode = 0\nvm.dirty_ratio = 20", &names, &["vm.swappiness", "60"], &["vm.dirty_ratio", "20"]);
    // What goes on under a value, and a line before the first.
    check(
        "● demo.service - Demo\n     Loaded: loaded (/usr/lib/demo.service; enabled)\n     Active: active (running) since Tue 23:37:34\n      \
         Tasks: 2\n     CGroup: /system.slice/demo.service\n             ├─1 /usr/bin/demo\n             └─2 /usr/bin/demo",
        &names,
        &["Loaded", "loaded (/usr/lib/demo.service; enabled)"],
        &["CGroup", "/system.slice/demo.service 1 /usr/bin/demo 2 /usr/bin/demo"],
    );
    assert!(super::Table::around(&["Name:\tcat", "Umask:\t0022", "Pid:\t42"], 1, &Hints::default()).unwrap().names_rows);
}

#[test]
fn the_lines_of_a_log_have_a_time_a_computer_a_program_and_a_message() {
    check(
        "Dec 23 09:01:12 box systemd[1]: Started Daily run: all of it.\nDec 23 09:01:13 box NetworkManager[812]: <info> done",
        &["Time", "Computer", "Program", "Message"],
        &["Dec 23 09:01:12", "box", "systemd[1]", "Started Daily run: all of it."],
        &["Dec 23 09:01:13", "box", "NetworkManager[812]", "<info> done"],
    );
    check(
        "2026-12-23T09:01:12+0300 box kernel: usb 1-2: new device\n2026-12-23T09:01:13+0300 box kernel: usb 1-2: gone",
        &["Time", "Computer", "Program", "Message"],
        &["2026-12-23T09:01:12+0300", "box", "kernel", "usb 1-2: new device"],
        &["2026-12-23T09:01:13+0300", "box", "kernel", "usb 1-2: gone"],
    );
    check(
        "[    0.000000] Linux version 7.3.8\n[   12.345678] usb 1-2: new device",
        &["Time", "Message"],
        &["0.000000", "Linux version 7.3.8"],
        &["12.345678", "usb 1-2: new device"],
    );
}

#[test]
fn what_is_no_table_is_none() {
    for text in [
        "extra/ripgrep 15.1.0-1 [installed]\n    A search tool that combines the usability of ag with the raw speed of grep\nextra/ripgrep-all 0.10.9-3\n    rga: ripgrep, but also search in PDFs, E-Books, Office documents, zip, tar.gz, etc.",
        " 00:41:29 up 1 day,  1:04,  1 user,  load average: 0.27, 1.59, 4.38",
        "bin  include  lib  lib64  share  src",
        "commit c52d4400a1dc083837d5b9c986988315a538e52c\nAuthor: A Tester <tester@example.org>\nDate:   Wed Dec 23 21:14:00 2026 +0300",
        "default via 192.0.2.1 dev wlan0 proto dhcp src 192.0.2.6 metric 600\n172.17.0.0/16 dev docker0 proto kernel scope link src 172.17.0.1 linkdown\n192.0.2.0/24 dev wlan0 proto kernel scope link src 192.0.2.6 metric 600",
    ] {
        assert_eq!(read(text, &Hints::default()), None, "{text}");
    }
}

/// What a terminal of `width` columns shows that parts lines wider than it.
fn parted(text: &str, width: usize) -> String {
    let part = |line: &str| {
        let chars: Vec<char> = line.chars().collect();
        chars.chunks(width).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join("\n")
    };
    text.split('\n').map(part).collect::<Vec<_>>().join("\n")
}

#[test]
fn rows_wider_than_the_terminal_are_whole() {
    let wide = |name: &str, image: &str, ports: &str, to: &str| format!("{name:20}{image:30}{ports:40}{to}");
    let text = [
        wide("CONTAINER ID", "IMAGE", "PORTS", "NAMES"),
        wide("3f2a1b9c0d1e", "nginx:latest", "0.0.0.0:80->80/tcp", "web"),
        wide("9a8b7c6d5e4f", "postgres:16", "", "db"),
    ]
    .join("\n");
    for (text, width) in [(text.as_str(), 60), (VMSTAT, 60), (VMSTAT, 40)] {
        let hints = Hints { width: Some(width), ..Hints::default() };
        assert_eq!(read(&parted(text, width), &hints), read(text, &Hints::default()), "{width}");
    }
    // Where the value stands: on the second line of its row.
    let shown = parted(&text, 60);
    let lines: Vec<&str> = shown.split('\n').collect();
    let table = super::Table::around(&lines, 3, &Hints { width: Some(60), ..Hints::default() }).unwrap();
    let web = &table.rows[0];
    assert_eq!((web.line, web.lines, table.row_at(3), table.row_at(4)), (2, 2, 0, 1));
    let from = lines[..2].iter().map(|line| line.chars().count() + 1).sum::<usize>() + web.cells[3].start;
    assert_eq!(shown.chars().skip(from).take(3).collect::<String>(), "web");
    // Lines that the command made as wide as the terminal are rows each.
    let short: Vec<String> = (1..6).map(|n| format!("tester  {n:>5} 0.0 /usr/bin/program --number {n} --and-more-of-it")[..48].to_string()).collect();
    let short = format!("USER      PID CPU COMMAND\n{}", short.join("\n"));
    let (_, rows) = read(&short, &Hints { width: Some(48), ..Hints::default() }).unwrap();
    assert_eq!((rows.len(), rows[4][1].as_str()), (5, "5"));
}

#[test]
fn a_command_that_names_no_columns_is_known() {
    let names_of = |typed: &str, wrote: &str| read(&format!("$ {typed}\n{wrote}\n$ "), &Hints { prompt: Some("$ "), ..Hints::default() });
    let named = |typed: &str, wrote: &str| {
        let (names, rows) = names_of(typed, wrote).expect(typed);
        format!("{}: {}", names.join(", "), rows[0].join(", "))
    };
    assert_eq!(named("wc *.txt", "  23   83 1167 a b.txt\n  23   83 1167 total"), "Lines, Words, Bytes, File: 23, 83, 1167, a b.txt");
    assert_eq!(named("wc -l a", "23 a"), "Lines, File: 23, a");
    assert_eq!(named("du -sh * | sort -h", "4.0K\ta b\n12M\tc"), "Size, File: 4.0K, a b");
    assert_eq!(named("sudo mount", "proc on /proc type proc (rw,nosuid)"), "Device, MountPoint, Type, Options: proc, /proc, proc, (rw,nosuid)");
    assert_eq!(
        named("grep root /etc/passwd", "root:x:0:0::/root:/bin/bash"),
        "User, Password, UserId, GroupId, Comment, HomeFolder, Shell: root, x, 0, 0, , /root, /bin/bash"
    );
    assert_eq!(named("lsusb", "Bus 001 Device 002: ID 1d6b:0002 Some hub"), "Bus, Device, Identifier, Name: 001, 002, 1d6b:0002, Some hub");
    assert_eq!(named("grep -n x a b", "a:12:let x: y\nb:3:x"), "File, Line, Text: a, 12, let x: y");
    // The header of a list of processes is not among those that were looked for.
    assert_eq!(
        named("ps aux | grep ssh", "root       812  0.0  0.0   9440  2356 ?        Ss   Dec23   0:00 sshd: /usr/bin/sshd -D"),
        "USER, PID, %CPU, %MEM, VSZ, RSS, TTY, STAT, START, TIME, COMMAND: root, 812, 0.0, 0.0, 9440, 2356, ?, Ss, Dec23, 0:00, sshd: /usr/bin/sshd -D"
    );
    // What it wrote is something else: an error, or more than it was known for.
    assert_eq!(names_of("wc x", "wc: x: No such file"), None);
    assert_eq!(names_of("ps aux | grep x", "one two\nthree four"), None);
}

#[test]
fn what_went_off_the_top_is_kept_with_its_command() {
    let row = |n: usize| format!("tester     {n:>5}  0.0  0.0   9440  2356 ?        Ss   Dec23   0:00 program {n}");
    let shown: Vec<String> = (50..60).map(row).collect();
    let shown = format!("{}\n$ ", shown.join("\n"));
    let first = |hints: Hints| {
        let (names, rows) = read(&shown, &Hints { prompt: Some("$ "), ..hints }).unwrap();
        (names[1].clone(), rows.len(), rows[0][1].clone())
    };
    // The first lines were seen.
    let began: Vec<String> =
        [vec!["USER         PID %CPU %MEM    VSZ   RSS TTY      STAT START   TIME COMMAND".to_string()], (1..4).map(row).collect()].concat();
    assert_eq!(first(Hints { began: &began, ..Hints::default() }), ("PID".into(), 10, "50".into()));
    // They were not, and the command is known.
    assert_eq!(first(Hints { command: Some("ps aux"), ..Hints::default() }), ("PID".into(), 10, "50".into()));
    assert_eq!(first(Hints::default()), (String::new(), 10, "50".into()));
}

#[test]
fn a_line_with_tabs_is_as_wide_as_the_terminal_shows_it() {
    // Its rows are longer than the 36 columns, and have fewer characters on the first line.
    let lines =
        ["NAME\tKIND\tSTATE\tNOTES", "web\tnginx\tup\ta note that ", "goes on", "db\tpgsql\tdown\tanother that", " does too", "log\tfile\tup\tshort"];
    let table = super::Table::around(&lines, 1, &Hints { width: Some(36), ..Hints::default() }).unwrap();
    assert_eq!(table.rows.iter().map(|row| (row.line, row.lines)).collect::<Vec<_>>(), [(1, 2), (3, 2), (5, 1)]);
    let notes: Vec<&str> = table.rows.iter().map(|row| row.cells[3].text.as_str()).collect();
    assert_eq!(notes, ["a note that goes on", "another that does too", "short"]);
}

#[test]
fn lines_of_nothing_and_lines_that_are_gone_are_no_trouble() {
    // A blank line is no header, over rows of one word either.
    for text in ["one\ntwo\nthree", "\n$", "one two\nthree four"] {
        for header in ["", "   ", "x"] {
            read(text, &Hints { header: Some(header), ..Hints::default() });
        }
    }
    // A row of nothing but a mark that joins the character before it.
    for text in ["\u{301}", "\u{301}\none two", "one two\n\u{301}\nthree four"] {
        read(text, &Hints::default());
    }
    // What a name is went on, and the name itself is off the top.
    let began = ["Flags:  one two".to_string(), "Size:   4".to_string(), "Notes:  first".to_string()];
    let hints = Hints { began: &began, ..Hints::default() };
    let table = super::Table::around(&["        second", "Cache:  12", "Model:  5", "Speed:  7"], 1, &hints).unwrap();
    assert_eq!(table.rows.iter().map(|row| row.line).collect::<Vec<_>>(), [1, 2, 3]);
    assert_eq!(table.rows[0].cells[1].text, "12");
    // Rows off the top in a terminal that parts its lines.
    let began = [" 00:41:29 up 1 day,  1:04,  1 user,  load".to_string()];
    let hints = Hints { began: &began, header: Some(" average: 0.27"), width: Some(41), ..Hints::default() };
    super::Table::above(&[" 00:41:29 up 1 day,  1:04,  1 user,  load", " average: 0.27, 1.59, 4.38"], 0, &hints);
}
