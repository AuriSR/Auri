<a id="Text"></a>

# Metni Okuma ve Düzenleme

Odak yazı alanı, belge ya da uçbirim gibi metin içeren bir nesnedeyken metin içinde sistem düzenleme imleciyle dolaşırsınız. Bu bölüm okurken, seçerken ve yazarken Auri'nin ne söylediğini anlatır.

<a id="SystemCaret"></a>

## Sistem Düzenleme İmleciyle Dolaşım

Düzenleme imlecini her zamanki gibi yön tuşları, home, end, önceki sayfa, sonraki sayfa ve kontrol tuşuyla hareket ettirin. Auri şunları söyler:

| Yaptığınız | Auri'nin söylediği |
|---|---|
| karakter karakter (sol ok, sağ ok) ya da satırın başına veya sonuna (home, end) gitmek | İmleçteki karakter; adı varsa adıyla, örneğin "aralık" ya da "nokta"; büyük harf [seçtiğiniz gibi](speech.md#CapitalLetters) belirtilir. Satırın ya da metnin sonunda "boş". |
| sözcük sözcük gitmek (kontrol+sol ok, kontrol+sağ ok) | Sözcük. |
| satır satır (yukarı ok, aşağı ok), sayfa sayfa ya da metnin başına veya sonuna (kontrol+home, kontrol+end) gitmek | Satır. Boş bir satır için "boş". |
| paragraf paragraf gitmek (kontrol+yukarı ok, kontrol+aşağı ok) | Paragraf. |
| backspace tuşuna basmak | Sildiğiniz karakter. |
| kontrol+backspace tuşlarına basmak | Sildiğiniz sözcük. Parolada kaç karakterin silindiği. |
| delete tuşuna basmak | Ardından imlecin üzerinde olan karakter. |
| kontrol+delete tuşlarına basmak | Ardından imlecin üzerinde olan sözcük. |
| yapıştırmak | Yapıştırdığınız metin. 500 karakterden uzunsa kaç karakter yapıştırıldığı. |
| odağı bir yazı alanına taşımak | Adı ve türü, ardından imlecin bulunduğu satır. Okunabilen ama değiştirilemeyen bir alan için "salt okunur" da denir. |

Bazı programlar yardım sayfası veya lisans gibi, okunabilen ama değiştirilemeyen uzun metinler gösterir ve ok tuşlarıyla bunları yalnızca kaydırır. Qt ile yazılmış programlarda düzenleme imlecini orada Auri kendisi hareket ettirir; böylece metni her metin gibi satır, sözcük ve karakter olarak okuyabilirsiniz.

Programlar kontrol+sağ okun nerede duracağı konusunda birbirinden ayrılır. Auri imlecin nerede durduğuna bakar ve geçtiği ya da üzerine geldiği sözcüğü söyler; böylece hiçbir sözcük iki kez söylenmez ve hiçbiri atlanmaz.

İmleç sizin bir tuşunuz olmadan hareket ettiğinde, örneğin program onu kendisi taşıdığında, Auri bir şey söylemez. Hızlı hareket ettiğinizde yalnızca son konum söylenir.

| Ad | Masaüstü tuşu | Dizüstü tuşu | Açıklama |
|---|---|---|---|
| Geçerli satırı oku | Auri+yukarı ok | Auri+L | Düzenleme imlecinin bulunduğu satırı okur. İki kez basıldığında harf harf okur. |
| Seçimi oku | Auri+şift+yukarı ok | Auri+şift+S | Seçili metni okur; seçim yoksa "Seçim yok" der. |
| Hepsini oku | Auri+aşağı ok | Auri+A | İmleçten metnin sonuna kadar, imleci de taşıyarak okur. Bkz. [Tümünü Okuma](#SayAll). |
| Biçimlendirmeyi bildir | Auri+F | Auri+F | İmleçteki biçimi söyler. Bkz. [Belge Formatları](#DocumentFormatting). |
| Düzenleme imlecinin konumunu bildir | Auri+numaratör delete | yok | İmlecin metnin yüzde kaçında olduğunu ve karakterinin ekranda nerede olduğunu söyler, örneğin "%65, 10, 160 konumunda". Metin yoksa odaktaki nesnenin ekrandaki yerini söyler. İki kez basıldığında nesnenin yerini söyler. |

Bir sözcüğün harflerini her harf için bir sözcükle, örneğin "Lüleburgaz" diye dinlemek için [Auri İmlecini](auri-cursor.md#ReviewingText) kullanın. Auri İmleci düzenleme imlecini takip ettiğinden, geçerli sözcük ve geçerli karakter tuşları imleçteki metni okur.

<a id="Selection"></a>

## Metin Seçme

Metni her zamanki gibi seçin: imleci hareket ettiren bir tuşla birlikte şift tuşuyla ya da kontrol+A gibi programın bir kısayoluyla. Auri seçime ekleneni, örneğin "dünya seçildi", ya da seçimden çıkarılanı, örneğin "dünya seçili değil", söyler. Uzun bir seçim karakter sayısıyla söylenir.

Seçili olanın tümünü dinlemek için Auri+şift+yukarı ok tuşlarına basın (dizüstü düzeninde Auri+şift+S). Auri metni ve ardından "seçili" sözcüğünü söyler.

<a id="WindowText"></a>

## Pencerenin Metni

İçinde olduğunuz pencerenin tüm metnini ayrı bir pencerede görmek için Auri+kontrol+W tuşlarına basın.
Metni orada yön tuşlarıyla okur, şift ile seçer, kontrol+C ile veya Kopyala düğmesiyle kopyalarsınız; programın kendisi seçmeye izin vermese de.
Pencerede, tuşa bastığınız anda ne varsa o vardır; programın bildirdiği kadarıyla, kaydırılıp görünmeyen bölümler de. Parola alanlarının içindekiler alınmaz. Çok uzun bir metin kesilir ve son satırı bunu söyler.
Escape pencereyi kapatır.

<a id="SayAll"></a>

## Tümünü Okuma

Hepsini oku komutu imleçten metnin sonuna kadar okur ve okurken imleci de taşır. Auri+aşağı ok tuşlarına basın (dizüstü düzeninde Auri+A). Herhangi bir tuş okumayı durdurur; imleç en son okunan satırda kalır, böylece oradan devam edebilirsiniz.

Auri satır sonlarında duraklamadan okur: bir sonraki satırda devam eden bir cümle tek bir cümle olarak okunur.

Tarama kipinde aynı tuş belgeyi okur; bkz. [Tarama Kipi](browse-mode.md#BrowseMode). Auri İmlecinin kendine ait bir tümünü okuma komutu vardır; bkz. [Auri İmleciyle Tümünü Okuma](auri-cursor.md#ReviewSayAll).

[Tümünü okuma ve Braille ile okuma sırasında ekranın kapanmasını engelle](settings.md#general.keep_display_on) açıkken, tümünü okuma sürdükçe Auri masaüstünün ekranı karartmasını ya da kilitlemesini engeller. Bu ayar varsayılan olarak açıktır.

<a id="TypingEcho"></a>

## Yazarken Seslendirme

Bir yazı alanına yazarken Auri yazdığınızı söyler. [Klavye ve Fare](settings.md#settings-keyboard) kategorisindeki [Yazarken seslendir](settings.md#keyboard.echo) ayarı neyin söyleneceğini seçer:

* Karakterler (varsayılan): yazdığınız her karakter.
* Sözcükler: bitirdiğiniz her sözcük.
* Karakterler ve sözcükler: ikisi birden.
* Kapalı: hiçbir şey.

Auri yazılanı yalnızca metnin düzenlendiği yerlerde seslendirir.

Bitirdiğiniz sözcük hatalı yazılmışsa ve uygulama yazarken yazım denetimi yapıyorsa (Firefox, Chromium, LibreOffice ve GTK düzenleyicileri yapar) kısa bir vızıltı çalınır. Aynı kategorideki [Yazarken yazım hataları için ses çal](settings.md#keyboard.alert_for_spelling_errors) bunu kapatır. Sesin çalınması için [Yazım ve imla hataları](settings.md#formatting.spelling_errors) da açık olmalıdır.

| Ad | Masaüstü tuşu | Dizüstü tuşu | Açıklama |
|---|---|---|---|
| Yazılan karakterleri seslendir | Auri+2 | Auri+2 | Yazılan karakterlerin seslendirilmesini açar ya da kapatır: "Yazılan karakterleri seslendir, Sadece yazım alanlarında" ya da "Yazılan karakterleri seslendir, Kapalı". |
| Yazılan sözcükleri seslendir | Auri+3 | Auri+3 | Yazılan sözcüklerin seslendirilmesini açar ya da kapatır. |
| Komut tuşlarını seslendir | Auri+4 | Auri+4 | Karakter yazmayan tuşların, örneğin "aşağı ok" ya da "kontrol+A", bastığınız anda seslendirilmesini açar ya da kapatır. Varsayılan olarak kapalıdır. |

<a id="PasswordFields"></a>

## Parola Alanları

Bir parola alanında ve ona benzeyen her yerde Auri, yazdığınız, sildiğiniz ya da üzerinden geçtiğiniz her karakter için "yıldız" der. Parola alanının bir satırı "gizli" sözcüğü ve karakter sayısıyla söylenir. Auri bir parola alanının içeriğini asla okumaz, harf harf söylemez ve kopyalamaz.

<a id="LineIndentation"></a>

## Satır Girintileri

Auri bir satırın ne kadar içeriden başladığını, yani başındaki boşlukları bildirebilir. Bu, program kodunda ve girintinin önemli olduğu başka metinlerde işe yarar. Nasıl bildirileceğini [Belgeler](settings.md#settings-formatting) kategorisindeki [Satır girintilerinin bildirimi](settings.md#formatting.line_indentation) ayarıyla seçin:

* Kapalı (varsayılan): girinti bildirilmez.
* Konuşma: sözcüklerle, örneğin "4 aralık", "sekme", girintisiz bir satır için de "girinti yok".
* Ses çalarak: kısa bir tonla. Girinti derinleştikçe ton incelir.
* Konuşarak ve Ses çalarak: ikisi birden.

Girinti yalnızca değiştiğinde bildirilir: bir önceki satırla aynı girintideki bir satır için girinti söylenmez. Tonlar yalnızca [konuşma modu](getting-started.md#SpeechModes) "konuşma" iken çalınır.

Girinti şu durumlarda bildirilir: bir metinde, bir LibreOffice belgesinde ve bir uçbirimde satır satır gittiğinizde; Auri+yukarı ok ile geçerli satırı okuduğunuzda; Auri İmleci satır satır hareket ettiğinde; tarama kipinde satır satır gittiğinizde; odak, satırı girintili bir metne geldiğinde. Tümünü okurken ve karakter, sözcük ya da paragraf ile hareket ederken bildirilmez.

[Satır girintilerini bildirirken boş satırları yok say](settings.md#formatting.ignore_blank_lines) (varsayılan olarak kapalı) boş satırları atlar: boş bir satırdan sonraki satır, boş satırdan önceki satırla karşılaştırılır. [Girinti tonu süresi (ms)](settings.md#formatting.indent_tone_duration) tonun ne kadar süreceğini belirler; varsayılan değeri 40 milisaniyedir.

Bu ayarları iki komut değiştirir. Bu komutların tuşu yoktur; ama [Girdi Hareketleri](getting-started.md#InputGestures) penceresinde, Belge biçimlendirme kategorisinde onlara tuş atayabilirsiniz.

| Ad | Masaüstü tuşu | Dizüstü tuşu | Açıklama |
|---|---|---|---|
| Satır girintilerinin bildirimi | yok | yok | Satır girintilerinin bildirim seçenekleri arasında geçiş yapar, örneğin "Satır girintisi bildirimi Ses çalarak". |
| Satır girintilerini bildirirken boş satırları yok say | yok | yok | Satır girintilerinin bildiriminde boş satırların yok sayılması ayarını açar ya da kapatır. |

<a id="DocumentFormatting"></a>

## Belge Formatları

İmleçteki metnin biçimini dinlemek için Auri+F tuşlarına basın: önce satırın girintisi sözcüklerle, ardından yazı tipi, boyutu, renkleri ve hizalama söylenir. Örneğin bir sekmeyle girintili bir satırda Auri önce "sekme" der, kısa bir duraklamadan sonra da yazı tipini ve öteki biçim bilgilerini söyler. LibreOffice Writer belgesinde paragrafın stilini de söyler. Söylenecek bir şey yoksa "Yazı biçimi bilgisi mevcut değil" der.

Bir ofis belgesinin metninde imleci hareket ettirirken Auri biçimin değiştiği yerleri de, tuşun ilerlediği metinden önce söyleyebilir; örneğin imleç kalın metne girerken "kalın" der. Neyin bildirileceğini [Belgeler](settings.md#settings-formatting) kategorisi seçer:

* [Yazı tipi adı](settings.md#formatting.font_name), varsayılan olarak kapalı.
* [Yazı tipi boyutu](settings.md#formatting.font_size), varsayılan olarak kapalı.
* [Yazı tipi öznitelikleri](settings.md#formatting.font_attributes): kalın, italik, altı çizili ve üstü çizili. Varsayılan olarak kapalı.
* [Üst simgeler ve alt simgeler](settings.md#formatting.superscripts), varsayılan olarak kapalı.
* [Renkler](settings.md#formatting.colors), varsayılan olarak kapalı.
* [Stil](settings.md#formatting.style): paragrafın stili, örneğin Başlık 1. Varsayılan olarak kapalı.
* [Yazım ve imla hataları](settings.md#formatting.spelling_errors): imleç yanlış yazılmış bir sözcüğe gelince "yazım hatası", oradan çıkınca "yazım hatası dışı". Varsayılan olarak açık.
* [Hizalama](settings.md#formatting.alignment), varsayılan olarak kapalı.
* [Satır aralığı](settings.md#formatting.line_spacing), varsayılan olarak kapalı.
* [Paragraf girintileri](settings.md#formatting.paragraph_indentation), varsayılan olarak kapalı.
* [Sayfalar](settings.md#formatting.pages): imleç başka bir sayfaya geçince sayfa. Varsayılan olarak açık.
* [Satır numaraları](settings.md#formatting.line_numbers): satırın sayfasındaki numarası. Varsayılan olarak kapalı.
* [Linkler](settings.md#formatting.links): imleç bir linke gelince "link". Varsayılan olarak açık.
* [Yorumlar](settings.md#formatting.comments): metindeki bir yorum. Varsayılan olarak açık.
* [İmleçten sonraki yazı biçimi değişikliklerini bildir](settings.md#formatting.after_cursor): bir satır okunurken satırın içinde değişen biçim, yalnızca imlecin olduğu yerde değil, değiştiği yerde söylenir. Varsayılan olarak kapalı.

Yalnızca değişen söylenir. Auri+kontrol+D Belgeler kategorisini doğrudan açar. Bu kategorideki web sayfaları ve tablolarla ilgili ayarlar [Tarama Kipi](browse-mode.md#BrowseMode) ve [Tablolar](tables.md#Tables) bölümlerinde anlatılır.

<a id="SpellCheck"></a>

## Yazım Denetimi

Bir ofis belgesinin metninde, [Yazım ve imla hataları](settings.md#formatting.spelling_errors) açıkken, imleç yazım denetiminin işaretlediği bir sözcüğe geldiğinde Auri "yazım hatası" der.

LibreOffice'te F7 ile açılan Yazım iletişim kutusu gibi bir yazım denetimi penceresinde Auri, pencere açılır açılmaz hatayı söyler: "Yanlış yazılmış sözcük:" ve sözcük, seçili öneri ve sözcüğün içinde geçtiği cümle ("Bağlam:" ve cümle). Yoksay ya da Düzelt düğmesine bastıktan sonra Auri bir sonraki hatayı da aynı biçimde söyler. Ayrıntıları [Belgeler](settings.md#settings-formatting) kategorisi seçer:

* [Yazım hatası](settings.md#spelling.spell_error): yanlış yazılmış sözcük ayrıca harf harf de söylenir. Varsayılan olarak açık.
* [Yazım önerisi](settings.md#spelling.spell_suggestion): öneri ayrıca harf harf de söylenir. Varsayılan olarak açık.
* [Hatanın bağlamını sun](settings.md#spelling.present_context): sözcüğün içinde geçtiği cümle sözcükten sonra söylenir. Varsayılan olarak açık.

<a id="Terminals"></a>

## Uçbirimler

Auri, LXTerminal ya da Ghostty gibi uçbirimleri ekranlarında görünene göre okur.

| Yaptığınız | Auri'nin söylediği |
|---|---|
| odağı bir uçbirime taşımak | Uçbirimin bulunduğu pencere, ardından imlecin bulunduğu satır. |
| bir karakter yazmak | Karakter; adı varsa adıyla. Ekranda bir şey belirmezse, örneğin bir parola sorulurken, hiçbir şey. |
| enter tuşuna basmak | Yazdığınız komut değil, komutun yazdıkları ve ardından gelen komut istemi. Daha sonra gelen çıktı da, söylenmekte olanın ardından söylenir. |
| sekme tuşuna basmak | Tamamlanan metin. |
| backspace tuşuna basmak | Silinen metin. |
| delete tuşuna basmak | Ardından imlecin üzerinde olan karakter. |
| sol ok, sağ ok, home ya da end ile hareket etmek | İmlecin geldiği karakter; satır sonunda "boş". |
| kontrol+sol ok ya da kontrol+sağ ok ile hareket etmek | Sözcük. |
| komut isteminde yukarı ok ya da aşağı ok tuşuna basmak | İmlecin bulunduğu satırın tamamı; örneğin geçmişten gelen bir komut, istemi söylenmeden. |
| bir sayfalayıcıda ya da düzenleyicide yukarı ok ya da aşağı ok tuşuna basmak | Görünüme giren satır ya da imlecin geldiği satır. |
| önceki sayfa ya da sonraki sayfa tuşuna, yazılanlarda geri gitmek için shift ile de, basmak | Görünüme giren sayfa. İmlecin bulunduğu satırı dinlemek için Auri+yukarı ok tuşlarına basın. |
| yapıştırmak | Hiçbir şey: yapıştırılan metin geri okunmaz. |
| kontrol+C gibi bir kısayola basmak | Uçbirimin onun için yazdığı, örneğin "^C". |

Bir tuştan sonra uçbirimin yazdıkları, komut ne kadar sürerse sürsün, bir sonraki tuşa basana kadar okunur. Bir sayaç gibi olduğu yerde değişen bir sayı okunmaz; yanında sözcükler belirdiği anda okunur. Çubuklar ve yüzdeler [İlerleme](applications.md#TerminalProgress) bölümünde anlatılır.

Bir uçbirimin ekranının başka yerlerini okumak için [Auri İmlecini](auri-cursor.md#AuriCursor) kullanın. Yeni çıktıyı hiç duymak istemiyorsanız Auri+5 ile dinamik içerik değişikliklerinin bildirimini kapatın.

Tablo kipi, komut istemine kadar sessizlik, sessiz bölgeler ve uçbirimin ekranını kendisi çizen programlar [Uçbirimlerde Çalışmak](applications.md#WorkingInTerminals) bölümünde anlatılır.
