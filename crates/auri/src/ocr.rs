//! NVDA's content recognition, with Tesseract for Windows' OCR: the screen is
//! captured where the object is ([`Screen`]: the X server's picture in
//! `ocr_x11.rs`, the desktop's in `wayland_screen.rs`), made grey and
//! larger (Tesseract reads small screen type badly; NVDA enlarges for its
//! OCR too), light text on a dark ground turned dark on light, and given to
//! the `tesseract` program, whose words and their places come back as TSV.
//!
//! Tesseract's data of a language comes with the system's packages
//! (`tesseract-data-eng`...), or from where `TESSDATA_PREFIX` says.

use auri_ax::Rect;
use auri_core::{Recognition, RecognitionError, RecognizedLine, RecognizedWord, Recognizer, ScreenArea};
use futures_util::future::BoxFuture;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

/// How long Tesseract may take with one picture.
const TIME: Duration = Duration::from_secs(60);

/// A part of the screen as it was captured.
pub(crate) struct Shot {
    pub grey: Grey,
    /// Where it is, in the coordinates of `area`.
    pub place: Rect,
    /// The area asked for, or what was taken in its place (see [`Recognition`]).
    pub area: ScreenArea,
    /// How many pixels of it stand for one of the screen's places (more than
    /// one where the desktop is drawn larger).
    pub density: f64,
}

/// Where pictures of the screen come from, and where a word is clicked.
pub(crate) trait Screen: Send + Sync {
    /// The part of `area` that is on the screen.
    fn taken(&self, area: ScreenArea) -> BoxFuture<'static, Result<Shot, RecognitionError>>;
    /// The left button clicked at a point of `area`.
    fn click(&self, area: ScreenArea, x: i32, y: i32) -> BoxFuture<'static, bool>;
}

/// Content recognition on the screen Auri runs on.
pub struct TesseractRecognizer {
    screen: Arc<dyn Screen>,
}

impl TesseractRecognizer {
    pub(crate) fn new(screen: Arc<dyn Screen>) -> TesseractRecognizer {
        TesseractRecognizer { screen }
    }
}

impl Recognizer for TesseractRecognizer {
    fn recognize(&self, area: ScreenArea, language: &str) -> BoxFuture<'static, Result<Recognition, RecognitionError>> {
        let (screen, language) = (self.screen.clone(), language.to_string());
        Box::pin(async move {
            if !valid_language(&language) {
                tracing::warn!(language, "not a language of Tesseract");
                return Err(RecognitionError::Failed);
            }
            let Shot { grey, place, area, density } = screen.taken(area).await?;
            let ready = tokio::task::spawn_blocking(move || {
                let scale = enlarged(&grey);
                (ground_light(larger(&grey, scale)), scale)
            });
            let Ok((picture, scale)) = ready.await else { return Err(RecognitionError::Failed) };
            let tsv = tesseract(&picture, &language, scale).await?;
            Ok(Recognition { lines: words(&tsv, place, scale as f64 * density), area })
        })
    }

    fn click(&self, area: ScreenArea, x: i32, y: i32) -> BoxFuture<'static, bool> {
        self.screen.click(area, x, y)
    }

    fn languages(&self) -> BoxFuture<'static, Vec<String>> {
        Box::pin(async {
            let listed = Command::new("tesseract").arg("--list-langs").stdin(Stdio::null()).stderr(Stdio::null()).kill_on_drop(true).output();
            match tokio::time::timeout(TIME, listed).await {
                Ok(Ok(out)) => languages(&String::from_utf8_lossy(&out.stdout)),
                _ => Vec::new(),
            }
        })
    }
}

/// Tesseract's code of a language, or several joined by `+`: nothing else
/// goes to its command line.
fn valid_language(code: &str) -> bool {
    !code.is_empty() && code.len() <= 64 && code.split('+').all(|l| !l.is_empty() && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
}

/// The languages `tesseract --list-langs` lists, but for its detection of
/// the script and the orientation, which is none.
fn languages(listed: &str) -> Vec<String> {
    listed.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("List of") && *l != "osd").map(String::from).collect()
}

