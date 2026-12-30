//! The gamma ramps of an X server's CRTCs, through RandR, for the Screen Curtain.

use super::screen_curtain_ramps::{Crtc, Display, Problem, Ramps};
use std::collections::BTreeMap;
use x11rb::connection::{Connection, RequestConnection};
use x11rb::errors::ReplyError;
use x11rb::protocol::randr::{self, ConnectionExt as _, NotifyMask};
use x11rb::protocol::xproto::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

pub struct X11 {
    conn: RustConnection,
    roots: Vec<u32>,
    sizes: BTreeMap<u32, usize>,
    /// Its changes were asked for.
    told: bool,
}

impl From<ReplyError> for Problem {
    fn from(e: ReplyError) -> Problem {
        match e {
            ReplyError::X11Error(_) => Problem::Refused,
            e => Problem::Lost(format!("the connection to the X server closed: {e}")),
        }
    }
}

impl X11 {
    pub fn connect(display: &str) -> Result<X11, String> {
        let (conn, _) = x11rb::connect(Some(display)).map_err(|e| format!("cannot connect to the X display {display}: {e}"))?;
        if !matches!(conn.extension_information(randr::X11_EXTENSION_NAME), Ok(Some(_))) {
            return Err("the X server has no RandR extension, through which the screen is made black".into());
        }
        let v = conn.randr_query_version(1, 3).map_err(ReplyError::from).and_then(|v| v.reply()).map_err(|e| e.to_string())?;
        if (v.major_version, v.minor_version) < (1, 3) {
            return Err(format!("RandR {}.{} has no gamma ramps of a CRTC (1.3 has)", v.major_version, v.minor_version));
        }
        let roots = conn.setup().roots.iter().map(|s| s.root).collect();
        Ok(X11 { conn, roots, sizes: BTreeMap::new(), told: false })
    }
}

impl Display for X11 {
    fn crtcs(&mut self, anew: bool) -> Result<BTreeMap<u32, Crtc>, String> {
        let mut found = BTreeMap::new();
        for root in &self.roots {
            let current = self.conn.randr_get_screen_resources_current(*root).map_err(ReplyError::from).and_then(|c| c.reply());
            let (list, timestamp) = match current {
                Ok(r) if !r.crtcs.is_empty() || self.told => (r.crtcs, r.config_timestamp),
                _ => {
                    let r =
                        self.conn.randr_get_screen_resources(*root).map_err(ReplyError::from).and_then(|c| c.reply()).map_err(|e| e.to_string())?;
                    (r.crtcs, r.config_timestamp)
                }
            };
            found.extend(list.into_iter().map(|crtc| (crtc, timestamp)));
        }
        if anew {
            self.sizes.clear();
        }
        let mut crtcs = BTreeMap::new();
        for (crtc, timestamp) in found {
            let size = match self.sizes.get(&crtc) {
                Some(size) => *size,
                None => {
                    let size = self.conn.randr_get_crtc_gamma_size(crtc).map_err(ReplyError::from).and_then(|c| c.reply());
                    usize::from(size.map_err(|e| e.to_string())?.size)
                }
            };
            self.sizes.insert(crtc, size);
            let info = self.conn.randr_get_crtc_info(crtc, timestamp).map_err(ReplyError::from).and_then(|c| c.reply());
            crtcs.insert(crtc, Crtc { size, lit: info.is_ok_and(|i| i.mode != 0) });
        }
        self.sizes.retain(|crtc, _| crtcs.contains_key(crtc));
        Ok(crtcs)
    }

    fn read(&mut self, crtc: u32) -> Result<Ramps, Problem> {
        let reply = self.conn.randr_get_crtc_gamma(crtc).map_err(ReplyError::from)?.reply()?;
        Ok([reply.red, reply.green, reply.blue])
    }

    fn set(&mut self, crtc: u32, ramps: &Ramps) -> Result<(), Problem> {
        Ok(self.conn.randr_set_crtc_gamma(crtc, &ramps[0], &ramps[1], &ramps[2]).map_err(ReplyError::from)?.check()?)
    }

    fn changed(&mut self) -> Result<bool, String> {
        let closed = |e: &dyn std::fmt::Display| format!("the connection to the X server closed: {e}");
        if !self.told {
            let mask = NotifyMask::SCREEN_CHANGE | NotifyMask::CRTC_CHANGE | NotifyMask::OUTPUT_CHANGE;
            for root in &self.roots {
                self.conn.randr_select_input(*root, mask).map_err(|e| closed(&e))?;
            }
            self.conn.get_input_focus().map_err(ReplyError::from).and_then(|c| c.reply()).map_err(|e| closed(&e))?;
            self.told = true;
            return Ok(true);
        }
        let mut changed = false;
        while self.conn.poll_for_event().map_err(|e| closed(&e))?.is_some() {
            changed = true;
        }
        Ok(changed)
    }
}
