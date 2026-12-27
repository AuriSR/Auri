use super::*;

const STATUS: &str = "Name:\tjava\nUmask:\t0022\nState:\tS (sleeping)\nTgid:\t4242\nPid:\t4242\nNSpid:\t4242\t7\nSigBlk:\t0000000000000000\nSigIgn:\t0000000000000000\nSigCgt:\t2000000181005ccf\n";

#[test]
fn a_process_is_asked_only_when_it_catches_the_signal() {
    let status = status_of(STATUS, 4242);
    assert!(status.catches_quit);
    // In a container the process has another number: the one its virtual machine names its files by.
    assert_eq!(status.inner_pid, 7);
    // One started with -Xrs catches none of the signals the virtual machine uses.
    let quiet = status_of("Pid:\t9\nNSpid:\t9\nSigCgt:\t0000000000000000\n", 9);
    assert!(!quiet.catches_quit);
    assert_eq!(quiet.inner_pid, 9);
    // Bit 2 alone is SIGQUIT; the bits beside it are other signals.
    assert!(status_of("SigCgt:\t0000000000000004\n", 1).catches_quit);
    assert!(!status_of("SigCgt:\t000000000000000b\n", 1).catches_quit);
    // A status that cannot be read says nothing is caught: the process is left alone.
    assert!(!status_of("", 5).catches_quit);
    assert!(!status_of("SigCgt:\tnot a number\n", 5).catches_quit);
    assert_eq!(status_of("", 5).inner_pid, 5);
}

#[test]
fn a_virtual_machine_is_known_by_what_it_has_loaded() {
    let line = |path: &str| format!("7f0000000000-7f0000001000 r-xp 00000000 08:01 123 {path}\n");
    let swing = line("/usr/lib/jvm/java-21-openjdk/lib/server/libjvm.so") + &line("/usr/lib/jvm/java-21-openjdk/lib/libawt_xawt.so");
    assert_eq!(loaded_of(&swing), Loaded { hotspot: true, windows: true });
    let fx = line("/opt/jdk/lib/server/libjvm.so") + &line("/home/u/.openjfx/cache/21/libglassgtk3.so");
    assert_eq!(loaded_of(&fx), Loaded { hotspot: true, windows: true });
    let wayland = line("/opt/idea/jbr/lib/server/libjvm.so") + &line("/opt/idea/jbr/lib/libawt_wlawt.so");
    assert!(loaded_of(&wayland).windows);
    // A program without windows (a build daemon), and one whose toolkit draws nothing.
    let server = line("/usr/lib/jvm/default/lib/server/libjvm.so") + &line("/usr/lib/jvm/default/lib/libawt_headless.so");
    assert_eq!(loaded_of(&server), Loaded { hotspot: true, windows: false });
    // OpenJ9 brings a libjvm.so of its own, and is another's.
    let j9 = line("/opt/ibm/lib/default/libjvm.so") + &line("/opt/ibm/lib/default/libj9vm29.so") + &line("/opt/ibm/lib/libawt_xawt.so");
    assert!(!loaded_of(&j9).hotspot);
    // No Java at all, though a file elsewhere is named like the library.
    assert!(!loaded_of(&line("/usr/bin/cat")).hotspot);
    assert!(!loaded_of("7f00-7f01 rw-p 0 00:00 0 [heap] libjvm.so\n").hotspot || loaded_of("").hotspot);
}

#[test]
fn what_a_program_was_started_with_can_refuse() {
    assert_eq!(refuses(b"java\0-Xmx1g\0-jar\0app.jar\0"), None);
    assert_eq!(refuses(b"java\0-XX:+DisableAttachMechanism\0Main\0"), Some(Refusal::Refuses));
    assert_eq!(refuses(b"java\0-Xrs\0Main\0"), Some(Refusal::Unsafe));
    // Given through the environment, where options stand with spaces between them.
    assert_eq!(refuses(b"java\0Main\0\0-Dfoo=1 -XX:+DisableAttachMechanism"), Some(Refusal::Refuses));
    // Only the option itself: not a name that holds it.
    assert_eq!(refuses(b"java\0-Dname=-Xrsomething\0-Xrs2\0Main\0"), None);
}

#[test]
fn the_session_of_a_program_is_the_one_its_environment_names() {
    assert_eq!(session_of(b"HOME=/home/u\0XDG_RUNTIME_DIR=/run/user/1000\0LANG=C\0"), Some(&b"/run/user/1000"[..]));
    assert_eq!(session_of(b"HOME=/home/u\0"), None);
    assert_eq!(session_of(b"XDG_RUNTIME_DIR=\0"), None);
    // A variable that only ends in the name is another.
    assert_eq!(session_of(b"MY_XDG_RUNTIME_DIR=/tmp/x\0"), None);
}

