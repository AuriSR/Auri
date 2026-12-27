//! `auri java`: what the user does about Java programs by hand.
//!
//! Auri gives its agent to the Java programs that run by itself
//! (`java_discovery.rs`). That cannot reach every program: one started not to
//! take agents while it runs, one in a container of its own process numbers,
//! a virtual machine that is not HotSpot. `auri java run` starts a program
//! with the agent in it from its first moment, which every virtual machine
//! with JVMTI allows; `status` says which programs Auri can read and why not
//! the others; `attach` gives the agent to one program now.

use crate::java_attach::{self as attach, Refusal};
use std::ffi::OsString;
use std::path::Path;

#[derive(clap::Subcommand, Debug)]
pub enum JavaAction {
    /// Run a command so that the Java programs it starts have Auri's agent from their start:
    /// for a program Auri cannot give it to while it runs (`auri java status` says why).
    Run {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, required = true)]
        command: Vec<OsString>,
    },
    /// The Java programs that run, and whether Auri reads them.
    Status,
    /// Give Auri's agent to a Java program that runs, now: by its process number.
    Attach { pid: u32 },
}

pub fn command(action: JavaAction) -> u8 {
    match action {
        JavaAction::Run { command } => run(command),
        JavaAction::Status => status(),
        JavaAction::Attach { pid } => give(pid),
    }
}

/// True for a path that cannot stand in the options of an agent, or among the options of a virtual machine.
fn unfit(path: &Path) -> bool {
    path.to_string_lossy().contains(['=', ';', '"', '\'', '\\', '\n'])
}

/// The option that loads the agent as a virtual machine starts: by Auri's library of machine code, which
/// every virtual machine with JVMTI loads, else as a Java agent. None when a path cannot be written there.
pub(crate) fn start_option(archive: &Path, native: Option<&Path>) -> Option<String> {
    if unfit(archive) || native.is_some_and(unfit) {
        return None;
    }
    let option = match native {
        Some(native) => format!("-agentpath:{}=jar={}", native.display(), archive.display()),
        None => format!("-javaagent:{}", archive.display()),
    };
    // The options of the environment are parted at spaces, but for what stands in quotes.
    Some(if option.contains(char::is_whitespace) { format!("\"{option}\"") } else { option })
}

/// The options the virtual machines take from their environment, with Auri's among them once.
pub(crate) fn tool_options(existing: Option<OsString>, option: &str) -> OsString {
    let mut options = existing.unwrap_or_default();
    if options.to_string_lossy().contains(option) {
        return options;
    }
    if !options.is_empty() {
        options.push(" ");
    }
    options.push(option);
    options
}

fn run(command: Vec<OsString>) -> u8 {
    use std::os::unix::process::CommandExt;
    let Some((program, arguments)) = command.split_first() else { return 2 };
    let Some(archive) = attach::library() else {
        eprintln!("auri: Auri's library for Java programs is not installed");
        return 1;
    };
    let native = attach::native_beside(&archive);
    let Some(option) = start_option(&archive, native.as_deref()) else {
        eprintln!(
            "auri: Auri's library for Java programs is in a directory whose name a Java virtual machine cannot be given: {}",
            archive.display()
        );
        return 1;
    };
    let options = tool_options(std::env::var_os("JAVA_TOOL_OPTIONS"), &option);
    let error = std::process::Command::new(program).args(arguments).env("JAVA_TOOL_OPTIONS", options).exec();
    eprintln!("auri: {} could not be run: {error}", program.to_string_lossy());
    127
}

/// What a process is called: its main class or archive where its command line shows one, else its name.
pub(crate) fn called(command_line: &[u8], name: &str) -> String {
    let arguments: Vec<String> = command_line.split(|b| *b == 0).filter(|a| !a.is_empty()).map(|a| String::from_utf8_lossy(a).into_owned()).collect();
    let mut rest = arguments.iter().skip(1);
    while let Some(argument) = rest.next() {
        match argument.as_str() {
            // What follows these is theirs, not the program.
            "-cp" | "-classpath" | "--class-path" | "-p" | "--module-path" | "--add-modules" | "--add-opens" | "--add-exports" | "--add-reads" => {
                rest.next();
            }
            "-jar" | "-m" | "--module" => {
                let named = rest.next().map(String::as_str).unwrap_or_default();
                let file = named.rsplit('/').next().unwrap_or(named);
                return file.chars().take(80).collect();
            }
            option if option.starts_with('-') => {}
            main => return main.chars().take(80).collect(),
        }
    }
    name.trim().to_string()
}

