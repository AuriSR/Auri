<a id="GettingStarted"></a>

# Başlarken

<a id="AuriKey"></a>

## Auri Tuşu

Auri'nin komutlarının çoğu, Auri tuşuyla birlikte basılan bir tuştur. Varsayılan Auri tuşları insört ve numaratör insört tuşlarıdır (Num Lock kapalıyken sayısal tuş takımının 0 tuşu). Büyük harf kilidi tuşu da Auri tuşu olabilir.

Auri tuşlarını Klavye ayarlarındaki [Auri değişken tuşlarını seçin](settings.md#keyboard.auri_keys) bölümünde seçersiniz: insört, numaratör insört ve büyük harf kilidi. En az biri işaretli olmalıdır. Değişiklik hemen geçerli olur.

Auri tuşunu basılı tuttuğunuz sürece bastığınız her tuş uygulamaya değil Auri'ye gider. Bir tuşun komutu yoksa hiçbir şey olmaz ve Auri bir şey söylemez.

Bir Auri tuşunu kendi işi için kullanmak istiyorsanız ona hızlıca iki kez basın. İnsört tuşu o zaman uygulamaya ulaşır; büyük harf kilidi tuşu kilidi açıp kapatır ve Auri "Büyük harf kilidi açık" ya da "Büyük harf kilidi kapalı" der. İki basışın ne kadar hızlı olması gerektiğini [Çoklu tuş basımı süresi (ms)](settings.md#keyboard.multiple_press_timeout) ayarı belirler.

Bir X11 oturumunda büyük harf kilidini Auri tuşu olarak kullanmak, Auri çalıştığı sürece X sunucusunun klavye ayarlarını değiştirir. Auri kapanırken onları geri koyar. Auri zorla sonlandırıldıysa ve büyük harf kilidi artık kilitlemiyorsa `auri recover` komutunu çalıştırın.

<a id="EmergencyKeys"></a>

## Klavye Yanıt Vermezse

İki şift tuşunu basılı tutup escape tuşuna basın. Auri klavyeyi hemen bırakır ve "Klavye serbest bırakıldı. Auri yeniden başlatılana kadar Auri komutları kapalı" der. Auri odağı okumayı sürdürür, ancak siz onu yeniden başlatana kadar komutları kapalıdır.

<a id="KeyboardLayouts"></a>

## Klavye Düzenleri

Auri'de NVDA'daki gibi iki tuş takımı vardır: masa üstü düzeni ve dizüstü düzeni. Varsayılan olan masa üstü düzeni, Auri imleci için sayısal tuş takımını kullanır. Dizüstü düzeni sayısal tuş takımı olmayan klavyeler içindir. Onu Klavye ayarlarındaki [Klavye düzeni](settings.md#keyboard.layout) ayarıyla seçin.

Bu kılavuz önce masa üstü tuşunu, farklıysa ardından dizüstü tuşunu verir.

<a id="InputHelp"></a>

## Girdi Yardımı

Tuşların nerede olduğunu ve ne yaptıklarını öğrenmek için Auri+1 tuşlarına basın. Auri "girdi yardımı, açık. Kapatmak için Auri+1 kısayoluna tekrar basın." der.

Girdi yardımı açıkken bastığınız her tuşun adı söylenir, ardından bulunduğunuz yerde komutunun ne yaptığı söylenir. Hiçbir komut çalışmaz ve hiçbir tuş uygulamaya ulaşmaz. Kapatmak için Auri+1 tuşlarına yeniden basın; Auri "girdi yardımı, kapalı" der.

<a id="AuriMenu"></a>

## Auri Menüsü

Auri menüsünü açmak için herhangi bir yerde Auri+N tuşlarına basın. Menüde şu ögeler vardır:

* Ayarlar...
* Konuşma sözlüğü (bir alt menü)
* Noktalama/imla Sözlüğü...
* Girdi Hareketleri...
* Uzaktan erişim (bir alt menü)
* Araçlar (Konuşma görüntüleyicinin, [Eklentilerin](add-ons.md#AddOnsWindow), [Auri Ajanının](auri-agent.md#AuriAgent) ve [Wine öneklerinin](applications.md#WinePrefixes) bulunduğu bir alt menü)
* Konfigürasyon profilleri...
* Fabrika ayarlarına dön
* Yardım (bu rehberin, [Güncelleme kontrolü...](installation.md#Updating) ögesinin ve Auri hakkında... ögesinin bulunduğu bir alt menü)
* Bekleyen güncellemeyi kur, yalnızca indirdiğiniz bir [güncelleme](installation.md#Updating) beklerken
* Çıkış

Yukarı ve aşağı ok tuşlarıyla dolaşın; home ve end ilk ve son ögeye gider. Bir harfe basarak o harfle başlayan sonraki ögeye gidin. Bir ögeyi seçmek için enter tuşuna basın. Sağ ok bir alt menüyü açar, sol ok ya da escape alt menüden geri döner. Menüdeyken escape menüyü kapatır ve sizi bulunduğunuz uygulamaya geri götürür.

<a id="FirstKeys"></a>

## Önce Öğrenilecek Tuşlar

En sık kullanılan tuşlar bunlardır. Hepsi [Girdi Hareketleri](#InputGestures) penceresinde değiştirilebilir.

| Ad | Tuş | Açıklama |
|---|---|---|
| Konuşmayı durdur | kontrol | Konuşmayı hemen durdurur. |
| Auri menüsünü aç | Auri+N | Auri menüsünü gösterir. |
| Girdi yardımı | Auri+1 | Girdi yardımını açar ya da kapatır. |
| Auri'yi kapat | Auri+Q | Ekran okuyucuyu kapatır. |
| Auri'yi yeniden başlat | Auri+kontrol+Q | Ekran okuyucuyu yeniden başlatır. |
| Konuşma modu | Auri+S | Sonraki konuşma moduna geçer. |
| Odağı bildir | Auri+sekme | Odaklanılan nesneyi okur. İki kez basıldığında adı harf harf okunur. |
| Pencere başlığını oku | Auri+T | Etkin pencerenin başlığını okur. İki kez basıldığında harf harf okunur. Üç kez basılırsa panoya kopyalanır. |
| Geçerli satırı oku | Auri+yukarı ok (dizüstü: Auri+L) | Düzenleme imlecinin bulunduğu satırı okur. İki kez basıldığında harf harf okunur. |
| Seçimi oku | Auri+şift+yukarı ok (dizüstü: Auri+şift+S) | Seçili metni okur. |
| Hepsini oku | Auri+aşağı ok (dizüstü: Auri+A) | İmlecin bulunduğu yerden, imleci de taşıyarak metnin sonuna kadar okur. Herhangi bir tuş okumayı durdurur. |
| Pencereyi oku | Auri+B | Etkin penceredeki tüm kontrolleri okur. |
| Durum çubuğunu oku | Auri+end (dizüstü: Auri+şift+end) | Etkin pencerenin durum çubuğunu okur. İki kez basıldığında harf harf okunur. Üç kez basılırsa panoya kopyalanır. |
| Son duyuruyu yinele | Auri+X | Son duyuruyu yeniden söyler. |
| Saati ve tarihi bildir | Auri+F12 | Bir kez basıldığında saati, iki kez basıldığında tarihi söyler. |
| Tarama kipiyle odak kipi arasında geçiş yap | Auri+aralık | Belgede: tarama kipiyle odak kipi arasında geçiş yapar. |
| Sonraki tuşu görmezden gel | Auri+F2 | Bastığınız sonraki tuş doğrudan uygulamaya gider. |
| Uyku kipi | Auri+şift+S (dizüstü: Auri+şift+Z) | Etkin uygulama için uyku kipini açıp kapatır. |

Uyku kipi kendi konuşan uygulamalar içindir. Açıkken Auri o uygulama hakkında hiçbir şey söylemez ve onun hiçbir tuşunu almaz; aynı tuşa yeniden basmak onu kapatır ve Auri "Uyku kipi kapalı" der. Uyku kipi Auri kapanana kadar sürer. NVDA'dan farklı olarak, uyku kipindeki bir uygulamada Auri'nin öbür tuş komutları hiçbir şey yapmaz.

<a id="StoppingSpeech"></a>

## Konuşmayı Durdurmak

Konuşmayı hemen durdurmak için kontrol tuşuna basın. Bastığınız başka her tuş da konuşmayı durdurur; yalnız başına basılan şift, alt, windows ve kilit tuşları bunun dışındadır. Konuşmayı durdur komutunun başka bir tuşu yoktur, ama [Girdi Hareketleri](#InputGestures) penceresinde ona bir tuş verebilirsiniz.

Auri'de, NVDA'daki şift tuşu gibi konuşmayı duraklatıp kaldığı yerden sürdüren bir komut yoktur. Auri'de şift tuşu konuşmayı ne durdurur ne de duraklatır.

Oyun oynuyorsanız bir oyun kumandası da bir tuş gibi konuşmayı durdurabilir: Klavye ayarlarındaki [Oyun kumandalarıyla konuşmayı kesme](settings.md#keyboard.controller_speech_interrupt) ayarına bakın.

<a id="SpeechModes"></a>

## Konuşma Modları

Auri'de NVDA'nın dört konuşma modu vardır:

* Konuşma: Auri her zamanki gibi konuşur. Auri her zaman bu modda başlar.
* İsteğe bağlı: Auri yalnızca bir şey bildiren bir komut kullandığınızda konuşur; örneğin pencere başlığını, geçerli satırı ya da odağı okuduğunuzda veya hepsini oku komutunda. Odak ya da imleç hareket ettiğinde konuşmaz.
* Kapalı: Auri hiçbir şey söylemez, ama uyku kipinden farklı olarak komutları çalışmaya devam eder.
* Bipleme: Auri'nin söyleyeceği her şeyin yerine kısa bir bip sesi duyulur.

Sonraki moda geçmek için Auri+S tuşlarına basın: konuşmadan isteğe bağlıya, kapalıya, biplemeye ve yeniden konuşmaya. Auri yeni modu söyler, örneğin "Konuşma modu, isteğe bağlı". Konuşma modu saklanmaz: Auri her başlayışında konuşma modunda başlar. Auri'nin sesleri, örneğin tarama kipinin sesi, her modda duyulur.

<a id="SettingsWindow"></a>

## Ayarlar Penceresi

Ayarlar penceresini açmak için Auri menüsünde Ayarlar...'ı seçin. Auri'nin bütün ayarları bu pencerededir. Pencerenin başlığı hangi kategoride olduğunuzu ve hangi konfigürasyonu değiştirdiğinizi söyler, örneğin "Auri Ayarları: Genel (normal konfigürasyon)".

Kategoriler soldaki listededir: [Genel](settings.md#settings-general), [Konuşma](settings.md#settings-speech), [Klavye ve Fare](settings.md#settings-keyboard), [Nesneler ve Auri İmleci](settings.md#settings-presentation), [Tarama Kipi](settings.md#settings-browse), [Belgeler](settings.md#settings-formatting), [Braille](settings.md#settings-braille), [Görsellik ve OCR](settings.md#settings-vision) ve [Uzaktan erişim](settings.md#settings-remote).

Pencereyi kullanmak için:

* Kategoriler arasında yukarı ve aşağı ok tuşlarıyla dolaşın. Bir kategorinin ayarları hemen gösterilir.
* Kategorinin ayarları arasında, ardından Tamam, İptal ve Uygula düğmelerine gitmek için sekme tuşuna basın. Auri her ayarın açıklamasını ayardan sonra okur.
* Bir seçim kutusunda yukarı ve aşağı ok tuşları ile bir seçeneğin ilk harfi hemen seçer; alt+aşağı ok listeyi açar.
* kontrol+sekme ve kontrol+şift+sekme, pencerenin her yerinden sonraki ve önceki kategoriye gider.
* Tamam ya da enter değişikliklerinizi kaydeder ve pencereyi kapatır.
* Uygula değişikliklerinizi kaydeder ve pencereyi açık bırakır.
* İptal ya da escape pencereyi kapatır ve hiçbir şeyi değiştirmez.

Bazı kategoriler NVDA'daki gibi doğrudan bir tuşla açılabilir:

| Ad | Tuş | Açıklama |
|---|---|---|
| Genel ayarlar | Auri+kontrol+G | Auri genel ayarlar iletişim kutusunu gösterir. |
| Konuşma ayarları | Auri+kontrol+V | Auri konuşma ayarları iletişim kutusunu gösterir. |
| Sentezleyici seç | Auri+kontrol+S | [Sentezleyici seçin iletişim kutusunu](speech.md#SelectSynthesizer) gösterir. |
| Klavye ayarları | Auri+kontrol+K | Auri klavye ayarları iletişim kutusunu gösterir. |
| Braille ayarları | Auri+kontrol+A | Auri braille ayarları iletişim kutusunu gösterir. |
| Fare ayarları | Auri+kontrol+M (yalnızca masa üstü düzeni) | Auri fare ayarları iletişim kutusunu gösterir. |
| Nesne sunum ayarları | Auri+kontrol+O (yalnızca masa üstü düzeni) | Auri nesne sunum ayarları iletişim kutusunu gösterir. |
| Tarama kipi ayarları | Auri+kontrol+B | Auri tarama kipi ayarları iletişim kutusunu gösterir. |
| Belge format ayarları | Auri+kontrol+D | Auri belge format ayarları iletişim kutusunu gösterir. |

Bir değişiklik, Tamam'a ya da Uygula'ya bastığınız anda geçerli olur. Hiçbir ayar için Auri'yi yeniden başlatmak gerekmez. Bir değer kabul edilmezse Auri bunun hangi kategoride ve hangi ayarda olduğunu söyler ve hiçbir şey değişmez.

<a id="SavingSettings"></a>

## Ayarlar Nasıl Kaydedilir

Her değişiklik hemen kaydedilir. Bu, ayarlar penceresi için de, [sentezleyici ayar zinciri](speech.md#SpeechSettingsRing) için de, noktalama düzeyi için Auri+P ya da yazılan karakterler için Auri+2 gibi bir şeyi açıp kapatan komutlar için de böyledir. Auri'de "Konfigürasyonu kaydet" ya da "Kaydedilmiş konfigürasyona dön" komutları yoktur. Konuşma modu ve uyku kipi saklanmaz: Auri her zaman konuşma modunda ve uyku kipi kapalı olarak başlar.

Bir [konfigürasyon profili](configuration-profiles.md#ConfigurationProfiles) düzenleniyorsa değişiklikler normal konfigürasyona değil o profile gider.

Ayarlarınız `~/.config/auri` klasöründedir:

* `config.toml` ayarlarınızı, yalnızca varsayılandan farklı olanları tutar;
* `keymap.toml` değiştirdiğiniz kısayolları tutar;
* `dictionaries` klasörü konuşma sözlüklerinizi, `profiles` klasörü konfigürasyon profillerinizi tutar.

`auri config path` ayar dosyasının nerede olduğunu söyler. `auri config show` her ayarı değeriyle listeler, `auri config default` ise her ayarın açıklandığı eksiksiz bir ayar dosyası yazdırır.

`config.toml` dosyasını elle düzenleyebilirsiniz; bunu Auri çalışmıyorken yapın ya da sonra Auri'yi yeniden başlatın. Dosyadaki bir hata Auri'nin başlamasını hiçbir zaman engellemez: Auri o ayar için varsayılanı kullanır ve bir kez, örneğin "Yapılandırma dosyasında 2 sorun var. Dinlemek için auri config check komutunu çalıştırın" der. Ardından `auri config check` her sorunu tek tek söyler. Hiç okunamayan bir dosyanın adı değiştirilir, dosya asla silinmez, ve varsayılanlar kullanılır.

Auri'yi bir kereliğine, ayarlarınızı okumadan ve yazmadan, bütün varsayılan ayarlarla başlatmak için `auri --safe-mode` komutunu çalıştırın.

<a id="FactoryDefaults"></a>

## Fabrika Ayarlarına Dönmek

Auri menüsünde Fabrika ayarlarına dön ögesini seçin. Auri "Tüm ayarları fabrika varsayılanlarına sıfırlamak istediğinizden emin misiniz? Bu geri alınamaz." diye sorar. Başta Hayır seçilidir. Evet'i seçin; Auri "Fabrika ayarlarına dönüldü" der.

Her ayar varsayılanına döner ve her konfigürasyon profili devre dışı bırakılır; profillerin kendileri silinmez. Kısayollarınız değişmez: [Girdi Hareketleri](#InputGestures) penceresinin kendi sıfırlaması vardır.

<a id="InputGestures"></a>

## Girdi Hareketleri

Girdi Hareketleri penceresinde Auri'nin bütün komutlarının tuşlarını görür, onları ekler, değiştirir ve kaldırırsınız. Pencereyi Auri menüsündeki Girdi Hareketleri... ögesiyle açın.

Komutlar NVDA'daki gibi kategorilere göre bir ağaçtadır: Tarama kipi, Konfigürasyon, Konuşma, Sistem odağı vb. Her komut adıyla gösterilir. Bir komutun ne yaptığını ayrıntılı duymak için Auri+1 ile girdi yardımını açıp komutun tuşuna basın.

* Ağaçta ok tuşlarıyla dolaşın: sağ ok bir kategoriyi açar, sol ok kapatır. Bir komutun kısayollarını altında görmek için onu açın.
* şift+sekme filtre alanına gider. Oraya sözcükler yazın; ağaç yalnızca adında bu sözcüklerin hepsi geçen komutları gösterir.
* sekme, ağaçtan orada çalışan düğmelere gider: Ekle, Değiştir, Kaldır, Fabrika ayarlarına sıfırla, ardından Tamam ve İptal.

Bir kısayol eklemek için komutu seçip Ekle'ye basın. Ardından yeni kısayola basın; bu kısayol hiçbir şey çalıştırmaz. Auri kısayolun hangi klavyeler için olduğunu sorar: yalnızca geçerli düzen, örneğin "masa üstü klavye", ya da "klavye, tüm düzenler". Escape vazgeçer. O kısayol başka bir komutta zaten varsa Auri onu bunun yerine bu komuta verip vermeyeceğini sorar.

Bir kısayolu kaldırmak için onu seçip Kaldır'a ya da delete tuşuna basın. Fabrika ayarlarına sıfırla, Auri'nin bütün yerleşik kısayollarını geri getirir.

Değişiklikleriniz Tamam'a bastığınızda geçerli olur ve `keymap.toml` dosyasına kaydedilir. İptal hiçbir şeyi değiştirmez.

Auri tuşu içermeyen bir kısayol yalnızca tek harfle dolaşım gibi tarama kipi komutlarına verilebilir; öbür komutlar için reddedilir, çünkü tuş her uygulamadan alınmış olurdu. Tarama kipinin ok tuşları, home, end, önceki sayfa ve sonraki sayfa tuşları NVDA'daki gibi listelenmez. Belgelerdeki sekme ve escape tuşları ile Auri'nin kendi listelerinin tuşları değiştirilemez.
