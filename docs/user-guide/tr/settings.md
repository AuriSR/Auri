<a id="Settings"></a>

# Ayarlar

Auri'nin çalışma biçiminin çoğu ayarlar penceresinden değiştirilebilir. Pencereyi Auri menüsündeki (Auri+N) "Ayarlar..." ile açın ya da doğrudan kategorilerinden birine gidin:

| Ad | Tuş | Açıklama |
|---|---|---|
| Genel ayarlar | Auri+kontrol+G | Ayarları Genel kategorisinde açar |
| Sentezleyici seç | Auri+kontrol+S | [Sentezleyici seçin iletişim kutusunu](speech.md#SelectSynthesizer) açar |
| Konuşma ayarları | Auri+kontrol+V | Ayarları Konuşma kategorisinde açar |
| Braille ayarları | Auri+kontrol+A | Ayarları Braille kategorisinde açar |
| Klavye ayarları | Auri+kontrol+K | Ayarları Klavye ve Fare kategorisinde açar |
| Tarama kipi ayarları | Auri+kontrol+B | Ayarları Tarama Kipi kategorisinde açar |
| Belge format ayarları | Auri+kontrol+D | Ayarları Belgeler kategorisinde açar |

Kategoriler soldaki listededir; seçili kategorinin ayarları onun yanındadır. kontrol+sekme ve kontrol+şift+sekme pencerenin her yerinden sonraki ve önceki kategoriye geçer. Tamam (ya da enter) değiştirilenleri kaydeder ve pencereyi kapatır, Uygula (ya da kontrol+S) kaydeder ve pencereyi açık bırakır, İptal (ya da escape) kaydetmeden kapatır.

Ayarlar penceresinin herhangi bir yerinde F1'e basarak bu rehberi odaktaki ayarda ya da onun kategorisinde açabilirsiniz.

Ayarlar Auri'nin yapılandırma dosyasına, `~/.config/auri/config.toml` dosyasına kaydedilir. Bir yapılandırma profili düzenlenirken pencere o profili değiştirir; bkz. [Yapılandırma Profilleri](configuration-profiles.md#ConfigurationProfiles). Birkaç ayar yalnızca normal yapılandırmaya aittir ve profillerde bulunmaz.

Her ayar aşağıda, kategorisine göre, pencerenin gösterdiği sırayla açıklanmıştır.

<!-- Written by the program from here on: see crates/auri/src/guide_reference.rs -->

<a id="settings-general"></a>

## Genel

<a id="general.language"></a>

### Auri dili

Auri'nin kendi iletilerinin dili. Kullanıcı Varsayılanı: oturumunuzun dili; Auri o dili bilmiyorsa İngilizce.

Seçenekler: Kullanıcı Varsayılanı, İngilizce (English), Türkçe, Arapça (العربية), Bulgarca (Български), Katalanca (Català), Çince (Basitleştirilmiş) (简体中文), Çince (Geleneksel) (繁體中文), Hırvatça (Hrvatski), Çekçe (Čeština), Danca (Dansk), Felemenkçe (Nederlands), Fince (Suomi), Fransızca (Français), Galiçyaca (Galego), Almanca (Deutsch), Yunanca (Ελληνικά), İbranice (עברית), Macarca (Magyar), İtalyanca (Italiano), Japonca (日本語), Korece (한국어), Norveççe (Norsk bokmål), Farsça (فارسی), Lehçe (Polski), Portekizce (Brezilya) (Português (Brasil)), Portekizce (Portekiz) (Português (Portugal)), Rumence (Română), Rusça (Русский), Sırpça (Srpski), Slovakça (Slovenčina), İspanyolca (Español), İsveççe (Svenska), Ukraynaca (Українська), Vietnamca (Tiếng Việt). Varsayılan: Kullanıcı Varsayılanı.

<a id="general.show_exit_options"></a>

### Auri kapatılırken çıkış seçeneklerini göster

Auri'yi kapatırken ne yapmak istediğinizin sorulup sorulmayacağı: kapatmak, yeniden başlatmak veya bekleyen bir güncellemeyi kurmak. İşaretli değilse Auri hemen kapanır.

Varsayılan: açık.

<a id="general.announce_start_and_exit"></a>

### Auri başlarken ve kapanırken bildir

Auri'nin başladığını ve kapandığını söyleyip söylemeyeceği.

Varsayılan: açık.

<a id="general.keep_display_on"></a>

### Tümünü okuma ve Braille ile okuma sırasında ekranın kapanmasını engelle

Auri kendiliğinden okumayı sürdürürken (tümünü oku) masaüstünün boşta sayılıp ekranı kapatmasının veya kilitlemesinin engellenip engellenmeyeceği.

Varsayılan: açık.

<a id="general.debug_log_folder"></a>

### Hata ayıklama günlüğünün klasörü

Auri'nin hata ayıklama modunda günlüğünü auri-debug.log adıyla kaydettiği klasör. Boş bırakılırsa: ~/.local/state/auri. Auri bir sonraki kez hata ayıklama modunda başlatıldığında kullanılır.

Varsayılan: ayarlanmamış.

<a id="speech_viewer.show_at_startup"></a>

### Konuşma Görüntüleyiciyi Başlangıçta Göster

Auri başladığında konuşma görüntüleyicinin, Auri'nin söylediklerini gösteren pencerenin, açılıp açılmayacağı.

Varsayılan: kapalı.

<a id="update.auto_check"></a>

### Otomatik güncelleme kontrolü

Auri'nin günde bir kez yeni bir sürüm olup olmadığına bakıp varsa bildirip bildirmeyeceği. Auri'nin sürümlerinin bulunduğu GitHub'a sorar; sizin ya da bilgisayarınızın hakkında bir şey göndermez.

Varsayılan: açık.

<a id="update.startup_notification"></a>

### Auri başladığında bekleyen güncelleme varsa bildir

Auri başladığında, indirilmiş ve kurulmayı bekleyen bir güncelleme varsa bildirip bildirmeyeceği.

Varsayılan: açık.

<a id="general.start_after_sign_in"></a>

### Auri'yi oturum açtıktan sonra başlat

Masaüstünün, oturum açtığınızda Auri'yi başlatıp başlatmayacağı.

Varsayılan: kapalı.

<a id="general.use_during_sign_in"></a>

### Oturum açma ekranında Auri'yi kullan (Yönetici yetkisi gerekir)

Oturum açma ekranının Auri'yi, kaydedilmiş ayarlarınızla başlatıp başlatmayacağı.

Varsayılan: kapalı.

<a id="settings-speech"></a>

## Konuşma

<a id="speech.synthesizer"></a>

### Sentezleyici

Neyin konuşacağı: Speech Dispatcher (konuşma sunucusu, çıkış modülüyle), Auri'nin içindeki eSpeak NG ya da yine Auri'nin içindeki Eloquence (ikisi için konuşma sunucusu gerekmez).

Seçenekler: Speech Dispatcher, eSpeak NG, Eloquence. Varsayılan: Speech Dispatcher.

<a id="speech.module"></a>

### Çıkış modülü

Konuşmak için kullanılan Speech Dispatcher çıkış modülü. Varsayılan: konuşma sunucusu seçer.

Varsayılan: ayarlanmamış.

<a id="speech.language"></a>

### Dil

Konuşma dili, örneğin en veya tr. Boş: konuşma sunucusu seçer.

Varsayılan: ayarlanmamış.

<a id="speech.rate"></a>

### Hız

Auri'nin konuşma hızı: -100 (en yavaş) ile 100 (en hızlı) arası.

-100 ile 100 arası. Varsayılan: 0.

<a id="speech.rate_boost"></a>

### Hız artırıcı

Auri'nin kendi sentezleyicilerinin en yüksek hızlarını aşıp aşmayacağı: eSpeak NG üç katına, Eloquence 1,6 katına kadar.

Varsayılan: kapalı.

<a id="speech.voice"></a>

### Ses

Seçili sentezleyicinin seslerinden biri. Varsayılan: konuşma sunucusu dile göre seçer.

Varsayılan: ayarlanmamış.

<a id="speech.variant"></a>

### Konuşucu

Sesin konuşulacağı konuşucu; sentezleyicinin seslerinin konuşucuları varsa (eSpeak NG, Eloquence). Bir ses seçilmiş olmalıdır. Yok: ses olduğu gibi.

Varsayılan: ayarlanmamış.

<a id="speech.pitch"></a>

### Ses Perdesi

Sesin perdesi: -100 (en kalın) ile 100 (en ince) arası.

-100 ile 100 arası. Varsayılan: 0.

<a id="speech.inflection"></a>

### Tonlama

Auri'nin kendi sentezleyicileri konuşurken sesin perdesinin ne kadar inip çıkacağı: 0 (düz) ile 100 arası.

0 ile 100 arası. Varsayılan: 75.

<a id="speech.volume"></a>

### Ses seviyesi

Konuşmanın ses seviyesi: -100 (en kısık) ile 100 (en yüksek) arası.

-100 ile 100 arası. Varsayılan: 100.

<a id="speech.head_size"></a>

### Baş büyüklüğü

Eloquence sesinin ne kadar büyük bir baştan geliyormuş gibi duyulacağı: -100 (en küçük) ile 100 (en büyük) arası. 0: sesin kendi değeri.

-100 ile 100 arası. Varsayılan: 0.

<a id="speech.roughness"></a>

### Pürüzlülük

Eloquence sesinin ne kadar pürüzlü olacağı: -100 (hiç) ile 100 arası. 0: sesin kendi değeri.

-100 ile 100 arası. Varsayılan: 0.

<a id="speech.breathiness"></a>

### Nefeslilik

Eloquence sesinin ne kadar nefesli olacağı: -100 (hiç) ile 100 arası. 0: sesin kendi değeri.

-100 ile 100 arası. Varsayılan: 0.

<a id="speech.expand_abbreviations"></a>

### Kısaltmaların açılımını söyle

Eloquence'ın kısaltmaları açılımlarıyla söyleyip söylemeyeceği, örneğin Dr. yerine doctor.

Varsayılan: kapalı.

<a id="speech.phrase_prediction"></a>

### Söz öbeklerini tahmin et

Eloquence'ın uzun bir cümlenin söz öbekleri arasında kendiliğinden duraklayıp duraklamayacağı.

Varsayılan: kapalı.

<a id="speech.shorten_pauses"></a>

### Duraklamaları kısalt

Eloquence'ın hangi duraklamaları kısaltacağı: hiçbirini, yalnızca noktalama işaretiyle bitmeyen bir metnin sonundakini ya da noktalama işaretlerindekileri de.

Seçenekler: Hiçbir zaman, Yalnızca metnin sonunda, Her zaman. Varsayılan: Yalnızca metnin sonunda.

<a id="speech.voice_tags"></a>

### Ters tırnakla başlayan ses komutlarına izin ver

Metindeki bir ters tırnağın (`) Eloquence'ın konuşmasını değiştiren kendi komutlarından birini başlatıp başlatmayacağı. Kapalıyken boşluk sayılır.

Varsayılan: kapalı.

<a id="speech.sample_rate"></a>

### Örnekleme hızı

Eloquence'ın sesini saniyede kaç örnekle üreteceği. Kendi hızı 11,025 kHz'dir; üstünde sesler aynı duyulur.

Seçenekler: 8 kHz, 11,025 kHz, 16 kHz, 22,05 kHz, 32 kHz, 44,1 kHz, 48 kHz. Varsayılan: 11,025 kHz.

<a id="speech.symbol_level"></a>

### Noktalama Seslendirme Düzeyi

Metin okunurken noktalama işaretleri ve sembollerin ne kadarının söyleneceği: hiçbiri, bazıları, çoğu ya da tümü. Auri+P de değiştirir.

Seçenekler: hiçbiri, bazıları, çoğu, tümü. Varsayılan: bazıları.

<a id="speech.trust_voice_language"></a>

### Karakter ve sembolleri işlerken sentezleyici ve sesin dilini dikkate al

Açıkken semboller, ayarlanmışsa sesin dilinde söylenir; kapalıyken Auri'nin kendi dilinde.

Varsayılan: açık.

<a id="speech.symbol_dictionaries"></a>

### Karakter ve sembol işleme için ekstra sözlükler

Karakterlerin ve sembollerin söylenişinde kullanılan ek sözlükler: Unicode Konsorsiyumu verisi, emojilerin ve başka karakterlerin adları.

Herhangi biri: Unicode Konsorsiyumu verisi (emoji dahil). Varsayılan: Unicode Konsorsiyumu verisi (emoji dahil).

<a id="speech.unicode_normalization"></a>

### Unikod normalleştirmesi

Bir harfin ya da rakamın başka bir yazılışı olan karakterler (bitişik harfler, daire içindeki harfler, tam genişlikli ve birleşik karakterler) o harf ya da rakam olarak söylenir.

Varsayılan: açık.

<a id="speech.report_normalized_for_character_navigation"></a>

### Karakter karakter dolaşırken 'Normal' de

Kodlanan bir karakter Unikod normalleştirmesiyle değiştiyse ardından "normal" denir.

Varsayılan: açık.

<a id="speech.capital_pitch_change"></a>

### Büyük harflerde ses perdesi değişim yüzdesi

Kodlanan büyük bir harfte sesin perdesinin ne kadar değişeceği: -100 ile 100 arası; 0: değişmez.

-100 ile 100 arası. Varsayılan: 30.

<a id="speech.say_cap_for_capitals"></a>

### Büyük harflerden önce büyük de

Kodlanan büyük bir harften önce "büyük" denir.

Varsayılan: kapalı.

<a id="speech.beep_for_capitals"></a>

### Büyük harflerde bip sesi çıkar

Kodlanan büyük bir harfte bip sesi çıkar.

Varsayılan: kapalı.

<a id="speech.delayed_character_descriptions"></a>

### İmleç hareket ettiğinde imlecin üzerinde bulunan karakteri gecikmeli olarak açıkla

İmleç bir harfin üzerine geldikten bir saniye sonra, başka bir şey yapılmadıysa, harfin kodlama sözcüğü (Adana, Bolu) söylenir.

Varsayılan: kapalı.

<a id="speech.auto_language"></a>

### Destekleniyorsa, konuşma dilini otomatik olarak değiştir

Bir sayfanın başka bir dilde söylediklerinin, sentezleyicinin o dilde bir sesi varsa o sesle okunup okunmayacağı. Bir ses veya dil seçilmiş olmalıdır.

Varsayılan: açık.

<a id="speech.auto_dialect"></a>

### Destekleniyorsa, konuşma lehçesini otomatik olarak değiştir

Sesin kendi dilinin başka bir lehçesinin (Britanya İngilizcesi bir ses için en-US) de o lehçenin bir sesiyle okunup okunmayacağı.

Varsayılan: kapalı.

<a id="speech.audio_ducking"></a>

### Ses zayıflaması modu

Auri'nin duyulabilmesi için diğer programların sesinin ne zaman kısılacağı: hiçbir zaman, Auri konuşurken ya da Auri çalıştığı sürece. Masaüstünün ses sunucusu PulseAudio protokolünü kabul ettiğinde (PipeWire eder).

Seçenekler: Ses zayıflaması kapalı, Ses zayıflaması açık, Auri konuşurken, Ses zayıflaması açık, her zaman. Varsayılan: Ses zayıflaması kapalı.

<a id="speech.output_device"></a>

### Ses çıkış cihazı

Auri'nin kendi sentezleyicilerinin ve seslerinin çalındığı ses çıkışı. Speech Dispatcher kendi çıkışını kullanır. Varsayılan: masaüstünün kullandığı çıkış.

Varsayılan: ayarlanmamış.

<a id="speech.announcements_kept"></a>

### Geri dönülebilmesi için saklanacak duyuru sayısı

Auri'nin söylediklerinden kaçının saklanacağı. Saklananlar arasında Shift+F11 ve Shift+F12 ile gezinebilir, F12 ile onları kopyalayabilirsiniz. Auri kapandığında hiçbiri saklanmaz.

1 ile 10000 arası. Varsayılan: 500.

<a id="speech.after_copying"></a>

### Bir duyuru kopyalandıktan sonra

Auri'nin söylediği bir şeyin kopyalandığının nasıl bildirileceği: hiçbir şeyle, bir bip sesiyle, "Kopyalandı" sözüyle ya da hem bip sesi hem de sözle.

Seçenekler: Hiçbir şey yapma, Bip sesi çıkar, Konuş, Konuş ve bip sesi çıkar. Varsayılan: Bip sesi çıkar.

<a id="speech.trim_start_when_copying"></a>

### Duyuru kopyalanırken baştaki boşlukları kaldır

Bir duyuru kopyalanırken başındaki boşlukların ve boş satırların atılıp atılmayacağı.

Varsayılan: kapalı.

<a id="speech.trim_end_when_copying"></a>

### Duyuru kopyalanırken sondaki boşlukları kaldır

Bir duyuru kopyalanırken sonundaki boşlukların ve boş satırların atılıp atılmayacağı.

Varsayılan: kapalı.

<a id="settings-keyboard"></a>

## Klavye ve Fare

<a id="keyboard.enabled"></a>

### Auri komutları için tuşları yakala

Auri'nin komutları için tuşları yakalayıp yakalamayacağı. Kapalıyken Auri yine de odağı bildirir ve metni izler.

Varsayılan: açık.

<a id="keyboard.auri_keys"></a>

### Auri değişken tuşlarını seçin

Auri tuşu olarak kullanılan tuşlar. Büyük harf kilidi seçilirse Auri çalıştığı sürece klavye tanımı değiştirilir.

Herhangi biri: insört, numaratör insört, büyük harf kilidi. Varsayılan: insört, numaratör insört.

<a id="keyboard.layout"></a>

### Klavye düzeni

Varsayılan kısayolların seçildiği klavye: masa üstü (sayısal tuş takımlı) veya dizüstü.

Seçenekler: masa üstü, dizüstü. Varsayılan: masa üstü.

<a id="keyboard.echo"></a>

### Yazarken seslendir

Yazarken neyin seslendirileceği. Parola alanlarında yalnızca "yıldız" denir.

Seçenekler: Karakterler, Sözcükler, Karakterler ve sözcükler, Kapalı. Varsayılan: Karakterler.

<a id="keyboard.multiple_press_timeout"></a>

### Çoklu tuş basımı süresi (ms)

Bir kısayola iki veya üç kez basmanın, ya da Auri tuşuna iki kez basmanın sayılması için basışlar arasında geçebilecek en uzun süre, milisaniye.

100 ile 2000 arası. Varsayılan: 500.

<a id="keyboard.speak_command_keys"></a>

### Komut tuşlarını seslendir

Karakter yazmayan her tuşun adının basıldığında söylenip söylenmeyeceği: aşağı ok, kontrol+C, Auri+T.

Varsayılan: kapalı.

<a id="keyboard.first_letter_navigation"></a>

### Liste ögelerine ilk harfleriyle git

Bir listedeyken basılan harfin, o harfle başlayan sonraki ögeye gidip gitmeyeceği. GTK 3 ile yazılmış dosya yöneticileri ve iletişim kutuları gibi, listeleri bunu kendisi yapmayan programlarda geçerlidir. Kapalıyken harfler programa gider.

Varsayılan: açık.

<a id="keyboard.alert_for_spelling_errors"></a>

### Yazarken yazım hataları için ses çal

Yazılan bir sözcüğü uygulama hatalı olarak işaretlediğinde kısa bir ses çalınıp çalınmayacağı. Yazım ve imla hataları seçeneği açık olmalıdır.

Varsayılan: açık.

<a id="keyboard.controller_speech_interrupt"></a>

### Oyun kumandalarıyla konuşmayı kesme

Bir oyun kumandasının, bir tuş gibi konuşmayı kesip kesmeyeceği: kapalı; düğmeleri ve yön tuşları; ya da bunlar ve ölü bölgenin ötesine itilen çubukları ve tetikleri. Kumandalar yalnızca okunur, oyundan alınmaz.

Seçenekler: Kapalı, Düğmeler ve yön tuşları, Düğmeler, yön tuşları ve analog çubuklar. Varsayılan: Kapalı.

<a id="keyboard.controller_dead_zone"></a>

### Oyun kumandası çubuğu ölü bölgesi (%)

Bir oyun kumandasının çubuğunun ya da tetiğinin, konuşmayı kesmeden önce ne kadar itileceği, yüzde olarak.

5 ile 90 arası. Varsayılan: 25.

<a id="mouse.report_shape"></a>

### Fare şekil değişikliklerini bildir

Fare imlecinin şekli değiştiğinde yeni şeklin seslendirilip seslendirilmeyeceği.

Varsayılan: kapalı.

<a id="mouse.tracking"></a>

### Fare izlemeyi etkinleştir

Fare imleci hareket ettikçe altındaki metnin seslendirilip seslendirilmeyeceği. Auri+M de açıp kapatır (dizüstü düzeninde Auri+şift+M).

Varsayılan: açık.

<a id="mouse.text_unit"></a>

### Metin birim çözünürlüğü

Fare imlecinin altındaki metnin ne kadarının seslendirileceği: karakter, sözcük, satır veya paragraf.

Seçenekler: karakter, sözcük, satır, paragraf. Varsayılan: paragraf.

<a id="mouse.report_object"></a>

### Fare imlecinin üzerine geldiği nesneyi seslendir

Fare imlecinin üzerine geldiği nesnenin, metninden önce seslendirilip seslendirilmeyeceği.

Varsayılan: kapalı.

<a id="mouse.ignore_injected"></a>

### Diğer uygulamalardan fare girdisini yok say

Programların gönderdiği fare hareketlerinin ve tıklamalarının yok sayılıp yalnızca farenin kendisininkilerin izlenip izlenmeyeceği.

Varsayılan: kapalı.

<a id="settings-presentation"></a>

## Nesneler ve Auri İmleci

<a id="presentation.context"></a>

### Girilen kapsayıcıları bildir

Yeni girilen kapsayıcıların (iletişim kutuları, gruplar, listeler) içlerindeki nesneden önce bildirilip bildirilmeyeceği.

Varsayılan: açık.

<a id="presentation.position"></a>

### Nesne konum bilgisini bildir

Bir kümedeki konumun, örneğin "2 bölü 5", bildirilip bildirilmeyeceği.

Varsayılan: açık.

<a id="presentation.description"></a>

### Nesne açıklamalarını bildir

Bir nesnenin açıklamasının durumlarından sonra bildirilip bildirilmeyeceği.

Varsayılan: açık.

<a id="presentation.shortcut_keys"></a>

### Nesne ile ilgili kısayol tuşlarını bildir

Bir nesneyi çalıştıran tuşun (menü ögesinin kısayolu, düğmenin erişim tuşu) nesneden sonra bildirilip bildirilmeyeceği.

Varsayılan: açık.

<a id="presentation.progress_bar_output"></a>

### Aşama Çubuğu bildirimi

İçinde bulunduğunuz uygulamadaki aşama çubuklarının ilerlemesinin nasıl bildirileceği: kapalı; konuşarak, on saniyede bir ve bittiğinde; her yüzdede onunla yükselen bir bip sesiyle; ikisi birden.

Seçenekler: Kapalı, Konuş, Bip sesi çıkar, Konuş ve bip sesi çıkar. Varsayılan: Konuş.

<a id="presentation.dynamic_content"></a>

### Dinamik içerik değişikliklerini bildir

Bir uygulamanın kendiliğinden eklediklerinin söylenip söylenmeyeceği: bir uçbirimdeki yeni metin ve bir web sayfasının canlı bölgelerinin söyledikleri.

Varsayılan: açık.

<a id="presentation.terminal_programs"></a>

### Uçbirim ekranını kendisi çizen programları oku

Uçbirim ekranını kendisi çizen programların (iletişim kutuları, menüler, dosya yöneticileri, düzenleyiciler) gösterdikleriyle okunup okunmayacağı: çubuğun bulunduğu öğe, bir düğme, bir onay kutusu.

Varsayılan: açık.

<a id="review.follow_focus"></a>

### Sistem odağını takip et

Odak bir nesneye geldiğinde Auri imlecinin de oraya gidip gitmeyeceği.

Varsayılan: açık.

<a id="review.follow_caret"></a>

### Sistem düzenleme imlecini takip et

Düzenleme imleci hareket ettiğinde Auri imlecinin de onunla gidip gitmeyeceği.

Varsayılan: açık.

<a id="review.follow_mouse"></a>

### Fare imlecini takip et

Fare imleci hareket ettikçe Auri İmlecinin altındaki nesneye gidip gitmeyeceği.

Varsayılan: kapalı.

<a id="review.simple_review_mode"></a>

### Basit İnceleme kipi

Nesne dolaşımının yalnızca yerleşim için var olan ve gösterilmeyen nesnelerin üzerinden geçip geçmeyeceği.

Varsayılan: açık.

<a id="settings-browse"></a>

## Tarama Kipi

<a id="presentation.read_pages_on_load"></a>

### Sayfa yüklendiğinde otomatik olarak hepsini okumaya başla

Bir web sayfasının yüklenmesi bittiğinde baştan okunup okunmayacağı. Herhangi bir tuş okumayı durdurur.

Varsayılan: açık.

<a id="browse.max_line_length"></a>

### Satır başına Maksimum karakter sayısı

Tarama kipinde bir satırdaki en fazla karakter sayısı; daha uzun bir satır bir sözcük sonunda bölünür.

10 ile 250 arası. Varsayılan: 100.

<a id="browse.lines_per_page"></a>

### Sayfa başına satır sayısı

Tarama kipinde Page Up ve Page Down tuşlarının kaç satır gideceği.

5 ile 150 arası. Varsayılan: 25.

<a id="browse.screen_layout"></a>

### (Destekleniyorsa) ekran düzenini kullan

Bağlantıların ve kontrollerin ekranda bulundukları satırda okunup okunmayacağı. Kapalıyken her biri ayrı bir satırdır.

Varsayılan: açık.

<a id="browse.on_page_load"></a>

### Sayfa yüklendiğinde tarama kipini etkinleştir

Girilen veya yüklenen bir sayfanın tarama kipinde olup olmayacağı. Kapalıyken odak kipinde başlar.

Varsayılan: açık.

<a id="browse.layout_tables"></a>

### Düzen tablolarını göster

Sayfanın yalnızca yerleşim için kullandığı tabloların tablo tuşlarına, T tuşuna ve söylenenlere dahil edilip edilmeyeceği.

Varsayılan: kapalı.

<a id="browse.focus_mode_on_focus_change"></a>

### Odak değiştiğinde otomatik olarak odak kipine geç

Odak bir kontrole gelince veya oradan ayrılınca odak kipinin kendiliğinden açılıp kapanıp kapanmayacağı.

Varsayılan: açık.

<a id="browse.focus_mode_on_caret_move"></a>

### Sistem düzenleme imleci hareket ettiğinde otomatik olarak Odak kipine geç

Okuma ok tuşlarıyla yazı yazılan bir kontrole getirildiğinde odak kipinin açılıp açılmayacağı.

Varsayılan: kapalı.

<a id="browse.mode_sounds"></a>

### Odak kipi ile tarama kipi arasındaki geçişi ses çalarak bildir

Tarama kipine veya odak kipine geçildiğinin söz yerine bir sesle bildirilip bildirilmeyeceği.

Varsayılan: açık.

<a id="browse.trap_keys"></a>

### Komut tuşu olmayan tuşların belgeye ulaşmasını engelle

Tarama kipinde komut olmayan tuşların sayfaya ulaşmasının engellenip engellenmeyeceği. Kapalıyken sayfaya ulaşırlar.

Varsayılan: açık.

<a id="browse.find_history"></a>

### Arama geçmişini sakla

Aranan metinlerin Auri kapanana kadar yeniden seçilmek üzere saklanıp saklanmayacağı.

Varsayılan: açık.

<a id="browse.native_selection"></a>

### Yerel seçim kipi

Tarama kipinde seçilenin sayfanın kendisinde de seçilip seçilmeyeceği; seçim orada gösterilir ve kopyalama onu oradan alır.

Varsayılan: kapalı.

<a id="settings-formatting"></a>

## Belgeler

<a id="formatting.clickable"></a>

### Tıklanabilir

Sayfada tıklanınca bir şey yapan bir ögenin tıklanabilir olduğunun söylenip söylenmeyeceği.

Varsayılan: açık.

<a id="formatting.table_headers"></a>

### başlıklar

Bir tablo hücresine gelindiğinde hangi başlıkların söyleneceği: satırının ve sütununun, satırının, sütununun ya da hiçbiri.

Seçenekler: Satırlar ve sütunlar, Satırlar, Sütunlar, Kapalı. Varsayılan: Satırlar ve sütunlar.

<a id="formatting.cell_coordinates"></a>

### Hücre koordinatları

Bir tablo hücresine gelindiğinde satırının ve sütununun söylenip söylenmeyeceği.

Varsayılan: açık.

<a id="formatting.revisions"></a>

### Editör düzenlemeleri

Bir sayfanın eklenmiş veya silinmiş olarak işaretlediği metnin öyle olduğunun söylenip söylenmeyeceği.

Varsayılan: açık.

<a id="formatting.highlight"></a>

### Vurgulanan (işaretlenmiş) metin

Bir sayfanın vurguladığı (işaretlediği) metnin öyle olduğunun söylenip söylenmeyeceği.

Varsayılan: açık.

<a id="formatting.font_name"></a>

### Yazı tipi adı

Bir ofis belgesinde imleç ilerlerken yazı tipinin adı değiştiği yerde söylenip söylenmeyeceği.

Varsayılan: kapalı.

<a id="formatting.font_size"></a>

### Yazı tipi boyutu

Bir ofis belgesinde imleç ilerlerken yazı tipinin boyutu değiştiği yerde söylenip söylenmeyeceği.

Varsayılan: kapalı.

<a id="formatting.font_attributes"></a>

### Yazı tipi öznitelikleri

Bir ofis belgesinde imleç ilerlerken kalın, italik, altı çizili ve üstü çizili metnin, bu değiştiği yerde öyle olduğunun söylenip söylenmeyeceği.

Varsayılan: kapalı.

<a id="formatting.superscripts"></a>

### Üst simgeler ve alt simgeler

Bir ofis belgesinde imleç ilerlerken üst ve alt simge metnin, bu değiştiği yerde öyle olduğunun söylenip söylenmeyeceği.

Varsayılan: kapalı.

<a id="formatting.colors"></a>

### Renkler

Bir ofis belgesinde imleç ilerlerken metnin renklerinin değiştiği yerde söylenip söylenmeyeceği.

Varsayılan: kapalı.

<a id="formatting.style"></a>

### Stil

Bir ofis belgesinde imleç ilerlerken paragraf stilinin (Başlık 1, Gövde Metni) değiştiği yerde söylenip söylenmeyeceği.

Varsayılan: kapalı.

<a id="formatting.spelling_errors"></a>

### Yazım ve imla hataları

Bir ofis belgesinde imleç, yazım denetiminin hatalı olarak işaretlediği metne gelince bunun söylenip söylenmeyeceği.

Varsayılan: açık.

<a id="formatting.pages"></a>

### Sayfalar

Bir ofis belgesinde imleç başka bir sayfaya gelince sayfanın söylenip söylenmeyeceği.

Varsayılan: açık.

<a id="formatting.line_numbers"></a>

### Satır numaraları

Bir ofis belgesinde imleç ilerlerken satırın sayfadaki numarasının söylenip söylenmeyeceği.

Varsayılan: kapalı.

<a id="formatting.line_indentation"></a>

### Satır girintilerinin bildirimi

Bir satır okunurken satırın başındaki boşlukların nasıl bildirileceği: hiç, sözcüklerle (4 aralık, sekme), girintiyle yükselen bir tonla veya ikisiyle; yalnızca değiştiği yerde.

Seçenekler: Kapalı, Konuşma, Ses çalarak, Konuşarak ve Ses çalarak. Varsayılan: Kapalı.

<a id="formatting.ignore_blank_lines"></a>

### Satır girintilerini bildirirken boş satırları yok say

Satır girintileri bildirilirken boş satırların atlanıp atlanmayacağı; atlanırsa boş satırdan sonraki satır, ondan önceki satırla karşılaştırılır.

Varsayılan: kapalı.

<a id="formatting.indent_tone_duration"></a>

### Girinti tonu süresi (ms)

Satır girintisi tonunun milisaniye cinsinden süresi: 10 ile 2000 arası.

10 ile 2000 arası. Varsayılan: 40.

<a id="formatting.paragraph_indentation"></a>

### Paragraf girintileri

Bir ofis belgesinde imleç ilerlerken paragraf girintisinin değiştiği yerde söylenip söylenmeyeceği.

Varsayılan: kapalı.

<a id="formatting.line_spacing"></a>

### Satır aralığı

Bir ofis belgesinde imleç ilerlerken paragrafın satır aralığının değiştiği yerde söylenip söylenmeyeceği.

Varsayılan: kapalı.

<a id="formatting.alignment"></a>

### Hizalama

Bir ofis belgesinde imleç ilerlerken paragraf hizalamasının değiştiği yerde söylenip söylenmeyeceği.

Varsayılan: kapalı.

<a id="formatting.links"></a>

### Linkler

Bir ofis belgesinde imleç bir linke gelince onun link olduğunun söylenip söylenmeyeceği.

Varsayılan: açık.

<a id="formatting.comments"></a>

### Yorumlar

Bir belgedeki yorumun ve bir hesap tablosu hücresindeki yorumun orada olduğunun söylenip söylenmeyeceği.

Varsayılan: açık.

<a id="formatting.after_cursor"></a>

### İmleçten sonraki yazı biçimi değişikliklerini bildir

Bir satır okunurken satırın içinde değişen biçimin, yalnızca imlecin olduğu yerde değil, değiştiği yerde söylenip söylenmeyeceği.

Varsayılan: kapalı.

<a id="tables.spreadsheet_row"></a>

### Hesap tablolarında satırın tümünü seslendir

Bir hesap tablosunda başka bir satırın hücresine gelindiğinde satırın tümünün (ekranda olan hücrelerinin) okunup okunmayacağı.

Varsayılan: kapalı.

<a id="tables.spreadsheet_range"></a>

### Seçilen hesap çizelgesi aralığını her zaman seslendir

Bir hesap tablosunda seçim her değiştiğinde, ona eklenenin veya ondan çıkarılanın yerine seçilenin tümünün söylenip söylenmeyeceği.

Varsayılan: kapalı.

<a id="spelling.spell_error"></a>

### Yazım hatası

Yazım denetimi penceresinin gösterdiği hatalı sözcüğün harf harf de söylenip söylenmeyeceği.

Varsayılan: açık.

<a id="spelling.spell_suggestion"></a>

### Yazım önerisi

Yazım denetimi penceresinin seçtiği önerinin harf harf de söylenip söylenmeyeceği.

Varsayılan: açık.

<a id="spelling.present_context"></a>

### Hatanın bağlamını sun

Hatalı sözcüğün içinde geçtiği cümlenin sözcükten sonra söylenip söylenmeyeceği.

Varsayılan: açık.

<a id="math.language"></a>

### Dil

Formüllerin hangi dilde söyleneceği. Otomatik: çevresindeki metnin dili; o dilde matematik sözleri yoksa (Türkçede yoktur) İngilizce.

Seçenekler: Otomatik, Almanca, Yunanca, İngilizce, İspanyolca, Fince, Fransızca, Macarca, Endonezce, Norveççe, Lehçe, Portekizce, Rusça, İsveççe, Vietnamca, Çince. Varsayılan: Otomatik.

<a id="math.speech_style"></a>

### Konuşma tarzı

Formüllerin nasıl söze döküleceği: sınıfta okunduğu gibi (ClearSpeak) ya da daha kısa, bir bölümün nerede bittiği yalnızca belirsizse söylenerek (SimpleSpeak).

Seçenekler: ClearSpeak, SimpleSpeak. Varsayılan: ClearSpeak.

<a id="math.speech_verbosity"></a>

### Konuşma ayrıntı düzeyi

Bir formül için ne kadar söz kullanılacağı.

Seçenekler: Öz, Orta, Ayrıntılı. Varsayılan: Orta.

<a id="math.navigation_mode"></a>

### Varsayılan dolaşım kipi

Okların bir formülde neye göre gideceği: birbirine ait bölümlere (Geliştirilmiş), kesir, kök gibileri dışında karakterlere (Basit) ya da her karaktere (Karakter).

Seçenekler: Geliştirilmiş, Basit, Karakter. Varsayılan: Geliştirilmiş.

<a id="math.navigation_verbosity"></a>

### Dolaşım ayrıntı düzeyi

Okların bir formülde gittiği yer için ne kadar söz söyleneceği.

Seçenekler: Öz, Orta, Ayrıntılı. Varsayılan: Orta.

<a id="math.auto_zoom_out"></a>

### İki boyutlu simgelerden otomatik olarak çık

Okların bir kesrin, kökün, üssün veya tablonun sonunda oradan kendiliğinden çıkıp çıkmayacağı; kapalıyken yalnızca Yukarı ok çıkarır.

Varsayılan: açık.

<a id="math.copy_as"></a>

### Matematiği şu şekilde panoya kopyala

Control+C'nin formülde üzerinde olduğunuz bölümü ne olarak kopyalayacağı.

Seçenekler: MathML, LaTeX, ASCIIMath, Konuşma. Varsayılan: MathML.

<a id="math.braille_code"></a>

### Braille çıktı kodu

Formüllerin hangi braille koduyla gösterileceği. Otomatik: Auri'nin dilinin konuşulduğu yerde kullanılan.

Seçenekler: Otomatik, Nemeth, UEB, ASCIIMath, LaTeX, CMU, Fransızca, Rusça, İsveççe, Vietnamca. Varsayılan: Otomatik.

<a id="settings-braille"></a>

## Braille

<a id="braille.display"></a>

### Braille ekran

Auri'nin okuduklarını BRLTTY'nin sürdüğü bir braille ekranda, ekran olduğunda gösterip göstermeyeceği.

Seçenekler: Otomatik, Braille yok. Varsayılan: Otomatik.

<a id="braille.table"></a>

### Çıktı tablosu

Braille'in yazıldığı liblouis tablosu, örneğin tr-g2.ctb. Ayarlanmamışsa Auri'nin dilinin tablosu.

Varsayılan: ayarlanmamış.

<a id="braille.input_table"></a>

### Girdi tablosu

Braille ekranın klavyesinde yazılanın okunduğu liblouis tablosu, örneğin tr-g2.ctb. Ayarlanmamışsa Auri'nin dilinin tablosu.

Varsayılan: ayarlanmamış.

<a id="braille.expand_at_cursor"></a>

### İmleç altındaki sözcüğü bilgisayar braille olarak genişlet

İmlecin bulunduğu sözcüğün bilgisayar braille'i ile gösterilip gösterilmeyeceği.

Varsayılan: açık.

<a id="braille.mode"></a>

### Braille kipi

Braille ekranın ne gösterdiği: odağın, düzenleme imlecinin ya da Auri İmlecinin üzerinde olduğu şey (follow_cursors) veya Auri'nin söylediği her şey (speech_output).

Seçenekler: imleçleri takip et, konuşma çıktısını göster. Varsayılan: imleçleri takip et.

<a id="braille.show_cursor"></a>

### İmleci göster

İmlecin ekranda gösterilip gösterilmeyeceği.

Varsayılan: açık.

<a id="braille.cursor_blink"></a>

### İmleç sinyali

İmlecin yanıp sönüp sönmeyeceği.

Varsayılan: açık.

<a id="braille.cursor_blink_rate"></a>

### İmleç titreşimi (MS)

İmleç yanıp sönerken kaç milisaniye gösterileceği ve ardından kaç milisaniye gizleneceği.

200 ile 2000 arası. Varsayılan: 500.

<a id="braille.cursor_shape_focus"></a>

### Odak için imleç şekli

Braille ekran odağı ve düzenleme imlecini takip ederken imlecin noktaları.

Seçenekler: 7 ve 8'inci noktalar, 8'inci nokta, Tüm noktalar. Varsayılan: 7 ve 8'inci noktalar.

<a id="braille.cursor_shape_review"></a>

### İnceleme için imleç şekli

Braille ekran Auri İmlecini takip ederken imlecin noktaları.

Seçenekler: 7 ve 8'inci noktalar, 8'inci nokta, Tüm noktalar. Varsayılan: 8'inci nokta.

<a id="braille.show_messages"></a>

### Mesajları göster

Auri'nin mesajlarının nasıl gösterileceği: aşağıdaki süre boyunca, bir tuşa basılana kadar veya hiç.

Seçenekler: Zaman aşımını kullan, Süresiz olarak göster, Devre dışı. Varsayılan: Zaman aşımını kullan.

<a id="braille.message_timeout"></a>

### Mesaj zaman aşımı (san)

Bir mesajın ekranda kaç saniye kalacağı.

1 ile 20 arası. Varsayılan: 4.

<a id="braille.tether"></a>

### Braille taşınsın

Ekranın neyi izleyeceği: odağı ve düzenleme imlecini, Auri imlecini veya en son hangisi hareket ettiyse onu.

Seçenekler: otomatik olarak, sistem odağı, inceleme imleci. Varsayılan: otomatik olarak.

<a id="braille.routing_moves_caret"></a>

### İnceleme imlecini taşırken sistem düzenleme imlecini hareket ettir

Braille ekranın bir yönlendirme tuşu Auri İmlecini taşıdığında düzenleme imlecinin de birlikte gidip gitmeyeceği: hiçbir zaman (never), yalnızca braille ekran en son hareket eden imleci takip ederken (automatic) ya da her zaman (always).

Seçenekler: Hiçbir zaman, Sadece otomatik olarak hareket ettirilirken, Her zaman. Varsayılan: Hiçbir zaman.

<a id="braille.read_by_paragraph"></a>

### Paragraf bazında oku

Braille ekranın tek tek satırlar yerine bütün paragrafları gösterip göstermeyeceği; satır tuşları da paragraflar arasında dolaşır.

Varsayılan: kapalı.

<a id="braille.paragraph_start_marker"></a>

### Paragraf başlangıç işareti

Braille ekran bütün paragrafları gösterirken bir paragrafın önünde ne gösterileceği: hiçbir şey, bir boşluk ya da paragraf işareti (¶).

Seçenekler: Paragraf başlangıç işareti yok, Boşluk, Paragraf işareti (¶). Varsayılan: Paragraf başlangıç işareti yok.

<a id="braille.focus_context"></a>

### Odak içerik sunumu

Odağın önünde nelerin gösterileceği: değişen kapsayıcılar, sığdığı kadarı veya yalnızca geri kaydırırken.

Seçenekler: Bağlam değişimleri için ekranı doldur, Her zaman ekranı doldur, Sadece geri kaydırırken. Varsayılan: Bağlam değişimleri için ekranı doldur.

<a id="braille.interrupt_speech"></a>

### Kaydırma sırasında konuşmayı kes

Braille ekranı kaydırmanın konuşmayı durdurup durdurmayacağı. Öteki tuşları her zaman durdurur.

Varsayılan: açık.

<a id="braille.show_selection"></a>

### Seçimi göster

Seçili metnin 7 ve 8. noktalarla işaretlenip işaretlenmeyeceği.

Varsayılan: açık.

<a id="braille.speak_on_routing"></a>

### İmleç braille ekran tuşlarıyla yönlendirildiğinde imleç altındaki karakteri seslendir

Braille ekranın bir yönlendirme tuşunun imleci götürdüğü karakterin söylenip söylenmeyeceği.

Varsayılan: kapalı.

<a id="braille.speak_on_navigating"></a>

### Satır veya paragraflar arasında dolaşırken konuş

Braille ekranın tuşlarıyla gidilen satırın ya da paragrafın söylenip söylenmeyeceği.

Varsayılan: kapalı.

<a id="braille.auto_scroll_rate"></a>

### Otomatik kaydırma hızı

Otomatik kaydırma tuşuyla açıldığında braille ekranın kendi kendine ne kadar hızlı kayacağı, saniyede hücre olarak.

1 ile 20 arası. Varsayılan: 10.

<a id="braille.text_wrap"></a>

### Metin kaydırma

Braille ekranın bir sözcüğün ortası yerine sözcük sınırında bitip bitmeyeceği (word), bir sözcüğün iki hecesi arasında da bitip bitemeyeceği (syllable), sözcüğün sürdüğünü son hücreden sonra 7 ve 8'inci noktalarla gösterip göstermeyeceği (mark) ya da yalnızca her hücreyi kullanacağı (off).

Seçenekler: Sözcük sınırlarında, Sözcük veya hece sınırlarında, Sözcükler bölündüğünde işaret göster, Kapalı. Varsayılan: Sözcük sınırlarında.

<a id="braille.unicode_normalization"></a>

### Unikod normalleştirmesi

Bitişik harfler, matematikte kullanılan kalın harfler ve daire içindeki harfler gibi, harflerin başka bir yazılışı olan karakterlerin o harfler olarak gösterilip gösterilmeyeceği.

Varsayılan: kapalı.

<a id="braille.formatting_display"></a>

### Biçimlendirme gösterimi

Kalın, italik ve altı çizili metnin braille ekranda nasıl gösterileceği: hiç gösterilmez (off), braille tablosunun işaretleriyle (liblouis) veya başladığı ve bittiği yerdeki işaretlerle (tags) gösterilir; bu işaretler üstü çizili metni de bildirir.

Seçenekler: Kapalı, Liblouis, Etiketler. Varsayılan: Kapalı.

<a id="braille.spelling_errors"></a>

### Yazım ve dil bilgisi hatalarını göster

Uygulamanın yazım veya dil bilgisi hatası olarak işaretlediği metnin başladığı ve bittiği yerin braille ekranda işaretlerle gösterilip gösterilmeyeceği.

Varsayılan: kapalı.

<a id="braille.live_regions"></a>

### Canlı bölgeleri bildir

Bir sayfanın kendiliğinden bildirdiklerinin, örneğin bir sohbetteki yeni bir iletinin, braille ekranda da gösterilip gösterilmeyeceği.

Varsayılan: açık.

<a id="settings-vision"></a>

## Görsellik ve OCR

<a id="screen_curtain.enabled"></a>

### Ekranı karart

Ekranın, Auri başladığından itibaren karartılıp karartılmayacağı (ekran perdesi). Auri+Control+Escape ekranı Auri kapanana kadar karartır; iki kez basılırsa kapatılana kadar.

Varsayılan: kapalı.

<a id="screen_curtain.warn_on_load"></a>

### Ekran perdesi etkinleştirilirken her zaman uyarı göster

Auri'nin ekranı karartmadan önce sorup sormayacağı.

Varsayılan: açık.

<a id="screen_curtain.play_toggle_sounds"></a>

### Ekran Perdesi açılıp kapanırken ses çal

Ekran karartılırken ve yeniden gösterilirken bir ses çalınıp çalınmayacağı.

Varsayılan: açık.

<a id="visual_highlight.enabled"></a>

### Vurgulamayı Etkinleştir

Odağın, nesne sunucusunun ve tarama kipi imlecinin çevresine ekranda çerçeve çizilip çizilmeyeceği.

Varsayılan: kapalı.

<a id="visual_highlight.focus"></a>

### Sistem odağını vurgula

Odaktaki nesnenin çerçevelenip çerçevelenmeyeceği: kesikli mavi; aynı zamanda nesne sunucusuysa düz mavi.

Varsayılan: açık.

<a id="visual_highlight.navigator"></a>

### Nesne sunucusunu vurgula

Nesne sunucusunun çerçevelenip çerçevelenmeyeceği: düz pembe.

Varsayılan: açık.

<a id="visual_highlight.browse_mode"></a>

### Tarama kipi imlecini vurgula

Tarama kipi imlecinin çerçevelenip çerçevelenmeyeceği: sarı.

Varsayılan: açık.

<a id="ocr.language"></a>

### Tanıma dili

Tesseract'ın tanıdığı dilin kodu (eng, tur...); boşsa Auri'nin dili. Tesseract'ın o dil için verisi kurulu olmalıdır.

Varsayılan: ayarlanmamış.

<a id="ocr.auto_refresh"></a>

### Tanınan içeriği düzenli olarak yenile

Tanıma sonucunun okunurken bir buçuk saniyede bir yeniden tanınıp tanınmayacağı; yeni metin söylenir.

Varsayılan: kapalı.

<a id="ocr.auto_say_all"></a>

### Sonuç penceresinde otomatik olarak tümünü oku

Tanıma sonucunun geldiğinde baştan sona okunup okunmayacağı.

Varsayılan: kapalı.

<a id="settings-remote"></a>

## Uzaktan erişim

<a id="remote.enabled"></a>

### Uzaktan Erişimi Etkinleştir

Uzaktan erişimin, yani başka bir bilgisayarı kontrol etmenin veya kontrol edilmenin kullanılıp kullanılamayacağı.

Varsayılan: kapalı.

<a id="remote.confirm_disconnect_as_follower"></a>

### Kontrol edilirken bağlantı kesilmeden önce onay iste

Bu bilgisayarın kontrol edildiği bir oturumun bağlantısı kesilmeden önce sorulup sorulmayacağı.

Varsayılan: açık.

<a id="remote.mute_on_local_control"></a>

### Yerel bilgisayar kontrol edilirken uzaktaki bilgisayarın sesini kapat

Klavye bu bilgisayarı kontrol ederken kontrol edilen bilgisayarın konuşmasının susturulup susturulmayacağı.

Varsayılan: kapalı.

<a id="remote.autoconnect"></a>

### Auri Başlatıldıktan sonra otomatik olarak bağlan

Auri başlarken aşağıdaki oturuma katılıp katılmayacağı.

Varsayılan: kapalı.

<a id="remote.mode"></a>

### Mod

Başlangıçta katılınan oturumda bu bilgisayarın rolü: kontrol edilen veya kontrol eden.

Seçenekler: Bu bilgisayarın kontrol edilmesine izin ver, Başka bilgisayarı kontrol et. Varsayılan: Bu bilgisayarın kontrol edilmesine izin ver.

<a id="remote.server"></a>

### Sunucu

O oturumun sunucusunun nerede olduğu: mevcut olan (aşağıdaki ana bilgisayar) veya yerel olarak barındırılan (aşağıdaki bağlantı noktasında).

Seçenekler: Mevcut olanı kullan, Yerel olarak barındır. Varsayılan: Mevcut olanı kullan.

<a id="remote.host"></a>

### Ana bilgisayar

Başlangıçta katılınan sunucu: ana bilgisayar veya ana bilgisayar:bağlantı noktası.

Varsayılan: ayarlanmamış.

<a id="remote.port"></a>

### Bağlantı noktası

Bu bilgisayarda barındırılan sunucunun dinlediği bağlantı noktası.

1 ile 65535 arası. Varsayılan: 6837.

<a id="remote.key"></a>

### Anahtar

Başlangıçta katılınan oturumun anahtarı.

Varsayılan: ayarlanmamış.

<a id="settings-agent"></a>

## Auri Ajanı

<a id="agent.enabled"></a>

### Auri Ajanını etkinleştir

Auri Ajanının kullanılıp kullanılamayacağı: öndeki pencereyi okuyan ve sizin için orada çalışan bir dil modeli. O penceredekiler aşağıda seçilen sağlayıcıya gönderilir.

Varsayılan: kapalı.

<a id="agent.provider"></a>

### Sağlayıcı

Modeli kimin çalıştırdığı: Claude (Anthropic), OpenAI, Gemini (Google) veya modeli bu bilgisayarda çalıştıran Ollama.

Seçenekler: Claude (Anthropic), OpenAI, Gemini (Google), Ollama (bu bilgisayarda). Varsayılan: Claude (Anthropic).

<a id="agent.anthropic_model"></a>

### Claude modeli

Sorulan Claude modeli; boşsa Auri'nin seçtiği (claude-haiku-5-5).

Varsayılan: ayarlanmamış.

<a id="agent.openai_model"></a>

### OpenAI modeli

Sorulan OpenAI modeli; boşsa Auri'nin seçtiği (gpt-6.1-terra).

Varsayılan: ayarlanmamış.

<a id="agent.gemini_model"></a>

### Gemini modeli

Sorulan Gemini modeli; boşsa Auri'nin seçtiği (gemini-4-hydrogen).

Varsayılan: ayarlanmamış.

<a id="agent.ollama_model"></a>

### Ollama modeli

Ollama'nın çalıştırdığı model; boşsa Auri'nin seçtiği (qwen3:8b).

Varsayılan: ayarlanmamış.

<a id="agent.openai_address"></a>

### OpenAI adresi

OpenAI API'sinin sorulduğu yer, aynı API'yi başka yerde sunan bir hizmet için; boşsa OpenAI. https:// ile başlamalıdır.

Varsayılan: ayarlanmamış.

<a id="agent.ollama_address"></a>

### Ollama adresi

Ollama'nın çalıştığı yer; boşsa bu bilgisayar (http://localhost:11434). Başka bir bilgisayar https:// ile verilmelidir.

Varsayılan: ayarlanmamış.

<a id="agent.ollama_context"></a>

### Ollama bağlam boyutu (belirteç)

Ollama modelinin aklında tuttuğu belirteç sayısı. Fazlası daha uzun pencereleri okur ve daha çok bellek ister.

4096 ile 262144 arası. Varsayılan: 16384.

<a id="agent.effort"></a>

### Düşünme çabası

Modelin harekete geçmeden önce ne kadar düşündüğü. Yükseği daha yavaştır ve daha pahalıdır; otomatik, Auri'nin her sağlayıcıda en düşük fiyata işe yaradığını gördüğü düzeydir.

Seçenekler: Otomatik, Düşük, Orta, Yüksek. Varsayılan: Otomatik.

<a id="agent.permission"></a>

### Adımlardan önce sor

Ajan bir adım yapmadan önce Auri'nin ne zaman sorduğu: her adımdan önce, önemli adımlardan önce (gönderme, silme, satın alma, yayımlama) veya hiçbir zaman. Parola alanına yazmadan önce her zaman sorulur.

Seçenekler: Her adımdan önce, Önemli adımlardan önce, Hiçbir zaman. Varsayılan: Önemli adımlardan önce.

<a id="agent.speak_steps"></a>

### Her adımı söyle

Ajan bir adım yaparken adımın söylenip söylenmeyeceği.

Varsayılan: açık.

<a id="agent.chat_returns"></a>

### Ajan yanıt verdiğinde sohbeti geri getir

Ajan yanıt verdiğinde sohbet penceresinin kendiliğinden yeniden açılıp açılmayacağı. Kapalıyken yanıt söylenir ve sohbet tuşuyla açıldığında orada durur.

Varsayılan: kapalı.

<a id="agent.per_application"></a>

### Her uygulama için ayrı sohbet

Her uygulamanın ajanla kendi sohbetinin olup olmayacağı: başka bir uygulamada açılan sohbet boş başlar ve bir uygulamada konuşulanlar, sohbet o uygulamada yeniden açıldığında yine oradadır. Kapalıyken tüm uygulamalar için tek bir sohbet vardır.

Varsayılan: açık.

<a id="agent.screenshots"></a>

### Pencere görüntülerine izin ver

Ajanın, ekran okuyucuya hiçbir şey sunmayan pencereler için öndeki pencerenin görüntüsünü modele gönderip gönderemeyeceği.

Varsayılan: kapalı.

<a id="agent.max_steps"></a>

### Bir görevin en çok adım sayısı

Ajan durmadan önce bir görevin en çok kaç tur sürebileceği.

3 ile 100 arası. Varsayılan: 25.

<a id="agent.timeout"></a>

### Yanıt zaman aşımı (saniye)

Modelin yanıt vermesi için tanınan süre, saniye olarak.

10 ile 900 arası. Varsayılan: 120.

<a id="agent.instructions"></a>

### Ajan için talimatlarınız

Auri'nin kendi talimatlarının yanında ajana söyledikleriniz: size nasıl hitap edeceği, neleri aklında tutacağı.

Varsayılan: ayarlanmamış.

<a id="settings-resources"></a>

## Kaynak İzleyici

<a id="resource_monitor.lock_layer"></a>

### Katman komutuna basıldığında Kaynak İzleyici katmanını kilitle

Kaynak İzleyici tuşlarının, Escape'e ya da bu tuşlardan olmayan bir tuşa basılana kadar açık kalması için Auri+Shift+E'ye kaç kez basılacağı: bir kez ya da art arda (iki kez). Art arda seçiliyken bir kez basılırsa tuşlar bir bildirimden sonra kapanır.

Seçenekler: Bir kez, Art arda. Varsayılan: Bir kez.

<a id="resource_monitor.temperature_unit"></a>

### Sıcaklık birimi

Kaynak İzleyicinin sıcaklıkları söylediği birim.

Seçenekler: Santigrat, Fahrenhayt. Varsayılan: Santigrat.

<a id="resource_monitor.wifi_notices"></a>

### Wi-Fi bağlantı durumu bildirimi

Bilgisayarın bir kablosuz ağa bağlandığının ya da bağlantının kesildiğinin, kablosuz aygıtların etkinleştirildiğinin ya da devre dışı bırakıldığının kendiliğinden nasıl bildirileceği: hiç (kapalı), iletiyle, sesle ya da ikisiyle birden.

Seçenekler: Kapalı, İleti, Ses, İleti ve ses. Varsayılan: İleti ve ses.

<a id="resource_monitor.size_notation"></a>

### Bellek ve depolama boyutu gösterimi

Kaynak İzleyicinin boyutları nasıl yazdığı: 6.40G (geleneksel), 6.40 GB (alternatif), 6.40 gigabayt (ayrıntılı), 6.40 GiB (IEC), hepsi 1024 tabanlı; ya da 1000 tabanlı 6.87 GB (SI).

Seçenekler: Geleneksel (K, M, G), Alternatif (KB, MB, GB), Ayrıntılı (kilobayt, megabayt), IEC (KiB, MiB, GiB), SI ondalık (kB, MB, GB). Varsayılan: Alternatif (KB, MB, GB).
