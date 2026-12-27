<a id="Browsers"></a>

# Web Tarayıcıları ve Belgeler

Auri, Firefox ve Chromium ile çalışır.
İkisi de bu bölümdeki bütün tuşlarla tarama kipinde okunur.

<a id="FirefoxBrowser"></a>

## Firefox

Firefox, Auri'den önce de sonra da başlatılabilir.
Auri başladığında zaten çalışıyorsa, penceresini bir sonraki kullanışınızda okunabilir hâle gelir.

Yerel seçim kipinde Firefox, sayfanın birkaç bölümünü kapsayan bir seçimi her bölümde ayrı bir seçim olarak gösterir.

<a id="ChromiumBrowser"></a>

## Chromium

Chromium'u ve ona dayalı tarayıcıları Auri'den sonra başlatın.
Auri başladığında zaten açık olan bir Chromium penceresi okunamaz.
Auri başlarken bunu size söyler ve o tarayıcıyı yeniden başlatmanızı ister.

<a id="WebLikePrograms"></a>

## Web Sayfası Gibi Yapılmış Programlar

Bazı programlar web sayfası gibi yapılmıştır; örneğin Visual Studio Code.
Pencerelerinin büyük kısmı bir uygulama olduğunu söyler; bu yüzden, odak kipinde olduğu gibi, bütün tuşlar programa gider ve Auri girerken kip hakkında bir şey söylemez.
Yardım sayfası veya önizleme gibi belge olan bölümler tarama kipinde okunur ve ikisi arasında geçtiğinizde Auri kipi bildirir.
Auri+aralık ile elle geçiş yine yapılabilir.

Böyle bir program başlarken, penceresinde henüz içerik yokken tarama kipi sesini bir kez duyabilirsiniz.

<a id="OnlineEditors"></a>

## Google Dokümanlar ve Diğer Çevrimiçi Düzenleyiciler

Google Dokümanlar, E-Tablolar ve Slaytlar belgelerini kendileri çizer: belge, sayfanın metni değildir.
Ekran okuyucuya ne söyleyeceğini onlar bildirir, Auri de bunu söyler.

* Önce düzenleyicinin ekran okuyucu desteğini açın: belgede kontrol+alt+Z tuşlarına basın veya Araçlar menüsünden Erişilebilirlik'i seçin. Bu bir kez yapılır.
* Auri belgede odak kipindedir; bu yüzden her tuş düzenleyiciye gider. Ok tuşları düzenleyicinin imlecini hareket ettirir, düzenleyicinin kendi kısayolları çalışır.
* Auri düzenleyicinin bildirdiğini söyler: gittiğiniz karakteri, kelimeyi veya satırı, sildiğinizi, değiştirdiğiniz biçimi ve düzenleyicinin mesajlarını. Aynı harfin veya aynı satırın üzerinden iki kez geçtiğinizde iki kez söylenir.
* Düzenleyicinin braille desteği de açıksa (Google Dokümanlar'da kontrol+alt+H veya Araçlar menüsündeki Erişilebilirlik), düzenleyici belgesini tarayıcıya metin olarak verir. Auri bunu herhangi bir yazı alanı gibi okur: ok tuşları satırı, kelimeyi veya karakteri ekrandaki satırlara göre söyler; geçerli satırı, kelimeyi veya karakteri okuyan komutlar çalışır. İki yol da çalışır; Orca'nın gerektirdiği yol budur. Çok uzun bir belge ilk 3000 parçasına kadar okunur.
* Auri yazdığınız karakterleri ve kelimeleri her yazı alanında olduğu gibi söyler. Düzenleyici tuşları kendisi alıp tarayıcı bunlarla ilgili hiçbir şey bildirmediğinde Auri bunları klavyeden söyler. Bunu parola alanlarında asla yapmaz.
* Düzenleyicinin menüleri kendi tuşlarıyla açılır (Chromium'da Dosya için alt+şift+F); Auri öğelerini okur.
* Escape tarama kipine geçer; orada belgenin çevresindeki sayfayı okuyabilirsiniz. Auri+boşluk odak kipine döner.

Geçerli satırı oku ve tümünü oku gibi Auri'nin kendi okuma komutlarının böyle bir belgede okuyacağı bir şey yoktur, çünkü metin sayfada değildir: düzenleyicinin tuşlarını kullanın.
Hareket ederken hiçbir şey duymuyorsanız ya düzenleyicide ekran okuyucu desteği kapalıdır ya da Auri'de [Dinamik içerik değişikliklerini bildir](settings.md#presentation.dynamic_content) ayarı kapalıdır.

<a id="ThunderbirdMessages"></a>

## Thunderbird'de E-posta

Thunderbird'de açtığınız bir ileti, başlıkları, linkleri, listeleri ve yukarıdaki bütün tuşlarla, bir web sayfası gibi tarama kipinde okunur.
Yazmakta olduğunuz bir ileti ise bir sayfa değil, bir yazı alanıdır: kip yoktur ve her tuş yazı yazar.

<a id="OtherBrowseDocuments"></a>

## Diğer Belgeler

LibreOffice Writer belgelerinin, Auri+boşluk ile açtığınız bir tarama kipi vardır; bkz. [Writer'da Tarama Kipi](applications.md#LibreOfficeBrowseMode).
Calc ve Impress belgeleri tarama kipinde okunmaz; bkz. [Uygulamalar](applications.md#Applications).

Wine altında çalışan Windows programlarındaki web sayfaları, Wine'ın kendi Internet Explorer'ı dahil, tek tuşla dolaşım, tablolar, odak kipi ve etkinleştirmeyle birlikte tarama kipinde okunur; bkz. [Uygulamalar](applications.md#Applications).

Bir sayfanın içinde bütün olarak düzenlenen bir belge, örneğin bir sohbet sitesinde iletilerin yazıldığı kutu, sayfanın bir yazı alanıdır: odak kipindedir ve escape tarama kipine geri döner.
