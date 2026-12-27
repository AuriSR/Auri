//! The words of NVDA's toggles and reports that came with its global
//! commands: synthesizer settings, sleep mode, input help, the time and
//! date, symbol level, typing echo, progress bars, focus and caret
//! following, braille tethering, links' destinations, the battery, the
//! clipboard, the screen's review, characters' code points.

use super::*;

pub(super) fn text(language: Language, message: &Message<'_>) -> String {
    use Message::*;
    let fixed = |en: &str, tr: &str| match language {
        English => en.to_string(),
        Turkish => tr.to_string(),
    };
    match *message {
        SymbolLevel { level } => {
            let (en, tr) = match level {
                "none" => ("none", "hiçbiri"),
                "most" => ("most", "çoğu"),
                "all" => ("all", "tümü"),
                _ => ("some", "bazıları"),
            };
            match language {
                English => format!("Symbol level {en}"),
                Turkish => format!("İmla seslendirme düzeyi {tr}"),
            }
        }
        // NVDA's words for its toggleReportCLDR, and its Turkish catalog's.
        CldrReporting { on: true } => fixed("report CLDR characters on", "emojileri bildir"),
        CldrReporting { on: false } => fixed("report CLDR characters off", "emojileri bildirme"),
        DelayedDescriptions { on: true } => fixed("delayed character descriptions on", "gecikmeli karakter açıklamaları, açık"),
        DelayedDescriptions { on: false } => fixed("delayed character descriptions off", "gecikmeli karakter açıklamaları, kapalı"),
        // NVDA's toggles of its global commands, in the words of its Turkish
        // catalog. Auri echoes typing only in edit controls: NVDA's "Only in edit controls".
        TypedCharacters { on: true } => {
            fixed("Speak typed characters Only in edit controls", "Yazılan karakterleri seslendir, Sadece yazım alanlarında")
        }
        TypedCharacters { on: false } => fixed("Speak typed characters Off", "Yazılan karakterleri seslendir, Kapalı"),
        TypedWords { on: true } => fixed("Speak typed words Only in edit controls", "Yazılan sözcükleri seslendir, Sadece yazım alanlarında"),
        TypedWords { on: false } => fixed("Speak typed words Off", "Yazılan sözcükleri seslendir, Kapalı"),
        SpeakCommandKeys { on: true } => fixed("speak command keys on", "komut tuşlarını seslendir, açık"),
        SpeakCommandKeys { on: false } => fixed("speak command keys off", "komut tuşlarını seslendir, kapalı"),
        DynamicContent { on: true } => fixed("report dynamic content changes on", "dinamik içerik değişikliklerini bildir, açık"),
        DynamicContent { on: false } => fixed("report dynamic content changes off", "dinamik içerik değişikliklerini bildir, kapalı"),
        ProgressBarOutput { speak: false, beep: false } => fixed("No progress bar updates", "Aşama çubuğu güncellemelerini bildirme"),
        ProgressBarOutput { speak: true, beep: false } => fixed("Speak progress bar updates", "Aşama çubuğu güncellemelerini konuşarak bildir"),
        ProgressBarOutput { speak: false, beep: true } => fixed("Beep for progress bar updates", "Aşama çubuğu güncellemelerini bip sesiyle bildir"),
        ProgressBarOutput { speak: true, beep: true } => {
            fixed("Beep and speak progress bar updates", "Aşama çubuğu güncellemelerini bip sesiyle ve konuşarak bildir")
        }
        FollowCaret { on: true } => fixed("caret moves review cursor on", "düzenleme imleci inceleme imlecini taşır, açık"),
        FollowCaret { on: false } => fixed("caret moves review cursor off", "düzenleme imleci inceleme imlecini taşır, kapalı"),
        FollowFocus { on: true } => fixed("focus moves navigator object on", "odak nesne sunucusunu taşır, açık"),
        FollowFocus { on: false } => fixed("focus moves navigator object off", "odak nesne sunucusunu taşır, kapalı"),
        // NVDA's "Braille tethered %s" (NVDA+Control+T), in the words of its Turkish catalog.
        BrailleTethered { to: "focus" } => fixed("Braille tethered to focus", "Braille hareketi sistem odağı"),
        BrailleTethered { to: "review" } => fixed("Braille tethered to review", "Braille hareketi inceleme imleci"),
        BrailleTethered { .. } => fixed("Braille tethered automatically", "Braille hareketi otomatik olarak"),
        // Auri's own.
        OrcaAlongside { switch: None } => fixed("Orca is running too, so both will speak.", "Orca da çalışıyor, bu yüzden ikisi de konuşacak."),
        OrcaAlongside { switch: Some(switch) } => match language {
            English => format!("Orca is running too, so both will speak. If Orca was turned on with {switch}, press it again to turn it off."),
            Turkish => format!("Orca da çalışıyor, bu yüzden ikisi de konuşacak. Orca {switch} ile açıldıysa kapatmak için yeniden basın."),
        },
        // NVDA's report of a link's destination (NVDA+K), in the words of its Turkish catalog.
        NotALink => fixed("Not a link.", "Link değil."),
        LinkNoDestination => fixed("Link has no apparent destination", "Linkin yönlendirdiği belirli bir web adresi yok"),
        LinkDestinationUnavailable => fixed("Unable to get the destination of this link.", "Linkin yönlendirdiği adres alınamadı."),
        Graphic => fixed("Graphic", "Grafik"),
        LinkDestinationTitle { name } => match language {
            English => format!("Destination of: {name}"),
            Turkish => format!("{name} linkinin web adresi"),
        },
        // NVDA's power status (winAPI._powerTracking), in the words of its Turkish catalog.
        PowerUnknown => fixed("Unknown power status", "Güç durumu bilinmiyor"),
        NoSystemBattery => fixed("No system battery", "Pil yok"),
        PluggedIn => fixed("Plugged in", "Prize takılı"),
        Unplugged => fixed("Unplugged", "Şarj olmuyor"),
        BatteryLeft { hours: 0, minutes: 0 } => fixed("Less than 1 minute remaining", "1 dakikadan az kaldı"),
        BatteryLeft { hours, minutes } => {
            let hour_text = (hours > 0).then(|| match language {
                English => format!("{hours} {}", if hours == 1 { "hour" } else { "hours" }),
                Turkish => format!("{hours} saat"),
            });
            let minute_text = (minutes > 0).then(|| match language {
                English => format!("{minutes} {}", if minutes == 1 { "minute" } else { "minutes" }),
                Turkish => format!("{minutes} dakika"),
            });
            let joined = match (hour_text, minute_text) {
                (Some(h), Some(m)) => match language {
                    English => format!("{h} and {m}"),
                    Turkish => format!("{h} {m}"),
                },
                (Some(one), None) | (None, Some(one)) => one,
                (None, None) => String::new(),
            };
            match language {
                English => format!("{joined} remaining"),
                Turkish => format!("{joined} kaldı"),
            }
        }
        // NVDA's report of the clipboard (NVDA+C).
        NoClipboardText => fixed("There is no text on the clipboard", "Panoda metin yok"),
        ClipboardTooLong { length } => match language {
            English => {
                format!("The clipboard contains a large amount of text. It is {length} {} long", if length == 1 { "character" } else { "characters" })
            }
            Turkish => format!("Panoda uzun bir metin var. {length} karakter uzunluğunda"),
        },
        NothingToReview => fixed("Nothing to review", "Bakılacak bir şey yok"),
        ReviewPartial => fixed("Not all of the window could be read", "Pencerenin tamamı okunamadı"),
        ReviewCopied => fixed("Copied contents to clipboard.", "Panoya kopyalanmış içerikler."),
        ReviewAppended => fixed("Appended contents to clipboard.", "Panoya eklenmiş içerikler."),
        LocationUnchanged => fixed("Location unchanged", "Konum değişmedi"),
        Unicode { code } => match language {
            English => format!("Unicode {code}"),
            Turkish => format!("Unikod {code}"),
        },
        NoSynthSettings => fixed("No settings", "Ayar mevcut değil"),
        SleepMode { on: true } => fixed("Sleep mode on", "Uyku kipi açık"),
        InputHelp { on: true, gesture } => match language {
            English => format!("input help on. Press {gesture} again to turn it off."),
            Turkish => format!("girdi yardımı, açık. Kapatmak için {gesture} kısayoluna tekrar basın."),
        },
        InputHelp { on: false, .. } => fixed("input help off", "girdi yardımı, kapalı"),
        SleepMode { on: false } => fixed("Sleep mode off", "Uyku kipi kapalı"),
        // As Windows writes them, which is what NVDA says: in Turkish the
        // 24-hour clock and "21 Kasım 2026 Cumartesi" (tr-TR), in English
        // "2:05 PM" and "Saturday, November 21, 2026" (en-US).
        Time { hour, minute } => match language {
            English => {
                let half = if hour < 12 { "AM" } else { "PM" };
                let twelve = match hour % 12 {
                    0 => 12,
                    h => h,
                };
                format!("{twelve}:{minute:02} {half}")
            }
            Turkish => format!("{hour:02}:{minute:02}"),
        },
        Date { weekday, day, month, year } => {
            let i = |n: u8, len: usize| usize::from(n).min(len - 1);
            let weekdays_en = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
            let weekdays_tr = ["Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi", "Pazar"];
            let months_en =
                ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
            let months_tr = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
            let month = i(month.saturating_sub(1), 12);
            match language {
                English => format!("{}, {} {day}, {year}", weekdays_en[i(weekday, 7)], months_en[month]),
                Turkish => format!("{day} {} {year} {}", months_tr[month], weekdays_tr[i(weekday, 7)]),
            }
        }
        // As the settings window names the voice that is not set.
        DefaultVoice => fixed("Default", "Varsayılan"),
        // As the settings window names the variant that is not set.
        NoVariant => fixed("None", "Yok"),
        // NVDA's words for a boolean setting of the ring (synthSettingsRing).
        OnOff { on: true } => fixed("on", "açık"),
        OnOff { on: false } => fixed("off", "kapalı"),
        _ => String::new(),
    }
}
