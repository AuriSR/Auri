use super::*;

const MATE: &str = "org.mate.ScreenSaver";

fn ours(pid: u32) -> Saver {
    Saver { pid, ours: true, active: Some(false), ..Saver::default() }
}

fn no_dialog(_: u32) -> bool {
    false
}

fn s(n: u64) -> Duration {
    Duration::from_secs(n)
}

#[test]
fn a_saver_that_only_blanks_the_screen_is_no_lock_screen() {
    let (mut spells, t) = (Spells::default(), Instant::now());
    spells.came(MATE, ours(40));
    spells.active_changed(MATE, true, t);
    assert_eq!(spells.decide(no_dialog), (None, true), "active, and waiting for evidence");
    // Its unlock dialog, once it runs, is the evidence.
    assert_eq!(spells.decide(|pid| pid == 40), (Some(HashSet::from([40])), false));
    // Once seen, the evidence lasts the spell, whether the dialog stays or not.
    assert_eq!(spells.decide(no_dialog).0, Some(HashSet::from([40])));
    spells.active_changed(MATE, false, t + s(30));
    assert_eq!(spells.decide(|_| true), (None, false));
}

#[test]
fn logind_asking_for_a_lock_near_the_activation_makes_it_one() {
    let (mut spells, t) = (Spells::default(), Instant::now() + s(100));
    spells.came(MATE, ours(40));
    spells.logind_lock(t);
    spells.active_changed(MATE, true, t + s(2));
    assert_eq!(spells.decide(no_dialog).0, Some(HashSet::from([40])));
    spells.active_changed(MATE, false, t + s(60));
    assert_eq!(spells.decide(no_dialog).0, None);
    // The request was spent: a later blank screen is no lock.
    spells.active_changed(MATE, true, t + s(70));
    assert_eq!(spells.decide(no_dialog).0, None);
    // A request long before the activation is not its cause.
    spells.active_changed(MATE, false, t + s(75));
    spells.logind_lock(t + s(80));
    spells.active_changed(MATE, true, t + s(95));
    assert_eq!(spells.decide(no_dialog).0, None);
}

#[test]
fn the_locked_hint_set_while_active_makes_it_one_until_it_is_cleared() {
    let (mut spells, t) = (Spells::default(), Instant::now() + s(100));
    spells.came(MATE, ours(40));
    spells.active_changed(MATE, true, t);
    spells.hint(true, t + s(30));
    assert_eq!(spells.decide(no_dialog).0, Some(HashSet::from([40])));
    spells.hint(false, t + s(40));
    assert_eq!(spells.decide(no_dialog).0, None);
    // logind's Unlock ends what any evidence said; a dialog still there says it again.
    spells.hint(true, t + s(50));
    assert!(spells.decide(no_dialog).0.is_some());
    spells.logind_unlock();
    assert_eq!(spells.decide(no_dialog).0, None);
}

#[test]
fn a_saver_already_active_with_the_hint_already_set_as_auri_starts_locks() {
    let (mut spells, t) = (Spells::default(), Instant::now());
    // GNOME's: active before Auri listened, with no dialog of its own to find.
    spells.came(MATE, Saver { pid: 40, ours: true, active: Some(true), ..Saver::default() });
    assert_eq!(spells.decide(no_dialog), (None, true));
    // What logind's hint is as listening begins.
    spells.hint(true, t);
    assert_eq!(spells.decide(no_dialog).0, Some(HashSet::from([40])));
}

#[test]
fn only_a_saver_of_this_session_locks_it_and_its_drawer_draws_with_it() {
    let (mut spells, t) = (Spells::default(), Instant::now());
    spells.came(MATE, Saver { ours: false, ..ours(40) });
    spells.active_changed(MATE, true, t);
    assert_eq!(spells.decide(|_| true), (None, false));
    let gnome = "org.gnome.ScreenSaver";
    spells.came(gnome, Saver { drawer: 50, drawer_ours: true, ..ours(41) });
    spells.active_changed(gnome, true, t);
    assert_eq!(spells.decide(|p| p == 41).0, Some(HashSet::from([41, 50])));
    // A saver that leaves the bus takes its lock screen with it.
    spells.gone(gnome);
    assert_eq!(spells.decide(|_| true).0, None);
}

#[test]
fn unlock_dialogs_are_known_by_name() {
    assert!(is_unlock_dialog("mate-screensaver-dialog"));
    assert!(!is_unlock_dialog("mate-screensaver"));
}
