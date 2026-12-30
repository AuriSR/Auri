<a id="Speech"></a>

# Konuşma

Bu bölüm Auri'nin nasıl konuştuğuyla ilgilidir: sentezleyici ve ses, çalışırken değiştirebileceğiniz ayarlar, noktalama işaretleri, semboller ve sözlükler, ve konuşma görüntüleyici. Ayarlar, ayarlar penceresinin [Konuşma](settings.md#settings-speech) kategorisindedir; açmak için Auri+kontrol+V tuşlarına basın.

<a id="Synthesizers"></a>

## Sentezleyiciler

[Sentezleyici](settings.md#speech.synthesizer) ayarı neyin konuşacağını seçer:

* Varsayılan olan Speech Dispatcher: Linux masaüstünün konuşma sunucusu. eSpeak NG gibi çıkış modüllerinden biriyle konuşur. Modülü [Çıkış modülü](settings.md#speech.module) ayarıyla seçebilirsiniz; Varsayılan, seçimi konuşma sunucusuna bırakır.
* eSpeak NG: Auri, NVDA'nın kendi içindeki eSpeak NG ile yaptığı gibi, konuşma sunucusu olmadan doğrudan eSpeak NG ile konuşur. Çabuk başlar ve konuşmanın tam olarak nerede olduğunu bildirir; böylece hepsini oku konuşmayı yakından izler.
* [Eloquence](#Eloquence): birçok ekran okuyucu kullanıcısının tanıdığı sesler, on dilde; bunun için de konuşma sunucusu gerekmez. Bir tuşa neredeyse anında karşılık verir.

Her sentezleyici kendi sesini, konuşucusunu, hızını, hız artırıcısını, ses perdesini, tonlamasını ve ses seviyesini saklar: birine geri döndüğünüzde onu bıraktığınız gibi konuşur. Speech Dispatcher'ı ya da eSpeak NG'yi ilk kez seçtiğinizde öbürünün ses ayarlarını devralır, çünkü ikisinde de eSpeak NG'nin sesleri aynı adlarla bulunur. Eloquence kendi varsayılanlarıyla başlar.

<a id="Eloquence"></a>

## Eloquence

Eloquence Auri ile gelir ve kurulacak bir şey yoktur: Auri+kontrol+S tuşlarına basıp Eloquence'ı seçin.

[Ses](settings.md#speech.voice) dildir: ABD ve Britanya İngilizcesi, İspanya ve Latin Amerika İspanyolcası, Fransızca, Kanada Fransızcası, Almanca, İtalyanca, Brezilya Portekizcesi ve Fince. [Konuşucu](settings.md#speech.variant) konuşan kişidir: Reed, Shelley, Bobby, Rocko, Glen, Sandy, Grandma ya da Grandpa. Ses seçilmemişse Reed, Eloquence'ta varsa Auri'nin dilini, yoksa ABD İngilizcesini konuşur. Konuşma dilini otomatik değiştirme açıkken öbür dilleri de aynı konuşucu okur.

Eloquence Türkçe konuşmaz. İngilizce sesler Türkçe sözcüklerdeki ç, ö ve ü harflerini İngilizcenin elverdiği kadar Türkçeye yakın okur.

Auri'yi kendiniz derlediyseniz ve Eloquence listede yoksa dilleri derlenmemiştir: kaynak klasöründe `eloquence/build.sh` komutunu çalıştırın. Auri onları kendi programlarının yanında ve `~/.local/share/auri/eloquence` klasöründe arar.

Sentezleyici Eloquence iken Konuşma ayarlarında şunlar da bulunur:

* [Baş büyüklüğü](settings.md#speech.head_size), [Pürüzlülük](settings.md#speech.roughness) ve [Nefeslilik](settings.md#speech.breathiness): sesin nasıl duyulacağı, -100 ile 100 arası. 0, sesi olduğu gibi bırakır.
* [Kısaltmaların açılımını söyle](settings.md#speech.expand_abbreviations): "Dr." kısaltmasını "doctor" diye okur. Varsayılan olarak kapalıdır.
* [Söz öbeklerini tahmin et](settings.md#speech.phrase_prediction): uzun bir cümlenin söz öbekleri arasında duraklar. Varsayılan olarak kapalıdır.
* [Duraklamaları kısalt](settings.md#speech.shorten_pauses): Hiçbir zaman, varsayılan olan Yalnızca metnin sonunda ya da noktalama işaretlerindeki duraklamaları da kısaltan Her zaman.
* [Ters tırnakla başlayan ses komutlarına izin ver](settings.md#speech.voice_tags): bir metindeki Eloquence komutlarını, örneğin hızı değiştiren `` `vs80 `` komutunu uygular. Varsayılan olarak kapalıdır, çünkü açıkken herhangi bir metin Auri'nin konuşmasını değiştirebilir.
* [Örnekleme hızı](settings.md#speech.sample_rate): varsayılan olan 11,025 kHz Eloquence'ın kendi hızıdır. Daha yükseğinde sesler aynı duyulur.

Eloquence'ın kendi sözlüklerini kullanabilirsiniz. Onları Auri'nin konfigürasyon dosyasının yanındaki `dictionaries/eloquence` klasörüne, Eloquence kullanıcılarının verdiği adlarla koyun: ABD İngilizcesinin bütün sözcükleri için `enumain.dic`, sözcük kökleri için `enuroot.dic`, kısaltmaları için `enuabbr.dic`. Öbür dillerin dosya adları `eng` (Britanya İngilizcesi), `esp`, `esm`, `fra`, `frc`, `deu`, `ita`, `ptb` ve `fin` ile başlar. Değişen bir dosya sonraki sözcüklerden başlayarak kullanılır. Auri'nin kendi [konuşma sözlükleri](#SpeechDictionaries) her sentezleyicide olduğu gibi Eloquence'ta da çalışır.

<a id="SelectSynthesizer"></a>

## Sentezleyici Seçmek

Sentezleyici seçin iletişim kutusunu açmak için herhangi bir yerde Auri+kontrol+S tuşlarına basın. [Konuşma ayarlarında](settings.md#settings-speech) sentezleyicinin yanındaki Değiştir... düğmesi de onu açar. İletişim kutusunda şunlar vardır:

* Sentezleyici: bu bilgisayardaki sentezleyiciler. Odak buradadır; yukarı ve aşağı ok tuşlarıyla birini seçin.
* Çıkış modülü: yalnızca Speech Dispatcher'da, onun konuştuğu modül.
* [Ses çıkış cihazı](settings.md#speech.output_device): Auri'nin kendi sentezleyicilerinin ve seslerinin çalındığı çıkış, örneğin kulaklığınız. Varsayılan, masaüstünün kullandığı çıkıştır. Speech Dispatcher kendi çıkışını kullanır.
* [Ses zayıflaması modu](settings.md#speech.audio_ducking): Auri konuşurken diğer programların sesinin kısılıp kısılmayacağı.
* Tamam ya da enter hemen o sentezleyiciye geçer: iletişim kutusu kapanırken Auri artık onunla konuşur. İptal ya da escape hiçbir şeyi değiştirmez.

Sentezleyici yüklenemezse önceki konuşmayı sürdürür, Auri bir iletide örneğin "eSpeak NG Sentezleyicisi yüklenemiyor." der ve hiçbir şey değişmez. İletiyi kapatmak için enter'a basın; başka bir sentezleyici seçebilmeniz için iletişim kutusu açık kalır.

<a id="VoiceSettings"></a>

## Ses ve Konuşma Ayarları

Sesi şu ayarlar değiştirir:

* [Ses](settings.md#speech.voice): sentezleyicinin seslerinden biri. Varsayılan, sesi dile göre konuşma sunucusunun seçmesine bırakır.
* [Konuşucu](settings.md#speech.variant): sentezleyicinin seslerinin eSpeak NG'deki ve Eloquence'taki gibi konuşucuları varsa, hangi konuşucuyla konuşulacağı. Yok, sesi olduğu gibi konuşturur. Konuşucu için bir ses seçilmiş olmalıdır.
* [Dil](settings.md#speech.language): konuşma dili, örneğin `en` ya da `tr`. Boş bırakılırsa ve ses de seçilmemişse Auri'nin kendi dili konuşulur; bu dil İngilizceyse konuşma sunucusu seçer.
* [Hız](settings.md#speech.rate): Auri'nin ne kadar hızlı konuşacağı, -100 (en yavaş) ile 100 (en hızlı) arası. Varsayılanı 0'dır.
* [Hız artırıcı](settings.md#speech.rate_boost): konuşmayı en yüksek hızın ötesinde hızlandırır; Auri'nin kendi eSpeak NG'siyle üç kata, Eloquence'la 1,6 kata kadar. Varsayılan olarak kapalıdır.
* [Ses Perdesi](settings.md#speech.pitch): -100 (en kalın) ile 100 (en ince) arası. Varsayılanı 0'dır.
* [Tonlama](settings.md#speech.inflection): Auri konuşurken sesin perdesinin ne kadar inip çıkacağı, 0 (düz) ile 100 arası. Varsayılanı 75'tir.
* [Ses seviyesi](settings.md#speech.volume): -100 (en kısık) ile 100 (en yüksek) arası. Varsayılanı 100'dür.

Hız artırıcı ve tonlama yalnızca sentezleyici eSpeak NG ya da Eloquence iken gösterilir. Speech Dispatcher'ın çıkış modüllerinde hız artırıcı ve tonlama yoktur.

<a id="SpeechSettingsRing"></a>

## Sentezleyici Ayar Zinciri

En sık kullanılan konuşma ayarlarını ayarlar penceresini açmadan her yerden değiştirmek için sentezleyici ayar zincirini kullanın.

| Ad | Tuş | Açıklama |
|---|---|---|
| Sonraki sentezleyici ayarı | Auri+kontrol+sağ ok (dizüstü: Auri+şift+kontrol+sağ ok) | Zincirdeki sonraki ayara, sonuncudan sonra da ilk ayara gider. |
| Önceki sentezleyici ayarı | Auri+kontrol+sol ok (dizüstü: Auri+şift+kontrol+sol ok) | Zincirdeki önceki ayara, ilkinden önce de son ayara gider. |
| Sentezleyici ayarını artır | Auri+kontrol+yukarı ok (dizüstü: Auri+şift+kontrol+yukarı ok) | Bulunduğunuz ayarı artırır ya da sonraki sesi seçer. |
| Sentezleyici ayarını azalt | Auri+kontrol+aşağı ok (dizüstü: Auri+şift+kontrol+aşağı ok) | Bulunduğunuz ayarı azaltır ya da önceki sesi seçer. |
| Sentezleyici ayarını büyük adımla artır | Auri+kontrol+önceki sayfa (dizüstü: Auri+şift+kontrol+önceki sayfa) | Ayarı daha büyük bir adımla artırır. |
| Sentezleyici ayarını büyük adımla azalt | Auri+kontrol+sonraki sayfa (dizüstü: Auri+şift+kontrol+sonraki sayfa) | Ayarı daha büyük bir adımla azaltır. |

Zincirde sırasıyla şunlar bulunur:

* Ses, sentezleyici seslerini listeliyorsa: önce Varsayılan, ardından her ses adıyla;
* Konuşucu, seçili sesin konuşucuları varsa: önce Yok, ardından her konuşucu;
* Hız;
* Hız artırıcı, Auri'nin kendi eSpeak NG'siyle ya da Eloquence'la: yukarı onu açar, aşağı kapatır;
* Ses Perdesi;
* Tonlama, Auri'nin kendi eSpeak NG'siyle ya da Eloquence'la;
* Ses seviyesi.

Zincir Hız'dan başlar. -100 ile 100 arasındaki ölçekte her adım 10, büyük adım 40'tır. Ses birer birer, büyük adımla yirmişer yirmişer değişir; tonlama 5'er, büyük adımla 20'şer değişir. Bir ayar iki ucunda durur ve değerini yeniden söyler.

Auri ayarı ve değerini, örneğin "Hız 40", yeni hızla söyler. Değişiklik, ayarlar penceresinde yapılmış gibi hemen kaydedilir. Hiçbir ayar yoksa Auri "Ayar mevcut değil" der.

<a id="AutomaticLanguageSwitching"></a>

## Konuşma Dilini Otomatik Değiştirme

Varsayılan olarak açık olan [Destekleniyorsa, konuşma dilini otomatik olarak değiştir](settings.md#speech.auto_language) ayarıyla, tarama kipindeki bir web sayfasının metni, sayfanın onu işaretlediği dildeki bir sesle okunur. Auri'nin kendi sözleri, örneğin roller ve durumlar, seçtiğiniz sesle söylenir. Varsayılan olarak kapalı olan [Destekleniyorsa, konuşma lehçesini otomatik olarak değiştir](settings.md#speech.auto_dialect) ayarıyla aynı dilin başka bir lehçesi de, örneğin bir Britanya İngilizcesi sesi için Amerikan İngilizcesi, kendi sesiyle okunur.

Bilmeniz gereken birkaç şey:

* Dil değiştirme için Konuşma ayarlarında bir ses ya da bir konuşma dili seçilmiş olmalıdır.
* Dil, sayfanın paragraf gibi her bloğu için alınır. Bir paragrafın içinde başka bir dille işaretlenmiş sözcükler paragrafın diliyle okunur.
* Yazı alanlarında, Auri imlecinde ve odakta dil değiştirilmez.
* Sentezleyicinin bir dil için sesi yoksa metin sizin sesinizle okunur ve bununla ilgili bir şey söylenmez.
* Chromium, dil belirtmeyen bir sayfaya kendi menülerinin dilini verir; böyle bir sayfa o dilde okunur. Bu sizi rahatsız ederse konuşma dilini otomatik değiştirmeyi kapatın.

<a id="SymbolLevel"></a>

## Noktalama ve İmlalar

Auri noktalama işaretlerini ve sembolleri, altmıştan fazla dilde adları bulunan NVDA imla dosyalarıyla kendisi söyler. [Noktalama Seslendirme Düzeyi](settings.md#speech.symbol_level) ayarı, bir metinde bunların ne kadarının söyleneceğini belirler: hiçbiri, bazıları (varsayılan), çoğu ya da tümü. Sonraki düzeye geçmek için Auri+P tuşlarına basın; Auri örneğin "İmla seslendirme düzeyi çoğu" der ve düzeyi saklar. Karakter karakter dolaşırken olduğu gibi tek başına söylenen bir karakterin adı her zaman söylenir.

| Ad | Tuş | Açıklama |
|---|---|---|
| Noktalama seslendirme düzeyi | Auri+P | Noktalama ve işaretlerin seslendirilme düzeyleri arasında dolaşır. |

Varsayılan olarak açık olan [Karakter ve sembolleri işlerken sentezleyici ve sesin dilini dikkate al](settings.md#speech.trust_voice_language) ayarı, sembollerin ve emojilerin, Auri'nin kendi dili ve [Dil](settings.md#speech.language) ayarı ne olursa olsun, seçtiğiniz sesin dilinde söylenmesini sağlar: Türkçe bir sesle "comma" değil, "virgül". Kapalıyken semboller Auri'nin kendi dilinde söylenir. Sesin dilinde adı olmayanlar İngilizce söylenir.

[Karakter ve sembol işleme için ekstra sözlükler](settings.md#speech.symbol_dictionaries) ayarında tek bir öge vardır: varsayılan olarak açık olan "Unicode Konsorsiyumu verisi (emoji dahil)". Bununla emojiler ve başka birçok karakter Unicode Konsorsiyumunun verdiği adlarla, örneğin "sırıtan yüz" diye söylenir. Emojileri bildir komutu bunu açıp kapatır; NVDA'daki gibi tuşu yoktur, ama [Girdi Hareketleri](getting-started.md#InputGestures) penceresinde ona bir tuş verebilirsiniz.

<a id="SymbolPronunciation"></a>

### Noktalama/İmla Sözlüğü

Bir sembolün nasıl söyleneceğini değiştirmek için Auri menüsünde Noktalama/imla Sözlüğü... ögesini seçin. Pencerenin başlığı sembollerin dilini söyler, örneğin "İmla telaffuzu (Türkçe)": sentezleyici ve sesin dilini dikkate alma ayarı açıkken bunlar sesinizin dilinin sembolleridir.

Pencerede bir filtre alanı, değiştirilecek okunuşları, düzeyleri ve korunup korunmadıklarıyla birlikte sembollerin listesi, altında da seçili sembolün alanları bulunur: Olarak değiştir, Düzey ve "Sentezleyiciye asıl sembolü gönder". Ekle kendi sembolünüzü ekler; Kaldır eklediğiniz bir sembolü kaldırır. Değişiklikleriniz Tamam'a bastığınızda geçerli olur ve sizinkiler olarak ayarlarınızın yanına kaydedilir.

<a id="Spelling"></a>

## Tek Başına Söylenen Karakterler

Auri bir karakteri tek başına söylediğinde, yani karakter karakter dolaşırken, yazarken ya da bir karakter silerken ve bir metni kodlarken her karakteri NVDA'nın söylediği gibi söyler. Bir noktalama işareti ya da sembol, noktalama seslendirme düzeyi ne olursa olsun NVDA'nın imla dosyalarındaki adıyla söylenir: "nokta", "virgül", "ünlem", "soru", "noktalıvirgül", "aralık". Bir sembolün adını [Noktalama/İmla Sözlüğü](#SymbolPronunciation) penceresinde değiştirdiyseniz o ad söylenir. Kodlanan bir metin, her karakterden sonra kısa bir duraklamayla karakter karakter söylenir.

<a id="CapitalLetters"></a>

## Büyük Harfler

Büyük harf yalnızca bir karakter tek başına söylendiğinde ya da bir metin kodlandığında belirtilir. Akan metinde büyük harfler belirtilmez. Nasıl belirtileceğini üç ayar belirler; üçü birlikte de açık olabilir:

* [Büyük harflerde ses perdesi değişim yüzdesi](settings.md#speech.capital_pitch_change): büyük harfte sesin perdesi değişir. Değer -100 ile 100 arasındadır; artı bir değer perdeyi yükseltir, eksi bir değer alçaltır, 0 olduğu gibi bırakır. Varsayılan 30'dur.
* [Büyük harflerden önce büyük de](settings.md#speech.say_cap_for_capitals): büyük harften önce "büyük" denir: "büyük A". Varsayılan olarak kapalıdır.
* [Büyük harflerde bip sesi çıkar](settings.md#speech.beep_for_capitals): büyük harfte kısa bir bip sesi çalınır. Varsayılan olarak kapalıdır.

<a id="UnicodeNormalization"></a>

## Unikod Normalleştirmesi

Bazı karakterler bir harfin ya da rakamın başka bir yazılışıdır: "ﬁ" gibi bitişik bir harf, daire içindeki bir harf, tam genişlikli bir harf ya da aksanı ayrı bir karakter olarak ardından yazılmış bir harf. Birçok sentezleyici bunları söyleyemez. Varsayılan olarak açık olan [Unikod normalleştirmesi](settings.md#speech.unicode_normalization) ayarıyla Auri böyle bir karakteri yerine geçtiği harfler ya da rakamlar olarak söyler: "ﬁne", "fine" diye söylenir.

Böyle bir karakterin üzerine geldiğinizde ya da karakter kodlandığında Auri önce yerine geçtiği şeyi, sonra "normal" der: "f i normal". Bu sözcüğü duymamak için [Karakter karakter dolaşırken 'Normal' de](settings.md#speech.report_normalized_for_character_navigation) ayarını kapatın.

"²" (üssü 2) gibi, sembollerde kendi adı olan bir karakter o adı korur.

<a id="DelayedCharacterDescriptions"></a>

## Gecikmeli Karakter Açıklamaları

Varsayılan olarak kapalı olan [İmleç hareket ettiğinde imlecin üzerinde bulunan karakteri gecikmeli olarak açıkla](settings.md#speech.delayed_character_descriptions) ayarıyla Auri, karakter karakter dolaşırken bir harfin üzerine geldikten bir saniye sonra o harfin kodlama sözcüğünü söyler: önce "b", bir saniye sonra "Bolu" duyarsınız. Sözcükler sesinizin dilindendir; NVDA'da altmıştan fazla dil için bulunurlar. O dilde sözcüğü olmayan bir harf İngilizce sözcüğüyle söylenir. Çince, Japonca ve Korecede bunlar karakterin hangi karakter olduğunu anlatır. Bu, kulağa benzer gelen harfleri ayırt etmeye yarar. O bir saniye içinde başka bir tuşa basarsanız ya da Auri başka bir şey söylerse sözcük söylenmez. Gecikmeli karakter açıklamaları komutu bunu açıp kapatır; NVDA'daki gibi tuşu yoktur, ama [Girdi Hareketleri](getting-started.md#InputGestures) penceresinde ona bir tuş verebilirsiniz.

<a id="SpeechDictionaries"></a>

## Konuşma Sözlükleri

Konuşma sözlükleri sözcüklerin ve sözlerin nasıl söyleneceğini değiştirir. NVDA'nın konuşma sözlükleri gibi çalışırlar ve dosyaları NVDA'nın biçimindedir. Auri menüsünde Konuşma sözlüğü'nü seçin; içinde şunlar vardır:

* Varsayılan sözlük...: kayıtları her yerde kullanılır.
* Ses sözlüğü...: kayıtları yalnızca kullanılan sesle kullanılır.
* Geçici sözlük...: kayıtları Auri kapanana kadar kullanılır ve hiçbir zaman kaydedilmez.
* Uygulama sözlüğü...: kayıtları yalnızca menüyü açmadan önce bulunduğunuz uygulama odaktayken kullanılır. NVDA'da böyle bir sözlük yoktur. Kayıtları ses ve varsayılan sözlüklerinkinden önce uygulanır.

Her sözlük penceresi kayıtlarını listeler; Ekle, Düzenle, Kaldır (delete tuşu da), Tümünü kaldır, Tamam ve İptal düğmeleri vardır. Bir kayıt eklerken ya da düzenlerken şunları doldurursunuz:

* İfade: değiştirilecek olan. Bir ifade girmek zorunludur.
* Olarak değiştir: onun yerine söylenecek olan.
* Açıklama: kendiniz için bir not.
* Büyük-küçük harf duyarlı: büyük harflerin de eşleşmesi gerekip gerekmediği.
* Tür: Her koşulda, Tam sözcük, Sözcük parçası, Sözcük başlangıcı, Sözcük sonu, Kurallı ifade ya da Unix kabuk stili joker karakterler.

Bir kurallı ifadedeki hata, kayıt kabul edilmeden önce bildirilir. Değişiklikleriniz sözlük penceresinde Tamam'a bastığınızda geçerli olur ve ayarlarınızın yanındaki `dictionaries` klasörüne kaydedilir.

<a id="AudioDucking"></a>

## Ses Zayıflaması

Ses zayıflaması, Auri duyulabilsin diye öbür programların sesini kısar. [Ses zayıflaması modu](settings.md#speech.audio_ducking) ayarının üç seçeneği vardır: Ses zayıflaması kapalı (varsayılan), Ses zayıflaması açık, Auri konuşurken ve Ses zayıflaması açık, her zaman. Sonrakine geçmek için Auri+şift+D tuşlarına basın; Auri onu söyler ve saklar.

| Ad | Tuş | Açıklama |
|---|---|---|
| Ses zayıflama modları arasında dolaş | Auri+şift+D | Auri'nin diğer seslerin seviyesini düşürmesiyle ilgili ses zayıflama modları arasında dolaşır. |

Ses zayıflaması, masaüstünün ses sunucusu PipeWire ve PulseAudio gibi PulseAudio protokolünü anlıyorsa çalışır; öbür durumlarda Auri "Ses zayıflaması desteklenmiyor" der. Öbür programlar kendi ses seviyelerine konuşma bittiğinde, modu değiştirdiğinizde ve Auri kapanırken geri döner.

<a id="SpeechSayAll"></a>

## Hepsini Oku

Hepsini oku, bulunduğunuz yerden sonuna kadar okur. Bir metinde imleçten itibaren okumak için Auri+aşağı ok (dizüstü: Auri+A) tuşlarına basın. Herhangi bir tuş okumayı durdurur ve imleç okunmakta olan satırda kalır.

Hepsini oku, NVDA'nın okuduğu gibi satır sonlarında duraklamadan okur: bir sonraki satıra taşan cümle tek bir cümle olarak söylenir. Konuşma her satıra ulaştıkça imleç o satıra gider; böylece okumayı durdurduğunuzda dinlemeyi bıraktığınız yerde olursunuz. Hepsini oku tarama kipinde, Auri imleciyle ve OCR ile tanınan bir metinde de aynı biçimde okur.

Hepsini oku sürerken Auri ekranın kapanmasını ya da kilitlenmesini engeller. Bu, Genel ayarlardaki varsayılan olarak açık olan [Tümünü okuma ve Braille ile okuma sırasında ekranın kapanmasını engelle](settings.md#general.keep_display_on) ayarıdır.

<a id="WhatAuriSaid"></a>

## Auri'nin Söylediklerine Geri Dönme

Bir şeyi kaçırdığınızda ya da saklamak istediğinizde, nerede olursanız olun Auri'nin söyledikleri arasında geri gidebilirsiniz:

* Şift+F11 bir önceki duyuruya döner ve onu yeniden söyler. Ondan önceki için yeniden basın.
* Şift+F12 yeniden ileri gider. İlk ve son duyuruda Auri bip sesi çıkarır ve o duyuruyu yeniden söyler.
* F12, üzerinde bulunduğunuz duyuruyu panoya kopyalar ve bip sesi çıkarır. Geri gitmediyseniz bu, Auri'nin en son söylediğidir.
* Auri+H her şeyi, en yenisi başta olmak üzere, duyurular alt alta gelecek biçimde bir pencerede gösterir. Orada her metin gibi okuyabilir, seçebilir ve kopyalayabilirsiniz. Escape pencereyi kapatır.

Auri yeni bir şey söyler söylemez yeniden en yeni duyuruda olursunuz.

Birkaç duyuruyu birlikte kopyalamak için Auri+şift+F11 tuşlarına basın. Auri "Konuşma kaydı başlatıldı" der ve o andan sonra söylediği her şeyi toplar. Auri+şift+F12 bunu bitirir ve hepsini, her satırda bir duyuru olmak üzere panoya kopyalar.

Auri son 500 duyuruyu saklar ve kapanırken unutur. [Kaç duyuru saklanacağını](settings.md#speech.announcements_kept) Konuşma ayarlarında değiştirebilirsiniz; [bir şeyin kopyalandığının nasıl bildirileceği](settings.md#speech.after_copying) ile [baştaki](settings.md#speech.trim_start_when_copying) ve [sondaki](settings.md#speech.trim_end_when_copying) boşlukların atılıp atılmayacağı da oradadır.

F12, şift+F11 ve şift+F12 artık uygulamaya ulaşmaz. Bunlardan birine uygulamada gereksinim duyarsanız, önce sonraki tuşu uygulamaya geçiren Auri+F2'ye basın ya da [Girdi Hareketleri](getting-started.md#InputGestures) penceresinde komuta başka bir işlev tuşu verin. Uyku kipindeki bir uygulama bütün tuşlarını alır. Kilit ekranında ve oturum açma ekranında Auri'nin söyledikleri arasında gezinilemez ve bunlar kopyalanamaz.

<a id="SpeechViewer"></a>

## Konuşma Görüntüleyici

Konuşma görüntüleyici, NVDA'nın konuşma görüntüleyicisi gibi, Auri'nin söylediklerini her söz bir satırda olmak üzere metin olarak gösteren bir penceredir. Sizinle çalışan gören kişilere yardımcı olur ve söyleneni yeniden okumanızı sağlar.

Onu açıp kapatmak için Auri menüsünde Araçlar'ı, ardından Konuşma görüntüleyici'yi seçin. Konuşma görüntüleyici komutu da aynı işi yapar ve "konuşma izleyici etkin" ya da "konuşma izleyici devre dışı" der; NVDA'daki gibi tuşu yoktur, ama [Girdi Hareketleri](getting-started.md#InputGestures) penceresinde ona bir tuş verebilirsiniz. Pencereyi kapatmak da görüntüleyiciyi kapatır.

"Auri konuşma görüntüleyici" penceresi, bulunduğunuz uygulamadan odağı almadan açılır. Ona başka her pencereye geçtiğiniz gibi geçin; o zaman odak onay kutusundadır. Pencerede şunlar bulunur:

* söylenenlerin salt okunur metni, imleç sonunda;
* "Konuşma Görüntüleyiciyi Başlangıçta Göster" onay kutusu; işaretliyse görüntüleyici Auri her başladığında açılır. Bu, Genel ayarlarda da bulunur: [Konuşma Görüntüleyiciyi Başlangıçta Göster](settings.md#speech_viewer.show_at_startup).

Metin odaktayken ya da fare imleci onun üzerindeyken, metni rahatça okuyabilmeniz için yeni bir şey eklenmez; NVDA'daki gibi bu arada söylenenler gösterilmez.

Konuşma görüntüleyici kilit ekranında ve oturum açma ekranında kullanılamaz. Oturumu kilitlemek onu temizler.
