use super::*;

fn sum_of(text: &str) -> String {
    copied(&mut text.as_bytes(), &mut std::io::sink()).unwrap()
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("auri-update-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }

    fn file(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    }

    /// A program that is run. Another process writes it: a test beside this one may just be starting a program, which
    /// has every file open here until it runs, and one open for writing cannot be run.
    fn program(&self, name: &str, script: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let write = Command::new("sh").args(["-c", "printf '#!/bin/sh\n%s\n' \"$2\" >\"$1\" && chmod 755 \"$1\"", "sh"]).arg(&path).arg(script).status();
        assert!(write.unwrap().success());
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn wanted(kind: Kind) -> AsRoot {
    AsRoot { kind, prefix: "/usr/local".into(), key_helper: true, only_key_helper: false, files: Vec::new() }
}

#[test]
fn what_root_is_asked_to_do_is_read_as_it_was_written() {
    let sum = sum_of("x");
    let root = AsRoot { files: vec![("/a b/auri=1.deb".into(), sum.clone())], ..wanted(Kind::Deb) };
    let written = root.arguments();
    let words: Vec<&str> = written.iter().map(|w| w.to_str().unwrap()).collect();
    assert_eq!(words[..7], ["update", "as-root", "--kind", "deb", "--prefix", "/usr/local", "--key-helper"]);
    assert_eq!(AsRoot::file(&written[8]), Some(root.files[0].clone()));
    for no in [format!("{sum}=relative"), sum.clone(), "abc=/x".into(), format!("{}=/x", sum.to_uppercase())] {
        assert_eq!(AsRoot::file(no.as_ref()), None, "{no}");
    }
}

#[test]
fn root_takes_only_the_files_that_were_agreed_to() {
    let from = Folder::new("from");
    let to = Folder::new("to");
    let path = from.file("auri_1.2.0_amd64.deb", "a package");
    let copy = taken(&to.0, &path, &sum_of("a package")).unwrap();
    assert_eq!(std::fs::read_to_string(copy).unwrap(), "a package");
    // Another content under the same name, a name that is an option, and a file that is there already.
    let changed = from.file("auri_1.3.0_amd64.deb", "something else");
    assert!(taken(&to.0, &changed, &sum_of("a package")).is_err());
    assert!(taken(&to.0, &from.file("-o", "x"), &sum_of("x")).is_err());
    assert!(taken(&to.0, &path, &sum_of("a package")).is_err());
    assert!(as_root(&wanted(Kind::Deb)).is_err(), "not without being root");
}

#[test]
fn each_way_of_installing_has_its_command() {
    let files = [PathBuf::from("/r/auri.x"), PathBuf::from("/r/auri-inputd.x")];
    let first = |kind, dnf: bool| {
        let command = commands(&wanted(kind), &files, |name| name == "dnf" && dnf).remove(0);
        command.iter().map(|w| w.to_str().unwrap().to_string()).collect::<Vec<_>>().join(" ")
    };
    assert_eq!(first(Kind::Deb, false), "apt-get -q -y -o Dpkg::Use-Pty=0 -o DPkg::Lock::Timeout=120 install /r/auri.x /r/auri-inputd.x");
    assert_eq!(first(Kind::Rpm, true), "dnf -y install /r/auri.x /r/auri-inputd.x");
    assert_eq!(first(Kind::Rpm, false), "zypper --non-interactive install --allow-unsigned-rpm /r/auri.x /r/auri-inputd.x");
    assert_eq!(first(Kind::Arch, false), "pacman -U --noconfirm --noprogressbar /r/auri.x /r/auri-inputd.x");
    let files = [PathBuf::from("/r/auri-1.2.0-linux-x86_64.tar.gz"), PathBuf::from("/r/install.sh")];
    let installer = commands(&wanted(Kind::Installer), &files, |_| false).remove(0);
    let words: Vec<&str> = installer.iter().map(|w| w.to_str().unwrap()).collect();
    assert_eq!(
        words,
        ["sh", "/r/install.sh", "--archive", "/r/auri-1.2.0-linux-x86_64.tar.gz", "--prefix", "/usr/local", "--no-key-helper", "--yes"]
    );
}

/// An installation in a folder of the user's, and an update whose installer writes the program `auri` with `says`.
fn an_update(folder: &Folder, says: &str) -> (Installation, Vec<(PathBuf, File)>) {
    folder.file("prefix/bin/auri", "old");
    let script =
        format!("printf '#!/bin/sh\\necho {says}\\n' >\"$4/bin/auri\"; chmod +x \"$4/bin/auri\"; test \"$2\" = '{0}/a.tar.gz'", folder.0.display());
    let files = [("a.tar.gz", "archive".to_string()), ("install.sh", script)];
    let files = files.map(|(name, text)| (folder.file(name, &text), File { name: name.into(), sha256: sum_of(&text) }));
    (Installation { kind: Kind::Installer, prefix: folder.0.join("prefix"), key_helper: false, foreign_helper: None }, files.to_vec())
}

#[test]
fn an_auri_in_the_users_own_folder_is_updated_by_the_installer_alone() {
    let folder = Folder::new("installer");
    let (installation, files) = an_update(&folder, "auri 1.2.0");
    let version = Version::parse("1.2.0").unwrap();
    assert_eq!(install(&installation, version, &files, false), Ok(None));
    // An installer that says it did, and what is there is another version.
    assert!(
        matches!(install(&installation, Version::parse("1.3.0").unwrap(), &files, false), Err(Failure::Failed(why)) if why.contains("auri 1.2.0"))
    );
    // One that fails says why, in the end.
    let (installation, mut files) = an_update(&folder, "x");
    let script = "echo one; echo 'Auri installer: no space' >&2; exit 1";
    files[1] = (folder.file("install.sh", script), File { name: "install.sh".into(), sha256: sum_of(script) });
    assert_eq!(install(&installation, version, &files, false), Err(Failure::Failed("Auri installer: no space".into())));
}

#[test]
fn a_download_that_was_changed_since_is_not_run() {
    let folder = Folder::new("changed");
    let (installation, files) = an_update(&folder, "auri 1.2.0");
    folder.file("install.sh", "touch \"$4/bin/run\"");
    assert!(
        matches!(install(&installation, Version::parse("1.2.0").unwrap(), &files, false), Err(Failure::Failed(why)) if why.contains("install.sh"))
    );
    assert!(!installation.prefix.join("bin/run").exists() && std::fs::read_to_string(installation.program()).unwrap() == "old");
}

#[test]
fn the_password_is_asked_for_by_pkexec_and_on_a_terminal_by_sudo_after_it() {
    let folder = Folder::new("password");
    let stand_in = |name: &str, script: &str| {
        folder.program(name, &format!("echo {name} \"$2 $3\" >>'{}/asked'\n{script}", folder.0.display()));
    };
    let ask = |attended| {
        let _ = std::fs::remove_file(folder.0.join("asked"));
        let done =
            asked_for_password(Path::new("/usr/bin/auri"), &wanted(Kind::Deb), attended, |name| Some(folder.0.join(name)).filter(|p| p.is_file()));
        (done, std::fs::read_to_string(folder.0.join("asked")).unwrap_or_default())
    };
    let by_sudo = "sudo update as-root\n".to_string();
    assert_eq!(ask(true), (Err(Failure::NobodyAsks), String::new()));
    // Without sudo, su is given the whole of it as one command, which its shell reads back.
    stand_in("su", "shift 3; eval \"set -- $1\"; echo \"$1 $2 $3\" >>\"${0%/*}/asked\"");
    assert_eq!(ask(true), (Ok(()), "su root -c\n/usr/bin/auri update as-root\n".to_string()));
    assert_eq!(ask(false), (Err(Failure::NobodyAsks), String::new()), "su asks on a terminal only");
    stand_in("sudo", "exit 0");
    assert_eq!(ask(false), (Err(Failure::NobodyAsks), String::new()), "sudo asks on a terminal only");
    assert_eq!(ask(true), (Ok(()), by_sudo.clone()));
    let by_pkexec = "pkexec update as-root\n".to_string();
    stand_in("pkexec", "exit 0");
    assert_eq!(ask(true), (Ok(()), by_pkexec.clone()));
    stand_in("pkexec", "exit 126");
    assert_eq!(ask(true), (Err(Failure::Refused), by_pkexec.clone()), "the user said no: nothing else asks again");
    // As polkit 127 says it without a terminal and an agent, and without its service.
    for said in ["Error creating textual authentication agent: Error opening current controlling terminal", "Error getting authority: no"] {
        stand_in("pkexec", &format!("echo '{said}' >&2; exit 127"));
        assert_eq!(ask(false), (Err(Failure::NobodyAsks), by_pkexec.clone()), "{said}");
    }
    assert_eq!(ask(true), (Ok(()), by_pkexec.clone() + &by_sudo));
    stand_in("pkexec", "echo 'auri: no space.' >&2; exit 1");
    assert_eq!(ask(false), (Err(Failure::Failed("no space.".into())), by_pkexec));
}

#[test]
fn a_command_for_su_is_read_back_by_its_shell_as_it_was() {
    let words = ["printf", "%s|", "a b", "it's", "$(id)", "\"", ""].map(OsString::from);
    let said = Command::new("sh").arg("-c").arg(quoted(&words)).output().unwrap();
    assert_eq!(String::from_utf8(said.stdout).unwrap(), "a b|it's|$(id)|\"||");
}

/// A program that calls itself a key helper that speaks `protocol`.
fn key_helper_of(folder: &Folder, name: &str, protocol: &str) -> PathBuf {
    folder.program(name, &format!("echo 'auri-inputd 1.0.0 (protocol {protocol})'"))
}

#[test]
fn a_key_helper_fits_as_long_as_it_speaks_the_same_protocol() {
    let folder = Folder::new("protocol");
    let of = |protocol: &str| key_helper_of(&folder, &format!("helper-{protocol}"), protocol);
    assert_eq!((protocol(&of("7")), protocol(&of("x")), protocol(Path::new("/nowhere"))), (Some(7), None, None));
    assert!(still_fits(&of("1"), &of("1")) && !still_fits(&of("2"), &of("1")));
    assert!(still_fits(&of("2"), Path::new("/nowhere")), "one that says nothing keeps nobody from an update");
}

#[test]
fn an_auri_beside_a_packaged_key_helper_it_would_not_understand_is_not_updated() {
    let folder = Folder::new("foreign");
    let (mut installation, mut files) = an_update(&folder, "auri 1.2.0");
    let version = Version::parse("1.2.0").unwrap();
    let release = format!("auri-1.2.0-linux-{}", std::env::consts::ARCH);
    key_helper_of(&folder, &format!("{release}/bin/auri-inputd"), "2");
    let archive = folder.0.join("a.tar.gz");
    assert!(Command::new("tar").arg("-czf").arg(&archive).arg("-C").arg(&folder.0).arg(&release).status().unwrap().success());
    let sha256 = copied(&mut std::fs::File::open(&archive).unwrap(), &mut std::io::sink()).unwrap();
    files[0] = (archive, File { name: "a.tar.gz".into(), sha256 });
    installation.foreign_helper = Some(key_helper_of(&folder, "packaged", "1"));
    let refused = install(&installation, version, &files, false);
    assert!(matches!(&refused, Err(Failure::Failed(why)) if why.contains("Install auri-inputd 1.2.0")), "{refused:?}");
    assert_eq!(std::fs::read_to_string(installation.program()).unwrap(), "old");
    installation.foreign_helper = Some(key_helper_of(&folder, "packaged", "2"));
    assert_eq!(install(&installation, version, &files, false), Ok(None));
}
