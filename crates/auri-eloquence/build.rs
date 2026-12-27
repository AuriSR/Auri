//! Builds the program that speaks with Eloquence's library
//! (helper/auri-eloquence-voice.c), beside Auri's own programs. It loads the
//! library as it runs: nothing of Eloquence is needed to build it. Without a
//! C compiler it is not built, and Auri does not offer Eloquence.

use std::path::{Path, PathBuf};

const SOURCE: &str = "helper/auri-eloquence-voice.c";
const PROGRAM: &str = "auri-eloquence-voice";

fn main() {
    println!("cargo:rerun-if-changed={SOURCE}");
    println!("cargo:rerun-if-env-changed=CC");
    let Some(out) = std::env::var_os("OUT_DIR").map(PathBuf::from) else { return };
    let built = out.join(PROGRAM);
    // The compiler's own command: its arguments (the target, when cross
    // compiling) and its environment kept, so the program is the target's.
    let compiler = cc::Build::new().opt_level(2).warnings(true).get_compiler();
    let done = compiler.to_command().arg("-o").arg(&built).arg(SOURCE).arg("-ldl").status();
    match done {
        Ok(status) if status.success() => {
            println!("cargo:rustc-env=AURI_ELOQUENCE_VOICE_BUILT={}", built.display());
            // Beside Auri's programs (target/<profile>), where an installation keeps it too.
            // How deep in target/<profile>/build this is differs between versions of Cargo.
            if let Some(profile) = out.ancestors().find(|dir| dir.ends_with("build")).and_then(Path::parent) {
                let _ = std::fs::copy(&built, profile.join(PROGRAM));
            }
        }
        _ => {
            println!("cargo:warning={PROGRAM} was not built (a C compiler missing): Auri cannot speak with Eloquence");
            println!("cargo:rustc-env=AURI_ELOQUENCE_VOICE_BUILT=");
        }
    }
}
