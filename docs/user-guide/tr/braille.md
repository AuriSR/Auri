<a id="Braille"></a>

# Braille

Bir braille ekranınız varsa Auri okuduklarını ekranda da gösterir ve ekranın braille klavyesiyle yazı yazabilirsiniz.
Auri braille ekranları, Linux'un braille sürücüsü BRLTTY üzerinden, NVDA'nın BRLTTY sürücüsüyle aynı biçimde kullanır: BRLTTY'nin çalıştırdığı her ekran Auri ile de çalışır.
Braille, Auri+kontrol+A ile açılan ayarların [Braille kategorisinde](settings.md#settings-braille) ayarlanır.

<a id="BrailleSetup"></a>

## Ekranı Hazırlamak

* BRLTTY'yi kurun ve kendi belgelerinde anlatıldığı gibi ekranınız için ayarlayın.
* Auri'nin BRLTTY'yi kullanmasına izin verilmelidir. BRLTTY bir anahtar dosyasına bakar; bu dosya genellikle `/etc/brlapi.key` dosyasıdır ve `brlapi` grubunun üyeleri tarafından okunabilir. Kullanıcınızı bu gruba ekleyin, ardından oturumu kapatıp yeniden açın. Sistem bunun yerine kimlik bilgilerinizi isterse Auri bunları kendisi verir.
* [Braille ekran](settings.md#braille.display) ayarını Otomatik olarak bırakın.

Bundan sonra Auri, BRLTTY bir ekran sunduğu sürece onu kullanır.
Başka bir şey başlatmanız gerekmez.
BRLTTY yoksa, ekran yoksa ya da onu kullanma izni yoksa Auri bu konuda bir şey söylemez ve üç saniyede bir yeniden bakar.
Kapatılan ya da çıkarılan bir ekran, geri geldiğinde yeniden kullanılır.

Auri'nin ekranı kullanmasını istemiyorsanız Braille ekran ayarını Braille yok olarak seçin.

<a id="BrailleWhatIsShown"></a>

## Ekranda Neler Gösterilir

Auri, NVDA'nın gösterdiklerini aynı sırayla ve aynı kısa etiketlerle gösterir:

* Odak hareket ettiğinde, önce odağın içinde bulunduğu kapsayıcılar adları ve kısa rolleriyle, ardından odaktaki nesne gösterilir: adı, değeri, durumları, rolü, açıklaması, kısayol tuşu, konumu ve düzeyi. Örneğin: "Ayarlar pnc Bildirimler grp Ses çal ⣏⣿⣹ ok".
* Bir iletişim kutusunun söylediği şey, odak onun içinde olduğu sürece iletişim kutusundan sonra gösterilir: "Çıkış ik Değişiklikler kaydedilsin mi? Evet dğm".
* Bir yazı alanında, alanın ardından metnin satırı gelir. İmleç 7 ve 8 numaralı noktalarla gösterilir, seçili metin de 7 ve 8 numaralı noktalarla işaretlenir. Çok satırlı bir alanda alanın adını yalnızca ilk satır izler; diğer satırlar ekranın solundan başlayarak tek başına gösterilir.
* Parola alanları ve korunan diğer metinler hiçbir zaman gösterilmez.
* Boş bir yazı alanı içindeki ipucunu gösterir. Hesap tablosundaki bir hücre konumunu, ayrıca formülü ya da açıklaması olduğunu gösterir.
* [Tarama kipinde](browse-mode.md#BrowseMode) okuduğunuz satır gösterilir; her link ve kontrol rolünden sonra gelir: "lnk Ana sayfa", "b2 Haberler". Sayfada seçtikleriniz bir yazı alanındaki gibi işaretlenir.
* Tarama kipinde listeler, tablolar, alıntılar ve sınır imleri başladıkları ve bittikleri yerde gösterilir: "lst3 bir" üç öğeli bir listenin ilk öğesi, "üç lst sonu" son öğesidir. Bir tablo hücresinde metinden önce satırı, sütununun başlığı ve sütunu gelir: "sat2 Kira süt2 900".

Bazı ayarlar bu görünümü değiştirir:

* [Odak içerik sunumu](settings.md#braille.focus_context): varsayılan olan "Bağlam değişimleri için ekranı doldur" seçiliyken, yeni olan ilk kapsayıcı solda tutulur ve diğerleri odaktan kalan yeri doldurur. "Her zaman ekranı doldur" ve "Sadece geri kaydırırken" NVDA'daki gibi çalışır.
* [Metin kaydırma](settings.md#braille.text_wrap): Sözcük sınırlarında seçiliyken bir sözcük ekranın iki penceresi arasında bölünmez. "Sözcük veya hece sınırlarında" seçiliyken sığmayan bir sözcük iki hecesinin arasından bölünür, böylece ekranın daha azı boş kalır; parçadan sonraki 7 ve 8 numaralı noktalar sözcüğün sürdüğünü gösterir. Heceler, sayfa metnin dilini belirtiyorsa o dile, belirtmiyorsa braille tablosunun diline göredir. Kapalı seçiliyken her hücre kullanılır. "Sözcükler bölündüğünde işaret göster" seçiliyken bir sözcük bölünebilir; son hücredeki 7 ve 8 numaralı noktalar sözcüğün sürdüğünü gösterir.
* [Paragraf bazında oku](settings.md#braille.read_by_paragraph): ekran paragrafın tek bir satırı yerine tamamını gösterir, satır tuşları da paragraftan paragrafa gider. Bir [paragraf başlangıç işareti](settings.md#braille.paragraph_start_marker) paragrafın nerede başladığını gösterebilir.
* [Unikod normalleştirmesi](settings.md#braille.unicode_normalization): "ﬁ" ya da matematikte kullanılan kalın harfler gibi, harflerin başka bir yazılışı olan karakterler, braille tablolarının bildiği o harfler olarak gösterilir. İmleç ve hücreye taşıma tuşları yine metnin kendi karakterleriyle çalışır.
* [İmleci göster](settings.md#braille.show_cursor), [İmleç sinyali](settings.md#braille.cursor_blink) ve [Seçimi göster](settings.md#braille.show_selection) imleci, imlecin yanıp sönmesini ve seçim işaretlerini açar ya da kapatır. İmlecin ne hızla yanıp söneceği ve hangi noktalardan oluşacağı da seçilebilir.

Birden çok satırı olan bir ekran metni satır satır gösterir: her satır bir öncekinin bittiği yerden devam eder.
Kaydırma bütün satırları birlikte kaydırır ve her braille hücresine taşıma tuşu kendi satırındaki hücre için çalışır.

<a id="BrailleFormatting"></a>

### Metnin Biçimlendirmesi

Ekran, tarama kipinde ve uygulaması bunu bildiren yazı alanlarında hangi metnin kalın, italik ya da altı çizili olduğunu gösterebilir.
Bunun nasıl gösterileceğini [Biçimlendirme gösterimi](settings.md#braille.formatting_display) belirler:

* Varsayılan olan Kapalı: gösterilmez.
* Liblouis: braille tablosunun bunun için olan işaretleriyle gösterilir.
* Etiketler: başladığı ve bittiği yerde bir işaretle gösterilir; bu, üstü çizili metni de bildirir. İşaret ⣋ ile ⣙ arasındadır. Bunların arasında başlayan şeyin harfi bulunur: kalın için ⠅, italik için ⠊, altı çizili için ⠁, üstü çizili için ⠳. Bittiği yerde aynı harfte 7 numaralı nokta da vardır: "Bir ⣋⠅⣙ kalın ⣋⡅⣙ sözcük."

[Yazım ve dil bilgisi hatalarını göster](settings.md#braille.spelling_errors) seçeneğiyle, uygulamanın yazım hatası (⠽) ya da dil bilgisi hatası (⠋) olarak işaretlediği metnin başladığı ve bittiği yer de böyle işaretlerle gösterilir.

Bir karakterin nasıl biçimlendirildiğini duymak ve okumak için onun üzerinde `descchar` ekran tuşunu kullanın ([Ekran Tuşları](#BrailleDisplayKeys) bölümüne bakın).

<a id="BrailleSpeechOutput"></a>

### Auri'nin Söylediklerini Göstermek

[Braille kipi](settings.md#braille.mode) "konuşma çıktısını göster" olarak seçildiğinde ekran odağı ya da bir imleci izlemez: Auri'nin söylediklerini, söylendiği sözlerle gösterir.
Son tuşa basmanızdan bu yana söylenen her şey oradadır; ekranın kaydırma tuşlarıyla içinde dolaşırsınız.
Auri+kontrol+alt+T ikisi arasında geçiş yapar.

<a id="BrailleAbbreviations"></a>

### Kısaltmalar

Ekrana daha çok şey sığsın diye roller ve durumlar NVDA'daki gibi kısaltılır.
Auri Türkçe konuşurken NVDA'nın Türkçe kısaltmaları kullanılır.
En sık görülenler şunlardır:

| Kısaltma | Anlamı |
|---|---|
| pnc | pencere |
| ik | iletişim kutusu |
| grp | gruplandırma |
| dğm | düğme |
| gçşdğm | geçiş düğmesi |
| ok | onay kutusu |
| sd | seçim düğmesi |
| sk | seçim kutusu |
| yza | yazı alanı |
| prlyza | parola alanı |
| lnk | link |
| zbln | ziyaret edilmiş link |
| lst | liste |
| mnü | menü |
| mnüöğe | menü öğesi |
| ag | ağaç görünümü |
| ağçg | ağaç görünümü öğesi |
| tbl | tablo |
| bel | belge |
| b1 - b6 | o düzeydeki başlık |
| snr | sınır imi; ardından türü gelir: "snr dlşm" (dolaşım), "snr ana" |
| ⣏⣿⣹ | işaretli |
| ⣏⣀⣹ | işaretli değil |
| + | daraltılmış |
| - | genişletilmiş |
| seç | seçili |
| grkl | gerekli |
| so | salt okunur |
| altmnu | alt menüsü var |

<a id="BrailleTables"></a>

## Braille Tabloları

Braille bir liblouis tablosuyla yazılır:

* [Çıktı tablosu](settings.md#braille.table) gösterilenlerin tablosudur. Otomatik seçiliyken Auri, NVDA'nın Auri'nin dili için kullandığı tabloyu kullanır: örneğin İngilizce için Unified English Braille 1. derece, Türkçe için Türkçe 1. derece. Bunun yerine başka bir liblouis tablosunu adıyla seçebilirsiniz: "Unified English contracted braille", "Turkish grade 2". Yapılandırma dosyasında tablonun dosyası yazılır: `tr-g2.ctb` ya da `en-ueb-g2.ctb` gibi.
* [Girdi tablosu](settings.md#braille.input_table), braille klavyesinde yazdıklarınızın okunduğu tablodur. Otomatik seçiliyken bu da Auri'nin dilinin tablosudur. Türkçe 2. derece gibi kısaltmalı tablolar da kullanılabilir.
* [İmleç altındaki sözcüğü bilgisayar braille olarak genişlet](settings.md#braille.expand_at_cursor), imlecin bulunduğu sözcüğü bilgisayar braille ile gösterir; böylece sözcüğü harf harf düzenleyebilirsiniz. Varsayılan olarak açıktır.

Auri tabloları liblouis'in tuttuğu yerlerde arar: `/usr/share/liblouis/tables`, `/usr/local/share/liblouis/tables` ya da `LOUIS_TABLE_PATH` değişkeninin gösterdiği klasör.
Bir tablo okunamazsa Auri'nin dilinin tablosu kullanılır, o da yoksa bilgisayar braille gösterilir.

<a id="BrailleTether"></a>

## Braille Taşınması

Ekran ya odağı ve düzenleme imlecini ya da [Auri İmlecini](auri-cursor.md#AuriCursor) izler.
Bunu NVDA'daki NVDA+kontrol+T gibi Auri+kontrol+T değiştirir: "Braille hareketi otomatik olarak", "Braille hareketi sistem odağı", "Braille hareketi inceleme imleci".
Aynı seçim [Braille taşınsın](settings.md#braille.tether) ayarıdır.

* Sistem odağına taşındığında ekran odağı ve düzenleme imlecinin satırını gösterir.
* İnceleme imlecine taşındığında Auri İmlecinin satırını gösterir; imlecin yeri 8 numaralı noktayla işaretlenir.
* Varsayılan olan otomatik seçiliyken Auri İmlecini hareket ettiren bir komut ekranı ona getirir; odağın ya da düzenleme imlecinin hareketi ekranı geri götürür.

<a id="BrailleDisplayKeys"></a>

## Ekran Tuşları

BRLTTY ekranınızın her tuşunu kendi komutlarından birine çevirir.
Hangi tuşun ne yaptığı BRLTTY'nin ekranınız için kullandığı tuş tablosuna bağlıdır: modelinize ilişkin BRLTTY belgelerine bakın.
Auri, NVDA'nın BRLTTY sürücüsünün kullandığı BRLTTY komutlarını kullanır:

| Ad | Tuş | Açıklama |
|---|---|---|
| Braille geri | `fwinlt` | Ekranı geri kaydırır. Satırın başındaysa bir önceki satırın sonuna gider. |
| Braille ileri | `fwinrt` | Ekranı ileri kaydırır. Satırın sonundaysa sonraki satıra gider. |
| Braille önceki satır | `lnup` | Ekranı bir önceki satıra götürür. |
| Braille sonraki satır | `lndn` | Ekranı sonraki satıra götürür. |
| Braille hücresine taşı | hücreye taşıma tuşları | İmleci hücreye taşır ya da altındaki nesneyi etkinleştirir (aşağıya bakın). |
| Braille hücresindeki biçimlendirmeyi bildir | `descchar` | Hücrenin altındaki metnin nasıl biçimlendirildiğini söyler. |
| Braille hücresinden başlayarak seç | `txtsel_start` | Bir seçimin başladığı yeri işaretler (aşağıya bakın). |
| Braille hücresine kadar seç | `txtsel_set` | Oradan bu hücreye kadar seçer. |
| Girdi yardımı | `learn` | Girdi yardımını açar ya da kapatır. |
| Auri menüsünü aç | `prefmenu` | Auri menüsünü açar. |
| Saati ve tarihi bildir | `time` | Saati söyler. |
| Auri imleci: geçerli satır | `say_line` | Auri İmlecinin bulunduğu satırı söyler. |
| Auri imleci: tümünü oku | `say_below` | Auri İmlecinden itibaren okur. |

[Satır veya paragraflar arasında dolaşırken konuş](settings.md#braille.speak_on_navigating) ya da [İmleç braille ekran tuşlarıyla yönlendirildiğinde imleç altındaki karakteri seslendir](settings.md#braille.speak_on_routing) seçeneğini işaretlemedikçe, bu tuşlarla hareket ederken Auri konuşmaz.
Ekranın bir tuşu, klavyenin bir tuşu gibi konuşmayı durdurur.
Kaydırırken dinlemeye devam etmek için [Kaydırma sırasında konuşmayı kes](settings.md#braille.interrupt_speech) seçeneğinin işaretini kaldırın.

Bir hücreye taşıma tuşu, bulunduğunuz yere göre anlamlı olanı yapar:

* Bir yazı alanında düzenleme imlecini o hücreye taşır.
* Odaktaki nesnenin üzerinde onun varsayılan eylemini yapar; örneğin bir düğmeye basar.
* Tarama kipinde okuma konumunuzu o hücreye taşır. Okuma konumunun zaten bulunduğu yerde basılırsa oradaki öğeyi etkinleştirir.
* İnceleme imlecine taşınmışken Auri İmlecini o hücreye taşır. [İnceleme imlecini taşırken sistem düzenleme imlecini hareket ettir](settings.md#braille.routing_moves_caret) ayarıyla düzenleme imleci de oraya gider.
* Bir satırdaki metnin bittiği yerden sonra basılırsa son karaktere gider.

Ekranla metin seçmek için metnin ilk karakteri üzerinde `txtsel_start` tuşuna, sonra son karakteri üzerinde `txtsel_set` tuşuna basın.
İki karakter de seçime girer; arada ekranı kaydırabilirsiniz.
Bu, metninin başka programlarca seçilmesine izin veren yazı alanlarında ve tarama kipinde çalışır.
Ekranların çoğunda BRLTTY bu komutları, başka bir tuşla birlikte basılan bir hücreye taşıma tuşuna verir.

Ekranın tuşları da diğerleri gibi kısayollardır: onları [Girdi Hareketleri](getting-started.md#InputGestures) iletişim kutusunda değiştirebilirsiniz.
İletişim kutusu yeni bir kısayol beklerken ekrandaki tuşa basın.
Ekran tuşları BRLTTY adlarıyla listelenir, örneğin "fwinlt (BRLTTY)".
Hiçbir Auri komutunun kullanmadığı ekran tuşları BRLTTY'de kalır ve onları BRLTTY kendisi işler.
Girdi yardımında ekranın bir tuşu adını ve ne yaptığını söyler; uzun bir açıklamayı okuyabilmeniz için kaydırma tuşları yine kaydırır.

<a id="BrailleAutoScroll"></a>

### Otomatik Kaydırma

Ekran kendi kendine kayabilir; böylece bir tuşa basmadan okumaya devam edersiniz.

| Ad | Tuş | Açıklama |
|---|---|---|
| Braille otomatik kaydırma | Auri+alt+K | Otomatik kaydırmayı açar ya da kapatır. |
| Braille daha hızlı kaydır | Auri+alt+L | Daha hızlı kaydırır ve hızı söyler. |
| Braille daha yavaş kaydır | Auri+alt+J | Daha yavaş kaydırır ve hızı söyler. |

Hız saniyede hücre olarak 1 ile 20 arasındadır: 40 hücreli bir ekran 10 hızında 4 saniye kalır.
Bir satırın sonunda ekran sonraki satıra geçer.
Metnin sonunda, odak başka yere gittiğinde ve siz bir hücreye taşıma tuşuna ya da bir satır tuşuna bastığınızda durur.
Bir mesaj gösterilirken bekler.
[Tümünü okuma ve Braille ile okuma sırasında ekranın kapanmasını engelle](settings.md#general.keep_display_on) seçeneğinin işaretini kaldırmadıkça, ekran kayarken ve bir ekran tuşundan sonra bir dakika boyunca bilgisayarın ekranı kapanmaz.

<a id="BrailleCommands"></a>

### Tuşu Olmayan Komutlar

Bu komutların, siz onlara Girdi Hareketleri iletişim kutusunun Braille kategorisinde bir tuş atayana kadar tuşu yoktur:

* Braille odağa, ekranı odağa geri getirir.
* Braille odak içeriği, Braille imlecini göster, Braille imleç şekli, Braille mesajlarını göster, Seçimi braille olarak göster, Braille yönlendirme düzenleme imlecini taşır, Braillede Unikod normalleştirmesi, Yönlendirirken karakteri seslendir ve Braille ile dolaşırken konuş komutlarının her biri o addaki ayarı değiştirir ve yeni durumunu söyler.

<a id="BrailleMessages"></a>

## Mesajlar

Bir komut bir şey söylediğinde ve başka bir şey göstermediğinde (bir ayarın değişmesi, saat, durum çubuğu, "sonraki başlık yok") sözler bir mesaj olarak gösterilir.
Mesaj [Mesaj zaman aşımı (san)](settings.md#braille.message_timeout) kadar, varsayılan olarak 4 saniye ekranda kalır; ya da siz bir hücreye taşıma tuşuna veya ekrana yeni bir şey getiren bir tuşa basana kadar.
[Mesajları göster](settings.md#braille.show_messages) ayarında "Zaman aşımını kullan", "Süresiz olarak göster" ya da "Devre dışı" seçilebilir.
Bir imlecin bulunduğu yerde okunan şeyler (bir satır, Auri İmlecinin hareketi, odak) mesaj olarak değil, o imlecin yerinde gösterilir.

Masaüstünün bir bildirimi ve bir sayfanın kendiliğinden bildirdikleri, örneğin bir sohbetteki yeni bir ileti, de mesaj olarak gösterilir.
Sayfaların bildirdiklerini ekranda istemiyorsanız [Canlı bölgeleri bildir](settings.md#braille.live_regions) seçeneğinin işaretini kaldırın.

<a id="BrailleInput"></a>

## Braille Girişi

Ekranınızın bir braille klavyesi varsa NVDA'daki gibi onunla yazabilirsiniz.

* Kısaltmasız bir tabloyla her hücre hemen yazılır.
* Kısaltmalı bir tabloyla bir sözcük, onu aralık tuşuyla bitirdiğinizde yazılır ve Auri sözcüğün tamamını söyler.
* Sayı işareti ya da büyük harf işareti gibi henüz metin oluşturmayan bir hücre noktalarıyla ("nokta 3 4 5 6") ya da kısaltmalı bir tabloda oluşturacağı şeyle söylenir ve metin oluşturana kadar imlecin yerinde, ⣏ ile ⣹ arasında gösterilir. Bu hücrelerden birinin üzerindeki taşıma tuşu imleci oraya götürür.
* Tarama kipindeki bir sayfa ya da bir düğme gibi yazı yazılacak bir yer olmadığında, yazdığınız her karakter o harfin tuşu gibi çalışır. Tarama kipinin tek harfli tuşları bu şekilde çalışır.
* Girdi yardımında braille klavyesinin tuşları yazılmaz, açıklanır.
* Odak başka yere giderse ya da düzenleme imlecini başka bir şey hareket ettirirse yazmakta olduğunuz şey bırakılır.

| Ad | Tuş | Açıklama |
|---|---|---|
| Son braille hücresini sil | nokta 7 | Yazılan son hücreyi ya da karakteri siler. |
| Braille enter | nokta 8 | Bekleyen girişi yazar ve enter tuşuna basar. |
| Braille girişini çevir | nokta 7 ve 8 | Bekleyen girişi yazar. |

<a id="BrailleKeyboardShortcuts"></a>

### Braille Klavyesinden Kısayollar

Braille klavyesinden kontrol+F gibi bir kısayola basmak için Auri'de, yazacağınız sonraki hücre için bir tuşu basılı tutan komutlar vardır: Braille şift, Braille kontrol, Braille alt, Braille windows, Braille Auri tuşu; birkaç tuş için birden de Braille kontrol ve şift, Braille alt ve şift, Braille Windows ve shift, Braille Auri tuşu ve shift, Braille kontrol ve alt, Braille kontrol, alt ve shift.
Bu komutların başlangıçta tuşu yoktur: onlara Girdi Hareketleri iletişim kutusunun Braille kategorisinde ekranınızdan tuşlar atayın.
Komuta basın, ardından harfi yazın.
Auri basılı tuttuğu tuşu söyler, örneğin "kontrol"; komuta yeniden basmak tuşu bırakır: "kontrol bırakıldı".
Kısayol Auri'nin kısayollarından biriyse onun komutu çalışır.
