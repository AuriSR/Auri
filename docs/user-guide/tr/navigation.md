<a id="Navigation"></a>

# Auri ile Dolaşım

Masaüstünüzde her programın bilinen tuşlarıyla dolaşırsınız; Auri de size nerede olduğunuzu söyler. Auri ayrıca hiçbir şeyi yerinden oynatmadan etrafa bakmanızı da sağlar: [Auri İmleci](auri-cursor.md#AuriCursor) ve [Dokunma İmleci](touch-cursor.md#TouchCursor) bunun içindir. Bu bölüm birinci yolu anlatır: odak hareket ettikçe Auri'nin ne söylediğini ve size nerede olduğunuzu söyleyen komutları.

<a id="Objects"></a>

## Nesneler

Her program ve masaüstünün kendisi birçok nesneden oluşur. Nesne; düğme, onay kutusu, liste, liste ögesi, bir metin parçası ya da yazı yazabileceğiniz bir yazı alanı gibi tek bir ögedir. Nesneler başka nesneleri içerebilir: bir iletişim kutusu kontrollerini, bir liste de ögelerini içerir.

<a id="SystemFocus"></a>

## Sistem Odağıyla Dolaşım

Sistem odağı ya da kısaca odak, klavyede bastığınız tuşları alan [nesnedir](#Objects). Bir yazı alanına yazarken odak o yazı alanındadır.

Odağı her zamanki gibi hareket ettirin: sekme ve şift+sekme kontroller arasında gezinir, yön tuşları listelerde ve menülerde hareket eder, birçok programda F10 ya da alt menü çubuğunu açar, alt+sekme de pencereler arasında geçiş yapar. Odak her hareket ettiğinde Auri geldiği nesneyi söyler.

Odak bir iletişim kutusu, grup ya da liste gibi yeni bir kapsayıcıya girdiğinde Auri önce kapsayıcıyı, en dıştakinden başlayarak, sonra içindeki nesneyi söyler.

Odaktaki nesne üzerinde çalışırken Auri nesnede neyin değiştiğini söyler:

* Bir onay kutusunu, seçim düğmesini, anahtarı ya da geçiş düğmesini değiştirdiğinizde: yeni durumunu, örneğin "işaretli", "işaretli değil", "açık" ya da "basılı".
* Bir sürgüyü ya da dönen düğmeyi yukarı ok ve aşağı ok tuşlarıyla hareket ettirdiğinizde: yeni değerini.
* Kapalı bir seçim kutusunda başka bir öge seçtiğinizde: ögeyi.
* Bir şeyi genişlettiğinizde ya da daralttığınızda: "genişletildi" ya da "daraltıldı".
* Etiketi sonradan değişen bir düğmeye bastığınızda: yeni etiketini.
* Nesneyi kullanılamaz hâle getiren bir şey yaptığınızda: "geçersiz".

Yalnızca gerçekten değişen söylenir ve bir değişiklik söylenmekte olanı asla kesmez.

Bir program yanıt vermez olursa Auri bunu söyler, örneğin "Firefox yanıt vermiyor", ve öteki programlarınızda çalışmayı sürdürür. O programı kullanmayı denedikçe bunu en çok beş saniyede bir yineler.

<a id="FirstLetters"></a>

### Listelerde İlk Harfler

Çoğu programda bir listedeyken bir harfe basmak, o harfle başlayan sonraki ögeye gider. GTK 3 ile yazılmış programların listeleri, tabloları, ağaçları ve simge görünümleri ise bunu yapmaz ya da küçük bir arama alanı açar. Orada bunu sizin için Auri yapar:

* Bir harfle başlayan sonraki ögeye gitmek için o harfe basın. Bir sonrakine gitmek için yeniden basın. Son ögeden sonra arama baştan sürer.
* Birkaç harfle başlayan ögeye gitmek için harfleri birer saniyeden az arayla art arda yazın.
* Büyük küçük harf ayrımı yapılmaz. Tabloda, bulunduğunuz sütun aranır.
* Yazdığınızla başlayan bir öge yoksa olduğunuz yerde kalırsınız.

Boşluk ve + - * / ~ . karakterleri her zaman programa gider; çünkü listeler bunları, örneğin bir ağacın dalını açmak için kullanır. Başka bir harfi programa göndermek için önce Auri+F2'ye basın ya da [Liste ögelerine ilk harfleriyle git](settings.md#keyboard.first_letter_navigation) ayarını kapatın.

<a id="ObjectPresentation"></a>

## Nesne Sunumu

Auri bir nesneyi şu sırayla söyler: adı, türü, değeri ve durumları; ardından açıklaması, kısayol tuşu ve grubundaki konumu. Türkçede tür sözcüğü addan sonra tek bir ifade olarak gelir ("Kaydet düğmesi"); öteki parçalar virgülle ayrılır. Örneğin: "Dil seçim kutusu, İngilizce, daraltıldı".

Neyin söyleneceğini ayarların [Nesneler ve Auri İmleci](settings.md#settings-presentation) kategorisinden seçebilirsiniz. Masaüstü düzeninde Auri+kontrol+O bu kategoriyi doğrudan açar.

* [Girilen kapsayıcıları bildir](settings.md#presentation.context): bir iletişim kutusunu, grubu ya da listeyi, içine girdiğinizde içindeki nesneden önce söyler. Varsayılan olarak açıktır.
* [Nesne konum bilgisini bildir](settings.md#presentation.position): bir ögenin grubundaki konumunu söyler, örneğin "2 bölü 5". Varsayılan olarak açıktır.
* [Nesne açıklamalarını bildir](settings.md#presentation.description): bir nesnenin açıklamasını durumlarından sonra söyler. Varsayılan olarak açıktır.
* [Nesne ile ilgili kısayol tuşlarını bildir](settings.md#presentation.shortcut_keys): bir menü ögesinin kısayolunu ya da bir düğmenin erişim tuşunu söyler. Varsayılan olarak açıktır.
* [Aşama Çubuğu bildirimi](settings.md#presentation.progress_bar_output): bkz. [Uyarılar, Bildirimler ve Aşama Çubukları](#AlertsAndNotifications).
* [Dinamik içerik değişikliklerini bildir](settings.md#presentation.dynamic_content): bkz. [Uyarılar, Bildirimler ve Aşama Çubukları](#AlertsAndNotifications).

<a id="ReportingFocus"></a>

## Odağı, Pencereyi ve Durum Çubuğunu Bildirme

Bu komutlar size nerede olduğunuzu söyler. Bir tuşa "iki kez basmak", ona [Çoklu tuş basımı süresi (ms)](settings.md#keyboard.multiple_press_timeout) içinde art arda iki kez basmak demektir.

| Ad | Masaüstü tuşu | Dizüstü tuşu | Açıklama |
|---|---|---|---|
| Odağı bildir | Auri+sekme | Auri+sekme | Odaktaki nesneyi programdan yeniden okuyarak, içerdiği metin satırıyla birlikte söyler. İki kez basıldığında adını harf harf okur. |
| Pencere başlığını oku | Auri+T | Auri+T | Odağın bulunduğu pencerenin başlığını, başlığı yoksa programının adını söyler. İki kez basıldığında harf harf okur. Üç kez basıldığında panoya kopyalar. |
| Pencereyi oku | Auri+B | Auri+B | Pencerede gösterilen her şeyi satır satır okur. İletişim kutularında işe yarar. Herhangi bir tuş okumayı durdurur. |
| Durum çubuğunu oku | Auri+end | Auri+şift+end | Pencerenin durum çubuğunu okur. İki kez basıldığında harf harf okur. Üç kez basıldığında panoya kopyalar. |

Programlar durum çubuğunu sürekli değiştirdiği için Auri onu kendiliğinden asla okumaz. Bir iletişim kutusundayken Auri+end, programın ana penceresinin durum çubuğunu okur. Durum çubuğu yoksa Auri "Durum satırı bulunamadı" der.

<a id="AlertsAndNotifications"></a>

## Uyarılar, Bildirimler ve Aşama Çubukları

Bazı şeyler odağın dışında olur. Auri bunları size şöyle bildirir:

* Bulunduğunuz programda beliren bir uyarı ya da ileti çubuğu, konuşmayı keserek hemen söylenir: adı, "uyarı" ve gösterdiği metin. Odak zaten onun içindeyse söylenmez.
* Bir programın ekran okuyucular için gönderdiği ileti, geldiğinde, konuşmayı kesmeden söylenir.
* Masaüstünün bir bildirimi, hangi program gösterirse göstersin, konuşmayı kesmeden söylenir: "bildirim" ve metni.
* Bulunduğunuz programda beliren bir araç ipucu, konuşmayı kesmeden söylenir.
* Bulunduğunuz programdaki bir aşama çubuğu, odakta olmasa da söylenir: önce adı ve yüzdesi, sonra değiştikçe on saniyede bir yeni yüzdesi, bittiğinde de hemen. Odaktaki bir aşama çubuğu değeriyle söylenir.

[Aşama Çubuğu bildirimi](settings.md#presentation.progress_bar_output), aşama çubuklarının nasıl bildirileceğini seçer: Kapalı, Konuş (varsayılan), Bip sesi çıkar ya da Konuş ve bip sesi çıkar. Bip sesi seçiliyken Auri her yüzdede kısa bir ton çalar; çubuk doldukça ton yükselir.

[Dinamik içerik değişikliklerini bildir](settings.md#presentation.dynamic_content) varsayılan olarak açıktır. Kapalıyken bir uçbirimde beliren yeni metin ve web sayfalarının canlı bölgeleri okunmaz. Bir programın söylenmesini istediği şeyler yine de söylenir.

Auri söylediği son 55 bildirimi kapanana kadar saklar; böylece onları yeniden dinleyebilirsiniz.

| Ad | Masaüstü tuşu | Dizüstü tuşu | Açıklama |
|---|---|---|---|
| En son bildirim iletisini sun | Auri+alt+N | Auri+alt+N | Son bildirimi ve ne kadar önce geldiğini söyler, örneğin "2 dakika önce". |
| Önceki bildirim iletisini sun | Auri+alt+şift+N | Auri+alt+şift+N | Az önce söylenenden önceki bildirimi söyler. |
| Sonraki bildirim iletisini sun | Auri+kontrol+şift+N | Auri+kontrol+şift+N | Az önce söylenenden sonraki bildirimi söyler. |
| Bildirim iletileri listesini sun | Auri+kontrol+N | Auri+kontrol+N | Bildirimleri, en yenisi başta olmak üzere, Temizle ve Kapat düğmeleri olan bir pencerede gösterir. Escape pencereyi kapatır. |
| Aşama Çubuğu bildirimi | Auri+U | yok | Aşama çubuklarını bildirmenin bir sonraki yoluna geçer, örneğin "Aşama çubuğu güncellemelerini bip sesiyle bildir". |
| Dinamik içerik değişikliklerini bildir | Auri+5 | Auri+5 | Dinamik içerik değişikliklerinin bildirimini açar ya da kapatır. |

Bildirimlerin iki ucunda Auri "Üst" ya da "Alt" der ve aynı bildirimi yeniden söyler. Hiç bildirim yoksa "Bildirim iletisi yok" der.

<a id="TimeAndDate"></a>

## Saat ve Tarih

| Ad | Masaüstü tuşu | Dizüstü tuşu | Açıklama |
|---|---|---|---|
| Saati ve tarihi bildir | Auri+F12 | Auri+F12 | Bir kez basıldığında saati söyler, örneğin "14:05". İki kez basıldığında tarihi söyler, örneğin "21 Kasım 2026 Cumartesi". |
| Batarya durumunu bildir | Auri+şift+B | Auri+şift+B | Güç kaynağı takılı değilse batarya durumunu ve kalan zamanı söyler. |
| Panodaki metni bildir | Auri+C | Auri+C | Panodaki metni okur. İki kez basıldığında harf harf, üç kez basıldığında kodlanarak okunur. |

Saat ve tarih, sisteminizin saatinden ve saat diliminden alınır.
