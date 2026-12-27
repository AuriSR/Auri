<a id="Introduction"></a>

# Giriş

Auri'ye hoş geldiniz!

Auri, Linux için ücretsiz bir ekran okuyucudur. Ekrandakileri seslendirir ve bir Braille ekranda gösterebilir; böylece görme engelli kişiler Linux masaüstünü ve uygulamalarını kullanabilir. Auri, GNU Genel Kamu Lisansı sürüm 3 veya sonrası ile dağıtılan özgür bir yazılımdır.

<a id="GeneralFeatures"></a>

## Auri Neler Yapar

Auri ile şunları yapabilirsiniz:

* GTK 3, GTK 4 ve Qt 6 ile yazılmış uygulamaları, Chromium ve Firefox web tarayıcılarını, LibreOffice Writer, Calc ve Impress'i ve uçbirimleri kullanmak;
* web sayfalarını NVDA'daki gibi tek harfle dolaşım, öge listesi ve arama ile tarama kipinde okumak;
* ekrandakileri Auri imleciyle (NVDA'nın inceleme imleci) incelemek ve nesne dolaşımıyla nesneler arasında gezinmek;
* konuşmayı masaüstünün konuşma sunucusu Speech Dispatcher üzerinden ya da Auri'nin içindeki eSpeak NG ile duymak;
* BRLTTY'nin sürdüğü bir Braille ekranda okumak;
* NVDA'nın uzaktan erişimiyle başka bir bilgisayarı kontrol etmek ya da kontrol edilmek;
* Wine altında çalışan ve NVDA üzerinden konuşan Windows programlarını duymak;
* JetBrains IDE'leri, Eclipse ve JabRef gibi Java ile yazılmış programları (Swing, JavaFX, SWT) kullanmak;
* konuşma sözlükleri ve imla telaffuzu ile söylenişi değiştirmek, konfigürasyon profilleriyle farklı uygulamalar için farklı ayarlar tutmak.

<a id="AuriAndNVDA"></a>

## Auri ve NVDA

Auri, Windows için ücretsiz ekran okuyucu NVDA örnek alınarak yapılmıştır. NVDA'yı biliyorsanız Auri'nin çoğunu zaten biliyorsunuz demektir: tuşlar, menü, ayarlar, iletişim kutuları ve Auri'nin söylediği sözler NVDA'nınkileri izler. NVDA'daki NVDA tuşunun yerinde Auri'de Auri tuşu vardır: NVDA+N NVDA menüsünü, Auri+N Auri menüsünü açar. Auri'nin inceleme imlecinin adı Auri imlecidir.

Auri'nin bir şeyi NVDA'dan farklı yaptığı ya da NVDA'nın bir özelliğinin Auri'de henüz bulunmadığı yerlerde bu kılavuz bunu belirtir.

<a id="X11AndWayland"></a>

## Masaüstleri: X11 ve Wayland

Auri hem X11 hem de Wayland oturumlarında çalışır. Odak, metin ve web sayfaları ikisinde de aynı biçimde okunur. Bir Wayland oturumunda bazı şeyler farklıdır:

* Bir Wayland oturumunda hiçbir program başka bir programa yazılan tuşları göremez. Bu yüzden Auri'nin klavye komutları için Auri'nin tuş yardımcısı `auri-inputd` gerekir; bu, bir kez kurduğunuz küçük bir sistem hizmetidir (bkz. [Wayland için Tuş Yardımcısı](installation.md#KeyHelper)). Tuş yardımcısı olmadan Auri yine odaktakini okur, ancak tuşları çalışmaz.
* Panoya kopyalamak için wl-clipboard paketindeki `wl-copy` programı gerekir.
* Fare imlecini kullanan komutlar, fare izleme, ekran perdesi ve görsel vurgu yalnızca X11 oturumunda çalışır.
* Erişilebilirlik veri yoluna hiçbir şey vermeyen programların (bazı oyunlar ve ortam oynatıcıları gibi) pencereleri, başlıklarıyla yalnızca X11 oturumunda izlenir.

<a id="Languages"></a>

## Diller

Auri kendi sözlerini İngilizce ya da Türkçe söyler: mesajlarını, rol ve durum adlarını, tuş ve karakter adlarını, menüsünün ve pencerelerinin sözlerini. Dili Genel ayarlardaki [Auri dili](settings.md#general.language) ayarıyla seçersiniz. Türkçe sözler NVDA'nın Türkçe çevirisinden alınmıştır; böylece NVDA kullanan Türk kullanıcılar zaten bildikleri sözleri duyar.

Uygulamaların gösterdikleri, örneğin düğme adları ve belgelerin metni, olduğu gibi okunur ve hiçbir zaman çevrilmez.

Auri'nin hangi dilde konuşacağı ayrı bir seçimdir: bunu Konuşma ayarlarındaki [Ses](settings.md#speech.voice) ve [Dil](settings.md#speech.language) ayarları belirler. Auri'yi Türkçeye geçirdiğinizde bir Türkçe ses de seçin ya da konuşma dilini `tr` yapın. Auri'nin komut satırı programlarının çıktısı yalnızca İngilizcedir.
