use super::*;

/// A folder of the test's own with what the kernel would tell in it.
pub(crate) struct Files(PathBuf);

impl Files {
    pub(crate) fn new(name: &str) -> Files {
        let folder = std::env::temp_dir().join(format!("auri-resources-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        Files(folder)
    }
    pub(crate) fn root(&self) -> &Path {
        &self.0
    }
    pub(crate) fn write(&self, file: &str, content: &str) {
        let file = self.0.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, format!("{content}\n")).unwrap();
    }
    /// `link` leads to `to`, both in the folder.
    pub(crate) fn link(&self, link: &str, to: &str) {
        let link = self.0.join(link);
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(self.0.join(to), link).unwrap();
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn used_memory_is_what_programs_could_not_have() {
    let told = "MemTotal: 1000 kB\nMemFree: 100 kB\nMemAvailable: 750 kB\nSwapCached: 1 kB\nSwapTotal: 200 kB\nSwapFree: 150 kB\n";
    let (memory_used, swap) = memory(told).unwrap();
    assert_eq!((memory_used.used, memory_used.total, memory_used.percent), (250 * 1024, 1000 * 1024, 25.0));
    assert_eq!(swap, Some(usage(50 * 1024, 200 * 1024, 200 * 1024)));
    let old =
        "MemTotal: 1000 kB\nMemFree: 100 kB\nBuffers: 50 kB\nCached: 300 kB\nShmem: 50 kB\nSReclaimable: 100 kB\nSwapTotal: 0 kB\nSwapFree: 0 kB";
    let (memory_used, swap) = memory(old).unwrap();
    assert_eq!((memory_used.used, swap), (500 * 1024, None));
    assert_eq!(memory("MemFree: 100 kB"), None);
}

#[test]
fn the_uptime_and_the_load_average_are_read_from_their_files() {
    assert_eq!((uptime("1539.96 34313.60"), uptime(""), uptime("-1 2")), (Some(1539), None, None));
    let files = Files::new("load");
    assert_eq!(load_average(files.root()), None);
    files.write("proc/loadavg", "0.89 0.54 0.47 2/758 35317");
    assert_eq!(load_average(files.root()), Some([0.89, 0.54, 0.47]));
}

#[test]
fn a_distribution_is_named_as_it_names_itself() {
    let files = Files::new("distribution");
    assert_eq!(distribution(files.root()), "Linux");
    files.write("usr/lib/os-release", "NAME=Debian\nVERSION_ID='13'");
    assert_eq!(distribution(files.root()), "Debian 13");
    files.write("etc/os-release", "NAME=\"Arch Linux\"\nPRETTY_NAME=\"The \\\"Arch\\\" Linux\"\nID=arch");
    assert_eq!(distribution(files.root()), "The \"Arch\" Linux");
}

#[test]
fn a_desktop_is_named_by_the_first_of_its_names_that_is_not_the_distribution_s() {
    let named = |names| desktop(names, "NAME=Mint\nID=linuxmint\nID_LIKE=\"ubuntu debian\"").unwrap_or_default();
    assert_eq!([named("ubuntu:GNOME"), named("X-Cinnamon"), named("i3"), named("KDE:"), named(":")], ["GNOME", "Cinnamon", "i3", "KDE", ""]);
    assert_eq!([named("Budgie:GNOME"), named("Unity:Unity7:ubuntu"), named("ubuntu")], ["Budgie", "Unity", "ubuntu"]);
}

#[test]
fn a_name_from_outside_is_one_line_and_not_endless() {
    assert_eq!(sayable(" a\nb\u{1b}[0m "), Some("a b [0m".into()));
    assert_eq!((sayable("\n\t"), sayable(&"x".repeat(5000)).unwrap().len()), (None, LONGEST));
}

#[tokio::test]
async fn this_computer_tells_its_memory_its_load_and_its_system() {
    let monitor = Arc::new(Resources::new(Arc::default(), &crate::session::Display::Wayland, true));
    let mut said = Vec::new();
    for ask in [ResourceAsk::Summary, ResourceAsk::Cpu, ResourceAsk::Memory, ResourceAsk::System, ResourceAsk::Uptime] {
        let report = monitor.clone().report(ask).await;
        assert!(report.is_some(), "{ask:?}");
        said.push(report.unwrap());
    }
    let ResourceReport::Cpu { cores, .. } = &said[1] else { panic!("{said:?}") };
    assert!(!cores.is_empty());
    let ResourceReport::System { session, .. } = &said[3] else { panic!("{said:?}") };
    assert_eq!(*session, Some("Wayland"));
}
