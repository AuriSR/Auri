//! The words of mathematics: what is said about going into a formula, the
//! settings of NVDA's Math panel, and the Turkish of the commands, all with
//! the words of NVDA's Turkish catalog where it has them.

use crate::settings::Words;
use crate::Language::{self, English, Turkish};

/// What is said about a formula besides its own words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MathMessage {
    /// Asked to go into something that is no formula.
    NotMath,
    /// Nothing here reads formulas.
    NotSupported,
    /// The formula could not be gone into.
    NotStarted,
    /// The formula could not be moved in.
    NotMoved,
}

/// The words for `message` in `language`.
pub fn math_text(language: Language, message: MathMessage) -> &'static str {
    use MathMessage::*;
    match (message, language) {
        (NotMath, English) => "Not math",
        (NotMath, Turkish) => "Matematik değil",
        (NotSupported, English) => "Math interaction not supported.",
        (NotSupported, Turkish) => "Matematiksel etkileşim desteklenmiyor.",
        (NotStarted, English) => "Error in starting navigation of math.",
        (NotStarted, Turkish) => "Matematik içeriği dolaşımının başlatılmasında hata oluştu.",
        (NotMoved, English) => "Error in navigating math",
        (NotMoved, Turkish) => "Matematik içeriğinde dolaşırken hata oluştu",
    }
}

const fn words(key: &'static str, english: &'static str, turkish: &'static str, description: &'static str) -> Words {
    Words { key, category: "formatting", label: (english, turkish), description }
}

#[rustfmt::skip]
pub(crate) const SETTINGS: &[Words] = &[
    words("math.language", "Language", "Dil", "Formüllerin hangi dilde söyleneceği. Otomatik: çevresindeki metnin dili; o dilde matematik sözleri yoksa (Türkçede yoktur) İngilizce."),
    words("math.speech_style", "Speech style", "Konuşma tarzı", "Formüllerin nasıl söze döküleceği: sınıfta okunduğu gibi (ClearSpeak) ya da daha kısa, bir bölümün nerede bittiği yalnızca belirsizse söylenerek (SimpleSpeak)."),
    words("math.speech_verbosity", "Speech verbosity", "Konuşma ayrıntı düzeyi", "Bir formül için ne kadar söz kullanılacağı."),
    words("math.navigation_mode", "Default navigation mode", "Varsayılan dolaşım kipi", "Okların bir formülde neye göre gideceği: birbirine ait bölümlere (Geliştirilmiş), kesir, kök gibileri dışında karakterlere (Basit) ya da her karaktere (Karakter)."),
    words("math.navigation_verbosity", "Navigation verbosity", "Dolaşım ayrıntı düzeyi", "Okların bir formülde gittiği yer için ne kadar söz söyleneceği."),
    words("math.auto_zoom_out", "Automatically zoom out of two-dimensional notation", "İki boyutlu simgelerden otomatik olarak çık", "Okların bir kesrin, kökün, üssün veya tablonun sonunda oradan kendiliğinden çıkıp çıkmayacağı; kapalıyken yalnızca Yukarı ok çıkarır."),
    words("math.copy_as", "Copy math as", "Matematiği şu şekilde panoya kopyala", "Control+C'nin formülde üzerinde olduğunuz bölümü ne olarak kopyalayacağı."),
    words("math.braille_code", "Braille output code", "Braille çıktı kodu", "Formüllerin hangi braille koduyla gösterileceği. Otomatik: Auri'nin dilinin konuşulduğu yerde kullanılan."),
];