#[test]
fn the_answer_of_the_virtual_machine_says_whether_it_loaded() {
    assert_eq!(answered("0\n"), Ok(()));
    assert_eq!(answered("0\nreturn code: 0\n"), Ok(()));
    assert_eq!(answered("0\n0\n"), Ok(()));
    // The command was taken and the library was not loaded.
    assert!(matches!(answered("0\nreturn code: 100\n"), Err(Refusal::Failed(_))));
    assert!(matches!(answered("0\n102\n"), Err(Refusal::Failed(_))));
    // The command was not taken, or nothing came.
    assert!(matches!(answered("101\nDynamic agent loading is not enabled\n"), Err(Refusal::Failed(why)) if why.contains("not enabled")));
    assert!(matches!(answered(""), Err(Refusal::Failed(_))));
}

#[test]
fn a_process_that_is_not_there_is_gone() {
    // No process has this number: the most a process may have is below it.
    assert_eq!(target(u32::MAX - 1, false), Err(Refusal::Gone));
    assert_eq!(started(u32::MAX - 1), None);
}

#[test]
fn auri_itself_is_no_java_program() {
    assert_eq!(target(std::process::id(), true), Err(Refusal::NotHotSpot));
    assert!(started(std::process::id()).is_some());
}

#[test]
fn a_copy_for_a_process_stays_in_what_the_process_sees() {
    use std::os::unix::fs::MetadataExt;
    let ours = std::fs::metadata("/proc/self").unwrap().uid();
    let base = std::env::temp_dir().join(format!("auri-java-copy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (root, outside) = (base.join("root"), base.join("outside"));
    std::fs::create_dir_all(root.join("tmp")).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    let file = base.join("agent.jar");
    std::fs::write(&file, b"an archive").unwrap();

    let inside = copied(&root, &file, ours).unwrap();
    assert_eq!(inside, std::path::PathBuf::from(format!("/tmp/.auri-java-{ours}/agent.jar")));
    let copy = root.join(format!("tmp/.auri-java-{ours}/agent.jar"));
    assert_eq!(std::fs::read(&copy).unwrap(), b"an archive");
    assert_eq!(std::fs::metadata(&copy).unwrap().mode() & 0o777, 0o600);
    // The same again writes nothing anew; another archive takes the place of the old.
    assert_eq!(copied(&root, &file, ours).unwrap(), inside);
    std::fs::write(&file, b"a newer archive").unwrap();
    copied(&root, &file, ours).unwrap();
    assert_eq!(std::fs::read(&copy).unwrap(), b"a newer archive");

    // A link in place of the directory is not followed.
    std::fs::remove_dir_all(root.join(format!("tmp/.auri-java-{ours}"))).unwrap();
    std::os::unix::fs::symlink(&outside, root.join(format!("tmp/.auri-java-{ours}"))).unwrap();
    assert!(copied(&root, &file, ours).is_err());
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);

    // Nor one in place of the temporary directory that leads out of what the process sees.
    std::fs::remove_dir_all(root.join("tmp")).unwrap();
    std::os::unix::fs::symlink(&outside, root.join("tmp")).unwrap();
    let led_out = copied(&root, &file, ours);
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0, "{led_out:?}");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn each_program_has_a_secret_of_its_own() {
    let (one, other) = (crate::java::secret_of("abc", 100), crate::java::secret_of("abc", 101));
    assert_ne!(one, other);
    assert_eq!(one, crate::java::secret_of("abc", 100));
    assert_eq!(one.len(), 64);
    assert_ne!(one, crate::java::secret_of("abd", 100));
}

/// A pipe the process left where the copy goes keeps Auri waiting for no writer: it is put in the place of.
#[test]
fn a_pipe_in_place_of_the_copy_keeps_nothing_waiting() {
    use std::os::unix::fs::MetadataExt;
    let ours = std::fs::metadata("/proc/self").unwrap().uid();
    let base = std::env::temp_dir().join(format!("auri-java-pipe-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (root, file) = (base.join("root"), base.join("agent.jar"));
    let folder = root.join(format!("tmp/.auri-java-{ours}"));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::set_permissions(&folder, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    std::fs::write(&file, b"an archive").unwrap();
    let copy = folder.join("agent.jar");
    rustix::fs::mknodat(rustix::fs::CWD, &copy, rustix::fs::FileType::Fifo, rustix::fs::Mode::from_raw_mode(0o600), 0).unwrap();
    let (done, finished) = std::sync::mpsc::channel();
    let (r, f) = (root.clone(), file.clone());
    std::thread::spawn(move || done.send(copied(&r, &f, ours)));
    let copied_now = finished.recv_timeout(Duration::from_secs(5)).expect("not kept waiting by the pipe");
    assert_eq!(copied_now.unwrap(), std::path::PathBuf::from(format!("/tmp/.auri-java-{ours}/agent.jar")));
    assert!(std::fs::symlink_metadata(&copy).unwrap().is_file());
    assert_eq!(std::fs::read(&copy).unwrap(), b"an archive");
    let _ = std::fs::remove_dir_all(&base);
}
