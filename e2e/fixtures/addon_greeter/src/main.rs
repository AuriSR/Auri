//! Greeter: the add-on Auri's end-to-end tests install, and a small sample
//! of everything an add-on is made of: a command with a key it proposes,
//! settings the user changes in a window Auri makes, and a reaction to
//! what happens.

use auri_addon::{Addon, Command, Setting};

fn main() -> std::process::ExitCode {
    Addon::new(())
        .setting(Setting::text("greeting", "Greeting", "Hello").description("What the add-on says first.").label_in("tr", "Selam"))
        .setting(
            Setting::toggle("applications", "Say the application when it changes", false)
                .label_in("tr", "Uygulama değiştiğinde adını söyle"),
        )
        .command(
            Command::new("greet", "Say the greeting")
                .description("Says the greeting, and what has the focus.")
                .name_in("tr", "Selam ver")
                .description_in("tr", "Selamı ve odağın nerede olduğunu söyler.")
                .gesture("auri+control+shift+h"),
            |_, auri, _press| {
                let greeting = auri.setting_text("greeting");
                // What has the focus, which the add-on asked to be allowed to know.
                match auri.focus() {
                    Ok(Some(focus)) => auri.say(&format!("{greeting}. {} {}", auri.tr("The focus is on", &[("tr", "Odak şurada:")]), focus.name)),
                    _ => auri.say(&greeting),
                }
            },
        )
        .on_application(|_, auri, name| {
            if auri.setting_on("applications") {
                auri.say(&format!("{} {name}", auri.tr("Now in", &[("tr", "Şimdi şurada:")])));
            }
        })
        .run()
}
