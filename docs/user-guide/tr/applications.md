<a id="Applications"></a>

# Uygulamalar

Auri, erişilebilirlik bilgisi sunan her programı erişilebilirlik veri yolu (AT-SPI) üzerinden okur: GTK, Qt ve wxWidgets ile yapılmış programlar, web tarayıcıları, LibreOffice ve daha fazlası.
Bu bölüm, Auri'nin bazı programlar için özel olarak yaptıklarını anlatır.
Uçbirimler [Uçbirimler](text.md#Terminals) bölümünde; oradaki tablolar, uzun çıktılar ve ekranı kendisi çizen programlar aşağıda anlatılır.

<a id="WorkingInTerminals"></a>

## Uçbirimlerde Çalışmak

Auri'nin bir uçbirimde kendiliğinden söyledikleri [Uçbirimler](text.md#Terminals) bölümünde anlatılır. Bu bölüm, orada Auri tuşlarıyla yapabileceklerinizi ve ekranı kendisi çizen programları anlatır.

<a id="TerminalTables"></a>

### Tablo Kipi

Pek çok komut tablo yazar: `docker ps`, `ps`, `df`, `vmstat`, `ls -l`. Tablo kipi açıkken bunlarda satır satır ve sütun sütun gezinirsiniz; sütun başlığıyla birlikte söylenir.

| Ad | Tuş | Açıklama |
|---|---|---|
| Uçbirimlerde tablo kipi | Auri+alt+T | Tablo kipini açar ya da kapatır. Açıldığında bulunduğunuz yere en yakın tablonun boyutunu ve ilk hücresini söyler: "Tablo kipi açık, tablo, 2 satır ve 5 sütun. CONTAINER ID 3f2a". |
| Sonraki sütun, önceki sütun | kontrol+alt+sağ ok, kontrol+alt+sol ok | Sütun sütun gezinir. Önce başlığı, ardından hücreyi söyler: "IMAGE nginx:latest". |
| Sonraki satır, önceki satır | kontrol+alt+aşağı ok, kontrol+alt+yukarı ok | Satır satır gezinir. Yalnızca hücreyi söyler. |
| İlk ya da son sütun, ilk ya da son satır | kontrol+alt+home ya da end, kontrol+alt+önceki sayfa ya da sonraki sayfa | Tablonun kenarına gider. |
| Satırı oku, sütunu oku | Auri+kontrol+alt+sol ok, Auri+kontrol+alt+yukarı ok | Yerinizi değiştirmeden satırın ya da sütunun tamamını okur. |
| Sütun başlığını ayarla | Auri+şift+C (dizüstü: Auri+kontrol+şift+C) | Bulunduğunuz satır sütunlara adını verir: "Sütun başlıkları: fruit, color, taste". İki kez basıldığında bunu unutur. |
| Satır başlığını ayarla | Auri+şift+R | Bulunduğunuz sütun satırlara adını verir. İki kez basıldığında hiçbir sütun vermez. |

Auri sütunları ve başlıkları metnin kendisinden bulur:

* `vmstat -d` çıktısında olduğu gibi sütunlara iki satır ad veriyorsa ikisi de söylenir: "reads total", "writes total".
* `lscpu` ya da `/proc/meminfo` gibi ad ve değer listeleri iki sütunlu tablolardır. Değerlerde aşağı inerken önce ad söylenir: "MemFree 57306700 kB".
* `journalctl` komutunun yazdığı gibi günlük satırlarında Zaman, Bilgisayar, Program ve İleti sütunları vardır. Böylece yalnızca iletilerde aşağı inebilirsiniz.
* Bazı komutlar başlık yazmaz. Auri bunların çoğunun sütunlarını yazdığınız komuttan bilir: `wc`, `du`, `mount`, `ip -br addr`, `git log --oneline`, `git status -s`, `lsusb`, `pacman -Q`, `uniq -c`, `grep -n` ve `/etc/passwd` gibi dosyalar.
* Uçbirimden geniş bir satır tek satırdır.

Auri başlık olarak yanlış satırı alırsa ya da hiç bulamazsa doğru satıra gidin ve sütun başlığı tuşuyla ayarlayın. Başlık yoksa sütun numarasıyla söylenir: "sütun 2". Auri'nin sütun bulamadığı metin tablo değildir: "Tablo yok".

Uçbirimin üstünden kayıp giden bir başlık, tablo kipi o sırada kapalı olsa bile, Auri onu orada gördüyse sütunlara adını vermeyi sürdürür. `ps` için başlığın orada olması bile gerekmez: `ps aux | grep ssh` çıktısındaki sütunların adları vardır. Adlar yoksa başlık görünene kadar bir kez yukarı kaydırın.

Auri İmleci tablo tuşlarıyla birlikte gider. Böylece bir hücreyi karakter karakter okuyabilir ya da kopyalayabilirsiniz; tablo tuşları da Auri İmlecini getirdiğiniz yerden sürer.

Tablo kipi kapalıyken bu tuşlar uçbirimdeki programındır. Auri başladığında tablo kipi kapalıdır.

<a id="TerminalQuiet"></a>

### Komut İstemine Kadar Sessizlik

Bir komut duymak istediğinizden çok yazıyorsa Auri+alt+S tuşlarına basın. Auri "Komut istemine kadar sessiz" der ve gerisini okumaz. Konuşma kendiliğinden geri gelir:

* komut bittiğinde: Auri yazdığı son satırı ve komut istemini söyler;
* bir şey sorulduğunda, örneğin "Proceed? [Y/n]" ya da bir parola: Auri soruyu söyler.

Çıktıyı hemen yeniden duymak için Auri+alt+S tuşlarına bir daha basın. Komut isteminde basıldığında bir sonraki komutu susturur. Yazdıklarınız her zamanki gibi söylenir.

Başka bir bilgisayara bağlıyken (`ssh`) Auri komut istemini yalnızca görünüşünden tanır: "$", "#", "%" ya da benzeri bir işaretle biten satır.

<a id="TerminalRegions"></a>

### Sessiz Bölgeler

Saat ya da durum satırı gibi sürekli değişen bir satır sessiz tutulabilir ve yalnızca istediğinizde okunur.

| Ad | Tuş | Açıklama |
|---|---|---|
| Uçbirimlerde sessiz bölge ayarla veya kaldır | Auri+alt+Q | Auri İmlecinin bulunduğu satır değiştiğinde okunmaz. Birden çok satır için ilkini Auri+F9 ile işaretleyin ve Auri İmlecini sonuncusuna getirin. Auri "Sessiz bölge, satır 3 ile 5 arası" der. Sessiz bir bölgede basıldığında onu kaldırır. |
| Uçbirimlerde sessiz bölgeleri oku | Auri+alt+W | Sessiz bölgelerde şu anda yazanları okur. |

Bölge, o uçbirimin ekranındaki bir yerdir: metin kaydığında bölge olduğu yerde kalır. İmlecin bulunduğu satır her zaman okunur. Sessiz bölgeler Auri kapanana kadar sürer.

<a id="TerminalProgress"></a>

### İlerleme

`curl`, `pip` ve `cargo` gibi bir komutun üst üste yazdığı çubuk ya da yüzde, [Aşama Çubuğu bildirimi](settings.md#presentation.progress_bar_output) ayarının seçtiği gibi bildirilir: arada bir yüzde ya da bip sesleri. Komutun çubuğun üstüne yazdıkları okunur. Komut çalışırken dönen işaret okunmaz.

<a id="TerminalPrograms"></a>

### Uçbirim Ekranını Kendisi Çizen Programlar

Pek çok program satırları art arda yazmaz: iletişim kutuları, menüler, listeler ve bölmeler çizer, bulunduğunuz yeri de başka renkte bir çubukla ya da bir işaretle gösterir. Auri bunları gösterdikleriyle okur. Bunun için bir şey başlatmanız ya da kurmanız gerekmez; [Uçbirim ekranını kendisi çizen programları oku](settings.md#presentation.terminal_programs) ayarı bunu açıp kapatır.

| Yaptığınız | Auri'nin söylediği |
|---|---|
| bir iletişim kutusu açmak | Başlığı, "iletişim kutusu", kutunun söylediği ve içinde üzerinde bulunduğunuz şey: "Confirm, iletişim kutusu. Pick fruit, a Apple, onay kutusu, işaretli". |
| denetimleri arasında hareket etmek | Denetim: "Ok, düğme", "m Medium, seçim düğmesi, işaretli, 2 / 3", "Your name, yazı alanı". |
| bir kutuyu işaretlemek ya da işaretini kaldırmak | "işaretli", "işaretli değil". |
| bir listede, menüde ya da dosya panelinde hareket etmek | Çubuğun ya da işaretin geldiği satır ve listenin tamamı görünüyorsa yeri: "3 Sound, 3 / 4". Panelin ya da menünün adı, içine girdiğinizde söylenir. |
| bir düzenleyicide ya da sayfalayıcıda imleci hareket ettirmek | İmlecin geldiği satır, sözcük ya da karakter; metin kaydığında görünüme giren satır, Page Up ve Page Down'dan sonra görünüme giren sayfa. |
| yazdığınız yerde Backspace ya da Delete ile silmek | Silinen ya da imlecin üzerine gelen karakter; komut satırı yardımcılarının yazı kutusu gibi, imlecini programın kendisinin çizdiği kutularda da. |
| programdan çıkmak | Programın yazılı bıraktığı ve komut istemi. |

Böyle bir ekranda kendiliğinden değişenler (göstergeler, saatler) okunmaz. Bu, dialog, whiptail, Midnight Commander, Vim, nano, less, fzf, htop, btop, lazygit, Ranger, Yazi ve tmux ile sınanır.

Auri'nin bilemedikleri:

* Bulunduğunuz yeri yalnızca hafif bir renk değişikliğiyle gösteren ya da hiç göstermeyen bir program izlenemez. Orada Auri İmlecini kullanın.
* Bir program iletişim kutusu olmadan, bölmelerle açıldığında Auri, siz bir tuşa basana kadar hangi bölmede olduğunuzu tahmin etmez.
* Wayland oturumunda ekranın renkleri görülemez; Auri o zaman yalnızca uçbirimin kendisinin bildirdiği renkleri bilir.
* Erişilebilirlik bilgisi sunmayan bir uçbirim (kitty, Alacritty, foot, xterm) okunmaz.
* Bazı yeni GNOME masaüstlerinin uçbirimi olan Ptyxis, siz izin verene kadar ekran okuyuculara hiçbir şey bildirmez. Başka bir uçbirimde ya da çalıştır iletişim kutusunda (Alt+F2) bir kez `gsettings set org.gnome.Ptyxis enable-a11y true` komutunu çalıştırın. Hemen etkili olur.

<a id="LibreOffice"></a>

## LibreOffice

Auri LibreOffice Writer, Calc ve Impress'i, NVDA'nın Word ve Excel için yaptıklarıyla, NVDA'nın bir yolu olmadığı yerde de Orca'nın yollarıyla okur.
Durum çubuğu Auri+end (dizüstü: Auri+şift+end) ile okunur.

<a id="LibreOfficeCalc"></a>

### Calc

Bir hücre gösterdiğini, ardından birden çok hücre seçiliyse seçili olduğunu, formül ve açıklama içerip içermediğini ve adresini söyler: "7, formül var, B4", "boş, C4".
Birleştirilmiş bir hücre aralığını söyler: "A6 ile B6 arasında".
Hücresine sığmayan metin ne kadar taştığını söyler: "1 karakter çok uzun".
Adres, [Hücre koordinatları](settings.md#formatting.cell_coordinates) açıkken söylenir.

Seçtikleriniz değiştikçe söylenir, örneğin "2 ile 4 satırları arası seçildi".
[Seçilen hesap çizelgesi aralığını her zaman seslendir](settings.md#tables.spreadsheet_range) açıkken seçimin tamamı her seferinde söylenir.
Auri+şift+yukarı ok (dizüstü: Auri+şift+S) seçimin tamamını okur.

Başka bir sayfaya kontrol+sonraki sayfa ya da kontrol+önceki sayfa ile geçmek sayfanın adını ve geçerli hücreyi söyler.
Bir hücreye yazarken yazdıklarınız seslendirilir.

| Ad | Tuş | Açıklama |
|---|---|---|
| Geçerli hücre için formülü sun | Auri+alt+F | Hücrenin formülünü yazıldığı gibi söyler: "=SUM(B2:B3)". |
| Açıklamayı bildir | Auri+alt+C | Hücrenin açıklamasını ya da "Açıklama yok" der. |
| Sütun başlığını ayarla | Auri+şift+C (dizüstü: Auri+kontrol+şift+C) | Hücreyi sütun başlıklarının başlangıcı yapar: "A1 sütun başlığı olarak ayarlandı". İki kez basıldığında bunu unutur. |
| Satır başlığını ayarla | Auri+şift+R | Hücreyi satır başlıklarının başlangıcı yapar. İki kez basıldığında bunu unutur. |
| Satırı oku | Auri+kontrol+alt+sol ok | Satırın ekranda görünen hücrelerini okur. |
| Sütunu oku | Auri+kontrol+alt+yukarı ok | Sütunun ekranda görünen hücrelerini okur. |
| Tablo hücresini okumayla tüm satırı okuma arasında geçiş yap | Auri+kontrol+F11 | "Hücreyi seslendir" ile "Satırı seslendir" arasında geçiş yapar. |

Ayarladığınız başlıklar, [başlıklar](settings.md#formatting.table_headers) ayarının istediği gibi, başka bir satıra ya da sütuna geçtiğinizde söylenir.
Her belge ve sayfa için Auri kapanana kadar saklanır.
"Satırı seslendir", [Hesap tablolarında satırın tümünü seslendir](settings.md#tables.spreadsheet_row) ayarıdır: açıkken başka bir satıra her geldiğinizde satırın görünen kısmı okunur.

<a id="LibreOfficeWriter"></a>

### Writer

Bir belgede hareket etmek, tuşun ne kadar ilerlediğini söyler: bir satır, bir karakter, bir sözcük ya da kontrol+yukarı ok ve kontrol+aşağı ok ile bütün paragraf.
Boş bir paragraf "boş" der.
Bir başlık düzeyini söyler: "başlık seviyesi 2".

Düzenleme imleci farklı bir biçime geldiğinde Auri, metinden önce neyin değiştiğini söyler; örneğin "yazım hatası", "link".
Neyin söyleneceği [Belgeler](settings.md#settings-formatting) ayarlarında seçilir.

| Ad | Tuş | Açıklama |
|---|---|---|
| Biçimlendirmeyi bildir | Auri+F | Düzenleme imlecindeki biçimi söyler: stil, yazı tipi, boyut, renkler, kalın gibi özellikler, hizalama ve satır aralığı. |
| Açıklamayı bildir | Auri+alt+C | Düzenleme imlecindeki açıklamayı okur: "Açıklama: Lütfen bunu kontrol et, Deneme tarafından, 01/01/2026 10:00". |

Biçim tuşları yanıtlanır: kontrol+B "Kalın açık" ya da "Kalın kapalı" der, kontrol+aç köşeli parantez ve kontrol+kapa köşeli parantez yeni boyutu, kontrol+0 ile kontrol+5 arası da yeni stili söyler.

Bir tabloya girdiğinizde Auri tabloyu, boyutunu ve hücreyi söyler; sütun değiştiğinde sütun başlığını söyler, tablodan çıktığınızda da bunu bildirir.
Düzenleme imleci bir tablodayken [tarama kipinin tablo tuşları](tables.md#Tables), yani kontrol+alt+ok tuşları ve diğerleri hücre hücre hareket eder.
Tablo sonraki sayfada sürüyorsa tuşlar da orada sürer ve her sayfada yinelenen başlık satırını atlar. "Tablo sınırı" yalnızca tablonun tamamı bittiğinde söylenir.
Sunulardaki (Impress) tablolarda LibreOffice, Auri'nin düzenleme imlecini başka bir hücreye götürmesine izin vermez: orada Tab ve şift+Tab kullanın.

Yazım iletişim kutusu (F7) hatayı Orca'nın söylediği gibi söyler: "Yanlış yazılmış sözcük: helo", harf harf, öneri, harf harf ve "Bağlam:" ile cümle.
Yoksay ya da Düzelt düğmesinden sonra sonraki hata söylenir.
Neyin harf harf söyleneceği [Belgeler](settings.md#settings-formatting) ayarlarında seçilir.

<a id="LibreOfficeBrowseMode"></a>

#### Writer'da Tarama Kipi

Bir Writer belgesi, NVDA'nın Word'de yaptığı gibi tarama kipinde okunabilir.
Belge açıldığında kapalıdır: her tuş yazı yazar.
Açmak için Auri+boşluk tuşuna basın; yeniden basınca kapanır.
Her belge, Auri kapanana kadar kendi kipini korur; kipini seçtiğiniz bir belgeye döndüğünüzde Auri, en son söylenen kipten farklıysa kipi söyler.

Tarama kipinde bulunduğunuz yer belgenin kendi düzenleme imlecidir: ok tuşları, home, end, önceki sayfa, sonraki sayfa ve seçmek için bunlarla birlikte şift her zamanki işini yapar.
Harfler yazı yazmaz; web sayfasında olduğu gibi hareket ettirir (bkz. [Tek Tuşla Dolaşım](browse-mode.md#SingleLetterNavigation)). Writer belgesinde şunların anlamı vardır:

| Tuş | Sonraki |
|---|---|
| H, 1-6 | başlık, o seviyedeki başlık |
| K | link |
| T | tablo |
| L, I | liste, liste ögesi |
| Q | alıntı bloğu |
| P | metin paragrafı |
| G | metnin içindeki ya da yanındaki grafik |
| O | metnin içindeki gömülü nesne |
| A | bilgi notu: bir açıklama ya da izlenen bir değişiklik ("eklenmiş", "silinmiş") |
| W | hata: yazım denetiminin işaretlediği bir sözcük |

Şift ile geriye gidilir. Gelinen yer önce metniyle, sonra ne olduğuyla söylenir: "Kanatlar, başlık seviyesi 2".
Diğer harfler bunun bu belgede desteklenmediğini söyler.

| Ad | Tuş | Açıklama |
|---|---|---|
| Etkinleştir | Enter, boşluk, kontrol+enter | Düzenleme imlecindeki linki izler: belgedeki yerine gider ya da web tarayıcınızda veya posta programınızda açar. |
| Sonraki ve önceki link | Sekme, şift+sekme | Sonraki ya da önceki linke gider. |
| Kapsayıcının başı, kapsayıcının sonu | Şift+virgül, virgül | Listenin ya da tablonun başına ya da sonrasına gider. |

Bir web sayfasına ya da posta adresine giden link açılır; bir dosyaya ya da başka bir şeye giden, ya da postaya dosya eklenmesini isteyen link için "Bu link izlenemiyor" denir.
Metni değiştirecek tuşlar (geri silme, delete, link olmayan yerde enter) bir şey yapmaz ve bunun sesini çalar.
LibreOffice'in kontrol+V ve kontrol+B gibi komutları tarama kipinde de çalışır.

[Öge listesi](browse-mode.md#ElementsList) (Auri+F7) ve bul (Auri+kontrol+F, Auri+F3, Auri+şift+F3) bir Writer belgesinde iki kipte de çalışır.
Öge listesi belgenin linklerini, başlıklarını, bilgi notlarını ya da hatalarını gösterir. Düzenleme imlecindeki linkin hedefi Auri+K (masaüstü düzeni) ile söylenir.

LibreOffice, belgede bulunabilecek bazı şeyleri hiç bildirmez: dipnotlara, bölümlere ve yatay çizgilere gidilemez.
Calc ve Impress'te tarama kipi yoktur: bir sayfa ve bir slayt yalnızca ekranda olanı bildirir.

<a id="LibreOfficeImpress"></a>

### Impress

Sonraki sayfa ya da önceki sayfa ile başka bir slayda geçmek slaydın adını ve başlığını söyler.
Sekme tuşuyla ulaşılan bir şekil gösterdiğiyle, ardından adıyla söylenir.

<a id="TextEditors"></a>

## Metin Düzenleyicileri

Pluma gibi metin düzenleyicileri her yazı alanı gibi okunur: bkz. [Metin Okuma](text.md#Text).
İletişim kutuları her yerde olduğu gibi okunur: bir iletişim kutusu açıldığında Auri ne sorduğunu söyler.

Pluma'da bul ve değiştir, neyi bulup neyi bulamadığını yalnızca durum çubuğunda bildirir.
Bunu duymak için iletişim kutusu açıkken de Auri+end (dizüstü: Auri+şift+end) tuşuna basın.

<a id="Desktops"></a>

## Masaüstleri

GNOME'da alt+sekme, geldiği programı ya da pencereyi söyler.
Genel bakışta aradığınızı yazın: Auri bulunan ilk ögeyi (enter onu açar) ya da sonuç bulunmadığını söyler.
Super+V bildirim listesini açar; sekme ve şift+sekme listede gezinir.
Bir bildirim bir iletiyi yanıtlamak gibi yapılabilecek bir şey sunuyorsa Auri metninden sonra kaç işlemi olduğunu söyler.
İşlemlerin listesini açmak için uygulama tuşuna ya da şift+F10'a basın: yukarı ve aşağı ok listede gezinir, bir harf o harfle başlayan sonraki işleme gider, enter işlemi yapar, escape listeyi kapatır.

MATE'de dosya yöneticisi Caja her dosya ve klasörü yeriyle söyler: "belgeler, 1 bölü 4" gibi.
Bir klasörü açtığınızda ya da üst klasöre döndüğünüzde Auri geldiğiniz ögeyi söyler.

<a id="Evolution"></a>

## Evolution

İleti listesinde yukarı ok ve aşağı ok iletiyi söyler: yeni mi, eki var mı, işaretli mi, gönderen, konu, tarih ve listedeki yeri.
F6 klasörler, iletiler ve pencerenin geri kalanı arasında geçiş yapar.
Enter iletiyi ayrı bir pencerede açar; ileti orada [tarama kipinde](browse-mode.md#BrowseMode) okunur.
İleti yazarken metin çok satırlı tek bir alandır: ok tuşları metni okur; yazdıklarınız, sildikleriniz ve seçtikleriniz öteki alanlarda olduğu gibi söylenir.

<a id="PDF"></a>

## PDF Belgeleri

Chromium, Atril ya da Evince'te açılan bir PDF [tarama kipinde](browse-mode.md#BrowseMode) satır satır, sayfadan sayfaya okunur.
Chromium'da her sayfa bir sınır imidir: D ve şift+D sayfadan sayfaya, K sonraki bağlantıya gider.

Papers'ta sonraki sayfa ve önceki sayfa tuşları sayfayı söyler.
Papers'ın imleçle gezinmesini açmak için F7'ye basın; ondan sonra oklar satır, sözcük ve karakter okur.

Yalnızca sayfa resimlerinden oluşan bir PDF'te okunacak metin yoktur; [metin tanıma](content-recognition.md#ContentRecognition) ekranda olanı okuyabilir.

<a id="Konversation"></a>

## Konversation

Konversation'dayken gösterilen kanala veya konuşmaya gelen ileti söylenir.
Arkada kalan konuşmalara gelen iletiler söylenmez.
Tab tuşu iletilere gitmez. Daha önce yazılanları okumak için Auri+numaratör 7 (dizüstü: Auri+önceki sayfa) ile [ekran incelemesine](auri-cursor.md#ScreenReview) geçin ve numaratör 7 (dizüstü: Auri+U) ile satır satır geri gidin.
İletilere tıklandıktan sonra ok tuşları da onları okur.
Bunu [Dinamik içerik değişikliklerini bildir](settings.md#presentation.dynamic_content) ayarı (Auri+5) kapatır.

<a id="Pidgin"></a>

## Pidgin

Pidgin'deyken bir konuşmaya gelen ileti söylenir; içinde olduğunuz konuşmada da, öteki sekmelerdekilerde de.
Birinin size yazmakta olduğu da söylenir; iletisi gelene veya on saniye geçene kadar bir kez.
Bunu [Dinamik içerik değişikliklerini bildir](settings.md#presentation.dynamic_content) ayarı (Auri+5) kapatır.

<a id="Wine"></a>

## Wine Altında Windows Programları

Auri, Wine altında çalışan Windows programlarını okur: hem NVDA üzerinden konuşmak için yazılmış programları hem de sıradan Windows programlarının kontrollerini.
Auri bunu çalıştığı sürece kendiliğinden yapar: bir Wine önekinin programlarınızdan birini çalıştırdığını fark eder ve o önekte kendine ait küçük bir yardımcı başlatır.

<a id="WineSpeaking"></a>

### NVDA Üzerinden Konuşan Programlar

Birçok Windows programı ve oyunu, çoğu zaman Tolk gibi bir kitaplık aracılığıyla, NVDA'nın denetleyici istemcisi üzerinden konuşur.
Wine altında bu programların NVDA'dan istedikleri NVDA'daki gibi Auri tarafından söylenir, braille ekranda gösterilir ya da konuşmayı durdurur.
Auri bu kitaplıkların NVDA'yı bulmasını da sağlar; böylece Windows'un kendi konuşması yerine Auri üzerinden konuşurlar.

Yardımcı, program başladıktan bir saniyeden kısa bir süre sonra gelir; bu yüzden bir programın ilk anda söyledikleri kaybolabilir.
Yardımcının önekle birlikte başlaması için bir kez şunu çalıştırın:

* Varsayılan önek için `auri wine setup`, başka bir önek için `auri wine setup ÖNEK`.
* `auri wine unsetup` bunu yeniden kaldırır.

<a id="WinePrefixes"></a>

### Wine Önekleri Penceresi

Bottles, Lutris, Heroic ve Steam gibi başlatıcılar, çoğu zaman kendi Wine'larıyla birlikte kendi öneklerini tutar.
Wine'ı sisteminki olmayan bir öneke Auri'nin bir kez kurulması gerekir.
Bunu yapan pencere Auri menüsündedir: Araçlar, ardından "Wine önekleri...".

Listede Auri'nin bulduğu önekler vardır; her birinin adı, başlatıcısı, Auri'nin ona kurulu olup olmadığı ve klasörü söylenir.
Oklarla birini seçin, sonra düğmelerden birine basın:

* Kur, önekin kendi Wine'ını kullanarak Auri'nin yardımcısını öneke koyar. Auri hangi Wine olduğunu bilemezse `wine` programını seçmenizi ister ve bunu o önek için hatırlar.
* Kaldır, yardımcıyı yeniden çıkarır.
* Başka bir önek, listede olmayan bir önekin klasörünü seçmenizi sağlar.
* Yenile, önekleri yeniden arar.

Bazı programlar NVDA üzerinden konuşur ama NVDA'nın istemci kitaplığını yanında getirmez; Auri onlar için öneke kendi kitaplığını koyar.
Bir programın onu bulmaması gerekiyorsa Kur'a basmadan önce onay kutusunun işaretini kaldırın.

Bir başlatıcının önekine kurmadan önce o önekteki programları kapatın. Gerektiğinde Auri bunu sizden ister.

Uçbirimde `auri wine list` aynı listeyi yazar, `auri wine setup --no-client` kitaplığı dışarıda bırakır, `auri wine setup --loader WINE` ise kullanılacak Wine'ı belirtir; Auri bunu önekten çıkarılana kadar hatırlar.

<a id="WineFirstRun"></a>

### Wine Bir Önek Hazırlarken

Başlattığınız ilk Windows programı Wine'a bir önek hazırlatır; bu bitene kadar içindeki hiçbir şey okunamaz.
Auri, Wine yapılandırmasının güncellendiğini söyler.
Wine, Mono ya da Gecko'yu indirmek isteyip istemediğinizi sorarsa Auri her birinin ne işe yaradığını söyler: Enter kurar, Escape onsuz devam eder.

<a id="WineReading"></a>

### Windows Kontrolleri, Menüleri ve Sayfaları

Wine altındaki bir Windows programında Auri, Windows'un kendi kontrollerini NVDA'nın okuduğu gibi okur: düğmeler, onay kutuları, seçim düğmeleri, yazı alanları (parolanın karakterleri yalnızca yıldız olarak), listeler, liste görünümleri, ağaçlar, sekmeler, sürgüler, aşama çubukları, durum çubukları, araç çubukları ve iletişim kutularının metni.
Menüler de kısayol tuşlarıyla birlikte okunur.
MSAA, IAccessible2 ya da UI Automation sunan programların kontrolleri NVDA'nın okuduğu gibi okunur.
Wine altındaki tarayıcılardaki web sayfaları ile Wine'ın Internet Explorer'ının ve yardım görüntüleyicisinin gösterdiği sayfalar [tarama kipinde](browse-mode.md#BrowseMode) okunur.
[Nesne dolaşımı](auri-cursor.md#AuriCursor), fare izleme ve Windows balonlarından gelen bildirimler orada da çalışır.

<a id="WineSteam"></a>

### Steam ve Proton

Steam'den bir oyun için oyunun başlatma seçeneklerine şunu ekleyin:

`auri wine run %command%`

Auri bu durumda yardımcısını oyunun önekine koyar ve Proton'un onu oyunun yanında başlatmasını sağlar.

Windows programlarına hiç karışmaması için Auri'yi ortamda `AURI_WINE=off` ile başlatın.

<a id="Java"></a>

## Java Programları

Auri Java ile yazılmış programları okur.
Bunun için bir şey yapmanız gerekmez: programı her zaman yaptığınız gibi başlatın.

* Swing ve AWT ile yapılmış programlar: IntelliJ IDEA ve diğer JetBrains IDE'leri, Android Studio, NetBeans, Ghidra, Burp Suite, JDownloader gibi.
* JavaFX ile yapılmış programlar: JabRef ve PDFsam gibi.
* SWT ile yapılmış programlar: Eclipse ve DBeaver gibi. Bunlar GTK programları gibi okunur.

Swing ve JavaFX için Auri, program çalışırken, ilk penceresi göründükten bir iki saniye sonra programın içine kendi küçük yardımcısını koyar.
Auri onun aracılığıyla pencereleri ve iletişim kutularını, kısayol tuşlarıyla birlikte menüleri, düğmeleri, onay kutularını, seçim düğmelerini, seçim kutularını, sürgüleri, dönen düğmeleri, sekmeleri, listeleri, düzeyleriyle birlikte ağaç görünümlerini, sütun başlıklarıyla birlikte tabloları ve metni okur.
Kod düzenleyicileri her metin gibi satır satır, sözcük sözcük ve karakter karakter okunur; düzenleyicinin imlecin yanında gösterdiği tamamlama önerileri listesi de ok tuşlarıyla içinde dolaşırken okunur.
İçinde bulunduğunuz pencerenin ilerleme çubukları, [ilerleme çubukları için ayarlarınıza](navigation.md#AlertsAndNotifications) göre, doldukça bildirilir.
[Nesne dolaşımı](auri-cursor.md#AuriCursor), [ekran incelemesi](auri-cursor.md#ScreenReview), [fare izleme](mouse.md#MouseTracking) ve [Braille](braille.md#Braille) her yerde olduğu gibi burada da çalışır.

Bilinmesi gerekenler:

* Yardımcı programın içine girene kadar bir JavaFX penceresi yalnızca başlığıyla duyurulur; içeriği ardından gelir.
* Java 21'den itibaren program, çalışırken içine bir ajan yüklendiğine dair bir uyarı yazar. Bu uyarı yalnızca programın başlatıldığı uçbirimde görünür ve zararsızdır.
* Bir JavaFX programında açık bir menü ya da açılan liste, bir Auri komutuna bastığınızda kapanır. Okumak istediğinizi menüyü açmadan önce okuyun ya da menüde ok tuşlarıyla dolaşın; her öğe okunur.
* Bir JavaFX programının içinde gösterilen web sayfaları okunmaz.

<a id="JavaRun"></a>

### Auri'nin Kendiliğinden Giremediği Programlar

Birkaç program çalışırken içine hiçbir şey almaz: `-XX:+DisableAttachMechanism` ya da `-Xrs` seçeneğiyle başlatılanlar, HotSpot olmayan bir Java (OpenJ9) üzerinde çalışanlar ve korumalı alanda çalışan bazıları.
`auri java status` çalışan Java programlarını listeler ve her biri için Auri'nin onu okuyup okumadığını, okumuyorsa nedenini söyler.

Böyle bir programı Auri üzerinden başlatın; yardımcı ilk andan itibaren programın içinde olur:

`auri java run KOMUT`

Örneğin `auri java run java -jar program.jar` ya da `auri java run /opt/program/bin/program`.

Java programlarına hiç karışmaması için Auri'yi ortamda `AURI_JAVA=off` ile başlatın.

<a id="Desktop"></a>

## Masaüstü

<a id="Notifications"></a>

### Bildirimler

Bir program bir masaüstü bildirimi gösterdiğinde Auri, söylenmekte olanı kesmeden "bildirim" ve metnini söyler.
Bildirimler yalnızca içinde bulunduğunuz programdan değil, her programdan söylenir.

İçinde bulunduğunuz programda beliren iletiler ve uyarılar hemen söylenir.
Aşama çubukları [Aşama Çubuğu bildirimi](settings.md#presentation.progress_bar_output) ayarının seçtiği gibi bildirilir; Auri+U (masa üstü düzeni) bu ayarı değiştirir.
Durum çubuğu hiçbir zaman kendiliğinden okunmaz: duymak için Auri+end (dizüstü: Auri+şift+end) tuşuna basın.

<a id="NotificationHistory"></a>

### Bildirim Geçmişi

Auri, söylediği son 55 bildirimi yeniden dinleyebilmeniz için kapanana kadar saklar:

| Ad | Tuş | Açıklama |
|---|---|---|
| En son bildirim iletisini sun | Auri+alt+N | Son bildirimi ve ne kadar önce geldiğini söyler: "Pil zayıf 2 dakika önce". |
| Önceki bildirim iletisini sun | Auri+alt+şift+N | Söylenenden önceki bildirimi söyler. En eskisindeyken Auri "Üst" der. |
| Sonraki bildirim iletisini sun | Auri+kontrol+şift+N | Söylenenden sonraki bildirimi söyler. En yenisindeyken Auri "Alt" der. |
| Bildirim iletileri listesini sun | Auri+kontrol+N | Hepsini en yenisi başta olmak üzere bir pencerede gösterir. |

Pencerenin başlığı kaç bildirim olduğunu söyler, örneğin "3 bildirim".
Listesinde her bildirim ne kadar önce geldiğiyle birlikte bulunur.
Temizle hepsini unutur; Kapat ya da escape pencereyi kapatır.
Hiç bildirim yoksa Auri "Bildirim iletisi yok" der.

<a id="SystemTray"></a>

### Sistem Tepsisi

Sohbet programları, posta programları ve ağ ayarları çoğu zaman sistem tepsisine bir simge koyar; masaüstlerinin çoğunda buraya klavyeyle ulaşılamaz.
Auri+F11, NVDA'nın SysTray List eklentisinin yaptığı gibi bu simgeleri bir pencerede gösterir.
Her simge adıyla ve programının onun için söyledikleriyle listelenir, örneğin "Posta, 3 yeni".

* Sol tık ya da listede enter, tıklamanın yaptığını yapar: çoğu program penceresini gösterir ya da gizler.
* Sağ tık ya da listede uygulama tuşu, simgenin menüsünü açar. Masaüstünün izin verdiği yerde bu menüyü Auri kendisi gösterir: ok tuşlarıyla gezinin, alt menüyü sağ okla açın, enter ile seçin, escape ile geri dönün.
* Sol çift tık, panelin içinde küçük bir pencere olan eski tür simgeler içindir. Auri böyle bir simgeyi fare imleciyle tıklar.
* İptal ya da escape pencereyi kapatır.

Bir sonuç alınamazsa Auri "Simge yanıt vermedi" iletisini gösterir.

Bunun yerine bütün çalışma alanlarındaki açık pencereleri listelemek için Auri+F11 tuşuna iki kez basın.
Enter, seçtiğiniz pencereye gider.
Wayland oturumunda hangi pencerelerin açık olduğu hiçbir programa bildirilmez; Auri bunu söyleyen bir ileti gösterir. Orada eski tür simgeler de listelenmez.

Çubuğu olmayan i3 gibi bazı pencere yöneticilerinde sistem tepsisi yoktur.
Orada Auri+F11 tuşuna ilk bastığınızda Auri tepsinin yerini alır ve programlar simgelerini ona verir.
Bazı programlar tepsiyi yalnızca başlarken arar: böyle bir programı, Auri+F11 tuşuna bir kez bastıktan sonra yeniden başlatın.
Bundan sonra bir program, penceresini kapattığınızda öteki masaüstlerinde olduğu gibi tepside kalabilir: ondan simgesinin menüsünden çıkın.
Sonradan başlayan bir panel yerini geri alır.

<a id="OrcaPrograms"></a>

### Orca İçin Yazılmış Programlar

TeamTalk gibi bazı programlar ve betikler doğrudan Orca üzerinden konuşur.
Auri onlara Orca'nın yerine yanıt verir: Orca'ya söyletmek istedikleri, söylenmekte olanın ardından Auri tarafından söylenir; konuşmayı durdurma istekleri de konuşmayı durdurur.
Orca'nın kendisi başlarsa Auri bu programları Orca'ya bırakır.
Bunu kapatmak için Auri'yi ortamda `AURI_ORCA_SERVICE=off` ile başlatın.

<a id="WindowsWithoutAccessibility"></a>

### Erişilebilirlik Bilgisi Sunmayan Pencereler

Bazı programlar pencerelerini kendileri çizer ve hiçbir erişilebilirlik bilgisi sunmaz: mpv gibi video oynatıcılar, birçok oyun, SDL ile yapılmış programlar.
X11 oturumunda böyle bir pencere etkin olduğunda Auri başlığını söyler; Auri+T ve Auri+sekme de başlığı söyler ve başlık değiştiğinde yeni başlık söylenir.
Böyle bir pencerenin içindekileri okumak için [içerik tanımayı](content-recognition.md#ContentRecognition) deneyin.

<a id="GameControllers"></a>

## Oyun Kumandaları

Bir oyun kumandası, bir tuş gibi konuşmayı durdurabilir; böylece Auri'nin sözünü bitirmesini beklemeden oynayabilirsiniz.
NVDA'da böyle bir özellik yoktur; siz açmadıkça kapalıdır.
Ayarlar [Klavye ve Fare kategorisindedir](settings.md#settings-keyboard); böylece bir oyun için hazırlanan bir [konfigürasyon profili](configuration-profiles.md#ConfigurationProfiles) bu özelliği açabilir:

* [Oyun kumandalarıyla konuşmayı kesme](settings.md#keyboard.controller_speech_interrupt): Kapalı; Düğmeler ve yön tuşları; ya da Düğmeler, yön tuşları ve analog çubuklar.
* [Oyun kumandası çubuğu ölü bölgesi (%)](settings.md#keyboard.controller_dead_zone), varsayılan olarak 25: bir çubuğun ya da tetiğin konuşmayı durdurmadan önce ne kadar itilmesi gerektiği.

Bir düğmeye basılması, yön tuşlarının ortadan ayrılması ve çubuklar açıkken bir çubuğun ya da tetiğin ölü bölgenin ötesine itilmesi konuşmayı ve tümünü okumayı durdurur.
Bir düğmeyi ya da çubuğu basılı tutmak, bırakılana kadar konuşmayı yeniden durdurmaz.
Auri kumandayı yalnızca okur; oyun her basışı yine alır.
Uyku kipindeki bir programda hiçbir şey durdurulmaz.

<a id="LockScreen"></a>

## Kilit Ekranı

Oturumunuz kilitliyken Auri, NVDA'nın Windows'ta yaptığı gibi yalnızca kilit ekranını okur.
Kilit ekranının arkasındaki programlar okunmaz ve yalnızca güvenli komutlar çalışır: konuşmayı durdurma, odağı bildirme, pencere başlığı, saat ve tarih, pil, Auri İmlecinin okuma komutları, tümünü oku, nesne dolaşımı, Auri İmlecinin fare komutları ve [dokunma imleci](touch-cursor.md#TouchCursor).
Diğer komutlar bir şey yapmaz.
Oturumun kilidi açıldığında Auri odağın nerede olduğunu yeniden söyler ve bütün komutlar çalışır.

<a id="SecureMode"></a>

## Güvenli Mod

Oturum açma ekranında Auri, NVDA'nın güvenli ekranlarda yaptığı gibi güvenli modda çalışır.
Auri'nin oturum açma ekranını nasıl okuyacağı [Oturum Açma Ekranı](installation.md#LoginScreen) bölümünde anlatılır.
Auri'yi güvenli modda kendiniz de `auri --secure` ile başlatabilirsiniz.
Güvenli modda:

* Oturum açma ekranının ayarları okunur ve hiçbir şey kaydedilmez.
* Auri menüsünde yalnızca Ayarlar, Fabrika ayarlarına dön, Auri hakkında ve Çıkış bulunur.
* Auri ne yapmak istediğinizi sormadan kapanır ve yeniden başlatılamaz.
* [Konuşma görüntüleyici](speech.md#SpeechViewer), konuşma sözlükleri, semboller, Girdi Hareketleri iletişim kutusu, konfigürasyon profilleri ve Uzaktan Erişim ile bağlanma kullanılamaz: Auri "Eylem güvenli bağlamda kullanılamıyor" der.
