<a id="BrowseMode"></a>

# Tarama Kipi

Web sayfaları ve benzeri karmaşık belgeler tarama kipinde okunur.
Tarama kipinde Auri sayfayı metin satırları hâlinde sunar ve siz de sayfada, düz bir metin belgesindeymiş gibi yön tuşlarıyla dolaşırsınız.
Siz ilerledikçe Auri her parçanın ne olduğunu söyler: link, başlık, liste, düğme, yazı alanı vb.

Tarama kipi şunlarda kullanılır:

* Firefox ve Chromium'daki web sayfaları (bkz. [Web Tarayıcıları ve Belgeler](browsers.md#Browsers))
* Thunderbird'deki iletiler
* Web sayfası gibi yapılmış programların belge olan bölümleri, örneğin Visual Studio Code'daki bir yardım sayfası
* Wine altında çalışan Windows programlarındaki web sayfaları

Tarama kipinde dolaşmak odağı hiçbir zaman taşımaz.
Auri sayfada kendi okuma konumunu tutar.
Odak, yalnızca bir şeyi etkinleştirdiğinizde, sekme tuşuna bastığınızda veya odak kipine geçtiğinizde bulunduğunuz yere gider.

<a id="BrowseAndFocusMode"></a>

## Tarama Kipi ve Odak Kipi

Bazen sayfadaki bir kontrolle doğrudan çalışmanız gerekir: bir yazı alanına yazmak, bir listede seçim yapmak, bir sürgüyü hareket ettirmek gibi.
Bunun için odak kipi vardır.
Odak kipinde hemen hemen bütün tuşlar sayfaya gider; Auri yalnızca olanları bildirir.

Auri odağı izleyerek iki kip arasında sizin yerinize geçiş yapar:

* Odak yazı yazılabilen bir alana, seçim kutusuna, sürgüye, dönen düğmeye, menüye, ağaç görünümüne, sekmeye, araç çubuğuna, bir liste kutusunun ögesine, bir seçim düğmesine veya bir ızgaranın hücresine geldiğinde Auri odak kipine geçer.
* Odak bir linke, düğmeye, onay kutusuna veya başka bir şeye geldiğinde Auri tarama kipine geri döner.
* Tarama kipinde bir yazı alanının üzerindeyken enter veya aralık tuşuna basmak odağı alana getirir ve odak kipine geçer.
* Auri'nin sizin için seçtiği odak kipinde escape tuşu tarama kipine geri döner. Bu tuş sayfaya gönderilmez.

Kipler arasında Auri+aralık ile elle de geçiş yapabilirsiniz.
Bu şekilde seçilen odak kipi, odak başka yere gitse bile, Auri+aralık tuşuna yeniden basana kadar kalır.
Bu odak kipinde escape tuşu sayfaya gider.
Elle odak kipine geçtiğinizde odak, okuma konumunuzun bulunduğu yere gider.

