use super::*;
use crate::private_bus::PrivateBus;

fn session(display: Display, desktop: Desktop) -> Session {
    Session { display, desktop }
}

#[test]
fn only_a_login_screen_without_an_x_server_is_without_keys_and_only_gnomes_and_kdes_hide_every_field() {
    let x11 = || Display::X11(":0".into());
    // On a login screen, its display and desktop; whether it is without keys, and whether every field is hidden.
    for (login, display, desktop, keyless, hides) in [
        (true, Display::Wayland, Desktop::Gnome, true, true),
        // Not even what kind of session it is was told to the service.
        (true, Display::None, Desktop::Other, true, true),
        // GDM without Wayland, an older one: the X server gives Auri its keys.
        (true, x11(), Desktop::Gnome, false, true),
        // LightDM's GTK greeter.
        (true, x11(), Desktop::Other, false, false),
        (false, Display::Wayland, Desktop::Gnome, false, false),
        (false, x11(), Desktop::Other, false, false),
    ] {
        let of = Login::of(login, &session(display.clone(), desktop));
        assert_eq!((of.keyless, of.hides_fields), (keyless, hides), "{login} {display:?} {desktop:?}");
    }
}

#[test]
fn espeak_speaks_on_the_login_screen_unless_the_settings_there_name_something_else() {
    let loaded = |from_file: Vec<&'static str>| {
        let mut loaded = auri_config::safe_mode();
        loaded.from_file = from_file;
        speak_alone(&mut loaded);
        loaded.settings.speech_synthesizer
    };
    let default = auri_config::Settings::default().speech_synthesizer;
    assert_eq!(loaded(vec![]), "espeak");
    assert_eq!(loaded(vec!["speech.rate"]), "espeak");
    for named in SPEAKS_WITH {
        assert_eq!(loaded(vec!["speech.rate", named]), default, "{named}");
        assert!(auri_config::specs().iter().any(|spec| spec.key == named), "{named} is a setting");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn auri_gives_way_as_soon_as_orca_is_on_the_bus() {
    let Some(bus) = PrivateBus::start("login-orca") else { return };
    let own = std::process::id();
    // One that is there already, though it has taken no name of its own.
    let auri = bus.connect().await;
    let _orca = bus.connect().await;
    assert!(tokio::time::timeout(Duration::from_secs(5), orca_comes(&auri, |pid| pid == own)).await.unwrap());
    // One that comes later: every process here is this one, so the first looks find none.
    let looks = std::sync::atomic::AtomicUsize::new(0);
    let before = ask::<_, Vec<String>>(&auri, DBUS, DBUS_PATH, DBUS, "ListNames", &()).await.unwrap().iter().filter(|n| n.starts_with(':')).count();
    let later = |_| looks.fetch_add(1, Ordering::Relaxed) >= before;
    let coming = orca_comes(&auri, later);
    tokio::pin!(coming);
    assert!(tokio::time::timeout(Duration::from_millis(300), &mut coming).await.is_err(), "nobody came yet");
    let _late = bus.connect().await;
    assert!(tokio::time::timeout(Duration::from_secs(5), coming).await.unwrap());
}
