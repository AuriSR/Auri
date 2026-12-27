//! The synthesizer's tables (`src/klatt/klatt_tables.c` of OpenEVV). They are IBM's data, as the languages are, and
//! not in this crate: `eloquence/build.sh` writes them into a file beside the language packs.

use std::io;
use std::path::Path;
use std::sync::OnceLock;

/// The file they are in, in the folder of the language packs.
pub const FILE: &str = "klatt.tables";
const MAGIC: &[u8; 8] = b"AURITAB\x01";

/// All of them; each has as many values as in the C source.
#[derive(Debug, PartialEq, Eq)]
pub struct Tables {
    /// `klatt_fxl2`: 2^(n/20), in units of 1/2^14.
    pub fxl2: [i16; 20],
    /// `klatt_tl_table`: the bandwidth of the tilt filter, by the tilt.
    pub tl_table: [i32; 42],
    /// `klatt_tilt8`: the filter's weights at 8000 Hz.
    pub tilt8: [i16; 168],
    /// `klatt_tilt11`: those at 11025 Hz.
    pub tilt11: [i16; 168],
    /// `klatt_flutter_sine`: a quarter of a sine wave.
    pub flutter_sine: Vec<i16>,
    /// `klatt_EX8`, `klatt_CO8`: how a resonator fades, by its bandwidth, and its cosine, by its frequency, at 8000 Hz.
    pub ex8: Vec<i16>,
    pub co8: Vec<i16>,
    /// `klatt_EX11`, `klatt_CO11`: those at 11025 Hz.
    pub ex11: Vec<i16>,
    pub co11: Vec<i16>,
}

static TABLES: OnceLock<Tables> = OnceLock::new();

/// The tables of `folder` read, once for the program.
pub fn load(folder: &Path) -> io::Result<()> {
    if TABLES.get().is_none() {
        let read = parsed(&std::fs::read(folder.join(FILE))?);
        let _ = TABLES.set(read.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, format!("{FILE} is damaged")))?);
    }
    Ok(())
}

/// The tables; [`load`] comes first.
pub fn tables() -> &'static Tables {
    TABLES.get().expect("the tables of the synthesizer were not loaded")
}

fn parsed(file: &[u8]) -> Option<Tables> {
    let mut rest = file.strip_prefix(MAGIC)?;
    let mut table = |size: usize| {
        let (count, after) = rest.split_first_chunk::<4>()?;
        let bytes = usize::try_from(u32::from_le_bytes(*count)).ok()?.checked_mul(size)?;
        let (values, after) = after.split_at_checked(bytes)?;
        rest = after;
        Some(values.to_vec())
    };
    let short = |bytes: Vec<u8>| bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect::<Vec<_>>();
    let long = |bytes: Vec<u8>| bytes.chunks_exact(4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect::<Vec<_>>();
    let read = Tables {
        fxl2: short(table(2)?).try_into().ok()?,
        tl_table: long(table(4)?).try_into().ok()?,
        tilt8: short(table(2)?).try_into().ok()?,
        tilt11: short(table(2)?).try_into().ok()?,
        flutter_sine: short(table(2)?),
        ex8: short(table(2)?),
        co8: short(table(2)?),
        ex11: short(table(2)?),
        co11: short(table(2)?),
    };
    // What the synthesizer reads of them, whatever it is asked to say.
    let resonators = |ex: &[i16], co: &[i16]| ex.len() >= super::rates::KLATT_EX_COUNT && co.len() >= super::rates::KLATT_CO_COUNT;
    (rest.is_empty() && !read.flutter_sine.is_empty() && resonators(&read.ex8, &read.co8) && resonators(&read.ex11, &read.co11)).then_some(read)
}
