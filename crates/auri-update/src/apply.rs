//! An update put in place, the way this Auri was installed.
//!
//! What only the administrator may do is one command, `auri update as-root`,
//! which `pkexec` runs once the password was given. It takes the files into
//! a folder only root can write to before it looks at them, and installs
//! them only when they are what the user agreed to by their checksums.

use crate::fetch::hex;
use crate::installation::HELPER;
use crate::release::{is_checksum, is_plain};
use crate::{File, Installation, Kind, Version};
use sha2::{Digest, Sha256};
use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output, Stdio};

/// Where root keeps the files while it installs them.
const ROOT_FOLDER: &str = "/var/cache";

/// Why an update was not installed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Failure {
    /// The question for the administrator's password was closed.
    #[error("the administrator's password was not given")]
    Refused,
    /// Nothing on this desktop asks for the password.
    #[error("it needs the administrator's password, and there is no program here that asks for it. Type this in a terminal: auri update install")]
    NobodyAsks,
    #[error("{0}")]
    Failed(String),
}

fn failed(what: impl std::fmt::Display) -> Failure {
    Failure::Failed(what.to_string())
}

/// What root is to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsRoot {
    pub kind: Kind,
    pub prefix: PathBuf,
    /// The installer updates the key helper too.
    pub key_helper: bool,
    /// Nothing but the key helper, out of the archive: Auri itself is in the user's own folder.
    pub only_key_helper: bool,
    /// The files, and the checksum of each.
    pub files: Vec<(PathBuf, String)>,
}

impl AsRoot {
    /// It as the arguments of `auri`.
    fn arguments(&self) -> Vec<OsString> {
        let mut all: Vec<OsString> = ["update", "as-root", "--kind", self.kind.name(), "--prefix"].map(OsString::from).to_vec();
        all.push(self.prefix.clone().into());
        all.extend(self.key_helper.then(|| "--key-helper".into()));
        all.extend(self.only_key_helper.then(|| "--only-key-helper".into()));
        all.push("--".into());
        all.extend(self.files.iter().map(|(path, sha256)| {
            let mut file = OsString::from(format!("{sha256}="));
            file.push(path);
            file
        }));
        all
    }

    /// A file as `arguments` writes it.
    pub fn file(argument: &OsStr) -> Option<(PathBuf, String)> {
        let text = argument.to_str()?;
        let (sha256, path) = text.split_once('=')?;
        (is_checksum(sha256) && path.starts_with('/')).then(|| (PathBuf::from(path), sha256.to_string()))
    }
}

/// The checksum of what can be read from `from`, which is copied to `to` meanwhile.
fn copied(from: &mut impl Read, to: &mut impl Write) -> std::io::Result<String> {
    let (mut hash, mut block) = (Sha256::new(), vec![0; 64 * 1024]);
    loop {
        match from.read(&mut block)? {
            0 => return Ok(hex(&hash.finalize())),
            read => {
                hash.update(&block[..read]);
                to.write_all(&block[..read])?;
            }
        }
    }
}

/// The last of what a program wrote: why it failed.
fn why(output: &Output) -> String {
    let last = |text: &[u8]| {
        let text = String::from_utf8_lossy(text);
        let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        lines[lines.len().saturating_sub(3)..].join(" ")
    };
    let said = last(&output.stderr);
    if said.is_empty() {
        last(&output.stdout)
    } else {
        said
    }
}

/// Run a program to its end. Attended, it has the terminal; else it has none that it could wait on for an answer
/// nobody hears the question of, also when Auri was started from one, and what it wrote is kept.
fn run(program: &OsStr, arguments: &[OsString], attended: bool) -> std::io::Result<Output> {
    if attended {
        let status = Command::new(program).args(arguments).status()?;
        return Ok(Output { status, stdout: Vec::new(), stderr: Vec::new() });
    }
    Command::new("setsid").arg("--wait").arg(program).args(arguments).stdin(Stdio::null()).output()
}

fn succeeded(status: ExitStatus) -> Result<(), String> {
    match status.code() {
        Some(0) => Ok(()),
        Some(code) => Err(format!("it ended with status {code}")),
        None => Err("it was stopped".into()),
    }
}

fn run_well(program: &OsStr, arguments: &[OsString], attended: bool) -> Result<(), Failure> {
    let output = run(program, arguments, attended).map_err(|e| failed(format!("{} could not be started: {e}", program.to_string_lossy())))?;
    succeeded(output.status).map_err(|how| match why(&output) {
        said if said.is_empty() => failed(format!("{}: {how}", program.to_string_lossy())),
        said => failed(said),
    })
}

