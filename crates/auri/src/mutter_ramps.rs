//! The gamma ramps of the screens of GNOME, for the Screen Curtain.
//!
//! GNOME's compositor lets no program put anything above the windows, but on
//! the session bus it lets any program set the ramps, as programs that tint
//! the screen do. They stay when that program ends, as those of an X server
//! do, and so the curtain keeps them the same way (`screen_curtain.rs`). The
//! compositor sets them anew itself for its night light and when a screen is
//! plugged in.

use super::screen_curtain_ramps::{Crtc, Display, Problem, Ramps};
use std::collections::{BTreeMap, HashMap};
use std::time::Duration;
use zbus::{Connection, OwnedVariant};

/// What names this display where the others are named as `DISPLAY` names them.
pub const NAME: &str = "gnome-shell";
const SERVICE: &str = "org.gnome.Mutter.DisplayConfig";
const PATH: &str = "/org/gnome/Mutter/DisplayConfig";
/// How long the compositor may take to answer before it counts as gone, and
/// the curtain as lost. It is busy for a second or two at times, as when the
/// computer wakes up, and the screen must not show then.
const ANSWER: Duration = Duration::from_secs(10);

/// A CRTC as it is told: its number, that of the driver, its place and size,
/// its mode (none: it shows nothing), how it is turned, how it can be, and more.
type Told = (u32, i64, i32, i32, i32, i32, i32, u32, Vec<u32>, HashMap<String, OwnedVariant>);
/// An output and a mode, of which nothing is used.
type Output = (u32, i64, i32, Vec<u32>, String, Vec<u32>, Vec<u32>, HashMap<String, OwnedVariant>);
type Mode = (u32, i64, u32, u32, f64, u32);
/// The number of the arrangement of the screens, the CRTCs, the outputs, the modes, and the largest size.
type Resources = (u32, Vec<Told>, Vec<Output>, Vec<Mode>, i32, i32);

pub struct Mutter {
    runtime: tokio::runtime::Runtime,
    bus: Connection,
    /// The number of the arrangement of the screens, which every question names.
    serial: u32,
    /// The arrangement `changed` was asked for last.
    seen: Option<u32>,
}

/// Whether the compositor of this session has them to set.
pub async fn is_offered(bus: &Connection) -> bool {
    let asked = zbus::fdo::DBusProxy::new(bus).await;
    let Ok(dbus) = asked else { return false };
    dbus.name_has_owner(zbus::names::BusName::from_static_str(SERVICE).expect("a name")).await.unwrap_or(false)
}

impl Mutter {
    pub fn connect() -> Result<Mutter, String> {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
        let connect = async { tokio::time::timeout(ANSWER, Connection::session()).await };
        let bus = runtime.block_on(connect).map_err(|_| "the session bus does not answer")?.map_err(|e| e.to_string())?;
        Ok(Mutter::on(runtime, bus))
    }

    fn on(runtime: tokio::runtime::Runtime, bus: Connection) -> Mutter {
        Mutter { runtime, bus, serial: 0, seen: None }
    }

    fn call<B, R>(&self, method: &str, body: &B) -> Result<R, Problem>
    where
        B: serde::Serialize + zbus::zvariant::DynamicType,
        R: for<'d> zbus::zvariant::DynamicDeserialize<'d>,
    {
        let lost = |e: &dyn std::fmt::Display| Problem::Lost(format!("the compositor does not answer: {e}"));
        let asked = async { tokio::time::timeout(ANSWER, self.bus.call_method(Some(SERVICE), PATH, Some(SERVICE), method, body)).await };
        match self.runtime.block_on(asked) {
            Ok(Ok(answer)) => answer.body().deserialize().map_err(|e| lost(&e)),
            // The screens were arranged anew, or the CRTC is gone.
            Ok(Err(zbus::Error::FDO(e))) if matches!(*e, zbus::fdo::Error::AccessDenied(_) | zbus::fdo::Error::InvalidArgs(_)) => {
                Err(Problem::Refused)
            }
            Ok(Err(e)) => Err(lost(&e)),
            Err(e) => Err(lost(&e)),
        }
    }

    fn resources(&mut self) -> Result<Vec<Told>, String> {
        let told: Resources = self.call("GetResources", &()).map_err(|why| match why {
            Problem::Lost(why) => why,
            Problem::Refused => "the compositor does not tell of its screens".into(),
        })?;
        self.serial = told.0;
        Ok(told.1)
    }

    /// Ask, and once more when the screens were arranged anew since the last question.
    fn ask<T>(&mut self, question: impl Fn(&Mutter) -> Result<T, Problem>) -> Result<T, Problem> {
        match question(self) {
            Err(Problem::Refused) => {
                let before = self.serial;
                self.resources().map_err(Problem::Lost)?;
                if self.serial == before {
                    return Err(Problem::Refused);
                }
                question(self)
            }
            answer => answer,
        }
    }
}

