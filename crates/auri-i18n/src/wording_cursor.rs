//! The words of the messages of NVDA's review cursor that came with its
//! start marker, its simple review mode and its reports of locations: in
//! NVDA's words, the Turkish of its catalog. And those of the clicks made
//! where the cursor is.

use super::*;

pub(super) fn text(language: Language, message: &Message<'_>) -> String {
    use Message::*;
    let fixed = |en: &str, tr: &str| match language {
        English => en.to_string(),
        Turkish => tr.to_string(),
    };
    match *message {
        LeftClick => fixed("Left click", "Sol tık"),
        RightClick => fixed("Right click", "Sağ tık"),
        PointerUnavailable => fixed("The pointer cannot be used here", "İşaretçi burada kullanılamıyor"),
        StartMarked => fixed("Start marked", "Başlangıç işareti"),
        NoStartMarker => fixed("No start marker set", "Başlangıç işareti konmadı"),
        PressTwiceToCopy => fixed("Press twice to copy or reset the start marker", "Kopyalamak ya da başlangıç işaretini sıfırlamak için iki kez basın"),
        NoTextToCopy => fixed("No text to copy", "Kopyalanabilir metin yok"),
        CannotSelectText => fixed("Can't select text, press twice to copy", "Metin seçilemiyor, kopyalamak için iki kez basın"),
        SimpleReviewMode { on: true } => fixed("Simple review mode on", "Basit İnceleme kipi açık"),
        SimpleReviewMode { on: false } => fixed("Simple review mode off", "Basit İnceleme kipi kapalı"),
        NoLocation => fixed("No location information", "Konum bilgisi mevcut değil"),
        ObjectEdges { left, top, width, height } => match language {
            English => format!(
                "Object edges positioned {left} percent from left edge of screen, {top} percent from top edge of screen, width is {width} percent of screen, height is {height} percent of screen"
            ),
            Turkish => format!(
                "Nesne kenarları ekranın sol kenarından yüzde {left} uzaklıkta, ekranın üst kenarından yüzde {top} uzaklıkta, genişlik ekranın yüzde {width} oranında, yükseklik ekranın {height} oranında"
            ),
        },
        TextLocation { percent, x, y } => match language {
            English => format!("{percent}%, at {x}, {y}"),
            Turkish => format!("%{percent}, {x}, {y} konumunda"),
        },
        TextPercent { percent } => match language {
            English => format!("{percent}%"),
            Turkish => format!("%{percent}"),
        },
        // NVDA's ui.reportTextCopiedToClipboard: a long text by its length.
        CopiedText { text } => {
            let count = text.chars().count();
            let said = if count < 1024 { text.to_string() } else { super::characters(language, count as i32) };
            match language {
                English => format!("Copied to clipboard: {said}"),
                Turkish => format!("Panoya kopyalandı: {said}"),
            }
        }
        UnableToCopy => fixed("Unable to copy", "Kopyalanamıyor"),
        // The Auri Cursor (NVDA's review cursor): the words of NVDA's Turkish catalog, Orca's where NVDA has none.
        ReviewNotIn => fixed("Nothing was read with the Auri cursor.", "Auri imleciyle bir şey okunmadı."),
        WhiteSpace => fixed("white space", "beyaz boşluk"),
        Top => fixed("Top", "Üst"),
        Left => fixed("Left", "Sol"),
        Right => fixed("Right", "Sağ"),
        ReviewMode { mode } => {
            let (en, tr) = match mode {
                "document" => ("Document review", "Belge incelemesi"),
                "screen" => ("Screen review", "Ekran incelemesi"),
                _ => ("Object review", "Nesne incelemesi"),
            };
            fixed(en, tr)
        }
        NoNextReviewMode => fixed("No next review mode", "İleride bir inceleme kipi bulunmuyor"),
        NoPreviousReviewMode => fixed("No previous review mode", "Geride inceleme kipi yok"),
        MoveToFocus => fixed("Move to focus", "Odağa git"),
        MoveToPointer => fixed("Move navigator object to mouse", "Nesne sunucusunu fare konumuna taşı"),
        // NVDA's object navigation, in the words of its Turkish catalog.
        NoContainingObject => fixed("No containing object", "Üst nesne yok"),
        NoObjectsInside => fixed("No objects inside", "Alt nesne yok"),
        NoNextObject => fixed("No next", "İleride nesne yok"),
        NoPreviousObject => fixed("No previous", "Geride nesne yok"),
        NoNavigatorObject => fixed("No navigator object", "Nesne sunucusu yok"),
        Activate => fixed("Activate", "Etkinleştir"),
        NoAction => fixed("No action", "İşlem yok"),
        CopiedToClipboard => fixed("Copied to clipboard", "Panoya kopyalandı"),
        _ => String::new(),
    }
}