/// True when Auri's agent is in a process already: its library of machine code is loaded, or its archive open.
fn has_agent(pid: u32) -> bool {
    let mapped = std::fs::read_to_string(format!("/proc/{pid}/maps")).is_ok_and(|maps| maps.lines().any(|l| l.ends_with("/libauri-java.so")));
    mapped
        || std::fs::read_dir(format!("/proc/{pid}/fd")).is_ok_and(|open| {
            open.filter_map(Result::ok)
                .filter_map(|f| std::fs::read_link(f.path()).ok())
                .any(|file| file.file_name().is_some_and(|name| name == "auri-java.jar"))
        })
}

fn status() -> u8 {
    let mut running = attach::running();
    running.sort_unstable();
    if running.is_empty() {
        println!("No Java program runs.");
        return 0;
    }
    for pid in running {
        let name = std::fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
        let called = called(&std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default(), &name);
        let state = if has_agent(pid) {
            "Auri's agent is in it".to_string()
        } else {
            match attach::target(pid, false) {
                Ok(_) => "can be given Auri's agent".to_string(),
                Err(Refusal::NoWindows) => "shows no windows".to_string(),
                Err(why) => format!("not read: {why}"),
            }
        };
        println!("{pid}\t{called}\t{state}");
    }
    0
}

/// Where the bridge of the Auri that runs listens, and its secret: as its file says.
fn bridge() -> Option<(u16, String)> {
    let said: serde_json::Value = serde_json::from_slice(&std::fs::read(crate::java::info_path()?).ok()?).ok()?;
    let port = u16::try_from(said.get("port")?.as_u64()?).ok()?;
    let token = said.get("token")?.as_str()?.to_string();
    (port != 0 && !token.is_empty() && token.bytes().all(|b| b.is_ascii_hexdigit())).then_some((port, token))
}

fn give(pid: u32) -> u8 {
    let Some(archive) = attach::library() else {
        eprintln!("auri: Auri's library for Java programs is not installed");
        return 1;
    };
    let Some((port, token)) = bridge() else {
        eprintln!("auri: Auri does not run, or does not read Java programs (AURI_JAVA=off)");
        return 1;
    };
    // The user named the process: one of another session of theirs is given the agent too.
    let given = attach::target(pid, true).and_then(|target| attach::attach(&target, &archive, port, &token));
    match given {
        Ok(()) => {
            println!("Process {pid} was given Auri's agent.");
            0
        }
        Err(why) => {
            eprintln!("auri: process {pid} was not given Auri's agent: {why}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn the_agent_is_loaded_at_start_by_machine_code_where_there_is_some() {
        let archive = PathBuf::from("/usr/lib/auri/java/auri-java.jar");
        let native = PathBuf::from("/usr/lib/auri/java/libauri-java.so");
        assert_eq!(
            start_option(&archive, Some(&native)).as_deref(),
            Some("-agentpath:/usr/lib/auri/java/libauri-java.so=jar=/usr/lib/auri/java/auri-java.jar")
        );
        assert_eq!(start_option(&archive, None).as_deref(), Some("-javaagent:/usr/lib/auri/java/auri-java.jar"));
        // A space parts the options of the environment: the option stands in quotes.
        let spaced = PathBuf::from("/home/a b/auri-java.jar");
        assert_eq!(start_option(&spaced, None).as_deref(), Some("\"-javaagent:/home/a b/auri-java.jar\""));
        // What would end the path, or the quotes, cannot be written.
        assert_eq!(start_option(Path::new("/x=y/auri-java.jar"), None), None);
        assert_eq!(start_option(Path::new("/x\"y/auri-java.jar"), None), None);
        assert_eq!(start_option(&archive, Some(Path::new("/x;y/libauri-java.so"))), None);
    }

    #[test]
    fn the_options_of_the_environment_keep_what_was_there() {
        assert_eq!(tool_options(None, "-javaagent:/a.jar"), OsString::from("-javaagent:/a.jar"));
        assert_eq!(tool_options(Some("-Xmx1g".into()), "-javaagent:/a.jar"), OsString::from("-Xmx1g -javaagent:/a.jar"));
        // Run from within a run: once.
        assert_eq!(tool_options(Some("-Xmx1g -javaagent:/a.jar".into()), "-javaagent:/a.jar"), OsString::from("-Xmx1g -javaagent:/a.jar"));
    }

    #[test]
    fn a_program_is_called_by_what_it_runs() {
        assert_eq!(called(b"java\0-Xmx1g\0-cp\0a.jar:b.jar\0org.example.Main\0--flag\0", "java"), "org.example.Main");
        assert_eq!(called(b"/usr/bin/java\0-jar\0/opt/app/tool.jar\0x\0", "java"), "tool.jar");
        assert_eq!(called(b"java\0--module-path\0mods\0-m\0app/app.Main\0", "java"), "app.Main");
        // A launcher of the program's own says nothing of a class.
        assert_eq!(called(b"/opt/idea/bin/idea\0", "idea\n"), "idea");
        assert_eq!(called(b"", "java\n"), "java");
    }
}