impl Display for Mutter {
    fn crtcs(&mut self, _anew: bool) -> Result<BTreeMap<u32, Crtc>, String> {
        let mut crtcs = BTreeMap::new();
        for (crtc, _, _, _, _, _, mode, ..) in self.resources()? {
            // One that shows nothing has no levels told.
            let size = match self.read(crtc) {
                Ok(ramps) => ramps[0].len(),
                Err(Problem::Refused) => 0,
                Err(Problem::Lost(why)) => return Err(why),
            };
            crtcs.insert(crtc, Crtc { size, lit: mode >= 0 });
        }
        Ok(crtcs)
    }

    fn read(&mut self, crtc: u32) -> Result<Ramps, Problem> {
        let (red, green, blue): (Vec<u16>, Vec<u16>, Vec<u16>) = self.ask(|own| own.call("GetCrtcGamma", &(own.serial, crtc)))?;
        if red.len() != green.len() || red.len() != blue.len() {
            return Err(Problem::Refused);
        }
        Ok([red, green, blue])
    }

    fn set(&mut self, crtc: u32, ramps: &Ramps) -> Result<(), Problem> {
        self.ask(|own| own.call("SetCrtcGamma", &(own.serial, crtc, &ramps[0], &ramps[1], &ramps[2])))
    }

    fn changed(&mut self) -> Result<bool, String> {
        self.resources()?;
        Ok(self.seen.replace(self.serial) != Some(self.serial))
    }
}

#[cfg(test)]
mod tests {
    use super::super::screen_curtain_ramps::{black, is_black, linear, put_back, Saved};
    use super::*;
    use crate::private_bus::PrivateBus;
    use std::sync::{Arc, Mutex as Lock};

    /// The compositor: the number of its arrangement, and its CRTCs with their ramps and whether they show anything.
    struct Screens(Arc<Lock<Arranged>>);
    type Arranged = (u32, Vec<(Ramps, bool)>);

    #[zbus::interface(name = "org.gnome.Mutter.DisplayConfig")]
    impl Screens {
        fn get_resources(&self) -> Resources {
            let screens = self.0.lock().unwrap();
            let crtc =
                |(id, (_, lit)): (usize, &(Ramps, bool))| (id as u32, 40, 0, 0, 1280, 800, if *lit { 3 } else { -1 }, 0, vec![0], HashMap::new());
            (screens.0, screens.1.iter().enumerate().map(crtc).collect(), Vec::new(), Vec::new(), 8192, 8192)
        }
        fn get_crtc_gamma(&self, serial: u32, crtc: u32) -> zbus::fdo::Result<(Vec<u16>, Vec<u16>, Vec<u16>)> {
            let screens = self.0.lock().unwrap();
            if serial != screens.0 {
                return Err(zbus::fdo::Error::AccessDenied("stale".into()));
            }
            let [red, green, blue] = screens.1[crtc as usize].0.clone();
            Ok((red, green, blue))
        }
        fn set_crtc_gamma(&self, serial: u32, crtc: u32, red: Vec<u16>, green: Vec<u16>, blue: Vec<u16>) -> zbus::fdo::Result<()> {
            let mut screens = self.0.lock().unwrap();
            if serial != screens.0 {
                return Err(zbus::fdo::Error::AccessDenied("stale".into()));
            }
            screens.1[crtc as usize].0 = [red, green, blue];
            Ok(())
        }
    }

    #[test]
    fn the_ramps_of_gnome_are_read_set_black_and_put_back_also_after_the_screens_changed() {
        let Some(daemon) = PrivateBus::start("mutter-ramps") else { return };
        let desktop = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
        let screens = Arc::new(Lock::new((7, vec![(linear(4), true), ([vec![], vec![], vec![]], false)])));
        let _serving = desktop.block_on(async {
            let bus = daemon.connect().await;
            assert!(!is_offered(&bus).await);
            bus.object_server().at(PATH, Screens(screens.clone())).await.unwrap();
            bus.request_name(SERVICE).await.unwrap();
            assert!(is_offered(&bus).await);
            bus
        });
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let bus = runtime.block_on(daemon.connect());
        let mut mutter = Mutter::on(runtime, bus);
        assert_eq!(mutter.changed(), Ok(true), "nothing was known of the screens");
        assert_eq!(mutter.changed(), Ok(false));
        let crtcs = mutter.crtcs(false).unwrap();
        assert_eq!(crtcs.into_iter().collect::<Vec<_>>(), [(0, Crtc { size: 4, lit: true }), (1, Crtc { size: 0, lit: false })]);
        // A screen was plugged in since: what was known is out of date.
        screens.lock().unwrap().0 = 8;
        mutter.set(0, &black(4)).unwrap();
        assert!(is_black(&screens.lock().unwrap().1[0].0));
        assert_eq!(mutter.changed(), Ok(true));
        let saved: Saved = [(0, linear(4)), (1, linear(4)), (9, linear(4))].into_iter().collect();
        assert!(put_back(&mut mutter, &saved, true));
        assert_eq!(mutter.read(0), Ok(linear(4)));
        assert!(screens.lock().unwrap().1[1].0[0].is_empty(), "a CRTC without ramps is left alone");
        // What somebody set since is kept.
        assert!(put_back(&mut mutter, &[(0, linear(4).map(|r| r.into_iter().rev().collect()))].into_iter().collect(), true));
        assert_eq!(mutter.read(0), Ok(linear(4)));
    }
}
