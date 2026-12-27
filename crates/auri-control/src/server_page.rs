//! Pages of the output log cut to what one message may hold.

use auri_protocol::{OutputEntry, OutputPage, MAX_LINE};

/// Room kept on a line for what surrounds the entries of a page.
pub(super) const PAGE_ENVELOPE: usize = 1024;

/// How many bytes an entry takes on the line.
fn wire_size(entry: &OutputEntry) -> usize {
    serde_json::to_string(entry).map_or(usize::MAX, |s| s.len() + 1)
}

/// Cut the text of an entry until the entry takes at most `budget` bytes on
/// the line, and mark the cut. Entries that fit are left alone.
pub(super) fn shorten(entry: &mut OutputEntry, budget: usize) {
    let mut keep = entry.text.chars().count();
    while wire_size(entry) > budget && keep > 0 {
        // Escaping can make a text several times longer on the line than it is: halve until it fits.
        keep /= 2;
        entry.text = entry.text.chars().take(keep).chain(std::iter::once('…')).collect();
    }
}

/// Cut a page down to what one line may hold: neither side accepts a longer
/// message. What does not fit stays for the next request, and `more` says so.
/// A page is never left empty for lack of room: an entry too long for a line
/// by itself is shortened.
pub(super) fn fit(mut page: OutputPage) -> OutputPage {
    let budget = MAX_LINE - PAGE_ENVELOPE;
    let (mut used, mut keep) = (0usize, 0usize);
    for entry in page.entries.iter_mut() {
        if keep == 0 {
            shorten(entry, budget);
        }
        let size = wire_size(entry);
        if used.saturating_add(size) > budget {
            break;
        }
        used += size;
        keep += 1;
    }
    if keep < page.entries.len() {
        page.entries.truncate(keep);
        page.more = true;
    }
    page
}
