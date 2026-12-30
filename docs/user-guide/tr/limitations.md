<a id="Limitations"></a>

# Sınırlamalar

Auri'nin yapmadıkları ya da yalnızca bir bölümünü yaptıkları. Başka bir yolu varsa burada yazar.

<a id="LimitationsDesktop"></a>

## Masaüstleri ve Oturumlar

* Bir Wayland oturumunda Auri'nin tuşları için [tuş yardımcısı](installation.md#KeyHelper) gerekir. Tuş yardımcısı bağımsız bir güvenlik incelemesinden geçmemiştir.
* Bir Wayland oturumunda fare izleme 50 sürümünden başlayarak GNOME'da, KDE Plasma 6'da ve sway'de, [bazı eksiklerle](mouse.md#MouseWayland) çalışır. Görsel vurgu ve ekran perdesi de [orada çalışır](vision.md#VisionWayland); yalnızca perde, GNOME'da sanal makinelerin bazı ekran kartlarıyla çalışmaz. Öbür masaüstlerinde bu üçünün bazıları ya da hepsi eksiktir.
* Bir Wayland oturumunda tıklamak, fare imlecini taşımak ve bir nesnenin yerini söylemek GNOME, KDE Plasma ve sway'de çalışır. Öbür masaüstlerinde hiçbir programa bir pencerenin nerede olduğu söylenmez. [İçerik tanıma](content-recognition.md#OcrWayland) orada bütün ekranı okur, ama sözcüklerine tıklanamaz.
* GNOME'un ekran görüntüsü alma penceresi denetimlerine ad vermez ve sekme tuşuna yanıt vermez; Auri orada sessiz kalır. şift+print screen ekranın tamamının, alt+print screen pencerenin görüntüsünü bu pencere olmadan alır.
* Oturum açma ekranlarından GDM'inki ve LightDM'in GTK karşılayıcısınınki okunur. SDDM ve Plasma'nın oturum açma yöneticisi okunmaz. GDM'in oturum açma ekranında Auri'nin kendi tuşları yoktur.
* Bir X11 oturumunda bazı programların açık menüsü ya da açılır listesi klavyenin tamamını alır. Onu kapatana kadar Auri'nin kendi tuşları çalışmaz. Ögeler arasında gezindikçe Auri onları yine okur.
* Auri, Flatpak ya da Snap olarak sunulmaz. Böyle yalıtılmış bir program, bir ekran okuyucunun yapması gerektiği gibi klavyeyi tutamaz, oturumla birlikte başlayamaz ve başka programlara ulaşamaz.

<a id="LimitationsSpeech"></a>

## Konuşma ve Diller

* Auri'nin kendi sözleri 34 dildedir. İngilizce ve Türkçe dışındakilerin çoğunu bir bilgisayar çevirmiştir ve yanlışları vardır. Bu rehber yalnızca İngilizce ve Türkçedir. Sesi olan her dil okunabilir.
* Konuşmayı duraklatıp aynı yerden sürdüren bir tuş yoktur.
* Braille ekranlar yalnızca BRLTTY ile çalışır.

<a id="LimitationsPrograms"></a>

## Programlar

* Chromium üzerine kurulu programlar Auri'den sonra başlatılmalıdır. Biri Auri'den önce başlatılmışsa Auri bunu söyler.
* LibreOffice'te tarama kipi yalnızca Writer'da vardır. Dipnotlara, bölümlere ve yatay çizgilere gidilemez.
* Bir GTK 4 programı penceresinde bir ileti çubuğu gösterdiğinde Auri bunu bildirmez, çünkü araç takımı bunu haber vermez. İleti, [pencerenin metninde](text.md#WindowText) bulunur.
* Ptyxis uçbiriminin önce [ekran okuyucularla konuşmasına izin verilmelidir](applications.md#TerminalPrograms).
* Qt programları bir ağacın dalının açıldığını ya da kapandığını haber vermez. Auri durumu, o ögeye yeniden geldiğinizde söyler.
* Yaygın Java çalışma ortamı HotSpot ile çalışmayan bir Java programı `auri java run` ile başlatılmalıdır. JavaFX programlarının içinde gösterilen sayfalar okunmaz.
* Oyunlarda ve penceresini kendi çizen diğer programlarda yalnızca [içerik tanıma](content-recognition.md#ContentRecognition) yardımcı olabilir.

<a id="LimitationsLength"></a>

## Çok Uzun Belgeler

* Çok uzun bir metin seçtiğinizde Auri kaç karakter seçildiğini söyler, hepsini okumaz.
* Tarama kipinden yapılan bir kopya iki milyon karakterde biter ve Auri bunu söyler.
* Çok büyük bir web sayfasında her tuşun yanıtı belirgin biçimde uzar.
