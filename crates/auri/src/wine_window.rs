//! The windows Wine shows while it makes a prefix or brings one up to date:
//! that it is at work, and whether to fetch Mono and Gecko. Wine starts no
//! other program in the prefix until they are gone, so Auri's host is not
//! there to read them, and the window's title says little. They are told by
//! the program that shows them, as their titles are in the user's language.

use auri_i18n::WineWindow;

/// Which of those windows a window of process `pid` is; none for any other program's.
pub(crate) fn of_process(pid: u32) -> Option<WineWindow> {
    let exe = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?;
    if !crate::wine_discovery::is_wine_process(&exe) {
        return None;
    }
    of_command(&std::fs::read(format!("/proc/{pid}/cmdline")).ok()?)
}

fn of_command(line: &[u8]) -> Option<WineWindow> {
    let line = String::from_utf8_lossy(line).to_lowercase();
    let words: Vec<&str> = line.split('\0').filter(|w| !w.is_empty()).collect();
    let (program, arguments) = words.split_first()?;
    match (program.rsplit(['/', '\\']).next()?, arguments) {
        ("wineboot.exe", ["--init" | "-i" | "--update" | "-u", ..]) => Some(WineWindow::Configuring),
        ("control.exe", ["appwiz.cpl", "install_mono"]) => Some(WineWindow::Mono),
        ("control.exe", ["appwiz.cpl", "install_gecko"]) => Some(WineWindow::Gecko),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wines_own_windows_are_told_by_what_shows_them() {
        assert_eq!(of_command(b"C:\\windows\\system32\\wineboot.exe\0--init\0"), Some(WineWindow::Configuring));
        assert_eq!(of_command(b"C:\\windows\\system32\\control.exe\0appwiz.cpl\0install_mono\0"), Some(WineWindow::Mono));
        assert_eq!(of_command(b"control.exe\0appwiz.cpl\0install_gecko\0"), Some(WineWindow::Gecko));
        // The control panel opened by the user, a restart, another program.
        assert_eq!(of_command(b"control.exe\0appwiz.cpl\0"), None);
        assert_eq!(of_command(b"wineboot.exe\0--restart\0"), None);
        assert_eq!(of_command(b"C:\\games\\game.exe\0--init\0"), None);
        assert_eq!(of_command(b""), None);
        assert_eq!(of_process(std::process::id()), None);
    }
}
