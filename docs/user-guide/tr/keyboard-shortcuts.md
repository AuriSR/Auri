<!-- Written by the program: see crates/auri/src/guide_reference.rs -->

<a id="KeyboardShortcuts"></a>

# Klavye Kısayolları

Auri'nin bütün komutları ve Auri ile gelen tuşları, Girdi hareketleri penceresindeki kategorileriyle. Tuşların çoğu masa üstü ve dizüstü klavye düzenlerinde aynıdır; bir komutun dizüstü düzenindeki tuşu farklıysa kendi sütununda yazar. Her tuşu [Girdi hareketleri](getting-started.md#InputGestures) penceresinden değiştirebilirsiniz.

Auri tuşu içermeyen tuşlar yalnızca komutun anlamlı olduğu yerde Auri'nindir: tarama kipinin harfleri tarama kipinde, sayısal tuş takımının tuşları Num Lock kapalıyken, dokunma imlecinin tuşları dokunma imleci açıkken. Yalnızca Auri'nin söyledikleri arasında gezinen F12, şift+F11 ve şift+F12 her yerde Auri'nindir; Auri+F2 böyle bir tuşu uygulamaya geçirir.

<a id="keys-speech"></a>

## Konuşma

| Komut | Tuş | Dizüstü düzeni | Ne yapar |
|---|---|---|---|
| Son duyuruyu yinele | Auri+X | aynı | Son duyuruyu yeniden söyler. |
| Konuşma modu | Auri+S | aynı | Konuşma modları arasında geçiş yapar. |
| Noktalama seslendirme düzeyi | Auri+P | aynı | Noktalama ve işaretlerin seslendirilme düzeyleri arasında dolaşır. |
| Yazılan karakterleri seslendir | Auri+2 | aynı | Yazılan karakterlerin nerede seslendirileceğini belirleyen seçenekler arasında geçiş yapar. |
| Yazılan sözcükleri seslendir | Auri+3 | aynı | Yazılan sözcüklerin nerede seslendirileceğini belirleyen seçenekler arasında geçiş yapar. |
| Dinamik içerik değişikliklerini bildir | Auri+5 | aynı | Uçbirimde gösterilen yeni metinler vb dinamik içeriğin bildirimiyle ilgili ayarı açıp kapatır |
| Aşama Çubuğu bildirimi | Auri+U | yok | Aşama çubuğunun bildirimiyle ilgili, bip, konuşma, bip ve konuşma ve kapalı kipleri arasında geçiş yapar |
| Sonraki sentezleyici ayarı | Auri+kontrol+sağ ok | Auri+kontrol+şift+sağ ok | Sentezleyici ayar zincirinde bir sonraki halkaya gider. |
| Önceki sentezleyici ayarı | Auri+kontrol+sol ok | Auri+kontrol+şift+sol ok | Sentezleyici ayar zincirinde bir önceki halkaya gider. |
| Sentezleyici ayarını artır | Auri+kontrol+yukarı ok | Auri+kontrol+şift+yukarı ok | Sentezleme ayar zincirindeki aktif halka için geçerli değeri artırır. |
| Sentezleyici ayarını azalt | Auri+kontrol+aşağı ok | Auri+kontrol+şift+aşağı ok | Sentezleme ayar zincirindeki aktif halka için geçerli değeri azaltır. |
| Sentezleyici ayarını büyük adımla artır | Auri+kontrol+önceki sayfa | Auri+kontrol+şift+önceki sayfa | Sentezleyici zincirinde mevcut ayarı daha büyük adımda arttırır. |
| Sentezleyici ayarını büyük adımla azalt | Auri+kontrol+sonraki sayfa | Auri+kontrol+şift+sonraki sayfa | Sentezleyici zincirinde mevcut ayarı daha büyük adımda azaltır. |
| Komut tuşlarını seslendir | Auri+4 | aynı | Komut tuşlarının seslendirilmesini açıp kapatır |
| Ses zayıflama modları arasında dolaş | Auri+şift+D | aynı | Auri'nin diğer seslerin seviyesini düşürmesiyle ilgili ses zayıflama modları arasında dolaşır |
| Auri'nin söylediğini kopyala | F12 | aynı | Auri'nin en son söylediğini ya da geri dönülen daha eski duyuruyu panoya kopyalar. |
| Önceki duyuru | şift+F11 | aynı | Auri'nin daha önce söylediğine geri döner ve onu yeniden söyler. |
| Sonraki duyuru | şift+F12 | aynı | Auri'nin ondan sonra söylediğine ilerler ve onu yeniden söyler. |
| Auri'nin söylediklerini kaydetmeye başla | Auri+şift+F11 | aynı | Birlikte kopyalanabilmesi için Auri'nin bundan sonra söylediği her şeyi toplar. |
| Kaydı durdur ve kopyala | Auri+şift+F12 | aynı | Auri'nin söylediklerini toplamayı durdurur ve hepsini panoya kopyalar. |
| Auri'nin söylediklerini listele | Auri+H | aynı | Auri'nin şimdiye kadar söylediklerini, okunup kopyalanabilecekleri bir pencerede en yeniden eskiye doğru gösterir. |

<a id="keys-system-focus"></a>

## Sistem odağı

| Komut | Tuş | Dizüstü düzeni | Ne yapar |
|---|---|---|---|
| Seçim kutusunu aç veya kapat | alt+aşağı ok, alt+yukarı ok | aynı | Alt+Aşağı ok ile kendiliğinden açılmayan bir seçim kutusunda (GTK 4) veya listesinde: onu açar veya kapatır. |
| Odağı bildir | Auri+sekme | aynı | Odaklanılan nesneyi okur. İki kez basıldığında adı harf harf okunur. |
| Pencere başlığını oku | Auri+T | aynı | Etkin pencerenin başlığını okur. İki kez basıldığında harf harf okunur. Üç kez basılırsa panoya kopyalanır. |
| Durum çubuğunu oku | Auri+end | Auri+şift+end | Aktif pencerenin durum çubuğunu okur. İki kez basıldığında bilgi kodlanarak seslendirilir. Üç kez basılırsa bilgi panoya kopyalanır. |

<a id="keys-system-caret"></a>

## Sistem düzenleme imleci

| Komut | Tuş | Dizüstü düzeni | Ne yapar |
|---|---|---|---|
| Geçerli satırı oku | Auri+yukarı ok | Auri+L | Düzenleme imlecinin bulunduğu satırı okur. İki kez basıldığında harf harf okunur. |
| Seçimi oku | Auri+şift+yukarı ok | Auri+şift+S | Seçili metni okur. |
| Hepsini oku | Auri+aşağı ok | Auri+A | Sistem imlecinin bulunduğu yerden itibaren imleci de taşıyarak metnin sonuna kadar okur. Herhangi bir tuş okumayı durdurur. |
| Pencereyi oku | Auri+B | aynı | Etkin penceredeki tüm kontrolleri okur. |
| Ayrıntıları bildir | Auri+D | aynı | Okuma konumundaki veya odaktaki herhangi bir bilgi notuyla ilgili ayrıntıları bildirir. |
| Biçimlendirmeyi bildir | Auri+F | aynı | İmleç altındaki metne ilişkin biçimlendirme bilgilerini bildirir. |
| Açıklamayı bildir | Auri+alt+C | aynı | Hesap tablosunda üzerinde bulunulan hücredeki notu, belgede sistem düzenleme imlecinin üzerinde bulunduğu yorumun metnini okur. |
| Geçerli hücre için formülü sun | Auri+alt+F | aynı | Hesap tablosunun geçerli hücresinin formülünü yazıldığı gibi bildirir. |
| Düzenleme imlecinin konumunu bildir | Auri+numaratör delete | yok | Sistem imleci konumundaki metin veya nesnenin konumuyla ilgili bilgileri raporlar. İki kez basmak daha fazla ayrıntı sağlayabilir. |

<a id="keys-system-status"></a>

## Sistem durumu

| Komut | Tuş | Ne yapar |
|---|---|---|
| Saati ve tarihi bildir | Auri+F12 | Birkez basıldığında saati, iki kez basıldığında da tarihi söyler. |
| Batarya durumunu bildir | Auri+şift+B | Güç kaynağı takılı değilse batarya durumunu ve kalan zamanı söyler |
| Panodaki metni bildir | Auri+C | Panodaki metni okur. İki kez basıldığında bilgi harf harf okunur. Üç kez basıldığında bilgi kodlanarak okunur. |

<a id="keys-browse-mode"></a>

## Tarama kipi