/// Install `files`, which make up `version`. `attended`: from a terminal, where questions can be answered.
pub fn install(installation: &Installation, version: Version, files: &[(PathBuf, File)], attended: bool) -> Result<(), Failure> {
    for (path, file) in files {
        let found = std::fs::File::open(path).and_then(|mut f| copied(&mut f, &mut std::io::sink()));
        if found.map_err(failed)? != file.sha256 {
            return Err(failed(format!("{} is not as it was downloaded; download the update again", file.name)));
        }
    }
    let root = AsRoot {
        kind: installation.kind,
        prefix: installation.prefix.clone(),
        key_helper: installation.key_helper,
        only_key_helper: false,
        files: files.iter().map(|(path, file)| (path.clone(), file.sha256.clone())).collect(),
    };
    if installation.needs_root() {
        elevated(&installation.program(), &root, attended)?;
    } else {
        let named = |end: &str| files.iter().map(|(path, _)| path).find(|p| p.to_string_lossy().ends_with(end));
        let (Some(archive), Some(script)) = (named(".tar.gz"), named("install.sh")) else {
            return Err(failed("a file of the update is missing"));
        };
        // First what can be refused: then nothing has changed. The helper and Auri must speak the same protocol.
        if installation.key_helper && helper_differs(archive, version) {
            let files = root.files.iter().filter(|(path, _)| path == archive).cloned().collect();
            elevated(&installation.program(), &AsRoot { only_key_helper: true, files, ..root }, attended)?;
        }
        run_well("sh".as_ref(), &installer(script, archive, &installation.prefix, "--no-key-helper"), attended)?;
    }
    // Whatever installed it said that it did: what is there now says so itself.
    let said = Command::new(installation.program()).arg("--version").stdin(Stdio::null()).output().map_err(failed)?;
    let said = String::from_utf8_lossy(&said.stdout).trim().to_string();
    if said != format!("auri {version}") {
        return Err(failed(format!("the update was installed, but {} still calls itself {said:?}", installation.program().display())));
    }
    Ok(())
}

fn installer(script: &Path, archive: &Path, prefix: &Path, key_helper: &str) -> Vec<OsString> {
    let option = |name: &str| OsString::from(name);
    vec![script.into(), option("--archive"), archive.into(), option("--prefix"), prefix.into(), option(key_helper)]
}

/// The folder a release's archive holds.
fn folder_in(version: Version) -> String {
    format!("auri-{version}-linux-{}", std::env::consts::ARCH)
}

/// Whether the archive has another key helper than the one installed.
fn helper_differs(archive: &Path, version: Version) -> bool {
    let inside = format!("{}/bin/auri-inputd", folder_in(version));
    let new = Command::new("tar").arg("-xzOf").arg(archive).arg(inside).stdin(Stdio::null()).stderr(Stdio::null()).output();
    match (new, std::fs::read(HELPER)) {
        (Ok(new), Ok(old)) => new.status.success() && new.stdout != old,
        _ => false,
    }
}