/// A picture in grey, a byte a pixel, row by row.
pub(crate) struct Grey {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

/// How much larger a picture is made: Tesseract reads type some thirty pixels high best.
fn enlarged(grey: &Grey) -> usize {
    match grey.width * grey.height {
        0..=1_000_000 => 3,
        1_000_001..=4_000_000 => 2,
        _ => 1,
    }
}

/// How bright a colour is.
pub(crate) fn grey_of(colour: [u8; 3]) -> u8 {
    let [r, g, b] = colour.map(u32::from);
    ((r * 299 + g * 587 + b * 114) / 1000) as u8
}

/// The picture `scale` times as wide and as high, each new pixel between
/// the old ones it falls among (bilinear).
fn larger(grey: &Grey, scale: usize) -> Grey {
    if scale <= 1 || grey.width == 0 || grey.height == 0 {
        return Grey { width: grey.width, height: grey.height, pixels: grey.pixels.clone() };
    }
    let (width, height) = (grey.width * scale, grey.height * scale);
    let mut pixels = Vec::with_capacity(width * height);
    let at = |x: usize, y: usize| u32::from(grey.pixels[y.min(grey.height - 1) * grey.width + x.min(grey.width - 1)]);
    for y in 0..height {
        // Where the new pixel's middle is among the old ones, in 256ths.
        let fy = ((2 * y + 1) * 256 / (2 * scale)).saturating_sub(128);
        let (y0, wy) = (fy / 256, (fy % 256) as u32);
        for x in 0..width {
            let fx = ((2 * x + 1) * 256 / (2 * scale)).saturating_sub(128);
            let (x0, wx) = (fx / 256, (fx % 256) as u32);
            let top = at(x0, y0) * (256 - wx) + at(x0 + 1, y0) * wx;
            let bottom = at(x0, y0 + 1) * (256 - wx) + at(x0 + 1, y0 + 1) * wx;
            pixels.push(((top * (256 - wy) + bottom * wy) / 65536) as u8);
        }
    }
    Grey { width, height, pixels }
}

/// Light type on a dark ground turned dark on light, which Tesseract reads.
fn ground_light(mut grey: Grey) -> Grey {
    let total: u64 = grey.pixels.iter().map(|p| u64::from(*p)).sum();
    if !grey.pixels.is_empty() && total / (grey.pixels.len() as u64) < 128 {
        grey.pixels.iter_mut().for_each(|p| *p = 255 - *p);
    }
    grey
}

/// What Tesseract found in the picture, as TSV.
async fn tesseract(picture: &Grey, language: &str, scale: usize) -> Result<String, RecognitionError> {
    let mut pgm = format!("P5\n{} {}\n255\n", picture.width, picture.height).into_bytes();
    pgm.extend_from_slice(&picture.pixels);
    // A screen has some 96 dots an inch, enlarged as much as the picture.
    let dpi = (96 * scale).to_string();
    let child = Command::new("tesseract")
        // TSV asked for by its variables: the `tsv` configuration file is not
        // in every directory of Tesseract's data.
        .args(["stdin", "stdout", "-l", language, "--dpi", &dpi, "-c", "tessedit_create_tsv=1", "-c", "tessedit_create_txt=0"])
        // Its threads wait for one another more than they work: a window took 4.6 seconds with a thread for each
        // of 24 processors, and 2.8 with one.
        .env("OMP_THREAD_LIMIT", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            tracing::warn!("no tesseract program: OCR is not available");
            return Err(RecognitionError::NotInstalled);
        }
        Err(e) => {
            tracing::warn!(error = %e, "tesseract did not start");
            return Err(RecognitionError::Failed);
        }
    };
    let mut stdin = child.stdin.take().ok_or(RecognitionError::Failed)?;
    let run = async move {
        // Written beside the reading of its output: a large picture fills the pipe.
        let write = async move {
            let _ = stdin.write_all(&pgm).await;
            drop(stdin);
        };
        let (_, out) = tokio::join!(write, child.wait_with_output());
        out
    };
    let out = match tokio::time::timeout(TIME, run).await {
        Ok(Ok(out)) => out,
        Ok(Err(e)) => {
            tracing::warn!(error = %e, "tesseract failed");
            return Err(RecognitionError::Failed);
        }
        Err(_) => {
            tracing::warn!("tesseract took too long");
            return Err(RecognitionError::Failed);
        }
    };
    if !out.status.success() {
        let said = String::from_utf8_lossy(&out.stderr);
        tracing::warn!(language, error = %said.trim(), "tesseract failed");
        // Without the data of the language there is no OCR in it.
        return Err(if said.contains("Failed loading language") { RecognitionError::NoLanguage } else { RecognitionError::Failed });
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The words of Tesseract's TSV in their lines, placed in the coordinates
/// of the area: the picture was taken at `place`, `scale` times larger.
fn words(tsv: &str, place: Rect, scale: f64) -> Vec<RecognizedLine> {
    let mut lines: Vec<((u32, u32, u32, u32), RecognizedLine)> = Vec::new();
    for row in tsv.lines().skip(1) {
        let columns: Vec<&str> = row.split('\t').collect();
        let [level, page, block, paragraph, line, _word, left, top, width, height, _confidence, text] = columns[..] else { continue };
        let text = text.trim();
        if level != "5" || text.is_empty() {
            continue;
        }
        let number = |v: &str| v.parse::<u32>().unwrap_or(0);
        let pixels = |v: &str| (v.parse::<f64>().unwrap_or(0.0) / scale) as i32;
        let key = (number(page), number(block), number(paragraph), number(line));
        let rect =
            Rect::new(place.x + pixels(left), place.y + pixels(top), pixels(width).max(1), pixels(height).max(1));
        let word = RecognizedWord { text: text.to_string(), rect };
        match lines.last_mut() {
            Some((last, words)) if *last == key => words.push(word),
            _ => lines.push((key, vec![word])),
        }
    }
    rows(lines.into_iter().map(|(_, words)| words).collect())
}

/// The lines in the rows of the screen they are in, top to bottom, each
/// row left to right: Tesseract takes the parts of a window for blocks of
/// their own, and gives them in the order it found them (a row of buttons
/// would be lines apart, with the line under them between).
fn rows(mut lines: Vec<RecognizedLine>) -> Vec<RecognizedLine> {
    let span = |line: &RecognizedLine| {
        let top = line.iter().map(|w| w.rect.y).min().unwrap_or(0);
        (top, line.iter().map(|w| w.rect.y + w.rect.height).max().unwrap_or(top))
    };
    lines.retain(|line| !line.is_empty());
    lines.sort_by_key(|line| {
        let (top, bottom) = span(line);
        (top + bottom, line.first().map_or(0, |w| w.rect.x))
    });
    let mut rows: Vec<RecognizedLine> = Vec::new();
    for line in lines {
        let (top, bottom) = span(&line);
        // In the same row: they share at least half of the height of the lower one.
        let same_row = rows.last().is_some_and(|row| {
            let (row_top, row_bottom) = span(row);
            2 * (bottom.min(row_bottom) - top.max(row_top)) >= (bottom - top).min(row_bottom - row_top)
        });
        match rows.last_mut() {
            Some(row) if same_row => {
                row.extend(line);
                row.sort_by_key(|w| w.rect.x);
            }
            _ => rows.push(line),
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    const TSV: &str = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext
1\t1\t0\t0\t0\t0\t0\t0\t600\t300\t-1\t
4\t1\t1\t1\t1\t0\t30\t30\t300\t36\t-1\t
5\t1\t1\t1\t1\t1\t30\t30\t120\t36\t96.5\tSave
5\t1\t1\t1\t1\t2\t180\t30\t150\t36\t95.1\tfile
5\t1\t1\t1\t2\t1\t30\t90\t180\t36\t91.0\tCancel
5\t1\t1\t1\t2\t2\t240\t90\t30\t36\t20.0\t \n";

    #[test]
    fn the_words_of_tesseract_are_lines_on_the_screen() {
        let lines = words(TSV, Rect::new(100, 200, 200, 100), 3.0);
        let text: Vec<Vec<&str>> = lines.iter().map(|l| l.iter().map(|w| w.text.as_str()).collect()).collect();
        assert_eq!(text, [vec!["Save", "file"], vec!["Cancel"]]);
        assert_eq!(lines[0][1].rect, Rect::new(160, 210, 50, 12));
    }

    #[test]
    fn the_parts_of_a_row_are_one_line_and_the_rows_go_down() {
        let word = |text: &str, x: i32, y: i32, height: i32| RecognizedWord { text: text.into(), rect: Rect::new(x, y, 20, height) };
        // As Tesseract gave them for a row of buttons over a status line.
        let lines = vec![vec![word("Save", 21, 641, 7)], vec![word("Ready", 10, 663, 9)], vec![word("Cancel", 70, 639, 12), word("x", 124, 640, 9)]];
        let text: Vec<Vec<String>> = rows(lines).iter().map(|l| l.iter().map(|w| w.text.clone()).collect()).collect();
        assert_eq!(text, [vec!["Save", "Cancel", "x"], vec!["Ready"]]);
        // Lines of a paragraph, one under the other, stay apart.
        let paragraph = vec![vec![word("one", 0, 0, 10)], vec![word("two", 0, 12, 10)]];
        assert_eq!(rows(paragraph).len(), 2);
    }

    #[test]
    fn only_codes_of_languages_reach_tesseract() {
        assert!(valid_language("eng") && valid_language("eng+tur") && valid_language("chi_sim"));
        assert!(!valid_language("") && !valid_language("-l") && !valid_language("eng+") && !valid_language("../x"));
    }

    #[test]
    fn the_languages_listed_are_those_but_the_detection() {
        let listed = "List of available languages in \"/usr/share/tessdata/\" (3):\neng\nosd\ntur\n";
        assert_eq!(languages(listed), ["eng", "tur"]);
    }

    #[test]
    fn a_colour_is_as_bright_as_it_looks() {
        assert_eq!([[255, 255, 255], [0, 0, 0], [0, 255, 0], [0, 0, 255]].map(grey_of), [255, 0, 149, 29]);
    }

    #[test]
    fn a_picture_made_larger_keeps_its_shades_and_a_dark_ground_is_made_light() {
        let grey = Grey { width: 2, height: 1, pixels: vec![0, 255] };
        let big = larger(&grey, 2);
        assert_eq!((big.width, big.height), (4, 2));
        assert_eq!(big.pixels[0], 0);
        assert_eq!(big.pixels[3], 255);
        assert!(big.pixels[1] > 0 && big.pixels[1] < big.pixels[2]);
        let dark = ground_light(Grey { width: 2, height: 1, pixels: vec![10, 20] });
        assert_eq!(dark.pixels, [245, 235]);
    }
}