/// The labels of what the settings can be: (setting, value, English, Turkish).
#[rustfmt::skip]
pub(crate) const CHOICES: &[(&str, &str, &str, &str)] = &[
    ("math.language", "auto", "Automatic", "Otomatik"),
    ("math.language", "de", "German", "Almanca"),
    ("math.language", "el", "Greek", "Yunanca"),
    ("math.language", "en", "English", "İngilizce"),
    ("math.language", "es", "Spanish", "İspanyolca"),
    ("math.language", "fi", "Finnish", "Fince"),
    ("math.language", "fr", "French", "Fransızca"),
    ("math.language", "hu", "Hungarian", "Macarca"),
    ("math.language", "id", "Indonesian", "Endonezce"),
    ("math.language", "nb", "Norwegian", "Norveççe"),
    ("math.language", "pl", "Polish", "Lehçe"),
    ("math.language", "pt", "Portuguese", "Portekizce"),
    ("math.language", "ru", "Russian", "Rusça"),
    ("math.language", "sv", "Swedish", "İsveççe"),
    ("math.language", "vi", "Vietnamese", "Vietnamca"),
    ("math.language", "zh", "Chinese", "Çince"),
    ("math.speech_verbosity", "Terse", "Terse", "Öz"),
    ("math.speech_verbosity", "Medium", "Medium", "Orta"),
    ("math.speech_verbosity", "Verbose", "Verbose", "Ayrıntılı"),
    ("math.navigation_verbosity", "Terse", "Terse", "Öz"),
    ("math.navigation_verbosity", "Medium", "Medium", "Orta"),
    ("math.navigation_verbosity", "Verbose", "Verbose", "Ayrıntılı"),
    ("math.speech_style", "ClearSpeak", "ClearSpeak", "ClearSpeak"),
    ("math.speech_style", "SimpleSpeak", "SimpleSpeak", "SimpleSpeak"),
    ("math.navigation_mode", "Enhanced", "Enhanced", "Geliştirilmiş"),
    ("math.navigation_mode", "Simple", "Simple", "Basit"),
    ("math.navigation_mode", "Character", "Character", "Karakter"),
    ("math.copy_as", "MathML", "MathML", "MathML"),
    ("math.copy_as", "LaTeX", "LaTeX", "LaTeX"),
    ("math.copy_as", "ASCIIMath", "ASCIIMath", "ASCIIMath"),
    ("math.copy_as", "Speech", "Speech", "Konuşma"),
    ("math.braille_code", "auto", "Automatic", "Otomatik"),
    ("math.braille_code", "Nemeth", "Nemeth", "Nemeth"),
    ("math.braille_code", "UEB", "UEB", "UEB"),
    ("math.braille_code", "ASCIIMath", "ASCIIMath", "ASCIIMath"),
    ("math.braille_code", "LaTeX", "LaTeX", "LaTeX"),
    ("math.braille_code", "CMU", "CMU", "CMU"),
    ("math.braille_code", "French", "French", "Fransızca"),
    ("math.braille_code", "Russian", "Russian", "Rusça"),
    ("math.braille_code", "Swedish", "Swedish", "İsveççe"),
    ("math.braille_code", "Vietnam", "Vietnamese", "Vietnamca"),
];