/// Have root do it: this program, when it is root's already, else through `pkexec`. On a terminal `sudo` does it where
/// `pkexec` is missing or cannot ask.
fn elevated(program: &Path, wanted: &AsRoot, attended: bool) -> Result<(), Failure> {
    if rustix::process::geteuid().is_root() {
        return as_root(wanted);
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    asked_for_password(program, wanted, attended, |name| std::env::split_paths(&path).map(|dir| dir.join(name)).find(|p| p.is_file()))
}

fn asked_for_password(program: &Path, wanted: &AsRoot, attended: bool, find: impl Fn(&str) -> Option<PathBuf>) -> Result<(), Failure> {
    let mut arguments = vec![program.as_os_str().to_os_string()];
    arguments.extend(wanted.arguments());
    let sudo = find("sudo").filter(|_| attended);
    let with_sudo = |sudo: PathBuf| run_well(sudo.as_ref(), &arguments, attended);
    let Some(pkexec) = find("pkexec") else {
        return sudo.map_or(Err(Failure::NobodyAsks), with_sudo);
    };
    let output = run(pkexec.as_ref(), &arguments, attended).map_err(failed)?;
    match output.status.code() {
        Some(0) => Ok(()),
        // What pkexec ends with itself: closed without a password; not allowed, or no way to ask.
        Some(126) => Err(Failure::Refused),
        Some(127) if sudo.is_some() => sudo.map_or(Err(Failure::NobodyAsks), with_sudo),
        Some(127) if !attended && nobody_asked(&String::from_utf8_lossy(&output.stderr)) => Err(Failure::NobodyAsks),
        _ => Err(match why(&output) {
            said if said.is_empty() => failed("it did not succeed as the administrator"),
            said => failed(said.strip_prefix("auri: ").unwrap_or(&said)),
        }),
    }
}

/// Whether `pkexec` failed for want of a program that asks (it would ask on a terminal itself, and has none), or of
/// the service that decides.
fn nobody_asked(said: &str) -> bool {
    said.contains("authentication agent") || said.contains("Error getting authority")
}

/// A folder of root's own, gone when this is dropped.
struct Own(PathBuf);

impl Own {
    fn make() -> std::io::Result<Own> {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        // Only root can put anything there, so one of that name was left by an update that was cut short.
        let path = Path::new(ROOT_FOLDER).join(format!("auri-update-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::DirBuilder::new().mode(0o700).create(&path)?;
        let own = Own(path);
        // Readable whatever the user's mask is: the package manager may read the files as another user.
        std::fs::set_permissions(&own.0, std::fs::Permissions::from_mode(0o755))?;
        Ok(own)
    }
}

impl Drop for Own {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Take a copy of the file into `folder`, when it is the one with this checksum.
fn taken(folder: &Path, path: &Path, sha256: &str) -> Result<PathBuf, Failure> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let name =
        path.file_name().and_then(OsStr::to_str).filter(|name| is_plain(name)).ok_or_else(|| failed("a file has a name none of Auri's has"))?;
    let to = folder.join(name);
    let take = || -> std::io::Result<String> {
        let mut copy = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&to)?;
        let sum = copied(&mut std::fs::File::open(path)?, &mut copy)?;
        copy.sync_all()?;
        Ok(sum)
    };
    if take().map_err(|e| failed(format!("{name}: {e}")))? != sha256 {
        return Err(failed(format!("{name} is not the file that was downloaded")));
    }
    std::fs::set_permissions(&to, std::fs::Permissions::from_mode(0o644)).map_err(failed)?;
    Ok(to)
}

/// The commands that install `files` as `wanted` has it: each is tried when the one before it failed.
fn commands(wanted: &AsRoot, files: &[PathBuf], has: impl Fn(&str) -> bool) -> Vec<Vec<OsString>> {
    let command = |words: &[&str]| -> Vec<OsString> { words.iter().map(OsString::from).chain(files.iter().map(OsString::from)).collect() };
    match wanted.kind {
        Kind::Deb => {
            // A package the new Auri needs may be newer than the lists: they are fetched when it does not go without.
            let install = ["apt-get", "-q", "-y", "-o", "Dpkg::Use-Pty=0", "-o", "DPkg::Lock::Timeout=120", "install"];
            vec![
                command(&install),
                ["sh", "-c", "apt-get -q update && exec \"$@\"", "sh"].iter().map(OsString::from).chain(command(&install)).collect(),
            ]
        }
        Kind::Rpm if has("dnf") => vec![command(&["dnf", "-y", "install"])],
        // The release has checksums, which were compared, and no signature zypper knows.
        Kind::Rpm => vec![command(&["zypper", "--non-interactive", "install", "--allow-unsigned-rpm"])],
        Kind::Arch => vec![command(&["pacman", "-U", "--noconfirm", "--noprogressbar"])],
        Kind::Installer => {
            let named = |end: &str| files.iter().find(|p| p.to_string_lossy().ends_with(end)).cloned().unwrap_or_default();
            let helper = if wanted.key_helper { "--key-helper" } else { "--no-key-helper" };
            let mut all = vec!["sh".into()];
            all.extend(installer(&named("install.sh"), &named(".tar.gz"), &wanted.prefix, helper));
            all.push("--yes".into());
            vec![all]
        }
    }
}

/// What `auri update as-root` does.
pub fn as_root(wanted: &AsRoot) -> Result<(), Failure> {
    if !rustix::process::geteuid().is_root() {
        return Err(failed("only the administrator can do this"));
    }
    let folder = Own::make().map_err(failed)?;
    let files = wanted.files.iter().map(|(path, sha256)| taken(&folder.0, path, sha256)).collect::<Result<Vec<_>, _>>()?;
    if wanted.only_key_helper {
        return key_helper(&folder.0, &files);
    }
    let has = |name: &str| ["/usr/bin", "/bin", "/usr/sbin"].iter().any(|dir| Path::new(dir).join(name).exists());
    std::env::set_var("DEBIAN_FRONTEND", "noninteractive");
    let mut result = Err(failed("there is no way to install it"));
    for command in commands(wanted, &files, has) {
        result = run_well(&command[0], &command[1..], false);
        if result.is_ok() {
            break;
        }
    }
    result
}

/// The key helper out of the archive, put in place by the archive's own script.
fn key_helper(folder: &Path, files: &[PathBuf]) -> Result<(), Failure> {
    let archive = files.first().ok_or_else(|| failed("no archive was given"))?;
    let name = archive.file_name().and_then(OsStr::to_str).and_then(|n| n.strip_suffix(".tar.gz")).ok_or_else(|| failed("that is no archive"))?;
    let words = |words: &[&OsStr]| -> Vec<OsString> { words.iter().map(OsString::from).collect() };
    run_well("tar".as_ref(), &words(&["-xzf".as_ref(), archive.as_ref(), "-C".as_ref(), folder.as_ref(), "--no-same-owner".as_ref()]), false)?;
    let inside = folder.join(name);
    std::env::set_var("PROGRAM", inside.join("bin/auri-inputd"));
    run_well(inside.join("scripts/install-auri-inputd.sh").as_ref(), &[], false)
}

#[cfg(test)]
#[path = "apply_tests.rs"]
mod tests;