Auri kipi her program için ayrı hatırlar.
Bir belgeye her girdiğinizde ve kip her değiştiğinde Auri size kipi bildirir.
Varsayılan olarak bunu konuşarak değil, bir sesle yapar: tarama kipi için yumuşak, pes bir ton; odak kipi için art arda iki kısa tık.
[Odak kipi ile tarama kipi arasındaki geçişi ses çalarak bildir](settings.md#browse.mode_sounds) ayarı kapalıyken Auri bunun yerine "Tarama kipi" ve "Odak kipi" der.

Tarama kipinde, bir karakter yazan ve komut olmayan bir tuş sayfaya ulaşmaz.
Sayfaya yanlışlıkla bir şey yazmamanız için Auri bunun yerine kısa bir bip sesi çalar.
Bunu [Komut tuşu olmayan tuşların belgeye ulaşmasını engelle](settings.md#browse.trap_keys) ayarıyla değiştirebilirsiniz.

Bazı sayfalar, bir bölümlerinin uygulama olduğunu söyler; örneğin sayfaya yerleştirilmiş bir sohbet veya düzenleyici.
Orada, odak kipinde olduğu gibi, bütün tuşlar sayfaya gider ve escape tuşunu Auri almaz.
O bölüm kendi içinde bir ileti gibi bir belge barındırıyorsa, orada yine tarama kipi kullanılır.
Her iki durumda da Auri+aralık ile elle geçiş yapabilirsiniz.

| Ad | Tuş | Açıklama |
|---|---|---|
| Tarama kipiyle odak kipi arasında geçiş yap | Auri+aralık | Kipi değiştirir. Bu şekilde seçilen odak kipi, tuşa yeniden basılana kadar kalır. |
| Odak kipinden çık | escape | Auri'nin sizin için seçtiği odak kipinden tarama kipine döner. |
| Belgeyi güncelle | Auri+F5 | Sayfayı yeniden okur ve bulunduğunuz satırla birlikte "Güncellendi" der. Sayfanın bir kısmı eksik görünüyorsa işe yarar. |
| Tarama kipi ayarları | Auri+kontrol+B | [Tarama Kipi ayarlarını](settings.md#settings-browse) açar. |

Tarama Kipi kategorisindeki diğer kip ayarları:

* [Sayfa yüklendiğinde tarama kipini etkinleştir](settings.md#browse.on_page_load): kapalıyken sayfa odak kipinde başlar ve siz Auri+aralık ile tarama kipini seçene kadar öyle kalır.
* [Odak değiştiğinde otomatik olarak odak kipine geç](settings.md#browse.focus_mode_on_focus_change): kapalıyken odağın bir yazı alanına gelmesi kipi değiştirmez. Alanın üzerinde enter yine odak kipine geçirir.
* [Sistem düzenleme imleci hareket ettiğinde otomatik olarak Odak kipine geç](settings.md#browse.focus_mode_on_caret_move): açıkken yön tuşlarıyla bir yazı alanına gelmek odağı oraya getirir ve odak kipine geçer. Varsayılan olarak kapalıdır.

<a id="ReadingAPage"></a>

## Sayfayı Okuma

Bir sayfanın yüklenmesi bittiğinde Auri sayfanın başlığını söyler ve sayfayı baştan okur.
Sayfa odağı bir yere koyduysa okuma oradan başlar.
Aynı adresteki bir sayfayı daha önce okuduysanız Auri kaldığınız yerden başlar.
Herhangi bir tuş okumayı durdurur.
Bunu [Sayfa yüklendiğinde otomatik olarak hepsini okumaya başla](settings.md#presentation.read_pages_on_load) ayarıyla kapatabilirsiniz.

Geldiğiniz bir sayfa bir saniye sonra hâlâ yükleniyorsa Auri "Belge yükleniyor..." der.
Okumakta olduğunuz bir sayfa yeniden yüklendiğinde Auri "Güncellendi" der ve bulunduğunuz satırı okur.

Sayfayı okumak için şu tuşları kullanın:

| Ad | Tuş | Açıklama |
|---|---|---|
| Sonraki satır, önceki satır | aşağı ok, yukarı ok | Sonraki veya önceki satıra gider ve okur. |
| Sonraki karakter, önceki karakter | sağ ok, sol ok | Karakter karakter ilerler ve karakteri adıyla söyler, örneğin "nokta"; büyük harf [seçtiğiniz gibi](speech.md#CapitalLetters) belirtilir. |
| Sonraki sözcük, önceki sözcük | kontrol+sağ ok, kontrol+sol ok | Sözcük sözcük ilerler. Bir noktalama işareti kendi başına bir sözcüktür. |
| Sonraki cümle, önceki cümle | alt+aşağı ok, alt+yukarı ok | Cümle cümle ilerler. Seçim kutusu gibi açılan bir kontrolün üzerindeyken bu tuşlar onu açıp kapatır. |
| Sonraki paragraf, önceki paragraf | kontrol+aşağı ok, kontrol+yukarı ok | Paragraf paragraf ilerler. |
| Satır başı, satır sonu | home, end | Satırın ilk veya son karakterine gider. |
| Belge başı, belge sonu | kontrol+home, kontrol+end | Sayfanın ilk veya son satırına gider. |
| Sonraki sayfa, önceki sayfa | sonraki sayfa, önceki sayfa | 25 satır aşağı veya yukarı gider. |
| Geçerli satırı oku | Auri+yukarı ok (dizüstü: Auri+L) | Bulunduğunuz satırı okur. İki kez basıldığında harf harf okur. |
| Hepsini oku | Auri+aşağı ok (dizüstü: Auri+A) | Bulunduğunuz yerden sayfanın sonuna kadar okur. Bkz. [Tarama Kipinde Hepsini Okuma](#BrowseSayAll). |

Bir satır en fazla 100 karakterdir; daha uzun bir satır bir sözcük sonunda bölünür.
Önceki sayfa ve sonraki sayfa tuşları 25 satır gider.
Bunların ikisini de [Satır başına Maksimum karakter sayısı](settings.md#browse.max_line_length) ve [Sayfa başına satır sayısı](settings.md#browse.lines_per_page) ayarlarıyla değiştirebilirsiniz.

Satır, sözcük veya karakter ilerlerken Auri bir linkin, başlığın veya kontrolün ne olduğunu metninden önce söyler: "başlık seviyesi 2, Kipler" gibi.
Tek tuşla dolaşımla, öge listesinden veya virgül tuşuyla bir ögeye atladığınızda ise önce metin gelir.
Link olan bir başlıkta ikisi de söylenir: "Haberler, link, başlık seviyesi 2".

Auri ayrıca listeler, tablolar, sınır imleri, alıntılar, formlar, makaleler, figürler ve çerçeveler gibi kapsayıcılara girip çıktığınızı da söyler.
Girerken önce kapsayıcıyı söyler; örneğin bir liste kaç öge içerdiğiyle birlikte söylenir.
Çıkarken "liste dışı" gibi bir bildirim yapar.
Daha az şey duymak için [Girilen kapsayıcıları bildir](settings.md#presentation.context) ayarını kapatın.

Aynı sayfadaki başka bir yere giden bir linki izlediğinizde okuma konumu oraya gider ve Auri o satırı okur.
Sayfa kendi düzenleme imlecini taşıdığında veya sayfanın metnine fareyle tıkladığınızda da aynısı olur.

Sayfadan ayrılıp geri döndüğünüzde, örneğin başka bir pencereden veya adres çubuğundan sonra, okuma konumunuz ve kip bıraktığınız gibidir.
Auri ayrıca 256 sayfaya kadar, adreslerine göre nerede kaldığınızı hatırlar ve aynı sayfayı yeniden açtığınızda oradan başlar.

Sayfa kendini yeniden oluşturduğu için üzerinde bulunduğunuz şey ortadan kalkarsa Auri sizi sayfanın hâlâ var olan en yakın bölümüne götürür.

<a id="ScreenLayout"></a>

## Ekran Düzeni

Varsayılan olarak Auri linkleri ve kontrolleri ekranda bulundukları satırda tutar.
Bir dolaşım çubuğundaki bir sıra link tek bir satır olarak okunur.
Etiketi ve düğmesiyle birlikte bir yazı alanı da tek bir satırdır.

Ekran düzeni kapalıyken her link ve kontrol yeni bir satır başlatır.
Bir sonraki link veya kontrole kadar olan sözcükler onun satırında kalır.
Bazı kullanıcılar satır satır dolaşırken bunu daha kolay bulur.
Hemen değiştirmek için Auri+V tuşlarına basın; Auri "Ekran düzenini kullan, açık" veya "Ekran düzenini kullan, kapalı" der ve seçiminizi saklar.
Aynı ayar, ayarlarda [(Destekleniyorsa) ekran düzenini kullan](settings.md#browse.screen_layout) adıyla bulunur.

<a id="SingleLetterNavigation"></a>

## Tek Tuşla Dolaşım

Tarama kipinde tek bir harfe basarak bir türdeki sonraki ögeye atlayabilirsiniz.
Önceki ögeye atlamak için şift ekleyin.
Auri başa sarmaz: sona gelindiğinde örneğin "ileride başlık yok" veya "geride link yok" der.
Sayfa hâlâ yükleniyorsa bunun yerine "Yükleniyor" der.

| Ad | Tuş | Açıklama |
|---|---|---|
| Başlık | H, şift+H | Sonraki veya önceki başlık. |
| 1'den 6'ya kadar seviyedeki başlık | 1'den 6'ya, şift+1'den şift+6'ya | O seviyedeki sonraki veya önceki başlık. |
| Link | K, şift+K | Sonraki veya önceki link. |
| Ziyaret edilmiş link | V, şift+V | Daha önce ziyaret ettiğiniz sonraki veya önceki link. |
| Ziyaret edilmemiş link | U, şift+U | Ziyaret etmediğiniz sonraki veya önceki link. |
| Düğme | B, şift+B | Sonraki veya önceki düğme. |
| Form alanı | F, şift+F | Sonraki veya önceki form alanı: yazı alanı, düğme, onay kutusu, seçim düğmesi, seçim kutusu, sürgü, liste kutusu vb. |
| Yazı alanı | E, şift+E | Yazı yazılabilen sonraki veya önceki alan; öneri sunan arama alanları da buna dahildir. |
| Onay kutusu | X, şift+X | Sonraki veya önceki onay kutusu. |
| Seçim düğmesi | R, şift+R | Sonraki veya önceki seçim düğmesi. |
| Seçim kutusu | C, şift+C | Sonraki veya önceki seçim kutusu. |
| Liste | L, şift+L | Sonraki veya önceki liste. |
| Liste ögesi | İ, şift+İ | Sonraki veya önceki liste ögesi. |
| Tablo | T, şift+T | Sonraki veya önceki tablo. Bkz. [Tablolar](tables.md#Tables). |
| Sınır imi | D, şift+D | Sonraki veya önceki sınır imi. Bkz. [Sınır İmleri](#Landmarks). |
| Grafik | G, şift+G | Sonraki veya önceki grafik. |
| Alıntı bloğu | Q, şift+Q | Sonraki veya önceki alıntı bloğu. |
| Ayraç | S, şift+S | Sonraki veya önceki ayraç. |
| Çerçeve | M, şift+M | Sonraki veya önceki çerçeve. |
| Gömülü nesne | O, şift+O | Sonraki veya önceki gömülü nesne: sayfadaki ses, video, bir uygulama veya bir iletişim kutusu. |
| Bilgi notu | A, şift+A | Sonraki veya önceki eklenmiş ya da silinmiş metin. |
| Hata | W, şift+W | Sayfanın geçersiz olarak işaretlediği sonraki veya önceki giriş. |
| Link bloğundan sonraki metin | N, şift+N | Bir link bloğunu atlayıp ondan sonraki metne gider (şift ile, ondan önceki metne). |
| Metin paragrafı | P, şift+P | Gerçek metin içeren, yani içinde tam bir cümle bulunan sonraki veya önceki paragraf. |
| Kapsayıcının sonu | virgül | İçinde bulunduğunuz liste veya tablonun, ikisinde de değilseniz sınır iminin sonunun ötesine gider. |
| Kapsayıcının başı | şift+virgül | İçinde bulunduğunuz liste veya tablonun ya da sınır iminin başına gider. |

Bir liste, tablo veya sınır iminin içinde değilseniz virgül ve şift+virgül "Bir öge bloğunun içinde değilsiniz" der.

P tuşu menüleri ve diğer kalabalığı atlayıp bir yazının başladığı yeri bulmak için kullanışlıdır.
Auri gerçek paragrafları diğer metinlerden ayırt etmeye çalışır, ancak yanılabilir.
P, her paragrafa giden kontrol+aşağı ok ile aynı şey değildir.

Bazı web uygulamaları tek harfleri kendi kısayol tuşları olarak kullanır.
Yön tuşlarıyla okumaya devam ederken harflerin sayfaya ulaşmasını istiyorsanız Auri+şift+aralık tuşlarına basın.
Auri "Tek tuşla dolaşım kapalı" der.
Harfleri yeniden açmak için tekrar basın.
Sayfaya yalnızca tek bir tuş göndermek için önce Auri+F2, ardından o tuşa basın.

| Ad | Tuş | Açıklama |
|---|---|---|
| Tek tuşla seri dolaşımı aç veya kapat | Auri+şift+aralık | Tarama kipinin tek tuşlarını kapatır, böylece harfler sayfaya ulaşır; yeniden basıldığında açar. |
| Sonraki tuşu görmezden gel | Auri+F2 | Bastığınız bir sonraki tuş, Auri onunla ne yapacak olursa olsun, doğrudan programa gider. |

<a id="OtherNavigationCommands"></a>

### Diğer Dolaşım Komutları

Auri'de ögeler arasında dolaşmak için varsayılan olarak tuşu olmayan başka komutlar da vardır.
Bunlara Girdi Hareketleri penceresinde tuş atayabilirsiniz (bkz. [Girdi Hareketleri](getting-started.md#InputGestures)); komutlar oradaki Tarama kipi kategorisindedir.
Her öge türü için biri sonraki, biri önceki ögeye giden iki komut vardır:

* Sürgü
* Makale
* Gruplandırma
* Sekme
* Figür
* Menü ögesi
* Geçiş düğmesi
* Aşama çubuğu
* Matematik formülü
* Tıklanabilir öge
* Dik hizalanmış paragraf: ekranda, bulunduğunuz paragrafla aynı yerden başlayan paragraf
* Aynı biçimde metin ve farklı biçimde metin: bulunduğunuz yerle aynı ya da farklı yazı tipi ve renklerde yazılmış metin
* Referans: tarayıcılar neyin referans olduğunu bildirmediğinden bu komut "Bu belge için desteklenmiyor" der

Tuşu olmayan iki komut daha vardır:

* Uzun tarifi göster: sayfa sunuyorsa üzerinde bulunduğunuz şeyin uzun tarifini gösterir. Yoksa Auri "Uzun tarif mevcut değil" der.
* Düzen tablolarını aç veya kapat: bkz. [Düzen Tabloları](tables.md#LayoutTables).

<a id="ElementsList"></a>

## Öge Listesi

Öge listesi sayfadaki linkleri, başlıkları, form alanlarını, düğmeleri veya sınır imlerini gösterir; böylece bunlardan birine gidebilir veya onu etkinleştirebilirsiniz.
Açmak için Auri+F7 tuşlarına basın.

Pencerede şu bölümler vardır:

* "Tür:", bir grup seçim düğmesi: Linkler, Başlıklar, Form alanları, Düğmeler ve Sınır imleri. Başka bir tür seçtiğinizde o türün ögeleri hemen gösterilir.
* Sayfadaki sıralarıyla ögelerin listesi. Liste, üzerinde bulunduğunuz ögede veya ondan öncekinde açılır. Bir başlık seviyesini söyler ("Kipler, seviye 2"). Listede bir harf yazdığınızda adı yazdığınızla başlayan sonraki ögeye gidilir.
* "Filtreleme kriteri:", bir yazı alanı. Bir adın bir kısmını yazın; listede yalnızca onu içeren ögeler kalır. Büyük ve küçük harf fark etmez.
* Etkinleştir, Git ve İptal düğmeleri.

Bir link veya düğmenin üzerinde enter'a veya Etkinleştir'e basmak, tarama kipindeki enter gibi onu etkinleştirir.
Diğer türlerde enter, Git düğmesi gibi çalışır: pencere kapanır ve okuma konumunuz ögeye gider.
Escape veya İptal pencereyi kapatır ve sizi bulunduğunuz yerde bırakır.
Liste bir sonraki açılışta, en son bir ögesine gittiğiniz veya bir ögesini etkinleştirdiğiniz türde açılır.

Listede en fazla 500 öge gösterilir.
Sayfada daha fazlası varsa listenin altındaki bir satır "Listelenmeyen başka ögeler var." der.

Auri'nin pencereleri gösterilemiyorsa, örneğin onlar için bir ekran yoksa, Auri listeyi bunun yerine sesli sunar.
O zaman yukarı ok ve aşağı ok listede dolaşır, sol ok ve sağ ok türü değiştirir, yazdıklarınız listeyi daraltır, enter etkinleştirir veya gider, şift+enter yalnızca gider ve escape listeyi kapatır.

| Ad | Tuş | Açıklama |
|---|---|---|
| Öge listesi | Auri+F7 | Sayfadaki linkleri, başlıkları, form alanlarını, düğmeleri veya sınır imlerini listeler. |

<a id="Find"></a>

## Metin Arama

Sayfada bir metin aramak için Auri+kontrol+F tuşlarına basın.
Ara penceresi, en son aradığınız metin seçili olarak açılır; böylece üzerine yazabilirsiniz.

* "Aramak istediğiniz metni giriniz", metnin yazıldığı alandır. Yukarı ok ve aşağı ok daha önce aradığınız metinler arasında, en yeniden başlayarak dolaşır.
* "Büyük-küçük harf duyarlı" bir onay kutusudur. İşaretliyken büyük ve küçük harfler ayrı sayılır.
* Tamam metni arar, İptal pencereyi kapatır.

Auri okuma konumunuzdan itibaren arar.
Metni bulduğunda okuma konumunuz metnin başına gider ve Auri satırı oradan okur.
Hiçbir şey seçilmez.
Metin yoksa bir ileti `metin "…" bulunamadı` der; kapatmak için enter'a basın.

"Büyük-küçük harf duyarlı" işaretli değilken Türkçedeki i, ı, İ ve I harfleri tek bir harf sayılır.

Auri, kapanana kadar en fazla 20 metni hatırlar.
Hiçbirini saklamamak için [Arama geçmişini sakla](settings.md#browse.find_history) ayarını kapatın.

Çok uzun bir sayfada arama sona ulaşmadan durabilir.
Auri o zaman "Arama sona ulaşmadan durdu; sürdürmek için yineleyin" der.

| Ad | Tuş | Açıklama |
|---|---|---|
| Bul | Auri+kontrol+F | Ara penceresini açar. |
| Sonrakini bul | Auri+F3 | Aynı metni okuma konumunuzdan sonra yeniden arar. |
| Öncekini bul | Auri+şift+F3 | Aynı metni okuma konumunuzdan önce yeniden arar. |

Henüz hiçbir şey aramadıysanız Auri+F3 ve Auri+şift+F3 Ara penceresini açar.

<a id="BrowseActivating"></a>

## Etkinleştirme ve Kontrollerle Çalışma

Tarama kipinde enter ve aralık üzerinde bulunduğunuz şeyi etkinleştirir:

* bir link izlenir
* bir düğmeye basılır
* bir onay kutusu işaretlenir veya işareti kaldırılır ve Auri yeni durumunu söyler
* bir yazı alanı odağı alır ve Auri odak kipine geçer

Üzerinde bulunduğunuz şey bir linkin veya kontrolün parçasıysa o link ya da kontrol etkinleştirilir.
Bir başlığa, liste öğesine veya tablo hücresine atladıktan sonra, onun başındaki link ya da kontrol etkinleştirilir.
Başında yazı varsa içindeki ilk link izlenir: önce linkin üzerine gitmeniz gerekmez. Tamamına tıklamak bir iş yapıyorsa, örneğin bir ileti listesindeki iletide, enter onu yapar.
Orada hiçbir şey bir eylem sunmuyorsa Auri fare imleciyle onun ortasına tıklar.
Fare imleci tıkladığı yerde kalır.
Hiçbir şeye basılamıyor veya tıklanamıyorsa Auri "Burada etkinleştirilecek bir şey yok" der.
Bir Wayland oturumunda bu, [oradaki fare](mouse.md#MouseWayland) gibi çalışır.

Bazı tuşlar, üzerinde bulunduğunuz şeye iletilir.
Önce odak oraya gider, ardından tuş ona ulaşır:

* Şift+F10 ve uygulama tuşu bağlam menüsünü açar. Escape menüyü kapatır ve sizi tarama kipine geri getirir.
* Kontrol+enter, şift+enter, kontrol+şift+enter ve alt+enter, tarayıcının bu tuşlarla yaptığı şeyi yapar; örneğin bir linki yeni bir sekmede veya pencerede açar.

Kapalı bir seçim kutusunun üzerinde alt+aşağı ok onu açar ve Auri odak kipine geçer.
Bir öge seçtiğinizde seçim kutusu kapanır ve tarama kipine geri dönersiniz.

Sekme ve şift+sekme odağı her zamanki gibi taşır.
Okuma konumunuz odaktan başka bir yerdeyse sekme, okuma konumunuzdan sonra odak alabilen ilk şeye, şift+sekme ise ondan önceki şeye gider.

Odak sayfadaki bir iletişim kutusunun içindeyken, ondan ayrılana kadar tarama kipi yalnızca o iletişim kutusunu okur.

<a id="BrowseSelection"></a>

## Metin Seçme ve Kopyalama

Metin seçmek için okuma tuşlarından herhangi birine şift ile birlikte basın.
Auri neyin seçildiğini veya seçimden çıkarıldığını söyler.
Şift olmadan dolaşmak seçimi kaldırır ve Auri "seçim iptal edildi" der.

| Ad | Tuş | Açıklama |
|---|---|---|
| Seçim | Okuma tuşlarıyla birlikte şift | Karakter, sözcük, satır, paragraf, sayfa olarak veya satırın ya da sayfanın başına veya sonuna kadar seçer. |
| Tümünü seç | kontrol+A | Sayfanın tamamını seçer. |
| Seçimi kopyala | kontrol+C | Seçili olanı kopyalar. Auri "Panoya kopyalandı" veya "Seçim yok" der. |
| Seçimi oku | Auri+şift+yukarı ok (dizüstü: Auri+şift+S) | Seçili olanı okur. |
| Yerel seçim kipini aç veya kapat | Auri+şift+F10 | Yerel seçim kipini açar veya kapatır. |

Varsayılan olarak seçim Auri'ye aittir: ekranda gösterilmez ve kontrol+C düz metin kopyalar.
Yerel seçim kipinde, tarama kipinde seçtiğiniz şey sayfada da seçilir.
Seçim ekranda gösterilir ve kontrol+C ile kopyalamayı tarayıcının kendisi yapar.
Auri "Yerel uygulama seçim kipi etkin" veya "Yerel uygulama seçim kipi devre dışı" der ve seçiminizi [Yerel seçim kipi](settings.md#browse.native_selection) ayarında saklar.
Tarayıcının bunu yapamadığı yerde Auri "Yerel seçim kipi bu tarama kipi belgesinde desteklenmiyor" der.

<a id="PageReporting"></a>

## Auri'nin Sayfalarda Bildirdikleri

Siz okurken Auri sayfanın parçaları hakkında şunları söyler:

* **Linkler**: "link"; ziyaret ettiğiniz bir link için "ziyaret edilmiş". Metni olmayan bir link, gittiği yerle adlandırılır. Bir linkin gittiği adresi duymak için Auri+K tuşlarına basın (masa üstü düzeni); iki kez basarsanız adres, kopyalayabileceğiniz bir pencerede gösterilir.
* **Başlıklar**: seviyeleriyle birlikte, "başlık seviyesi 2".
* **Listeler**: öge sayılarıyla birlikte; listeden çıkarken "liste dışı".
* **Bir kümenin geçerli ögesi**: "geçerli sayfa", "mevcut adım", "geçerli konum", "geçerli tarih", "geçerli zaman" veya "mevcut"; örneğin bulunduğunuz sayfayı işaretleyen bir menüde.
* **Tıklanabilir metin**: link veya düğme olmadığı hâlde tıklanınca bir şey yapan bölümler için "tıklanabilir". Bunu [Tıklanabilir](settings.md#formatting.clickable) ayarıyla kapatabilirsiniz.
* **Hatalar**: sayfanın hatalı olarak işaretlediği bir alan "geçersiz giriş" der, ardından sayfanın bu konudaki iletisi okunur.
* **Ayrıntılar**: ek ayrıntıları olan bir bölüm "ayrıntı var", "açıklama var" veya "dipnot var" der. Ayrıntıları okumak için Auri+D tuşlarına basın. Ayrıntı yoksa Auri "Ek ayrıntı yok" der.
* **Eklenmiş, silinmiş ve vurgulanan metin**: "eklenmiş", "silinmiş", "vurgulanan"; vurgunun bittiği yerde "vurgulanan dışı". Bunları [Editör düzenlemeleri](settings.md#formatting.revisions) ve [Vurgulanan (işaretlenmiş) metin](settings.md#formatting.highlight) ayarlarıyla kapatabilirsiniz.
* **Sürgüler**: değer, sayfanın verdiği sözcüklerle söylenir; örneğin "1 dakika 5 saniye / 3 dakika 20 saniye" gibi.
* **Seçim kutuları**: "daraltıldı" veya "genişletildi"; değer değiştiğinde yeni değer.
* **Sayfanın bir bölümünü gösterip gizleyen düğmeler**: "daraltıldı" veya "genişletildi".
* **Ölçerler**: bir ölçer değeriyle birlikte "düzey çubuğu" olarak adlandırılır.
* **Aşama çubukları**: değeriyle birlikte "aşama çubuğu". Bir sayfa yüklenirken aşama çubuğu ilerledikçe bildirilir.

Bir sayfa bir bölümüne, ne olduğunu anlatan kendi adını verdiğinde, örneğin "slayt", Auri her zamanki rol yerine o adı söyler.

Bir alana yazılan metin de tarama kipinde okunur; parola alanları hariç.

Bildirilenlerin bir kısmı [Belgeler ayarlarında](settings.md#settings-formatting) ve [Nesneler ve Auri İmleci ayarlarında](settings.md#settings-presentation) değiştirilebilir.

| Ad | Tuş | Açıklama |
|---|---|---|
| Link hedefini bildir | Auri+K (masa üstü düzeni) | Üzerinde bulunduğunuz linkin adresini söyler. İki kez basıldığında bir pencerede gösterir. |
| Ayrıntıları bildir | Auri+D | Üzerinde bulunduğunuz şeyin veya odağın ayrıntılarını okur. |

<a id="Landmarks"></a>

## Sınır İmleri

Sınır imleri sayfanın ana bölümleridir: başlık bölümü, dolaşım, ana içerik, arama bölümü, alttaki içerik bilgisi vb.
Kendine ait bir adı olan bölüm bir bölgedir.

Sınır imleri arasında atlamak için D ve şift+D tuşlarına basın ya da Auri+F7 ile öge listesini açıp Sınır imleri türünü seçin.
Auri, varsa sınır iminin adını, ardından türünü ("ana sınır imi", "dolaşım sınır imi", "bölge"), ardından içindeki ilk satırı söyler.

Odak bir sınır iminin içine geldiğinde de Auri sınır imini söyler.
Bir sınır iminden satır satır çıkarken Auri bunu söylemez; böylece okuma sade kalır.

<a id="FramesAndEmbeddedObjects"></a>

## Çerçeveler ve Gömülü Nesneler

Bir sayfa ve içindeki çerçeveler tek bir belge olarak okunur.
Bir çerçeveye girmeniz gerekmez: yön tuşları içinden geçer ve Auri bir çerçevenin başladığı yerde "çerçeve" der.
Çerçeveler arasında atlamak için M ve şift+M tuşlarına basın.

Gömülü nesneler sayfanın içindeki ses ve video oynatıcılar, uygulamalar ve iletişim kutularıdır.
Bunlar arasında atlamak için O ve şift+O tuşlarına basın.
Bir uygulamanın içinde, [Tarama Kipi ve Odak Kipi](#BrowseAndFocusMode) bölümünde anlatıldığı gibi, bütün tuşlar sayfaya gider.

<a id="LiveRegions"></a>

## Canlı Bölgeler

Sayfanın bazı bölümleri kendiliğinden değişir: bir sohbet iletisi gelir, bir durum satırı "Kaydedildi" der, bir sayaç artar.
Sayfa böyle bir bölümü canlı olarak işaretlediğinde Auri, okuma konumunuzu değiştirmeden orada değişeni söyler.
Acil değişiklikler, bekleyen her şeyden önce söylenir.
Sayfadaki bir uyarı bir kez söylenir.

Canlı bölgeler içinde bulunduğunuz sayfa için okunur; adres çubuğu gibi tarayıcının kendi kontrollerindeyken de.
Başka bir sekmenin arkasındaki veya başka bir penceredeki sayfa için okunmazlar.

Dinamik içeriğin okunmasını açmak veya kapatmak için Auri+5 tuşlarına basın.
Auri "dinamik içerik değişikliklerini bildir, açık" veya "dinamik içerik değişikliklerini bildir, kapalı" der.
Bu, [Dinamik içerik değişikliklerini bildir](settings.md#presentation.dynamic_content) ayarıdır ve uçbirimlerdeki yeni metni de kapsar.

| Ad | Tuş | Açıklama |
|---|---|---|
| Dinamik içerik değişikliklerini bildir | Auri+5 | Canlı bölgelerin ve uçbirimlerdeki yeni metnin okunmasını açar veya kapatır. |

<a id="PageLanguages"></a>

## Başka Dillerdeki Sayfalar

Bir sayfa veya sayfanın bir bölümü başka bir dilde yazıldığını söylediğinde Auri o metni o dildeki bir sesle okur.
Auri'nin kendi söyledikleri, örneğin "link" veya "başlık", sizin sesinizle söylenmeye devam eder.

Bunun için gerekenler:

* Varsayılan olarak açık olan [Destekleniyorsa, konuşma dilini otomatik olarak değiştir](settings.md#speech.auto_language) ayarı
* [Konuşma ayarlarında](settings.md#settings-speech) bir ses veya dil seçilmiş olması
* Sentezleyicinizde sayfanın dili için bir ses bulunması

[Destekleniyorsa, konuşma lehçesini otomatik olarak değiştir](settings.md#speech.auto_dialect) ayarı, İngiliz ve Amerikan İngilizcesi gibi bir dilin lehçeleri arasında da geçiş yapar. Varsayılan olarak kapalıdır.

Bilmeniz gerekenler:

* Bir paragrafın içinde başka bir dil olarak işaretlenmiş birkaç sözcük de o dilde okunur; cümle bunun için bölünmez.
* Yazı alanları, odak ve Auri imleci için dil değiştirilmez.
* Sentezleyicinizde bir dil için ses yoksa Auri bu konuda bir şey söylemez ve metni sizin sesinizle okur.
* Chromium, dil belirtmeyen bir sayfaya kendi menülerinin dilini, çoğu zaman İngilizceyi verir. Bu tür sayfalar yanlış sesle okunuyorsa otomatik dil değiştirmeyi kapatın.

<a id="Math"></a>

## Matematik

Bir sayfanın matematik olarak (MathML ile) yazdığı formüller, bulundukları yerde sözle okunur: "The formula, a over b, stands in this line."
Braille ekranda bir matematik braille koduyla gösterilirler.
Karakter karakter veya sözcük sözcük ilerlerken bir formülün tamamı tek adımdır.
Sözleri NVDA'da olduğu gibi MathCAT oluşturur. Formül, çevresindeki metnin dilinde söylenir; MathCAT'in o dilde sözleri yoksa, Türkçede olduğu gibi, İngilizce söylenir.

Bir formülün bölümlerine bakmak için üzerine gelip Enter, Boşluk veya Auri+Alt+M tuşuna basın. Auri "matematik" der ve ilk bölümü söyler.
Braille ekranda formülün üstündeki yönlendirme tuşuna basın. Formülün içindeyken şu tuşlar çalışır:

| Ad | Tuş | Açıklama |
|---|---|---|
| Sonraki, önceki | Sağ ok, Sol ok | Sonraki veya önceki bölüme gider |
| İçine gir, dışına çık | Aşağı ok, Yukarı ok | Üzerinde olduğunuz bölümün (bir kesrin, bir kökün) içine girer veya dışına çıkar |
| Sonuna kadar | Kontrol+şift+Aşağı ok, kontrol+şift+Yukarı ok | Gidilebildiği kadar içeri girer veya formülün tamamına çıkar |
| Tablo hücreleri ve basamaklar | Kontrol+oklar, kontrol+Alt+oklar | Bir matriste veya tabloda hücre hücre, alt alta yazılmış sayılarda basamak basamak gider |
| Baş, son | Home, End | Formülün başına veya sonuna gider; kontrol ile satırın, şift ile sütunun |
| Oku | Boşluk | Üzerinde olduğunuz bölümü okur; şift+Sağ veya Sol ok, yerinizi değiştirmeden sonraki veya önceki bölümü okur |
| Betimle | Kontrol+şift+Boşluk | Üzerinde olduğunuz bölümü birkaç sözle anlatır; kontrol+şift+Sağ veya Sol ok, sonraki veya önceki bölümü |
| Neredeyim | Enter | Formülün neresinde olduğunuzu söyler; kontrol ile formülün tamamından başlayarak |
| Dolaşım kipi | şift+Aşağı ok, şift+Yukarı ok | Okların daha küçük mü, daha büyük mü bölümlere göre gideceğini değiştirir |
| Oku veya betimle | şift+Boşluk | Okların bir bölümü okuyacağını mı, anlatacağını mı değiştirir |
| Geri | Geri silme | Son hareketten önceki yere döner |
| Yer işaretleri | 0'dan 9'a | Bir yer işaretine gider. Kontrol ve rakam onu koyar, şift ve rakam oradakini okur, kontrol+şift ve rakam anlatır |
| Kopyala | Kontrol+C | Üzerinde olduğunuz bölümü MathML, LaTeX, ASCIIMath olarak veya sözle kopyalar |
| Ayrıl | Escape | Formülden çıkar; okuma sayfada sürer |

Formüllerin nasıl söyleneceği, gösterileceği ve kopyalanacağı, ayarların Belgeler kategorisindeki Matematik grubunda seçilir.
Bir formülün resmi Auri için matematik değildir: sayfanın onun için verdiği metinle okunur.

<a id="BrowseSayAll"></a>

## Tarama Kipinde Hepsini Okuma

Bulunduğunuz yerden sayfanın sonuna kadar okumak için Auri+aşağı ok (dizüstü: Auri+A) tuşlarına basın.
Okuma konumunuz konuşmayla birlikte ilerler; durdurmak için herhangi bir tuşa bastığınızda o an okunan satırda olursunuz.
Birkaç satıra yayılan cümleler kesintisiz okunur.
Daha fazlası için bkz. [Hepsini Okuma](text.md#SayAll).

<a id="BrowseDocumentReview"></a>

## Belge İncelemesi

Tarama kipinde Auri imleci, okuma konumunuzu taşımadan sayfayı inceleyebilir.
Bu, Auri imlecinin belge incelemesi kipidir.
Tarama kipiyle aynı satırları, sözcükleri ve karakterleri aynı şekilde okur.
Tarama kipinde dolaştığınızda Auri imleci kendiliğinden belge incelemesine geçer.
İnceleme kipleri arasında Auri+numaratör 7 ve Auri+numaratör 1 (dizüstü: Auri+önceki sayfa ve Auri+sonraki sayfa) ile de geçiş yapabilirsiniz.
Bkz. [Auri İmleci](auri-cursor.md#AuriCursor).
