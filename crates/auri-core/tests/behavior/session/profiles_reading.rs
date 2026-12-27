//! The say all profile in browse mode: what the reading works out before
//! its first line already follows it, not only the lines. Against the
//! in-memory page of the reading tests.
use crate::support::profiles as keeper;
use crate::support::page;
use auri_control::CoreSettings;
use keeper::{defaults, Keeper};
use page::*;

/// What a say all from the second item of the page's list says first, with
/// containers announced in the normal configuration or not, and a profile
/// for say all, or none.
async fn first_line_of_say_all(containers: bool, say_all_profile: Option<CoreSettings>) -> String {
    let settings = auri_rules::Settings { context: containers, ..Default::default() };
    let cfg = CoreConfig { announce_lifecycle: false, settings, ..Default::default() };
    let h = match say_all_profile {
        Some(reading) => start_profiled(cfg, Arc::new(Keeper { reading: Some(reading), ..Default::default() })),
        None => start_as(cfg),
    };
    h.focus(AGREE).await;
    h.commands("browse.next", 2).await;
    let before = h.said().len();
    h.command("read.say-all").await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    h.said().get(before).cloned().unwrap_or_default()
}

#[tokio::test(start_paused = true)]
async fn a_say_all_from_inside_a_list_starts_as_its_profile_announces_containers() {
    let normal = first_line_of_say_all(true, None).await;
    assert_eq!(normal, "two", "inside the list, it is not said again");
    // Containers announced only in the profile for say all: the same first line.
    assert_eq!(first_line_of_say_all(false, Some(CoreSettings { context: true, ..defaults() })).await, normal);
}
