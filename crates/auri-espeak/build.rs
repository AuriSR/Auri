//! Builds the program that speaks with eSpeak NG's library and tells where
//! the marks of a message are (helper/auri-espeak-voice.c), beside Auri's
//! own programs. Where eSpeak NG's development files or a C compiler are
//! missing it is not built: Auri then speaks with eSpeak NG's own program,
//! which tells no marks.

use std::path::{Path, PathBuf};

const SOURCE: &str = "helper/auri-espeak-voice.c";
const PROGRAM: &str = "auri-espeak-voice";

fn main() {
    println!("cargo:rerun-if-changed={SOURCE}");
    println!("cargo:rerun-if-env-changed=CC");
    let Some(out) = std::env::var_os("OUT_DIR").map(PathBuf::from) else { return };
    let built = out.join(PROGRAM);
    // The compiler's own command: its arguments (the target, when cross
    // compiling) and its environment kept, so the program is the target's.
    let compiler = cc::Build::new().opt_level(2).warnings(true).get_compiler();
    let done = compiler.to_command().arg("-o").arg(&built).arg(SOURCE).arg("-lespeak-ng").status();
    match done {
        Ok(status) if status.success() => {
            println!("cargo:rustc-env=AURI_ESPEAK_VOICE_BUILT={}", built.display());
            // Beside Auri's programs (target/<profile>), where an installation keeps it too.
            // How deep in target/<profile>/build this is differs between versions of Cargo.
            if let Some(profile) = out.ancestors().find(|dir| dir.ends_with("build")).and_then(Path::parent) {
                let _ = std::fs::copy(&built, profile.join(PROGRAM));
            }
        }
        _ => {
            println!("cargo:warning={PROGRAM} was not built (eSpeak NG's development files or a C compiler missing): eSpeak NG's own program speaks, without marks");
            println!("cargo:rustc-env=AURI_ESPEAK_VOICE_BUILT=");
        }
    }
}
