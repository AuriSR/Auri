//! PrepareForSleep on a bus of the test's own, with a stand-in login manager
//! and another user of the bus: only what the owner of the login manager's
//! name broadcast is told to the server, and the lock that delays the sleep
//! is kept until then. Needs `dbus-daemon`; without it the test says so and passes.
use super::super::bus_of_a_test::PrivateBus;
use super::*;
use std::sync::Arc;
use zbus::Connection;

async fn prepare_for_sleep(from: &Connection, to: Option<&str>, coming: bool) {
    from.emit_signal(to, LOGIN_PATH, MANAGER, "PrepareForSleep", &(coming,)).await.unwrap();
}

async fn told(notices: &mut mpsc::Receiver<Notice>, within: Duration) -> Option<String> {
    tokio::time::timeout(within, notices.recv()).await.ok().flatten().map(|n| format!("{n:?}"))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_login_managers_broadcast_sleep_is_told_and_takes_the_lock() {
    let Some(private) = PrivateBus::start() else {
        eprintln!("no dbus-daemon: not tested");
        return;
    };
    let (manager, helper, other) = (private.connect().await, private.connect().await, private.connect().await);
    manager.request_name(LOGIN_BUS).await.unwrap();
    let rule = MatchRule::builder().msg_type(Type::Signal).sender(LOGIN_BUS).interface(MANAGER).member("PrepareForSleep").build().unwrap();
    let bus = Bus(Arc::new(tokio::sync::Mutex::new(Some(helper.clone()))));
    let Ok(signals) = bus.signals(rule).await else { panic!("the signals cannot be listened for") };
    let lock = OwnedFd::from(std::os::fd::OwnedFd::from(std::fs::File::open("/dev/null").unwrap()));
    let (tell, mut notices) = mpsc::channel(8);
    let hearing = tokio::spawn(async move { hear_sleep(&bus, signals, Some(lock), &tell).await });
    let me = helper.unique_name().unwrap().to_string();

    // Another user of the bus, and the login manager itself, send it to the helper alone: nothing is told.
    prepare_for_sleep(&other, Some(&me), true).await;
    prepare_for_sleep(&manager, Some(&me), true).await;
    assert_eq!(told(&mut notices, Duration::from_millis(300)).await, None);
    // What the login manager broadcasts is, and the lock goes with it.
    prepare_for_sleep(&manager, None, true).await;
    let notice = told(&mut notices, Duration::from_secs(5)).await.expect("the sleep is told");
    assert!(notice.contains("coming: true") && notice.contains("SleepHold(held)"), "{notice}");
    hearing.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_answer_that_is_an_error_does_not_count_as_a_broken_bus() {
    let Some(private) = PrivateBus::start() else {
        eprintln!("no dbus-daemon: not tested");
        return;
    };
    let bus = Bus(Arc::new(tokio::sync::Mutex::new(Some(private.connect().await))));
    // Nobody has the login manager's name here: the bus says so, with an error the D-Bus specification names.
    let answer = bus.property(LOGIN_PATH, MANAGER, "PreparingForSleep").await;
    assert!(matches!(answer, Err(Unanswered::Said(name)) if name == "org.freedesktop.DBus.Error.ServiceUnknown"));
    assert!(bus.0.lock().await.is_some(), "the connection is kept");
}
