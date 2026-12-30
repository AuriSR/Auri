<a id="Vision"></a>

# Görsellik

Auri konuşma ve braille kullananlar için yapılmıştır; ama yanınızda ekrana bakan birine de yardımcı olabilir.
Aşağıdaki iki özellik X11 oturumunda, Wayland oturumunda da GNOME, KDE Plasma ve sway'de çalışır. Orada farklı olanlar [aşağıdadır](#VisionWayland).
Ayarları [Görsellik ve OCR](settings.md#settings-vision) kategorisindedir.

<a id="VisualHighlight"></a>

## Görsel Vurgu

Görsel Vurgu, ekranda bulunduğunuz yerin çevresine NVDA'nın renkleriyle çerçeveler çizer:

* Kesik çizgili mavi: odaktaki nesne.
* Düz pembe: nesne sunucusu, yani [Auri İmlecinin](auri-cursor.md#AuriCursor) üzerinde bulunduğu nesne.
* Düz mavi: odak ve nesne sunucusu çoğu zaman olduğu gibi aynı nesnenin üzerindeyken ikisi birlikte.
* İnce sarı: tarama kipi imleci, yani [tarama kipinde](browse-mode.md#BrowseMode) okuma konumunuzun bulunduğu karakter.

Çerçeveler, çevreledikleri şey değiştiği anda yer değiştirir.
Çerçeveler hiçbir şeyi örtmez ve her tıklama onların içinden geçer.

Özelliği Görsellik kategorisindeki [Vurgulamayı Etkinleştir](settings.md#visual_highlight.enabled) ayarıyla açın.
Ardından [Sistem odağını vurgula](settings.md#visual_highlight.focus), [Nesne sunucusunu vurgula](settings.md#visual_highlight.navigator) ve [Tarama kipi imlecini vurgula](settings.md#visual_highlight.browse_mode) hangi çerçevelerin çizileceğini seçer; üçü de varsayılan olarak açıktır.
Bu ayarlar her [konfigürasyon profilinde](configuration-profiles.md#ConfigurationProfiles) farklı olabilir.

<a id="ScreenCurtain"></a>

## Ekran Perdesi

Ekran Perdesi, Auri ekranı okumaya devam ederken ekranı tamamen karartır.
Kimse omzunuzun üstünden bakamaz ve bütün programlar eskisi gibi çalışır.
Perde sonradan takılan bir monitörü de kapsar ve hiçbir pencere onun üstüne çıkamaz.

| Ad | Tuş | Açıklama |
|---|---|---|
| Ekran perdesi | Auri+kontrol+escape | Bir kez basıldığında ekran Auri kapanana kadar kararır: "Geçici ekran perdesi, bir sonraki yeniden başlatmaya kadar etkin". İki kez basıldığında ekran, Auri yeniden başladıktan sonra da karanlık kalır: "Ekran perdesi etkin". Perde açıkken basıldığında ekran yeniden görünür: "Ekran perdesi devre dışı". |
| Ekran perdesinin durumunu bildir | yok | Perdenin açık olup olmadığını söyler. |

Ekran kararmadan önce Auri bir uyarı gösterir ve devam edilip edilmeyeceğini sorar; varsayılan yanıt Hayır'dır.
Bir daha sorulmasını istemiyorsanız uyarıdaki "Ekran perdesi etkinleştirilirken her zaman uyarı göster" onay kutusunun işaretini kaldırın ve Evet yanıtını verin.
Varsayılan olarak perde açılırken ve kapanırken bir ses çalınır.

Ayarlar [Görsellik ve OCR](settings.md#settings-vision) kategorisindedir:

* [Ekranı karart](settings.md#screen_curtain.enabled): perde Auri başladığı andan itibaren açıktır. Değişiklik Tamam ya da Uygula düğmesine bastığınızda geçerli olur.
* [Ekran perdesi etkinleştirilirken her zaman uyarı göster](settings.md#screen_curtain.warn_on_load), varsayılan olarak açık.
* [Ekran Perdesi açılıp kapanırken ses çal](settings.md#screen_curtain.play_toggle_sounds), varsayılan olarak açık.

Bu ayarlar her konfigürasyon profilinde aynıdır.

Auri, ekranın yanlışlıkla karanlık kalmamasını sağlar.
Perde açıkken ekranın renklerini değiştiren bir program, örneğin bir gece ışığı programı, bir saniye içinde geçersiz kılınır.
Auri nasıl kapanırsa kapansın küçük bir yardımcı süreç ekranı yeniden gösterir.
Bu yardımcı da sonlandırılmışsa Auri bir sonraki başlayışında ekranı yeniden gösterir.

Ekranın karartılamadığı yerlerde Auri "Ekran perdesi mevcut değil" ya da "Ekran perdesi etkinleştirilemiyor" der.
Ekran kartında ayarlanacak renkler bulunmayan bazı sanal makinelerde durum budur.

<a id="VisionWayland"></a>

## Wayland Oturumunda

Görsel Vurgu çerçevelerini GNOME, KDE Plasma ve sway'de çizer. Öbür masaüstleri bir pencerenin nerede olduğunu söylemez; bu yüzden orada çerçeve çizilebiliyorsa bile yalnızca X11 için yazılmış programlarda çizilir.

* Çerçeveler öndeki pencerede çizilir.
* GNOME'un kendi gösterdiği şeylerde, yani üst çubukta, onun menülerinde ve genel görünümde çerçeve yoktur.
* GTK 4 kullanan programların menülerinde çerçeve biraz fazla aşağıda ve sağdadır, çünkü program yeri böyle söyler.

Ekran Perdesi, masaüstünün buna verdiği yolla yapılır:

* GNOME ve sway, X11 oturumunda olduğu gibi ekranın renklerini siyah yapar. GNOME bunu her ekran kartıyla yapamaz: Auri o zaman "Ekran perdesi etkinleştirilemiyor" der. Sway'de Auri bu durumda ekranın üzerine siyah bir örtü serer.
* KDE Plasma'da Auri bütün ekranın, yani bütün pencerelerin, panellerin ve bildirimlerin üzerine siyah bir örtü serer. Fare imleci onun üzerinde yine görülür ve Plasma'nın kilit ekranı örtünün üstündedir.
* Öbür masaüstlerinde bu yollardan biri vardır ya da hiçbiri yoktur.

Siyah bir örtünün ardında ekran, görüntülerinde de siyahtır. KDE Plasma 6.6 sürümünden başlayarak örtüyü görüntülere almaz; böylece [içerik tanıma](content-recognition.md#ContentRecognition) çalışmaya devam eder. Başka yerlerde Auri şöyle der: "Bu sistemde Ekran Perdesi etkinken içerik tanıma kullanılamaz. Lütfen Ekran Perdesini devre dışı bırakıp tekrar deneyin."
