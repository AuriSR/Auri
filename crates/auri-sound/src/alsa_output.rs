//! The audio output through the ALSA library. Its default device is the
//! desktop's audio server where one runs (PipeWire, PulseAudio), which
//! follows the user's choice of speakers or headphones by itself; a sound
//! card of its own otherwise.

use crate::output::Device;
use alsa::pcm::{Access, Format, HwParams, State, PCM};
use alsa::{Direction, ValueOr};
use std::sync::{Mutex, PoisonError};

/// The device opened.
const NAME: &str = "default";
/// The rate asked for; the device may choose another, and the sounds are made for that.
const RATE: u32 = 48_000;
/// What the output holds at most, in microseconds: a cue starts at most this late after another.
const BUFFER_US: u32 = 40_000;
/// What it takes at a time, in microseconds.
const PERIOD_US: u32 = 10_000;

/// The output the user chose, by its name in PipeWire (`None`: the
/// default), and how often that changed: what was opened before the last
/// change is let go of.
static CHOSEN: Mutex<(Option<String>, u64)> = Mutex::new((None, 0));

fn chosen() -> (Option<String>, u64) {
    CHOSEN.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Play through the output `name` from now on (`None`: the default).
pub fn choose(name: Option<&str>) {
    let mut chosen = CHOSEN.lock().unwrap_or_else(PoisonError::into_inner);
    let name = name.map(str::trim).filter(|n| !n.is_empty());
    if chosen.0.as_deref() != name {
        *chosen = (name.map(str::to_string), chosen.1 + 1);
    }
}

/// The device of the ALSA library that plays through the PipeWire node `node`.
fn through(node: &str) -> String {
    let quoted: String = node.chars().flat_map(|c| matches!(c, '\'' | '\\').then_some('\\').into_iter().chain([c])).collect();
    format!("pipewire:NODE='{quoted}'")
}

pub struct Alsa {
    pcm: PCM,
    /// The device, as it was opened.
    name: String,
    /// The count of changes of the output chosen when it was opened.
    chosen: u64,
    rate: u32,
    channels: usize,
    /// The samples of one write, as the device takes them.
    frames: Vec<i16>,
}

/// Open the output that is chosen, or the default device where none is, or
/// where that one cannot be opened (NVDA does the same). What the ALSA library says on the way, which
/// it would write to the standard error output at every attempt (a computer
/// without a sound card: eight lines every few seconds), is kept instead,
/// and its last line given with the reason.
pub fn open() -> Result<Box<dyn Device>, String> {
    let said = quiet();
    let (wanted, count) = chosen();
    if let Some(node) = wanted {
        match Alsa::open(&through(&node), count) {
            Ok(a) => return Ok(Box::new(a)),
            Err(e) => tracing::warn!(error = %e, output = node, "the audio output chosen cannot be opened: the default one is used"),
        }
    }
    Alsa::open(NAME, count).map(|a| Box::new(a) as Box<dyn Device>).map_err(|e| {
        let said = said.map(|s| s.borrow().to_string()).unwrap_or_default();
        match said.lines().map(str::trim).rfind(|l| !l.is_empty()) {
            Some(last) => format!("{e}: {last}"),
            None => e.to_string(),
        }
    })
}

/// From now on, what the ALSA library says on this thread is kept in a new
/// buffer rather than written out; the old buffer is let go of.
fn quiet() -> Option<std::rc::Rc<std::cell::RefCell<alsa::Output>>> {
    alsa::Output::local_error_handler().ok()
}

impl Alsa {
    fn open(name: &str, chosen: u64) -> alsa::Result<Alsa> {
        let pcm = PCM::new(name, Direction::Playback, false)?;
        {
            let hw = HwParams::any(&pcm)?;
            hw.set_access(Access::RWInterleaved)?;
            hw.set_format(Format::s16())?;
            hw.set_channels_near(2)?;
            hw.set_rate_near(RATE, ValueOr::Nearest)?;
            hw.set_buffer_time_near(BUFFER_US, ValueOr::Nearest)?;
            hw.set_period_time_near(PERIOD_US, ValueOr::Nearest)?;
            pcm.hw_params(&hw)?;
        }
        let (rate, channels, period) = {
            let hw = pcm.hw_params_current()?;
            (hw.get_rate()?, hw.get_channels()?, hw.get_period_size()?)
        };
        {
            // Playing starts with the first period written, not when the
            // output is full: a cue is often shorter than what it holds.
            let sw = pcm.sw_params_current()?;
            sw.set_start_threshold(period)?;
            sw.set_avail_min(period)?;
            pcm.sw_params(&sw)?;
        }
        Ok(Alsa { pcm, name: name.to_string(), chosen, rate, channels: channels.max(1) as usize, frames: Vec::new() })
    }
}

impl Device for Alsa {
    fn rate(&self) -> u32 {
        self.rate
    }

    fn write(&mut self, samples: &[f32]) -> Result<(), String> {
        self.frames.clear();
        for s in samples {
            let value = (s.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
            self.frames.extend(std::iter::repeat_n(value, self.channels));
        }
        let io = self.pcm.io_i16().map_err(|e| e.to_string())?;
        let mut done = 0;
        while done < samples.len() {
            match io.writei(&self.frames[done * self.channels..]) {
                Ok(n) => done += n,
                // Run dry since the last cue, or suspended with the
                // computer: started again. Anything else: the device is gone.
                Err(e) => self.pcm.try_recover(e, true).map_err(|_| e.to_string())?,
            }
        }
        Ok(())
    }

    fn rest(&mut self) {
        // What was written has been heard by now; ready for the next write.
        let _ = self.pcm.drop();
        let _ = self.pcm.prepare();
        // What the library said while it played is not kept for ever.
        quiet();
    }

    fn present(&mut self) -> bool {
        self.pcm.state_raw() != State::Disconnected as i32 && self.chosen == chosen().1
    }

    fn describe(&self) -> String {
        format!("{}, {} Hz, {} channels", self.name, self.rate, self.channels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_an_output_is_one_argument_of_the_device_whatever_it_holds() {
        assert_eq!(through("alsa_output.usb-KT_Audio-00.analog-stereo"), "pipewire:NODE='alsa_output.usb-KT_Audio-00.analog-stereo'");
        assert_eq!(through("a,b='c\\"), "pipewire:NODE='a,b=\\'c\\\\'");
    }

    #[test]
    fn another_output_chosen_makes_what_is_open_be_opened_anew_and_the_same_one_does_not() {
        let before = chosen().1;
        choose(Some("speakers"));
        assert_eq!(chosen(), (Some("speakers".into()), before + 1));
        choose(Some(" speakers "));
        assert_eq!(chosen().1, before + 1);
        choose(Some(""));
        assert_eq!(chosen(), (None, before + 2));
    }
}