/// The Turkish names and descriptions of the commands.
#[rustfmt::skip]
pub(crate) const COMMANDS: &[(&str, &str, &str)] = &[
    ("math.interact", "Matematikle etkileşim", "Matematiksel içerikle etkileşime başlar"),
    ("math.previous", "Matematik: önceki ögeye git", "Matematikte önceki ögeye git."),
    ("math.next", "Matematik: sonraki ögeye git", "Matematikte sonraki ögeye git."),
    ("math.zoom-out", "Matematik: uzaklaştır", "Matematikte uzaklaştır."),
    ("math.zoom-in", "Matematik: yakınlaştır", "Matematikte yakınlaştır."),
    ("math.previous-cell", "Matematik: önceki tablo hücresine veya sayı basamağına git", "Matematikte önceki tablo hücresine veya sayı basamağına git."),
    ("math.next-cell", "Matematik: sonraki tablo hücresine veya sayı basamağına git", "Matematikte sonraki tablo hücresine veya sayı basamağına git."),
    ("math.cell-above", "Matematik: üstteki hücreye veya sayı basamağına git", "Matematikte üstteki hücreye veya sayı basamağına git."),
    ("math.cell-below", "Matematik: alttaki hücreye veya sayı basamağına git", "Matematikte alttaki hücreye veya sayı basamağına git."),
    ("math.read-previous", "Matematik: önceki ögeyi oku", "Matematikte önceki ögeyi oku."),
    ("math.read-next", "Matematik: sonraki ögeyi oku", "Matematikte sonraki ögeyi oku."),
    ("math.larger-parts", "Matematik: gezinme modunu daha büyük olarak değiştir", "Matematik gezinme modunu daha büyük olarak değiştir."),
    ("math.smaller-parts", "Matematik: gezinme modunu daha küçük olarak değiştir", "Matematik gezinme modunu daha küçük olarak değiştir."),
    ("math.describe-previous", "Matematik: önceki ögeyi betimle", "Matematikte önceki ögeyi betimle."),
    ("math.describe-next", "Matematik: sonraki ögeyi betimle", "Matematikte sonraki ögeyi betimle."),
    ("math.zoom-out-all", "Matematik: tamamen uzaklaştır", "Matematikte tamamen uzaklaştır."),
    ("math.zoom-in-all", "Matematik: tamamen yakınlaştır", "Matematikte tamamen yakınlaştır."),
    ("math.read-position", "Matematik: geçerli konumu bildir", "Matematikte geçerli konumu bildir."),
    ("math.read-full-position", "Matematik: genel konumu bildir", "Matematikte genel konumu bildir."),
    ("math.read-current", "Matematik: üzerinde bulunulan ögeyi oku", "Matematikte üzerinde bulunulan ögeyi oku."),
    ("math.read-cell", "Matematik: üzerinde bulunulan tablo hücresini oku", "Matematikte üzerinde bulunulan tablo hücresini oku."),
    ("math.read-or-describe", "Matematik: matematik konuşma kipini oku ve betimle arasında değiştir", "Matematik konuşma kipini oku ve betimle arasında değiştir."),
    ("math.describe-current", "Matematik: üzerinde bulunulan ögeyi betimle", "Matematikte üzerinde bulunulan ögeyi betimle."),
    ("math.start", "Matematik: ifadenin başına git", "Matematik ifadesinin başına git."),
    ("math.line-start", "Matematik: satırın başına git", "Matematikte satırın başına git."),
    ("math.column-start", "Matematik: sütunun başına git", "Matematikte sütunun başına git."),
    ("math.end", "Matematik: ifadenin sonuna git", "Matematik ifadesinin sonuna git."),
    ("math.line-end", "Matematik: satırın sonuna git", "Matematikte satırın sonuna git."),
    ("math.column-end", "Matematik: sütunun sonuna git", "Matematikte sütunun sonuna git."),
    ("math.back", "Matematik: son konuma geri git", "Matematikte son konuma geri git."),
    ("math.go-to-marker-0", "Matematik: 10. yer işaretine atla", "Matematikte 10. yer işaretine atla."),
    ("math.set-marker-0", "Matematik: 10. yer işaretini koy", "Matematikte 10. yer işaretini koy."),
    ("math.read-marker-0", "Matematik: 10. yer işaretini oku", "Matematikte 10. yer işaretini oku."),
    ("math.describe-marker-0", "Matematik: 10. yer işaretini betimle", "Matematikte 10. yer işaretini betimle."),
    ("math.go-to-marker-1", "Matematik: 1. yer işaretine atla", "Matematikte 1. yer işaretine atla."),
    ("math.set-marker-1", "Matematik: 1. yer işaretini koy", "Matematikte 1. yer işaretini koy."),
    ("math.read-marker-1", "Matematik: 1. yer işaretini oku", "Matematikte 1. yer işaretini oku."),
    ("math.describe-marker-1", "Matematik: 1. yer işaretini betimle", "Matematikte 1. yer işaretini betimle."),
    ("math.go-to-marker-2", "Matematik: 2. yer işaretine atla", "Matematikte 2. yer işaretine atla."),
    ("math.set-marker-2", "Matematik: 2. yer işaretini koy", "Matematikte 2. yer işaretini koy."),
    ("math.read-marker-2", "Matematik: 2. yer işaretini oku", "Matematikte 2. yer işaretini oku."),
    ("math.describe-marker-2", "Matematik: 2. yer işaretini betimle", "Matematikte 2. yer işaretini betimle."),
    ("math.go-to-marker-3", "Matematik: 3. yer işaretine atla", "Matematikte 3. yer işaretine atla."),
    ("math.set-marker-3", "Matematik: 3. yer işaretini koy", "Matematikte 3. yer işaretini koy."),
    ("math.read-marker-3", "Matematik: 3. yer işaretini oku", "Matematikte 3. yer işaretini oku."),
    ("math.describe-marker-3", "Matematik: 3. yer işaretini betimle", "Matematikte 3. yer işaretini betimle."),
    ("math.go-to-marker-4", "Matematik: 4. yer işaretine atla", "Matematikte 4. yer işaretine atla."),
    ("math.set-marker-4", "Matematik: 4. yer işaretini koy", "Matematikte 4. yer işaretini koy."),
    ("math.read-marker-4", "Matematik: 4. yer işaretini oku", "Matematikte 4. yer işaretini oku."),
    ("math.describe-marker-4", "Matematik: 4. yer işaretini betimle", "Matematikte 4. yer işaretini betimle."),
    ("math.go-to-marker-5", "Matematik: 5. yer işaretine atla", "Matematikte 5. yer işaretine atla."),
    ("math.set-marker-5", "Matematik: 5. yer işaretini koy", "Matematikte 5. yer işaretini koy."),
    ("math.read-marker-5", "Matematik: 5. yer işaretini oku", "Matematikte 5. yer işaretini oku."),
    ("math.describe-marker-5", "Matematik: 5. yer işaretini betimle", "Matematikte 5. yer işaretini betimle."),
    ("math.go-to-marker-6", "Matematik: 6. yer işaretine atla", "Matematikte 6. yer işaretine atla."),
    ("math.set-marker-6", "Matematik: 6. yer işaretini koy", "Matematikte 6. yer işaretini koy."),
    ("math.read-marker-6", "Matematik: 6. yer işaretini oku", "Matematikte 6. yer işaretini oku."),
    ("math.describe-marker-6", "Matematik: 6. yer işaretini betimle", "Matematikte 6. yer işaretini betimle."),
    ("math.go-to-marker-7", "Matematik: 7. yer işaretine atla", "Matematikte 7. yer işaretine atla."),
    ("math.set-marker-7", "Matematik: 7. yer işaretini koy", "Matematikte 7. yer işaretini koy."),
    ("math.read-marker-7", "Matematik: 7. yer işaretini oku", "Matematikte 7. yer işaretini oku."),
    ("math.describe-marker-7", "Matematik: 7. yer işaretini betimle", "Matematikte 7. yer işaretini betimle."),
    ("math.go-to-marker-8", "Matematik: 8. yer işaretine atla", "Matematikte 8. yer işaretine atla."),
    ("math.set-marker-8", "Matematik: 8. yer işaretini koy", "Matematikte 8. yer işaretini koy."),
    ("math.read-marker-8", "Matematik: 8. yer işaretini oku", "Matematikte 8. yer işaretini oku."),
    ("math.describe-marker-8", "Matematik: 8. yer işaretini betimle", "Matematikte 8. yer işaretini betimle."),
    ("math.go-to-marker-9", "Matematik: 9. yer işaretine atla", "Matematikte 9. yer işaretine atla."),
    ("math.set-marker-9", "Matematik: 9. yer işaretini koy", "Matematikte 9. yer işaretini koy."),
    ("math.read-marker-9", "Matematik: 9. yer işaretini oku", "Matematikte 9. yer işaretini oku."),
    ("math.describe-marker-9", "Matematik: 9. yer işaretini betimle", "Matematikte 9. yer işaretini betimle."),
    ("math.copy", "Matematik: dolaşım odağını panoya kopyala", "Dolaşım odağını panoya kopyala."),
    ("math.exit", "Matematik: matematiksel etkileşimden çık", "Matematiksel etkileşimden çık."),
];

#[cfg(test)]
mod tests {
    use crate::Language::Turkish;
    use crate::{choice_label, command_name, setting_group_name, setting_label};

    #[test]
    fn mathematics_has_nvdas_turkish_words() {
        assert_eq!(setting_label(Turkish, "math.speech_style"), "Konuşma tarzı");
        assert_eq!(setting_group_name(Turkish, "math.speech_style"), Some("Matematik"));
        assert_eq!(choice_label(Turkish, "math.navigation_mode", "Enhanced"), "Geliştirilmiş");
        assert_eq!(command_name(Turkish, "math.set-marker-0", ""), "Matematik: 10. yer işaretini koy");
    }
}