| Komut | Tuş | Dizüstü düzeni | Ne yapar |
|---|---|---|---|
| Tarama kipiyle odak kipi arasında geçiş yap | Auri+aralık | aynı | Belgede: tarama kipiyle odak kipi arasında geçiş yapar. Bu şekilde seçilen odak kipi, tuşa yeniden basılana kadar kalır. LibreOffice Writer metin belgelerinde başlangıçta odak kipi açıktır. |
| Sonraki satır | kontrol+alt+aşağı ok | aynı | Belgedeki bir tabloda: bir sonraki tablo satırına gider. |
| Önceki satır | kontrol+alt+yukarı ok | aynı | Belgedeki bir tabloda: bir önceki tablo satırına gider. |
| Sonraki sütun | kontrol+alt+sağ ok | aynı | Belgedeki bir tabloda: bir sonraki tablo sütununa gider. |
| Önceki sütun | kontrol+alt+sol ok | aynı | Belgedeki bir tabloda: bir önceki tablo sütununa gider. |
| İlk satır | kontrol+alt+önceki sayfa | aynı | Belgedeki bir tabloda: ilk tablo satırına gider. |
| Son satır | kontrol+alt+sonraki sayfa | aynı | Belgedeki bir tabloda: son tablo satırına gider. |
| İlk sütun | kontrol+alt+home | aynı | Belgedeki bir tabloda: ilk tablo sütununa gider. |
| Son sütun | kontrol+alt+end | aynı | Belgedeki bir tabloda: son tablo sütununa gider. |
| Satırı oku | Auri+kontrol+alt+sol ok | aynı | Belgedeki bir tabloda: yer değiştirmeden satırın tümünü okur. |
| Sütunu oku | Auri+kontrol+alt+yukarı ok | aynı | Belgedeki bir tabloda: yer değiştirmeden sütunun tümünü okur. |
| Satırı buradan itibaren oku | Auri+kontrol+alt+sağ ok | aynı | Belgedeki bir tabloda: geçerli hücreden sağa doğru satırdaki son hücreye kadar satırı, okuma konumunu da taşıyarak yatay olarak okur. |
| Sütunu buradan itibaren oku | Auri+kontrol+alt+aşağı ok | aynı | Belgedeki bir tabloda: sütunu, okuma konumunu da taşıyarak geçerli hücreden aşağıya, sütundaki son hücreye kadar dikey olarak okur. |
| Geçerli ögeyi etkinleştir | enter, numaratör enter, aralık, kontrol+enter, kontrol+numaratör enter | aynı | Belgede üzerinde bulunulan nesneyi etkinleştirir. |
| Sonraki satır | aşağı ok | aynı | Belgede: okumayı sonraki satıra taşır. |
| Önceki satır | yukarı ok | aynı | Belgede: okumayı önceki satıra taşır. |
| Sonraki başlık | H | aynı | Belgede: sonraki ögeye gider. Öge türü: başlık. |
| Önceki başlık | şift+H | aynı | Belgede: önceki ögeye gider. Öge türü: başlık. |
| Sonraki 1. seviye başlık | 1 | aynı | Belgede: sonraki ögeye gider. Öge türü: 1. seviye başlık. |
| Önceki 1. seviye başlık | şift+1 | aynı | Belgede: önceki ögeye gider. Öge türü: 1. seviye başlık. |
| Sonraki 2. seviye başlık | 2 | aynı | Belgede: sonraki ögeye gider. Öge türü: 2. seviye başlık. |
| Önceki 2. seviye başlık | şift+2 | aynı | Belgede: önceki ögeye gider. Öge türü: 2. seviye başlık. |
| Sonraki 3. seviye başlık | 3 | aynı | Belgede: sonraki ögeye gider. Öge türü: 3. seviye başlık. |
| Önceki 3. seviye başlık | şift+3 | aynı | Belgede: önceki ögeye gider. Öge türü: 3. seviye başlık. |
| Sonraki 4. seviye başlık | 4 | aynı | Belgede: sonraki ögeye gider. Öge türü: 4. seviye başlık. |
| Önceki 4. seviye başlık | şift+4 | aynı | Belgede: önceki ögeye gider. Öge türü: 4. seviye başlık. |
| Sonraki 5. seviye başlık | 5 | aynı | Belgede: sonraki ögeye gider. Öge türü: 5. seviye başlık. |
| Önceki 5. seviye başlık | şift+5 | aynı | Belgede: önceki ögeye gider. Öge türü: 5. seviye başlık. |
| Sonraki 6. seviye başlık | 6 | aynı | Belgede: sonraki ögeye gider. Öge türü: 6. seviye başlık. |
| Önceki 6. seviye başlık | şift+6 | aynı | Belgede: önceki ögeye gider. Öge türü: 6. seviye başlık. |
| Sonraki link | K | aynı | Belgede: sonraki ögeye gider. Öge türü: link. |
| Önceki link | şift+K | aynı | Belgede: önceki ögeye gider. Öge türü: link. |
| Sonraki ziyaret edilmiş link | V | aynı | Belgede: sonraki ögeye gider. Öge türü: ziyaret edilmiş link. |
| Önceki ziyaret edilmiş link | şift+V | aynı | Belgede: önceki ögeye gider. Öge türü: ziyaret edilmiş link. |
| Sonraki ziyaret edilmemiş link | U | aynı | Belgede: sonraki ögeye gider. Öge türü: ziyaret edilmemiş link. |
| Önceki ziyaret edilmemiş link | şift+U | aynı | Belgede: önceki ögeye gider. Öge türü: ziyaret edilmemiş link. |
| Sonraki düğme | B | aynı | Belgede: sonraki ögeye gider. Öge türü: düğme. |
| Önceki düğme | şift+B | aynı | Belgede: önceki ögeye gider. Öge türü: düğme. |
| Sonraki form alanı | F | aynı | Belgede: sonraki ögeye gider. Öge türü: form alanı. |
| Önceki form alanı | şift+F | aynı | Belgede: önceki ögeye gider. Öge türü: form alanı. |
| Sonraki yazı alanı | E | aynı | Belgede: sonraki ögeye gider. Öge türü: yazı alanı. |
| Önceki yazı alanı | şift+E | aynı | Belgede: önceki ögeye gider. Öge türü: yazı alanı. |
| Sonraki onay kutusu | X | aynı | Belgede: sonraki ögeye gider. Öge türü: onay kutusu. |
| Önceki onay kutusu | şift+X | aynı | Belgede: önceki ögeye gider. Öge türü: onay kutusu. |
| Sonraki seçim düğmesi | R | aynı | Belgede: sonraki ögeye gider. Öge türü: seçim düğmesi. |
| Önceki seçim düğmesi | şift+R | aynı | Belgede: önceki ögeye gider. Öge türü: seçim düğmesi. |
| Sonraki seçim kutusu | C | aynı | Belgede: sonraki ögeye gider. Öge türü: seçim kutusu. |
| Önceki seçim kutusu | şift+C | aynı | Belgede: önceki ögeye gider. Öge türü: seçim kutusu. |
| Sonraki liste | L | aynı | Belgede: sonraki ögeye gider. Öge türü: liste. |
| Önceki liste | şift+L | aynı | Belgede: önceki ögeye gider. Öge türü: liste. |
| Sonraki liste ögesi | İ | aynı | Belgede: sonraki ögeye gider. Öge türü: liste ögesi. |
| Önceki liste ögesi | şift+İ | aynı | Belgede: önceki ögeye gider. Öge türü: liste ögesi. |
| Sonraki tablo | T | aynı | Belgede: sonraki ögeye gider. Öge türü: tablo. |
| Önceki tablo | şift+T | aynı | Belgede: önceki ögeye gider. Öge türü: tablo. |
| Sonraki sınır imi | D | aynı | Belgede: sonraki ögeye gider. Öge türü: sınır imi. |
| Önceki sınır imi | şift+D | aynı | Belgede: önceki ögeye gider. Öge türü: sınır imi. |
| Sonraki grafik | G | aynı | Belgede: sonraki ögeye gider. Öge türü: grafik. |
| Önceki grafik | şift+G | aynı | Belgede: önceki ögeye gider. Öge türü: grafik. |
| Sonraki alıntı bloğu | Q | aynı | Belgede: sonraki ögeye gider. Öge türü: alıntı bloğu. |
| Önceki alıntı bloğu | şift+Q | aynı | Belgede: önceki ögeye gider. Öge türü: alıntı bloğu. |
| Sonraki ayraç | S | aynı | Belgede: sonraki ögeye gider. Öge türü: ayraç. |
| Önceki ayraç | şift+S | aynı | Belgede: önceki ögeye gider. Öge türü: ayraç. |
| Sonraki karakter | sağ ok | aynı | Belgede: okumayı sonraki karaktere taşır. |
| Önceki karakter | sol ok | aynı | Belgede: okumayı önceki karaktere taşır. |
| Sonraki sözcük | kontrol+sağ ok | aynı | Belgede: okumayı sonraki sözcüğe taşır. |
| Önceki sözcük | kontrol+sol ok | aynı | Belgede: okumayı önceki sözcüğe taşır. |
| Sonraki paragraf | kontrol+aşağı ok | aynı | Belgede: okumayı sonraki paragrafa taşır. |
| Önceki paragraf | kontrol+yukarı ok | aynı | Belgede: okumayı önceki paragrafa taşır. |
| Sonraki sayfa | sonraki sayfa | aynı | Belgede: okumayı bir sayfa kadar satır aşağı taşır. |
| Önceki sayfa | önceki sayfa | aynı | Belgede: okumayı bir sayfa kadar satır yukarı taşır. |
| Satır başı | home | aynı | Belgede: okumayı satırın ilk karakterine taşır. |
| Satır sonu | end | aynı | Belgede: okumayı satırın son karakterine taşır. |
| Belge başı | kontrol+home | aynı | Belgede: okumayı ilk satıra taşır. |
| Belge sonu | kontrol+end | aynı | Belgede: okumayı son satıra taşır. |
| Sonraki karakteri seç | şift+sağ ok | aynı | Belgede: seçimi bir karakter ileri taşır. |
| Önceki karakteri seç | şift+sol ok | aynı | Belgede: seçimi bir karakter geri taşır. |
| Sonraki sözcüğü seç | kontrol+şift+sağ ok | aynı | Belgede: seçimi bir sözcük ileri taşır. |
| Önceki sözcüğü seç | kontrol+şift+sol ok | aynı | Belgede: seçimi bir sözcük geri taşır. |
| Sonraki satırı seç | şift+aşağı ok | aynı | Belgede: seçimi bir satır ileri taşır. |
| Önceki satırı seç | şift+yukarı ok | aynı | Belgede: seçimi bir satır geri taşır. |
| Sonraki paragrafı seç | kontrol+şift+aşağı ok | aynı | Belgede: seçimi bir paragraf ileri taşır. |
| Önceki paragrafı seç | kontrol+şift+yukarı ok | aynı | Belgede: seçimi bir paragraf geri taşır. |
| Sonraki sayfayı seç | şift+sonraki sayfa | aynı | Belgede: seçimi bir sayfa ileri taşır. |
| Önceki sayfayı seç | şift+önceki sayfa | aynı | Belgede: seçimi bir sayfa geri taşır. |
| Satır başına kadar seç | şift+home | aynı | Belgede: seçimi satırın başına taşır. |
| Satır sonuna kadar seç | şift+end | aynı | Belgede: seçimi satırın sonuna taşır. |
| Belge başına kadar seç | kontrol+şift+home | aynı | Belgede: seçimi belgenin başına taşır. |
| Belge sonuna kadar seç | kontrol+şift+end | aynı | Belgede: seçimi belgenin sonuna taşır. |
| Tümünü seç | kontrol+A | aynı | Belgede: belgenin tümünü seçer. |
| Seçimi kopyala | kontrol+C | aynı | Belgede: seçili olanı panoya kopyalar. |
| Okumadan sonraki ögeye odaklan | sekme | aynı | Belgede: okumanın bulunduğu yerden sonra odak alabilen ilk ögeye odaklanır; LibreOffice Writer'da tarama kipindeyken sonraki linke gider. |
| Okumadan önceki ögeye odaklan | şift+sekme | aynı | Belgede: okumanın bulunduğu yerden önce odak alabilen ilk ögeye odaklanır; LibreOffice Writer'da tarama kipindeyken önceki linke gider. |
| Tuşu geçir | alt+enter, alt+numaratör enter, uygulama, kontrol+enter, kontrol+numaratör enter, kontrol+şift+enter, kontrol+şift+numaratör enter, şift+uygulama, şift+enter, şift+F10, şift+numaratör enter | aynı | Belgede: okumanın bulunduğu ögeye odaklanır ve tuşu ona gönderir (bağlam menüsü tuşu, Control+Enter). |
| Sonraki cümle | alt+aşağı ok | aynı | Belgede: açılan bir kontrolde (seçim kutusu) onu açar veya kapatır; başka yerde sonraki cümleye gider. |
| Önceki cümle | alt+yukarı ok | aynı | Belgede: açılan bir kontrolde (seçim kutusu) onu açar veya kapatır; başka yerde önceki cümleye gider. |
| Kapsayıcının başı | şift+virgül | aynı | Belgede: okumanın içinde bulunduğu liste veya tablonun başına gider. |
| Kapsayıcının sonu | virgül | aynı | Liste veya tablo gibi öge bloklarının dışına çıkar. |
| Tek tuşla seri dolaşımı aç veya kapat | Auri+şift+aralık | aynı | Tek tuşla seri dolaşımı açıp kapatır. Kapalıyken bu tuşlar uygulamaya gönderilir. |
| Ekran düzenini kullan | Auri+V | aynı | Mevcut sayfanın ekranda göründüğü gibi sergilenmesiyle ilgili ayarı açıp kapatır |
| Odak kipinden çık | escape | aynı | Belgede: odağın seçtiği odak kipinden tarama kipine döner. |
| Öge listesi | Auri+F7 | aynı | Belgede: linkleri, başlıkları, form alanlarını, düğmeleri veya sınır imlerini (LibreOffice Writer'da linkleri, başlıkları, bilgi notlarını veya hataları) listeler. |
| Belgeyi güncelle | Auri+F5 | aynı | Belgede: belge içeriğini günceller. |
| Bul | Auri+kontrol+F | aynı | Belgede: bir metin sorar ve metni mevcut imleç konumundan sonra arar. |
| Sonrakini bul | Auri+F3 | aynı | Belgede: en son aranan metnin sonraki geçtiği yere gider. |
| Öncekini bul | Auri+şift+F3 | aynı | Belgede: en son aranan metnin önceki geçtiği yere gider. |
| Sonraki çerçeve | M | aynı | Belgede: sonraki ögeye gider. Öge türü: çerçeve. |
| Önceki çerçeve | şift+M | aynı | Belgede: önceki ögeye gider. Öge türü: çerçeve. |
| Sonraki gömülü nesne | O | aynı | Belgede: sonraki ögeye gider. Öge türü: gömülü nesne. |
| Önceki gömülü nesne | şift+O | aynı | Belgede: önceki ögeye gider. Öge türü: gömülü nesne. |
| Sonraki bilgi notu | A | aynı | Belgede: sonraki ögeye gider. Öge türü: bilgi notu. |
| Önceki bilgi notu | şift+A | aynı | Belgede: önceki ögeye gider. Öge türü: bilgi notu. |
| Sonraki hata | W | aynı | Belgede: sonraki ögeye gider. Öge türü: hata. |
| Önceki hata | şift+W | aynı | Belgede: önceki ögeye gider. Öge türü: hata. |
| Sonraki metin paragrafı | P | aynı | Belgede: sonraki ögeye gider. Öge türü: metin paragrafı. |
| Önceki metin paragrafı | şift+P | aynı | Belgede: önceki ögeye gider. Öge türü: metin paragrafı. |
| Link bloğundan sonraki metin | N | aynı | Belgede: bir link bloğunu ileri doğru atlar. |
| Link bloğundan önceki metin | şift+N | aynı | Belgede: bir link bloğunu geri doğru atlar. |
| Yerel seçim kipini aç veya kapat | Auri+şift+F10 | aynı | Yerel seçim kipini açar veya kapatır. |
| Sütun başlığını ayarla | Auri+şift+C | Auri+kontrol+şift+C | Mevcut hücreyi sütun başlığının başlangıcı olarak ayarlar. Bir kez basıldığında, bu hücreyi, bu bölge içinde altında ve sağında bulunan her hücre için ilk sütun başlığı olarak ayarlar. İki kez basıldığında, bu hücre için mevcut sütun başlığını unutur. |
| Satır başlığını ayarla | Auri+şift+R | aynı | Mevcut hücreyi satır başlığının başlangıcı olarak ayarlar. Bir kez basıldığında, bu hücreyi, bu bölge içinde altında ve sağında bulunan her hücre için ilk satır başlığı olarak ayarlar. İki kez basıldığında, bu hücre için mevcut satır başlığını unutur. |
| Tablo hücresini okumayla tüm satırı okuma arasında geçiş yap | Auri+kontrol+F11 | aynı | Hesap tablosunda: yalnızca gelinen hücrenin mi, yoksa satırının ekranda olan tümünün mü okunacağını değiştirir. |

<a id="keys-text-review"></a>

## Metin incelemesi

| Komut | Tuş | Dizüstü düzeni | Ne yapar |
|---|---|---|---|
| Düzenleme imleci inceleme imlecini taşır | Auri+6 | aynı | İnceleme imlecinin düzenleme imlecini takip etmesiyle ilgili ayarı açıp kapatır. |
| Auri imleci: en üst satır | şift+numaratör 7 | Auri+kontrol+U | Auri imlecini en üst satıra taşır ve okur. |
| Auri imleci: en alt satır | şift+numaratör 9 | Auri+kontrol+O | Auri imlecini en alt satıra taşır ve okur. |
| Auri imleci: önceki satır | numaratör 7 | Auri+U | Auri imlecini önceki satıra taşır ve okur. |
| Auri imleci: geçerli satır | numaratör 8 | Auri+İ | Auri imlecinin konumlandığı satırı okur. Bu tuşa iki kez basılırsa, mevcut satır harf harf okunur. Üç kez basıldığında ise, satır karakter tanımları kullanılarak kodlanır (Adana, Bolu, Ceyhan gibi). |
| Auri imleci: sonraki satır | numaratör 9 | Auri+O | Auri imlecini sonraki satıra taşır ve okur. |
| Auri imleci: satır başı | şift+numaratör 1 | Auri+home | Auri imlecini, konumlandığı satırın başına taşır ve okur. |
| Auri imleci: satır sonu | şift+numaratör 3 | Auri+kontrol+M | Auri imlecini, konumlandığı satırın sonuna taşır ve okur. |
| Auri imleci: önceki sözcük | numaratör 4 | Auri+J | Auri imlecini önceki sözcüğe taşır ve okur. |
| Auri imleci: geçerli sözcük | numaratör 5 | Auri+K | Auri imlecinin konumlandığı sözcüğü okur. Bu tuşa iki kez basılırsa, sözcük harf harf okunur. Üç kez basıldığında ise, karakter tanımları kullanılarak kodlanır (Adana, Bolu, Ceyhan gibi). |
| Auri imleci: sonraki sözcük | numaratör 6 | yok | Auri imlecini sonraki sözcüğe taşır ve okur. |
| Auri imleci: önceki karakter | numaratör 1 | Auri+M | Auri imlecini önceki karaktere taşır ve okur. |
| Auri imleci: geçerli karakter | numaratör 2 | Auri+virgül | Auri imlecinin üzerinde bulunduğu karakteri okur. İki kez basılırsa karakterin tanımı (adana, bolu, ceyhan gibi) okunur. Üç kez basıldığında ise, karakterin decimal ve hexadecimal değerleri söylenir. |
| Auri imleci: sonraki karakter | numaratör 3 | Auri+nokta | Auri imlecini sonraki karaktere taşır ve okur. |
| Auri imleci: sonraki inceleme kipi | Auri+numaratör 7 | Auri+önceki sayfa | Sonraki inceleme kipine geçer (örneğin, nesne, belge ya da ekran inceleme kipi) ve Auri imlecini nesnenin bulunduğu noktada konumlandırır. |
| Auri imleci: önceki inceleme kipi | Auri+numaratör 1 | Auri+sonraki sayfa | Önceki inceleme kipine geçer (örneğin, nesne, belge ya da ekran inceleme kipi) ve Auri imlecini nesnenin bulunduğu noktada konumlandırır. |
| Auri imleci: üstteki sözcük | Auri+şift+numaratör 4 | Auri+kontrol+J | Auri imlecini geçerli sözcüğün üstündeki sözcüğe taşır ve okur. |
| Auri imleci: alttaki sözcük | Auri+şift+numaratör 6 | Auri+kontrol+L | Auri imlecini geçerli sözcüğün altındaki sözcüğe taşır ve okur. |
| Auri imleci: tümünü oku | numaratör artı | Auri+noktalıvirgül | Auri imlecinden itibaren imleci de taşıyarak metnin sonuna kadar okur. Herhangi bir tuş okumayı durdurur. |
| Auri imleci: kopyala | Auri+şift+numaratör 8 | Auri+şift+İ | Auri imlecinin son okuduğunu panoya kopyalar: satırı, sözcüğü, karakteri ya da nesneyi. |
| Auri imleci: ekle | Auri+kontrol+numaratör 8 | Auri+kontrol+İ | Auri imlecinin son okuduğunu panodaki metne, ayrı bir satır olarak ekler. |
| Auri imleci: başlangıcı işaretle | Auri+F9 | aynı | Auri imlecinin mevcut konumunu panoya kopyalanacak ya da seçilecek metnin başlangıcı olarak işaretler |
| Auri imleci: başlangıç işaretine git | Auri+şift+F9 | aynı | Auri imlecini, panoya kopyalanacak ya da seçilecek metnin başlangıcı olarak işaretlenmiş konuma taşır |
| Auri imleci: seç ve kopyala | Auri+F10 | aynı | Bir kez basıldığında, daha önce başlangıç işareti konan yerle, Auri imlecinin mevcut pozisyonu arasındaki metni seçer. İki kez basılırsa metin panoya kopyalanır |
| Auri imleci: sol tık | numaratör bölü | Auri+7 | Auri imlecinin üzerinde bulunduğu ögeye basar ya da tıklar. |
| Auri imleci: sağ tık | numaratör çarpı | Auri+8 | Auri imlecinin üzerinde bulunduğu ögenin bağlam menüsünü açar. |
| Auri imleci: bul | numaratör delete | Auri+aç köşeli parantez | Bir metin sorar ve Auri imlecini onun bir sonraki görüldüğü yere taşır. |
| Auri imleci: sonrakini bul | Auri+kontrol+numaratör delete | Auri+kapa köşeli parantez | Auri imlecini en son aranan metnin sonraki görüldüğü yere taşır. |
| Auri imleci: öncekini bul | Auri+kontrol+şift+numaratör delete | Auri+kontrol+kapa köşeli parantez | Auri imlecini en son aranan metnin önceki görüldüğü yere taşır. |

<a id="keys-object-navigation"></a>

## Nesne dolaşımı

| Komut | Tuş | Dizüstü düzeni | Ne yapar |
|---|---|---|---|
| Odak nesne sunucusunu taşır | Auri+7 | yok | Nesne sunucusunun odağı takip etmesiyle ilgili ayarı açıp kapatır |
| Dokunma imleci | şift+numaratör artı | Auri+şift+noktalıvirgül, şift+numaratör artı | Dokunma imlecini açar: oklarla penceredeki ögeler arasında gezilir, Enter ögeyi etkinleştirir. |
| Dokunma imleci: sonraki öge | sağ ok, sekme | aynı | Dokunma imleciyle sonraki ögeye gider. |
| Dokunma imleci: önceki öge | sol ok, şift+sekme | aynı | Dokunma imleciyle önceki ögeye gider. |
| Dokunma imleci: türün sonraki ögesi | aşağı ok | aynı | Dokunma imleciyle seçili türdeki sonraki ögeye gider; gelişmiş gezinmede ilk alt ögeye gider. |
| Dokunma imleci: türün önceki ögesi | yukarı ok | aynı | Dokunma imleciyle seçili türdeki önceki ögeye gider; gelişmiş gezinmede üst ögeye gider. |
| Dokunma imleci: sonraki tür | sonraki sayfa | aynı | Yukarı ve Aşağı okun gezdiği öge türünü sonrakine değiştirir; gelişmiş gezinmede penceredeki son ögeye gider. |
| Dokunma imleci: önceki tür | önceki sayfa | aynı | Yukarı ve Aşağı okun gezdiği öge türünü öncekine değiştirir; gelişmiş gezinmede pencerenin kendisine gider. |
| Dokunma imleci: ilk öge | kontrol+home | aynı | Dokunma imleciyle penceredeki ilk ögeye gider. |
| Dokunma imleci: son öge | kontrol+end | aynı | Dokunma imleciyle penceredeki son ögeye gider. |
| Dokunma imleci: etkinleştir | enter, numaratör enter, aralık | aynı | Dokunma imlecindeki ögeyi etkinleştirir. |
| Dokunma imleci: ögeyi söyle | numaratör 5 | aynı | Dokunma imlecindeki ögeyi söyler. |
| Dokunma imleci: bağlam menüsü | uygulama, şift+F10 | aynı | Dokunma imlecindeki ögenin bağlam menüsünü açar. |
| Dokunma imleci: sol tık | numaratör bölü | aynı | Dokunma imlecindeki ögenin ortasına sol tıklar. |
| Dokunma imleci: sağ tık | numaratör çarpı | aynı | Dokunma imlecindeki ögenin ortasına sağ tıklar. |
| Gelişmiş gezinme | Auri+A | Auri+şift+9 | Gelişmiş nesne gezinmesini açar veya kapatır. |
| PC imleci | numaratör artı | aynı | PC imlecine döner: dokunma imlecini kapatır. |
| İçeri taşı: dokunma imlecini odağa veya odağı Auri imlecine | Auri+numaratör artı | Auri+' | Dokunma imleci açıkken onu odağa getirir; değilse odağı Auri imlecinin bulunduğu yere getirir. |
| Etkin imleci bildir | Auri+delete | aynı | Hangi imlecin etkin olduğunu söyler. |
| Nesne sunucusunu bildir | Auri+numaratör 5 | Auri+şift+O | Nesne sunucusunun üzerinde bulunduğu nesneyi seslendirir. İki kez basılırsa bilgi kodlanır. Üç kez basılırsa nesnenin adı ve değeri panoya kopyalanır. |
| Nesne sunucusu: üst nesne | Auri+numaratör 8 | Auri+şift+yukarı ok | Nesne sunucusunu, üzerinde bulunulanı kapsayan nesneye taşır. |
| Nesne sunucusu: sonraki | Auri+numaratör 6 | Auri+şift+sağ ok | Nesne sunucusunu, mevcut nesneyle hiyerarşik açıdan aynı düzeyde bulunan bir sonraki nesneye taşır. |
| Nesne sunucusu: önceki | Auri+numaratör 4 | Auri+şift+sol ok | Nesne sunucusunu, mevcut nesneyle hiyerarşik açıdan aynı düzeyde bulunan bir önceki nesneye taşır. |
| Nesne sunucusu: alt nesne | Auri+numaratör 2 | Auri+şift+aşağı ok | Nesne sunucusunu, üzerinde bulunulanın kapsadığı ilk nesneye taşır. |
| Nesne sunucusu: düz görünümde sonraki | Auri+numaratör 3 | Auri+şift+kapa köşeli parantez | Nesne dolaşım hiyerarşisinin düzleştirilmiş görünümünde sonraki nesneye gider. |
| Nesne sunucusu: düz görünümde önceki | Auri+numaratör 9 | Auri+şift+aç köşeli parantez | Nesne dolaşım hiyerarşisinin düzleştirilmiş görünümünde önceki nesneye gider. |
| Nesne sunucusunu etkinleştir | Auri+numaratör enter | Auri+enter | Nesne sunucusunun üzerinde bulunduğu nokta için varsayılan işlemi gerçekleştirir ( yani üzerinde enter ya da aralık tuşuna basılmış gibi bir işlev görür). |
| Auri imlecinin konumunu bildir | Auri+şift+numaratör delete | Auri+şift+delete | Auri imlecinin pozisyonundaki metnin ya da nesnenin konum ve boyut bilgisini seslendirir. İki kez basılırsa daha ayrıntılı bilgi verilir. |
| Auri imlecini odağa taşı | Auri+numaratör eksi | Auri+backspace | Auri imlecini geçerli odağa ve mümkünse düzenleme imlecinin konumuna taşır. |
| Odağı Auri imlecine taşı | Auri+şift+numaratör eksi | Auri+şift+backspace | Odağı, varsa düzenleme imlecini de, Auri imlecinin bulunduğu yere taşır. |
| Fareyi Auri imlecine taşı | Auri+numaratör bölü | Auri+9 | Fare imlecini Auri imlecinin konumuna taşır. |
| Auri imlecini fareye taşı | Auri+numaratör çarpı | Auri+şift+N | Auri imlecini fare imlecinin altındaki nesneye taşır ve okur. |

<a id="keys-remote-access"></a>

## Uzaktan erişim

| Komut | Tuş | Ne yapar |
|---|---|---|
| Uzaktan erişimi aç veya kapat | Auri+alt+R | Uzaktan erişim bağlantısını açar/kapatır |
| Kontrolü yerel ve uzak bilgisayar arasında değiştir | Auri+alt+sekme | Klavyenin bu bilgisayarı veya uzaktaki bilgisayarı kontrol etme durumunu değiştirir |

<a id="keys-configuration"></a>

## Konfigürasyon

| Komut | Tuş | Dizüstü düzeni | Ne yapar |
|---|---|---|---|
| Genel ayarlar | Auri+kontrol+G | aynı | Auri genel ayarlar iletişim kutusunu gösterir |
| Konuşma ayarları | Auri+kontrol+V | aynı | Auri konuşma ayarları iletişim kutusunu gösterir |
| Sentezleyici seç | Auri+kontrol+S | aynı | Auri sentezleyici iletişim kutusunu gösterir |
| Braille ayarları | Auri+kontrol+A | aynı | Auri braille ayarları iletişim kutusunu gösterir |
| Klavye ayarları | Auri+kontrol+K | aynı | Auri klavye ayarları iletişim kutusunu gösterir |
| Fare ayarları | Auri+kontrol+M | yok | Auri fare ayarları iletişim kutusunu gösterir |
| Nesne sunum ayarları | Auri+kontrol+O | yok | Auri nesne sunum ayarları iletişim kutusunu gösterir |
| Tarama kipi ayarları | Auri+kontrol+B | aynı | Auri tarama kipi ayarları iletişim kutusunu gösterir |
| Belge format ayarları | Auri+kontrol+D | aynı | Auri belge format ayarları iletişim kutusunu gösterir |

<a id="keys-configuration-profiles"></a>

## Konfigürasyon profilleri

| Komut | Tuş | Ne yapar |
|---|---|---|
| Konfigürasyon profilleri | Auri+kontrol+P | Auri Konfigürasyon Profilleri iletişim kutusunu gösterir |

<a id="keys-terminals"></a>

## Uçbirimler

| Komut | Tuş | Ne yapar |
|---|---|---|
| Uçbirimlerde tablo kipi | Auri+alt+T | Tablo kipini açıp kapatır: açıkken tablo tuşları bir komutun uçbirime yazdığı tabloda satır satır ve sütun sütun gezinir, sütun başlığıyla birlikte söylenir. |
| Uçbirimlerde komut istemine kadar sessiz | Auri+alt+S | Uçbirimde: komutun yazmayı sürdürdükleri seslendirilmez. Konuşma, komut istemi geldiğinde ya da bir şey sorulduğunda kendiliğinden geri gelir. Yeniden basıldığında konuşma hemen geri gelir. |
| Uçbirimlerde sessiz bölge ayarla veya kaldır | Auri+alt+Q | Uçbirimde: Auri İmlecinin bulunduğu satırda ya da başlangıç işaretinden oraya kadarki satırlarda değişenler kendiliğinden seslendirilmez. Sessiz bir bölgede onu kaldırır. |
| Uçbirimlerde sessiz bölgeleri oku | Auri+alt+W | Uçbirimde: sessiz bölgelerde şu anda yazanları okur. |

<a id="keys-tools"></a>

## Araçlar

| Komut | Tuş | Dizüstü düzeni | Ne yapar |
|---|---|---|---|
| Link hedefini bildir | Auri+K | yok | Düzenleme imlecinin veya odağın üzerinde bulunduğu linkin yönlendirdiği web adresini okur. İki kez basıldığında daha kolay incelenebilmesi için web adresini bir pencerede gösterir. |
| Sistem tepsisi listesi | Auri+F11 | aynı | Sistem tepsisindeki simgeleri, tıklanabilecekleri bir pencerede gösterir. İki kez basıldığında açık pencereleri gösterir. |
| Pencerenin metnini göster | Auri+kontrol+W | aynı | Etkin penceredeki tüm metni okunabilen, seçilebilen ve kopyalanabilen bir pencerede gösterir. |

<a id="keys-notifications"></a>

## Bildirimler

| Komut | Tuş | Ne yapar |
|---|---|---|
| En son bildirim iletisini sun | Auri+alt+N | Son bildirimi ve ne kadar önce geldiğini söyler. |
| Önceki bildirim iletisini sun | Auri+alt+şift+N | Söylenenden önceki bildirimi ve ne kadar önce geldiğini söyler. |
| Sonraki bildirim iletisini sun | Auri+kontrol+şift+N | Söylenenden sonraki bildirimi ve ne kadar önce geldiğini söyler. |
| Bildirim işlemleri | uygulama, şift+F10 | GNOME'un bildirim listesindeki bir bildirimde: yanıtlamak gibi, bildirimin sunduğu işlemlerin listesini açar. Yukarı ve aşağı ok listede gezinir, enter işlemi yapar. |
| Bildirim iletileri listesini sun | Auri+kontrol+N | Daha önce söylenen bildirimleri, en yenisi başta, bir pencerede gösterir. |

<a id="keys-braille"></a>

## Braille

| Komut | Tuş | Ne yapar |
|---|---|---|
| Braille taşınsın | Auri+kontrol+T | Braille ekranın sistem odağını mı yoksa inceleme imlecini mi takip edeceğiyle ilgili ayarı değiştirir |
| Braille otomatik kaydırma | Auri+alt+K | Otomatik braille kaydırmayı açar/kapatır |
| Braille daha hızlı kaydır | Auri+alt+L | Braille otomatik kaydırma hızını artırır |
| Braille daha yavaş kaydır | Auri+alt+J | Braille otomatik kaydırma hızını azaltır |
| Braille kipi | Auri+kontrol+alt+T | Braille kipini değiştirir |

<a id="keys-mouse"></a>

## Fare

| Komut | Tuş | Dizüstü düzeni | Ne yapar |
|---|---|---|---|
| Fare izleme | Auri+M | Auri+şift+M | Fare hareketlerinin bildirimiyle ilgili ayarı açıp kapatır |
| Sol fare kilidi | şift+numaratör bölü | Auri+kontrol+aç köşeli parantez | Sol fareyi kilitleyip açar |
| Sağ fare kilidi | şift+numaratör çarpı | Auri+kontrol+şift+kapa köşeli parantez | Sağ fareyi kilitleyip açar |

<a id="keys-vision"></a>

## Görsellik

| Komut | Tuş | Ne yapar |
|---|---|---|
| Ekran perdesi | Auri+kontrol+escape | Ekranı karartarak ya da ekranda olanları göstererek ekran Perdesi statüsünü değiştirir. Ekran perdesi devre dışıyken, bir kez basılırsa ekran perdesi Auri'yi yeniden başlatana kadar etkinleştirilir. Ekran perdesi etkinse, bu tuş kombinasyonu perdeyi devre dışı bırakır. İki kez basılırsa, devre dışı bırakılana kadar ekran karartılacaktır |
| OCR ile tanı | Auri+R | Tesseract OCR ile nesne sunucusunun konumunda Optik Karakter Tanıma OCR işlemi yapar |
| Sonuç: sonraki satır | aşağı ok | Tanıma sonucunda sonraki satıra gider. |
| Sonuç: önceki satır | yukarı ok | Tanıma sonucunda önceki satıra gider. |
| Sonuç: sonraki sözcük | kontrol+sağ ok | Tanıma sonucunda sonraki sözcüğe gider. |
| Sonuç: önceki sözcük | kontrol+sol ok | Tanıma sonucunda önceki sözcüğe gider. |
| Sonuç: sonraki karakter | sağ ok | Tanıma sonucunda sonraki karaktere gider. |
| Sonuç: önceki karakter | sol ok | Tanıma sonucunda önceki karaktere gider. |
| Sonuç: satır başı | home | Tanıma sonucunda satırın başına gider. |
| Sonuç: satır sonu | end | Tanıma sonucunda satırın sonuna gider. |
| Sonuç: en üst | kontrol+home | Tanıma sonucunun başına gider. |
| Sonuç: en alt | kontrol+end | Tanıma sonucunun sonuna gider. |
| Sonuç: etkinleştir | enter, numaratör enter, aralık | Mümkünse imleç konumundaki metni etkinleştirir |
| Sonuç: kapat | escape | Tanıma sonucunu dikkate alma |

<a id="keys-math"></a>

## Matematik dolaşımı

| Komut | Tuş | Ne yapar |
|---|---|---|
| Matematikle etkileşim | Auri+alt+M | Matematiksel içerikle etkileşime başlar |
| Matematik: önceki ögeye git | sol ok | Matematikte önceki ögeye git. |
| Matematik: sonraki ögeye git | sağ ok | Matematikte sonraki ögeye git. |
| Matematik: uzaklaştır | yukarı ok | Matematikte uzaklaştır. |
| Matematik: yakınlaştır | aşağı ok | Matematikte yakınlaştır. |
| Matematik: önceki tablo hücresine veya sayı basamağına git | kontrol+alt+sol ok, kontrol+sol ok | Matematikte önceki tablo hücresine veya sayı basamağına git. |
| Matematik: sonraki tablo hücresine veya sayı basamağına git | kontrol+alt+sağ ok, kontrol+sağ ok | Matematikte sonraki tablo hücresine veya sayı basamağına git. |
| Matematik: üstteki hücreye veya sayı basamağına git | kontrol+alt+yukarı ok, kontrol+yukarı ok | Matematikte üstteki hücreye veya sayı basamağına git. |
| Matematik: alttaki hücreye veya sayı basamağına git | kontrol+alt+aşağı ok, kontrol+aşağı ok | Matematikte alttaki hücreye veya sayı basamağına git. |
| Matematik: önceki ögeyi oku | şift+sol ok | Matematikte önceki ögeyi oku. |
| Matematik: sonraki ögeyi oku | şift+sağ ok | Matematikte sonraki ögeyi oku. |
| Matematik: gezinme modunu daha büyük olarak değiştir | şift+yukarı ok | Matematik gezinme modunu daha büyük olarak değiştir. |
| Matematik: gezinme modunu daha küçük olarak değiştir | şift+aşağı ok | Matematik gezinme modunu daha küçük olarak değiştir. |
| Matematik: önceki ögeyi betimle | kontrol+şift+sol ok | Matematikte önceki ögeyi betimle. |
| Matematik: sonraki ögeyi betimle | kontrol+şift+sağ ok | Matematikte sonraki ögeyi betimle. |
| Matematik: tamamen uzaklaştır | kontrol+şift+yukarı ok | Matematikte tamamen uzaklaştır. |
| Matematik: tamamen yakınlaştır | kontrol+şift+aşağı ok | Matematikte tamamen yakınlaştır. |
| Matematik: geçerli konumu bildir | enter, numaratör enter | Matematikte geçerli konumu bildir. |
| Matematik: genel konumu bildir | kontrol+enter | Matematikte genel konumu bildir. |
| Matematik: üzerinde bulunulan ögeyi oku | aralık | Matematikte üzerinde bulunulan ögeyi oku. |
| Matematik: üzerinde bulunulan tablo hücresini oku | kontrol+aralık | Matematikte üzerinde bulunulan tablo hücresini oku. |
| Matematik: matematik konuşma kipini oku ve betimle arasında değiştir | şift+aralık | Matematik konuşma kipini oku ve betimle arasında değiştir. |
| Matematik: üzerinde bulunulan ögeyi betimle | kontrol+şift+aralık | Matematikte üzerinde bulunulan ögeyi betimle. |
| Matematik: ifadenin başına git | home | Matematik ifadesinin başına git. |
| Matematik: satırın başına git | kontrol+home | Matematikte satırın başına git. |
| Matematik: sütunun başına git | şift+home | Matematikte sütunun başına git. |
| Matematik: ifadenin sonuna git | end | Matematik ifadesinin sonuna git. |
| Matematik: satırın sonuna git | kontrol+end | Matematikte satırın sonuna git. |
| Matematik: sütunun sonuna git | şift+end | Matematikte sütunun sonuna git. |
| Matematik: son konuma geri git | backspace | Matematikte son konuma geri git. |
| Matematik: 10. yer işaretine atla | 0 | Matematikte 10. yer işaretine atla. |
| Matematik: 10. yer işaretini koy | kontrol+0 | Matematikte 10. yer işaretini koy. |
| Matematik: 10. yer işaretini oku | şift+0 | Matematikte 10. yer işaretini oku. |
| Matematik: 10. yer işaretini betimle | kontrol+şift+0 | Matematikte 10. yer işaretini betimle. |
| Matematik: 1. yer işaretine atla | 1 | Matematikte 1. yer işaretine atla. |
| Matematik: 1. yer işaretini koy | kontrol+1 | Matematikte 1. yer işaretini koy. |
| Matematik: 1. yer işaretini oku | şift+1 | Matematikte 1. yer işaretini oku. |
| Matematik: 1. yer işaretini betimle | kontrol+şift+1 | Matematikte 1. yer işaretini betimle. |
| Matematik: 2. yer işaretine atla | 2 | Matematikte 2. yer işaretine atla. |
| Matematik: 2. yer işaretini koy | kontrol+2 | Matematikte 2. yer işaretini koy. |
| Matematik: 2. yer işaretini oku | şift+2 | Matematikte 2. yer işaretini oku. |
| Matematik: 2. yer işaretini betimle | kontrol+şift+2 | Matematikte 2. yer işaretini betimle. |
| Matematik: 3. yer işaretine atla | 3 | Matematikte 3. yer işaretine atla. |
| Matematik: 3. yer işaretini koy | kontrol+3 | Matematikte 3. yer işaretini koy. |
| Matematik: 3. yer işaretini oku | şift+3 | Matematikte 3. yer işaretini oku. |
| Matematik: 3. yer işaretini betimle | kontrol+şift+3 | Matematikte 3. yer işaretini betimle. |
| Matematik: 4. yer işaretine atla | 4 | Matematikte 4. yer işaretine atla. |
| Matematik: 4. yer işaretini koy | kontrol+4 | Matematikte 4. yer işaretini koy. |
| Matematik: 4. yer işaretini oku | şift+4 | Matematikte 4. yer işaretini oku. |
| Matematik: 4. yer işaretini betimle | kontrol+şift+4 | Matematikte 4. yer işaretini betimle. |
| Matematik: 5. yer işaretine atla | 5 | Matematikte 5. yer işaretine atla. |
| Matematik: 5. yer işaretini koy | kontrol+5 | Matematikte 5. yer işaretini koy. |
| Matematik: 5. yer işaretini oku | şift+5 | Matematikte 5. yer işaretini oku. |
| Matematik: 5. yer işaretini betimle | kontrol+şift+5 | Matematikte 5. yer işaretini betimle. |
| Matematik: 6. yer işaretine atla | 6 | Matematikte 6. yer işaretine atla. |
| Matematik: 6. yer işaretini koy | kontrol+6 | Matematikte 6. yer işaretini koy. |
| Matematik: 6. yer işaretini oku | şift+6 | Matematikte 6. yer işaretini oku. |
| Matematik: 6. yer işaretini betimle | kontrol+şift+6 | Matematikte 6. yer işaretini betimle. |
| Matematik: 7. yer işaretine atla | 7 | Matematikte 7. yer işaretine atla. |
| Matematik: 7. yer işaretini koy | kontrol+7 | Matematikte 7. yer işaretini koy. |
| Matematik: 7. yer işaretini oku | şift+7 | Matematikte 7. yer işaretini oku. |
| Matematik: 7. yer işaretini betimle | kontrol+şift+7 | Matematikte 7. yer işaretini betimle. |
| Matematik: 8. yer işaretine atla | 8 | Matematikte 8. yer işaretine atla. |
| Matematik: 8. yer işaretini koy | kontrol+8 | Matematikte 8. yer işaretini koy. |
| Matematik: 8. yer işaretini oku | şift+8 | Matematikte 8. yer işaretini oku. |
| Matematik: 8. yer işaretini betimle | kontrol+şift+8 | Matematikte 8. yer işaretini betimle. |
| Matematik: 9. yer işaretine atla | 9 | Matematikte 9. yer işaretine atla. |
| Matematik: 9. yer işaretini koy | kontrol+9 | Matematikte 9. yer işaretini koy. |
| Matematik: 9. yer işaretini oku | şift+9 | Matematikte 9. yer işaretini oku. |
| Matematik: 9. yer işaretini betimle | kontrol+şift+9 | Matematikte 9. yer işaretini betimle. |
| Matematik: dolaşım odağını panoya kopyala | kontrol+C | Dolaşım odağını panoya kopyala. |
| Matematik: matematiksel etkileşimden çık | escape | Matematiksel etkileşimden çık. |

<a id="keys-agent"></a>

## Auri Ajanı

| Komut | Tuş | Ne yapar |
|---|---|---|
| Auri Ajanı sohbeti | Auri+alt+A | Auri Ajanı ile sohbeti açar: öndeki pencerede ne yapmasını istediğinizi veya pencere hakkında ne öğrenmek istediğinizi yazın. |
| Auri Ajanını durdur | Auri+alt+şift+A | Auri Ajanının yaptığı işi durdurur. |

<a id="keys-resource-monitor"></a>

## Kaynak İzleyici

| Komut | Tuş | Ne yapar |
|---|---|---|
| Kaynak İzleyici komutları | Auri+şift+E | Kaynak İzleyici komut katmanına girer. |
| Kaynak özetini bildir | aralık | Kullanılan RAM'i, ortalama işlemci kullanımını ve ortalama yükü bildirir. İki kez basıldığında bilgiyi panoya kopyalar. |
| İşlemci yükünü bildir | C | Ortalama işlemci kullanımını, ortalama yükleri, varsa işlemci sıcaklığını ve her çekirdeğin yükünü bildirir. İki kez basıldığında bilgiyi panoya kopyalar. |
| Bellek kullanımını bildir | M | Kullanılan ve toplam RAM ile takas alanını bildirir. İki kez basıldığında bilgiyi panoya kopyalar. |
| Depolama kullanımını bildir | D | Bağlı yerel, çıkarılabilir ve ağ dosya sistemlerinin kullanılan ve toplam alanını bildirir. İki kez basıldığında bilgiyi panoya kopyalar. |
| Kablosuz ağı bildir | W | Kablosuz ağın adını (SSID), sinyal gücünü ve güvenlik türünü bildirir. İki kez basıldığında bilgiyi panoya kopyalar. |
| İşletim sistemini bildir | O | Linux dağıtımını, işlemci mimarisini, çekirdek sürümünü ve masaüstü oturumunu bildirir. İki kez basıldığında bilgiyi panoya kopyalar. |
| Çalışma süresini bildir | U | Sistemin ne kadar süredir açık olduğunu bildirir. İki kez basıldığında bilgiyi panoya kopyalar. |
| Ekran kartı kullanımını bildir | G | Ekran kartının kullanımını ve sıcaklığını bildirir. İki kez basıldığında bilgiyi panoya kopyalar. |
| Ekran kartı belleği kullanımını bildir | şift+G | Ekran kartı belleğinin kullanımını bildirir. İki kez basıldığında bilgiyi panoya kopyalar. |
| Kaynak İzleyici komutlarından çık | escape | Kaynak İzleyici komut katmanından çıkar. |

<a id="keys-miscellaneous"></a>

## Çeşitli

| Komut | Tuş | Dizüstü düzeni | Ne yapar |
|---|---|---|---|
| Girdi yardımı | Auri+1 | aynı | Girdi yardım kipini açıp kapatır. Açıkken, klavyede bastığınız herhangi bir tuş ya da tuş kombinasyonunun Auri için işlevi söylenir. |
| Uyku kipi | Auri+şift+S | Auri+şift+Z | Aktif uygulama için uyku kipini açıp kapatır. |
| Sonraki tuşu görmezden gel | Auri+F2 | aynı | Bir sonraki tuş kombinasyonu Auri kısayol tuşu olarak algılanmaz, doğrudan uygulamaya gönderilir. |
| Auri menüsünü aç | Auri+N | aynı | Auri menüsünü gösterir. |
| Auri'yi kapat | Auri+Q | aynı | Ekran okuyucuyu kapatır. |
| Auri'yi yeniden başlat | Auri+kontrol+Q | aynı | Ekran okuyucuyu yeniden başlatır. |

<a id="keys-none"></a>

## Tuşu Olmayan Komutlar

Bu komutlara Girdi hareketleri penceresinden bir tuş verebilirsiniz.

| Komut | Ne yapar |
|---|---|
| Konuşmayı durdur | Konuşmayı hemen durdurur. |
| Emojileri bildir | Emoji gibi CLDR (ortak yerel veri deposu) karakterlerinin bildirimini açıp kapatır |
| Gecikmeli karakter açıklamaları | Gecikmeli karakter açıklamalarını açıp kapatır |
| Sonraki sürgü | Belgede: sonraki ögeye gider. Öge türü: sürgü. |
| Önceki sürgü | Belgede: önceki ögeye gider. Öge türü: sürgü. |
| Sonraki makale | Belgede: sonraki ögeye gider. Öge türü: makale. |
| Önceki makale | Belgede: önceki ögeye gider. Öge türü: makale. |
| Sonraki gruplandırma | Belgede: sonraki ögeye gider. Öge türü: gruplandırma. |
| Önceki gruplandırma | Belgede: önceki ögeye gider. Öge türü: gruplandırma. |
| Sonraki sekme | Belgede: sonraki ögeye gider. Öge türü: sekme. |
| Önceki sekme | Belgede: önceki ögeye gider. Öge türü: sekme. |
| Sonraki figür | Belgede: sonraki ögeye gider. Öge türü: figür. |
| Önceki figür | Belgede: önceki ögeye gider. Öge türü: figür. |
| Sonraki menü ögesi | Belgede: sonraki ögeye gider. Öge türü: menü ögesi. |
| Önceki menü ögesi | Belgede: önceki ögeye gider. Öge türü: menü ögesi. |
| Sonraki geçiş düğmesi | Belgede: sonraki ögeye gider. Öge türü: geçiş düğmesi. |
| Önceki geçiş düğmesi | Belgede: önceki ögeye gider. Öge türü: geçiş düğmesi. |
| Sonraki aşama çubuğu | Belgede: sonraki ögeye gider. Öge türü: aşama çubuğu. |
| Önceki aşama çubuğu | Belgede: önceki ögeye gider. Öge türü: aşama çubuğu. |
| Sonraki matematik formülü | Belgede: sonraki ögeye gider. Öge türü: matematik formülü. |
| Önceki matematik formülü | Belgede: önceki ögeye gider. Öge türü: matematik formülü. |
| Sonraki tıklanabilir öge | Belgede: sonraki tıklanabilir ögeye gider. |
| Önceki tıklanabilir öge | Belgede: önceki tıklanabilir ögeye gider. |
| Sonraki dik hizalanmış paragraf | Belgede: sonraki dik hizalanmış paragrafa gider. |
| Önceki dik hizalanmış paragraf | Belgede: önceki dik hizalanmış paragrafa gider. |
| Sonraki aynı biçimde metin | Belgede: sonraki aynı biçimdeki metne gider. |
| Önceki aynı biçimde metin | Belgede: önceki aynı biçimde metne gider. |
| Sonraki farklı biçimde metin | Belgede: sonraki farklı biçimde metne gider. |
| Önceki farklı biçimde metin | Belgede: önceki farklı biçimde metne gider. |
| Sonraki referans | Belgede: sonraki referansa gider. |
| Önceki referans | Belgede: önceki referansa gider. |
| Uzun tarifi göster | Varsa, bulunulan konumdaki ögeyle ilgili uzun tarifi gösterir. |
| Düzen tablolarını aç veya kapat | Tarama kipinde düzen tablolarının dahil edilip edilmemesiyle ilgili ayarı açıp kapatır. |
| Dokunma imlecini odağa getir | Dokunma imlecini odaktaki ögeye getirir. |
| Basit inceleme kipi | Basit inceleme kipini açıp kapatır |
| Bağlan | Uzaktaki bilgisayara bağlanır |
| Bağlantıyı kes | Mevcut uzaktan erişim oturumu bağlantısını keser |
| Uzaktakini sustur | Uzaktan erişilen bilgisayarın konuşmasının sesini açar/kapatır |
| Panoyu gönder | Panonun içeriğini uzaktan erişilen bilgisayara gönderir |
| Bağlantıyı kopyala | Mevcut uzaktan erişim oturumunun linkini panoya kopyalar |
| Kontrol+alt+delete gönder | Kontrol edilen bilgisayara kontrol+alt+delete komutunu gönderir. |
| Ayarları aç | Auri ayarlarının değiştirildiği pencereyi gösterir. |
| Kısayolları aç | Auri komutlarının klavye kısayollarının değiştirildiği pencereyi gösterir. |
| Varsayılan sözlük | Auri varsayılan sözlük iletişim kutusunu gösterir |
| Ses sözlüğü | Auri ses sözlüğü iletişim kutusunu gösterir |
| Geçici sözlük | Auri geçici sözlük iletişim kutusunu gösterir |
| Uygulama sözlüğü | Odaktaki uygulamanın sözlük iletişim kutusunu gösterir; bu sözlük yalnızca o uygulama odaktayken uygulanır |
| Noktalama/imla sözlüğü | Auri imla sözlüğü iletişim kutusunu gösterir |
| Tüm tetikleyicileri geçici olarak devre dışı bırak | Konfigürasyon profili tetikleyicisini devre dışı bırakıp etkinleştirir. Devre dışı bırakılınca, bu Auri yeniden başlatılıncaya kadar etkili olur |
| Geçerli konfigürasyon profilinin adını bildir | Geçerli Auri konfigürasyon profilinin adını bildirir |
| Satır girintilerinin bildirimi | Satır girintilerinin bildirim seçenekleri arasında geçiş yapar |
| Satır girintilerini bildirirken boş satırları yok say | Satır girintilerinin bildiriminde boş satırların yok sayılması ayarını açar/kapatır |
| Eklentiler | Auri için hazırlanmış eklenti paketlerinin kurulup yönetilebilmesi için Eklentiler penceresini gösterir |
| Konuşma görüntüleyici | Auri'nin konuştuğu metinlerin aktığı pencereyi, Auri konuşma görüntüleyici, açıp kapatır |
| Braille odağa | Braille ekranı geçerli odağa taşır |
| Braille odak içeriği | İçerik bilgisinin Braille olarak gösterilme biçimini değiştirir |
| Braille imlecini göster | Braille imlecini açıp kapatır |
| Braille imleç şekli | Braille imleç şekilleri arasında dolaşır |
| Braille mesajlarını göster | Braille mesaj gösterimi kipleri arasında dolaşır |
| Seçimi braille olarak göster | Seçili olanın braille olarak gösterilmesini açar/kapatır |
| Braille yönlendirme düzenleme imlecini taşır | İnceleme imlecini taşırken sistem düzenleme imlecini hareket ettirme ayarları arasında geçiş yapar |
| Yönlendirirken karakteri seslendir | İmleç braille ekran tuşlarıyla yönlendirildiğinde imleç altındaki karakterin seslendirilmesini açar/kapatır |
| Braille ile dolaşırken konuş | Braille ile satır veya paragraflar arasında dolaşırken konuşmayı açıp kapatır |
| Braillede Unikod normalleştirmesi | Braillede Unikod normalleştirmesini açar/kapatır |
| Braille geri | Braille ekranını geriye alır |
| Braille ileri | Braille ekranını ileri alır |
| Braille önceki satır | Braille ekranını bir önceki satıra taşır |
| Braille sonraki satır | Braille ekranını bir sonraki satıra taşır |
| Braille hücresine taşı | İmleci Bu braille hücresine  taşır ya da hücrenin üzerindeki nesneyi etkinleştirir |
| Braille hücresindeki biçimlendirmeyi bildir | Bu braille hücresi altındaki metnin biçimlendirme bilgisini gösterir |
| Braille hücresinden başlayarak seç | Bu braille hücresi altındaki metni seçimin başlangıcı olarak işaretler |
| Braille hücresine kadar seç | İşaretlenen başlangıçtan bu braille hücresine kadar olan metni seçer |
| Son braille hücresini sil | En son girilen Braille hücreyi ya da karakteri siler |
| Braille enter | Herhangi Braille girişini çevirir ve enter tuşuna basar |
| Braille girişini çevir | Braille girişini çevirir |
| Braille şift | Braille girişi ile yapılan bir klavye kısayolunu taklit için sanal olarak shift tuşunu değiştirir |
| Braille kontrol | Braille girişi ile yapılan bir klavye kısayolunu taklit için sanal olarak kontrol tuşunu değiştirir |
| Braille alt | Braille girişi ile yapılan bir klavye kısayolunu taklit için sanal olarak alt tuşunu değiştirir |
| Braille windows | Braille girişi ile yapılan bir klavye kısayolunu taklit için sanal olarak sol windows tuşunu değiştirir |
| Braille Auri tuşu | Braille girişi ile yapılan bir klavye kısayolunu taklit için sanal olarak Auri tuşunu değiştirir |
| Braille kontrol ve şift | Braille girişli bir klavye kısayolunu taklit etmek için kontrol ve kaydırma tuşlarını sanal olarak değiştirir |
| Braille alt ve şift | Braille girişli bir klavye kısayolunu taklit etmek için alt ve üst karakter tuşlarını sanal olarak değiştirir |
| Braille Windows ve shift | Braille girişli bir klavye kısayolunu taklit etmek için Windows ve shift tuşlarını sanal olarak değiştirir |
| Braille Auri tuşu ve shift | Braille girişli bir klavye kısayolunu taklit etmek için Auri ve shift tuşlarını sanal olarak değiştirir |
| Braille kontrol ve alt | Braille girişli bir klavye kısayolunu taklit etmek için kontrol ve alt tuşlarını sanal olarak değiştirir |
| Braille kontrol, alt ve shift | Braille girişli bir klavye kısayolunu taklit etmek için kontrol, alt ve shift tuşlarını sanal olarak değiştirir |
| Fare metin birim çözünürlüğü | Fare hareket ettiğinde ne kadar metin seslendirileceğini değiştirir |
| Yukarı kaydır | Mevcut fare konumunda yukarı kaydırır |
| Aşağı kaydır | Mevcut fare konumunda aşağı kaydırır |
| Sola kaydır | Mevcut fare konumunda sola kaydırır |
| Sağa kaydır | Mevcut fare konumunda sağa kaydırır |
| Ekran perdesinin durumunu bildir | Ekran perdesinin durumunu seslendirir. |
| Sonraki OCR dili | Mevcut Tesseract OCR dilleri arasında dolaşır |
| OCR otomatik yenileme | Bir OCR sonucunun periyodik olarak yenilenmesini açıp kapatır |
| Auri Ajanı ile yeni sohbet | Auri Ajanı ile olan sohbeti unutur ve yenisini başlatır. |
| Auri Ajanının son yanıtı | Auri Ajanının son yanıtını yeniden söyler. |
| Auri'yi hata ayıklama modunda yeniden başlat | Ekran okuyucuyu yeniden başlatır ve yaptıklarını bir dosyaya yazmasını sağlar; bir şeyin neden ters gittiğini bulmak içindir. |
