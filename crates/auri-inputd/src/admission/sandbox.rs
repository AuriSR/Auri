//! Whether a program runs in the sandbox of an application store.
//!
//! Such a program is the user's too, and may even be in the user's session,
//! but it was let at a few things only. Whoever starts it puts it into a
//! control group of its own, named after what it is, which it cannot leave:
//! that name is what is looked at. A program that Flatpak starts outside
//! its sandbox on request is in the group of Flatpak's own service, and is
//! a program as any other.

/// The store whose sandbox the process is in, from the kernel's list of its
/// control groups (`/proc/PID/cgroup`): `number:controllers:/path/of/groups`
/// on each line.
pub(super) fn sandbox_of(groups: &str) -> Option<&'static str> {
    groups.lines().filter_map(|line| line.splitn(3, ':').nth(2)).flat_map(|path| path.split('/')).find_map(|group| {
        let scope = group.ends_with(".scope");
        if scope && (group.starts_with("app-flatpak-") || group.starts_with("flatpak-")) {
            Some("Flatpak")
        } else if group.starts_with("snap.") && (scope || group.ends_with(".service")) {
            Some("Snap")
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_in_a_sandbox_is_known_by_its_control_group() {
        let user = "/user.slice/user-1000.slice/user@1000.service/app.slice";
        for (groups, store) in [
            (format!("0::{user}/app-flatpak-org.example.App-4242.scope\n"), Some("Flatpak")),
            (format!("0::{user}/flatpak-org.example.App-4242.scope\n"), Some("Flatpak")),
            (format!("0::{user}/snap.firefox.firefox-0f5c.scope\n"), Some("Snap")),
            ("0::/system.slice/snap.example.service.service\n".into(), Some("Snap")),
            // Inside a group of its own making, and with the first version of control groups.
            (format!("0::{user}/app-flatpak-org.example.App-4242.scope/inner\n"), Some("Flatpak")),
            (format!("12:pids:/user.slice\n1:name=systemd:{user}/snap.code.code-1.scope\n0::/\n"), Some("Snap")),
            // Auri as the desktops start it, from a terminal, and as a service.
            (format!("0::{user}/app-auri@autostart.service\n"), None),
            (format!("0::{user}/app-gnome-auri-4242.scope\n"), None),
            ("0::/user.slice/user-1000.slice/session-2.scope\n".into(), None),
            // What Flatpak itself runs outside of its sandboxes.
            (format!("0::{user}/flatpak-session-helper.service\n"), None),
            (format!("0::{user}/snapd.session-agent.service\n"), None),
            (String::new(), None),
        ] {
            assert_eq!(sandbox_of(&groups), store, "{groups}");
        }
    }
}
