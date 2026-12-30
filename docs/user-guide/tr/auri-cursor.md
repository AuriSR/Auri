<a id="AuriCursor"></a>

# Auri İmleci ve Nesne Dolaşımı

Auri İmleci, Auri'nin inceleme imlecidir. Ekranda gösterileni odağı ya da düzenleme imlecini hareket ettirmeden satır satır, sözcük sözcük ve karakter karakter okur; böylece etrafa bakarken çalıştığınız yerden ayrılmazsınız. Auri İmleci her zaman oradadır: açılacak bir şey yoktur. NVDA'yı biliyorsanız Auri İmleci, NVDA'nın inceleme imlecidir; masaüstü düzeninde NVDA'nın tuşlarını, NVDA tuşunun yerine Auri tuşuyla kullanır.

Auri İmlecinin incelediği nesneye nesne sunucusu denir. [Nesne dolaşımı](#ObjectNavigation) ile nesne sunucusunu nesneden nesneye, klavyenin ulaşamadığı nesnelere de taşırsınız.

Masaüstü düzeninde sayısal tuş takımının (numaratörün) tuşları yalnızca numara kilidi kapalıyken Auri İmlecine aittir. Numara kilidi açıkken eskisi gibi rakam yazarlar. Auri tuşuyla birlikte basılan numaratör tuşları, numara kilidi açık da olsa kapalı da olsa çalışır. Dizüstü düzeninde her şeyin kendi tuşları vardır; aşağıdaki tablolarda verilmiştir.

<a id="ReviewModes"></a>

## İnceleme Kipleri

Auri İmleci üç kipten birinde inceleme yapar. Kipler arasında şu tuşlarla geçiş yapın:

| Ad | Masaüstü tuşu | Dizüstü tuşu | Açıklama |
|---|---|---|---|
| Auri imleci: sonraki inceleme kipi | Auri+numaratör 7 | Auri+önceki sayfa | Sonraki inceleme kipine geçer ve Auri İmlecini nesne sunucusunun bulunduğu yere koyar. |
| Auri imleci: önceki inceleme kipi | Auri+numaratör 1 | Auri+sonraki sayfa | Önceki inceleme kipine geçer ve Auri İmlecini nesne sunucusunun bulunduğu yere koyar. |

Auri yeni kipi, yani "Nesne incelemesi", "Belge incelemesi" ya da "Ekran incelemesi", ve Auri İmlecinin bulunduğu satırı söyler. Başka kip yoksa "İleride bir inceleme kipi bulunmuyor" ya da "Geride inceleme kipi yok" der.

<a id="ObjectReview"></a>

### Nesne İncelemesi

Nesne incelemesi Auri İmlecinin başladığı kiptir. Yalnızca nesne sunucusunu inceler: bir yazı alanının ya da uçbirimin metnini veya bir düğmenin adını. Nesnenin görünen kısmını gösterir: görünümün dışına kaydırılmış metin burada yoktur, bir uçbirim de ekranını gösterir.

<a id="DocumentReview"></a>

### Belge İncelemesi

Belge incelemesi yalnızca [tarama kipinde](browse-mode.md#BrowseMode) vardır. Tarama kipinin okuduğu yeri değiştirmeden, tarama kipinin satırları, sözcükleri ve karakterleriyle bütün belgeyi inceler. Tarama kipinde okuma konumunu hareket ettirdiğinizde nesne incelemesi kendiliğinden belge incelemesine, tarama kipinin olmadığı yerde de belge incelemesi nesne incelemesine dönüşür.

<a id="ScreenReview"></a>

### Ekran İncelemesi

Ekran incelemesi, odağın bulunduğu pencerenin, iletişim kutusunun ya da menünün tamamını ekranda göründüğü gibi inceler. Ekranda yan yana olanlar tek satırdır ve soldan sağa okunur. Bir onay kutusu ya da seçim düğmesi önce durumunu söyler ("işaretli Ses çal"); bir etiket de etiketlediği şeyin yanında kalır ("Ad: Ada Lovelace"). Bir parola alanının içeriği asla okunmaz.

Bir uygulama yanıt vermezse Auri "Uygulama şu anda yanıt vermiyor" der. Bir pencere tamamen okunamadıysa "Pencerenin tamamı okunamadı" der.

<a id="ReviewingText"></a>

## Metin İnceleme

Bu tuşlar Auri İmlecini hareket ettirir ve geldiği yeri okur. Odak ve düzenleme imleci yerinden oynamaz.

| Ad | Masaüstü tuşu | Dizüstü tuşu | Açıklama |
|---|---|---|---|
| Auri imleci: en üst satır | şift+numaratör 7 | Auri+kontrol+U | İncelenen metnin en üst satırına gider ve okur. |
| Auri imleci: önceki satır | numaratör 7 | Auri+U | Önceki satıra gider ve okur. |
| Auri imleci: geçerli satır | numaratör 8 | Auri+İ | Geçerli satırı okur. İki kez basıldığında harf harf okur. Üç kez basıldığında her harfi bir sözcükle kodlayarak okur. |
| Auri imleci: sonraki satır | numaratör 9 | Auri+O | Sonraki satıra gider ve okur. |
| Auri imleci: en alt satır | şift+numaratör 9 | Auri+kontrol+O | En alt satıra gider ve okur. Uçbirimde bu, metin içeren son satırdır. |
| Auri imleci: önceki sözcük | numaratör 4 | Auri+J | Önceki sözcüğe gider ve okur. |
| Auri imleci: geçerli sözcük | numaratör 5 | Auri+K | Geçerli sözcüğü okur. İki kez basıldığında harf harf okur. Üç kez basıldığında her harfi bir sözcükle kodlayarak okur. |
| Auri imleci: sonraki sözcük | numaratör 6 | yok | Sonraki sözcüğe gider ve okur. |
| Auri imleci: satır başı | şift+numaratör 1 | Auri+home | Satırın ilk karakterine gider ve okur. |
| Auri imleci: önceki karakter | numaratör 1 | Auri+M | Satırdaki önceki karaktere gider ve okur. |
| Auri imleci: geçerli karakter | numaratör 2 | Auri+virgül | Geçerli karakteri okur. İki kez basıldığında harfi bir sözcükle söyler, örneğin "Lüleburgaz". Üç kez basıldığında onluk ve onaltılık sayı değerini söyler. |
| Auri imleci: sonraki karakter | numaratör 3 | Auri+nokta | Satırdaki sonraki karaktere gider ve okur. |
| Auri imleci: satır sonu | şift+numaratör 3 | Auri+kontrol+M | Satırın son karakterine gider ve okur. |
| Auri imleci: üstteki sözcük | Auri+şift+numaratör 4 | Auri+kontrol+J | Geçerli sözcüğün üstündeki sözcüğe gider ve okur. |
| Auri imleci: alttaki sözcük | Auri+şift+numaratör 6 | Auri+kontrol+L | Geçerli sözcüğün altındaki sözcüğe gider ve okur. |

Masaüstü numaratöründe bu tuşlar üçe üçlük bir tablo oluşturur. Yukarıdan aşağıya satırlar satır, sözcük ve karakterdir; soldan sağa sütunlar önceki, geçerli ve sonrakidir.

| Birim | Önceki | Geçerli | Sonraki |
|---|---|---|---|
| Satır | numaratör 7 | numaratör 8 | numaratör 9 |
| Sözcük | numaratör 4 | numaratör 5 | numaratör 6 |
| Karakter | numaratör 1 | numaratör 2 | numaratör 3 |

Sözcük ile gidince bir satırdan sonrakine geçilir; karakter ile gidince satırın içinde kalınır. Boş bir satırda ya da sözcükte Auri "boş", yalnızca boşluklardan oluşan bir yerde "beyaz boşluk" der. Bir kenarın ötesine gitmeye çalıştığınızda Auri "Üst", "Alt", "Sol" ya da "Sağ" der, ardından Auri İmlecinin üzerinde bulunduğunu okur.

Dizüstü düzeninde sonraki sözcüğün tuşu yoktur: orada Auri+L geçerli satırı okur. Köşeli parantezlerin ya da noktalı virgülün ayrı bir tuşu olmayan klavyelerde, örneğin Türkçe Q klavyede, bu tuşları kullanan dizüstü kısayolları basılamaz; bu komutlara [Girdi Hareketleri](getting-started.md#InputGestures) penceresinde başka tuşlar atayabilirsiniz.

Bir uçbirimi incelerken uçbirim bir şey yazarsa Auri bunu incelemenizin üzerine okumaz ve Auri İmleci yerinde kalır; Auri İmlecinin bir sonraki tuşu yazılanı görür. Bu durum Auri İmlecine son bastığınız tuştan sonra beş saniye sürer ve uçbirime giden bir tuşa bastığınızda hemen sona erer.

<a id="ObjectNavigation"></a>

## Nesne Dolaşımı

Nesne dolaşımı, odağı hareket ettirmeden nesne sunucusunu nesneler arasında taşır. Nesneler bir ağaç gibi düzenlenmiştir: bir liste ögelerini içerir; ögelere ulaşmak için listenin içine girersiniz, onlardan çıkmak için de yeniden listeye gidersiniz. Her nesne, odakta olsaydı nasıl söylenecekse öyle söylenir, örneğin "Ses çal onay kutusu, işaretli".

Bütün nesneleri birbiri ardına dolaşmayı tercih ederseniz düz görünüm komutlarını kullanın: bunlar başka nesneleri içeren bir nesnenin içine girer, nesne bitince de ondan çıkar.

Nesne dolaşımı odağın bulunduğu pencerenin içinde kalır. Odak hareket ettiğinde nesne sunucusu yeniden odağa gider.

| Ad | Masaüstü tuşu | Dizüstü tuşu | Açıklama |
|---|---|---|---|
| Nesne sunucusunu bildir | Auri+numaratör 5 | Auri+şift+O | Nesne sunucusunu yeniden okuyarak söyler. İki kez basıldığında adını ve değerini harf harf okur. Üç kez basıldığında adını ve değerini panoya kopyalar. |
| Nesne sunucusu: üst nesne | Auri+numaratör 8 | Auri+şift+yukarı ok | Nesne sunucusunu kapsayan nesneye gider. |
| Nesne sunucusu: önceki | Auri+numaratör 4 | Auri+şift+sol ok | Önceki nesneye gider. |
| Nesne sunucusu: sonraki | Auri+numaratör 6 | Auri+şift+sağ ok | Sonraki nesneye gider. |
| Nesne sunucusu: alt nesne | Auri+numaratör 2 | Auri+şift+aşağı ok | Nesne sunucusunun içindeki ilk nesneye gider. |
| Nesne sunucusu: düz görünümde önceki | Auri+numaratör 9 | Auri+şift+aç köşeli parantez | Nesne ağacının düzleştirilmiş görünümünde önceki nesneye gider. |
| Nesne sunucusu: düz görünümde sonraki | Auri+numaratör 3 | Auri+şift+kapa köşeli parantez | Nesne ağacının düzleştirilmiş görünümünde sonraki nesneye gider. |
| Nesne sunucusunu etkinleştir | Auri+numaratör enter | Auri+enter | Nesne sunucusunun varsayılan işlemini, örneğin bir düğmeye basmayı, gerçekleştirir. Auri "Etkinleştir" der; yapılacak bir şey yoksa "İşlem yok" der. |
| Basit inceleme kipi | yok | yok | Basit inceleme kipini açar ya da kapatır. |

Bir kenarda Auri "İleride nesne yok", "Geride nesne yok", "Üst nesne yok" ya da "Alt nesne yok" der.

Varsayılan olarak açık olan [Basit İnceleme kipi](settings.md#review.simple_review_mode), adsız bir panel ya da bölüm gibi yalnızca yerleşim için var olan nesnelerin ve gösterilmeyen nesnelerin üzerinden geçer. Kapalıyken üst, sonraki, önceki ve ilk alt nesne komutları her nesneye gider. Düz görünüm bu nesnelerin üzerinden her zaman geçer.

<a id="ReviewAndFocus"></a>

## Auri İmleci, Odak ve Fare

| Ad | Masaüstü tuşu | Dizüstü tuşu | Açıklama |
|---|---|---|---|
| Auri imlecini odağa taşı | Auri+numaratör eksi | Auri+backspace | Auri İmlecini ve nesne sunucusunu yeniden odağa, varsa düzenleme imlecinin bulunduğu yere getirir. Auri "Odağa git" der ve odağı söyler. |
| Odağı Auri imlecine taşı | Auri+şift+numaratör eksi | Auri+şift+backspace | Odağı ve varsa düzenleme imlecini tek basışta Auri İmlecinin bulunduğu yere taşır. Auri imlecin geldiği sözcüğü ya da yeni odağı söyler. Hiçbir şey taşınamadığında "Konum değişmedi" der. |
| İçeri taşı | Auri+numaratör artı | Auri+' (tek tırnak) | [Dokunma İmleci](touch-cursor.md#TouchCursor) açıksa onu odağa getirir. Değilse, Odağı Auri imlecine taşı komutu gibi, odağı Auri İmlecinin bulunduğu yere taşır. |
| Auri imleci: sol tık | numaratör bölü | Auri+7 | Auri İmlecinin üzerinde bulunduğu ögeye basar ya da tıklar. Auri "Sol tık" der. |
| Auri imleci: sağ tık | numaratör çarpı | Auri+8 | Auri İmlecinin üzerinde bulunduğu ögeye sağ tıklar; bu genellikle bağlam menüsünü açar. Auri "Sağ tık" der. |
| Fareyi Auri imlecine taşı | Auri+numaratör bölü | Auri+9 | Fare imlecini Auri İmlecinin bulunduğu yere taşır. |
| Auri imlecini fareye taşı | Auri+numaratör çarpı | Auri+şift+N | Auri İmlecini fare imlecinin altındaki nesneye taşır ve okur. Auri "Nesne sunucusunu fare konumuna taşı" der ve nesneyi söyler. |

Auri tıklarken önce, mümkünse, nesnenin kendisinden işlemi yapmasını ister; olmazsa oraya fare imleciyle tıklar. İkisi de mümkün değilse "İşaretçi burada kullanılamıyor" der. Fare imleci yalnızca bir X11 oturumunda taşınabilir ve bulunabilir.

<a id="ReviewSayAll"></a>

## Auri İmleciyle Tümünü Okuma

| Ad | Masaüstü tuşu | Dizüstü tuşu | Açıklama |
|---|---|---|---|
| Auri imleci: tümünü oku | numaratör artı | Auri+noktalıvirgül | Auri İmlecinden incelenen metnin sonuna kadar, Auri İmlecini de taşıyarak okur. Herhangi bir tuş okumayı durdurur. |

Belge incelemesinde bu komut, Auri İmlecinden başlatılan tarama kipi tümünü okumasıdır.

<a id="ReviewFind"></a>

## Auri İmleciyle Metin Bulma

| Ad | Masaüstü tuşu | Dizüstü tuşu | Açıklama |
|---|---|---|---|
| Auri imleci: bul | numaratör delete | Auri+aç köşeli parantez | Bir metin sorar ve Auri İmlecini metnin bir sonraki görüldüğü yere taşır. |
| Auri imleci: sonrakini bul | Auri+kontrol+numaratör delete | Auri+kapa köşeli parantez | En son aranan metnin bir sonraki görüldüğü yere gider. |
| Auri imleci: öncekini bul | Auri+kontrol+şift+numaratör delete | Auri+kontrol+kapa köşeli parantez | En son aranan metnin bir önceki görüldüğü yere gider. |

Auri "Aramak istediğiniz metni giriniz" der. Metni yazın; Auri her karakteri söyler. Aramak için enter tuşuna, vazgeçmek için escape tuşuna basın. Auri metnin bulunduğu satırı okur ya da metnin bulunamadığını söyler. Büyük ve küçük harfler aynı sayılır ve arama sona gelince başa dönmez. Belge incelemesinde bunun yerine tarama kipinin bulma komutu kullanılır.

<a id="ReviewCopy"></a>

## Auri İmleciyle Seçme ve Kopyalama

Auri İmlecinin incelediği metinden, işaretlediğiniz bir başlangıçtan Auri İmlecinin bulunduğu yere kadar olan kısmı kopyalayabilirsiniz.

| Ad | Masaüstü tuşu | Dizüstü tuşu | Açıklama |
|---|---|---|---|
| Auri imleci: başlangıcı işaretle | Auri+F9 | Auri+F9 | Auri İmlecinin bulunduğu yeri, seçilecek ya da kopyalanacak metnin başlangıcı olarak işaretler. Auri "Başlangıç işareti" der. |
| Auri imleci: başlangıç işaretine git | Auri+şift+F9 | Auri+şift+F9 | Auri İmlecini başlangıç işaretine geri götürür ve oradaki karakteri okur. |
| Auri imleci: seç ve kopyala | Auri+F10 | Auri+F10 | Bir kez basıldığında başlangıç işaretinden Auri İmlecinin bulunduğu yere kadar, o yer de dahil olmak üzere metni seçer. İki kez basıldığında metni panoya kopyalar. |
| Auri imleci: kopyala | Auri+şift+numaratör 8 | Auri+şift+I | Auri İmlecinin son okuduğunu panoya kopyalar: satırı, sözcüğü, karakteri ya da nesneyi. |
| Auri imleci: ekle | Auri+kontrol+numaratör 8 | Auri+kontrol+I | Auri İmlecinin son okuduğunu panodaki metne, ayrı bir satır olarak ekler. |

Metin yalnızca belge incelemesinde seçilebilir. Nesne ve ekran incelemesinde Auri "Metin seçilemiyor, kopyalamak için iki kez basın" der; metni kopyalamak için Auri+F10 tuşlarına iki kez basın. Metin kopyalanınca Auri "Panoya kopyalandı:" ve metni söyler, başlangıç işareti de kaldırılır. Başlangıç işareti yoksa "Başlangıç işareti konmadı" der. Bir başlangıç işareti yalnızca bir pencereye ya da bir belgeye aittir.

Bir satırı, örneğin uçbirimden, kopyalamanın en kısa yolu: satırı Auri İmleciyle okuyun, sonra Auri+şift+numaratör 8 tuşlarına basın (dizüstü düzeninde Auri+şift+I). Auri "Panoya kopyalanmış içerikler." der. Başka bir satırı okuyup Auri+kontrol+numaratör 8 tuşlarına (Auri+kontrol+I) basarsanız o satır da eklenir: "Panoya eklenmiş içerikler." Bu komutlar en son ne okunduysa onu kopyalar: bir satırı, bir sözcüğü, bir karakteri ya da nesne dolaşımının veya Dokunma İmlecinin gittiği nesneyi, adı ve değeriyle. Henüz bir şey okunmadıysa ya da o zamandan beri odak değiştiyse Auri İmlecinin bulunduğu satır kopyalanır ve okunur. Arada başka tuşlara bastıysanız Auri kopyaladığı metni de okur. Kopyalanacak bir şey yoksa Auri "Kopyalanabilir metin yok" der ve pano olduğu gibi kalır.

<a id="ReviewLocation"></a>

## Konumu Bildirme

| Ad | Masaüstü tuşu | Dizüstü tuşu | Açıklama |
|---|---|---|---|
| Auri imlecinin konumunu bildir | Auri+şift+numaratör delete | Auri+şift+delete | Auri İmlecinin metnin yüzde kaçında olduğunu ve karakterinin ekranda nerede olduğunu söyler. Metin yoksa nesne sunucusunun ekrandaki yerini söyler, örneğin "Nesne kenarları ekranın sol kenarından yüzde 7.0 uzaklıkta". İki kez basıldığında nesnenin yerini söyler. |

Söylenecek bir şey yoksa Auri "Konum bilgisi mevcut değil" der. Bir Wayland oturumunda nesnelerin ekrandaki yeri, öndeki pencere için GNOME, KDE Plasma ve sway'de söylenir.

<a id="FollowFocusAndCaret"></a>

## Odağı, Düzenleme İmlecini ve Fareyi Takip Etme

Varsayılan olarak Auri İmleci odağı alan nesneye gider; nesne incelemesinde de düzenleme imlecini bir tuşla hareket ettirdiğinizde onu takip eder. İkisini de hareket ettirmeyen bir tuş Auri İmlecini yerinde bırakır. Bu ayarlar [Nesneler ve Auri İmleci](settings.md#settings-presentation) kategorisindedir:

* [Sistem odağını takip et](settings.md#review.follow_focus): Auri İmleci odağı alan nesneye gider. Varsayılan olarak açık.
* [Sistem düzenleme imlecini takip et](settings.md#review.follow_caret): Auri İmleci, düzenleme imleci hareket ettiğinde onunla birlikte gider. Varsayılan olarak açık.
* [Fare imlecini takip et](settings.md#review.follow_mouse): Auri İmleci, fare imleci hareket ettikçe altındaki nesneye gider. Varsayılan olarak kapalı.

| Ad | Masaüstü tuşu | Dizüstü tuşu | Açıklama |
|---|---|---|---|
| Düzenleme imleci inceleme imlecini taşır | Auri+6 | Auri+6 | Sistem düzenleme imlecini takip et ayarını açar ya da kapatır: "düzenleme imleci inceleme imlecini taşır, kapalı". |
| Odak nesne sunucusunu taşır | Auri+7 | yok | Sistem odağını takip et ayarını açar ya da kapatır: "odak nesne sunucusunu taşır, kapalı". |
