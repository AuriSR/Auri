<a id="ResourceMonitor"></a>

# Kaynak İzleyici

Kaynak İzleyici, bilgisayarınızın neyle meşgul olduğunu ve elinde ne kaldığını söyler: işlemci, bellek, diskler, ekran kartı, kablosuz ağ ve daha fazlası.
NVDA'nın Resource Monitor (Kaynak İzleyici) eklentisi gibi çalışır.

<a id="ResourceMonitorKeys"></a>

## Tuşları

Auri+Shift+E'ye basın. Kısa bir bip duyarsınız; bundan sonra şu tuşların her biri bir bilgi verir:

| Tuş | Bilgi |
|---|---|
| Boşluk | Özet: kullanılan bellek, işlemci yükü ve ortalama yük. |
| C | İşlemci: yükü, bir algılayıcı bildiriyorsa sıcaklığı, son bir, beş ve on beş dakikanın ortalama yükleri ve her çekirdeğin yükü. |
| M | Bellek ve takas alanı. |
| D | Diskler: dosyalarınızı tutan her dosya sisteminin doluluğu; çıkarılabilir ortamlar ve ağdakiler de dahil. |
| W | Kablosuz ağ: adı, sinyal gücü ve nasıl korunduğu. |
| O | İşletim sistemi: dağıtım, mimari, çekirdek, masaüstü ve görüntü sunucusu. |
| U | Bilgisayarın ne kadar süredir açık olduğu. |
| G | Ekran kartları: ne kadar meşgul ve ne kadar sıcak oldukları. |
| Shift+G | Ekran kartlarının belleği. |

Bir bilgiyi panoya kopyalamak için tuşuna hızlıca iki kez basın.

Tuşlar açık kalır; böylece bilgileri art arda sorabilirsiniz.
Escape, daha kalın ve daha uzun bir bip sesiyle tuşları kapatır.
Başka herhangi bir tuş da onları sessizce kapatır, sonra da her zamanki işini yapar.
Bip sesleri duyulamıyorsa Auri bunların yerine "Kaynak İzleyici" ve "Kaynak İzleyici kapatıldı" der.

Her bilgiye kendi tuşunu vermek isterseniz bunu [Girdi Hareketleri](getting-started.md#InputGestures) penceresinde, Kaynak İzleyici kategorisinde yapabilirsiniz.
Böyle bir tuş, Auri+Shift+E'ye gerek kalmadan her zaman çalışır.

<a id="ResourceMonitorOnce"></a>

## Tek Seferde Bir Bilgi

Çoğunlukla tek bir bilgi istiyorsanız [Katman komutuna basıldığında Kaynak İzleyici katmanını kilitle](settings.md#resource_monitor.lock_layer) ayarını "Art arda" yapın.
O zaman Auri+Shift+E'ye bir kez basmak bir bilgi sormanızı bekler ve ardından tuşları kapatır.
Bilgi sormadan önce yeniden basarsanız tuşlar Escape'e kadar açık kalır; ikinci bip daha tizdir.

<a id="ResourceMonitorReports"></a>

## Bilgilerin Anlamı

* İşlemci yükü saniyenin yaklaşık üçte biri boyunca ölçülür; bu yüzden bilgi, tuştan bir an sonra gelir.
* Ortalama yük, işlemciyi aynı anda isteyen programların sayısıdır. Sekiz çekirdekli bir bilgisayarda 8.00, bütün çekirdeklerin meşgul olduğu anlamına gelir.
* Sistemin yalnızca diskleri hızlandırmak için kullandığı bellek boş sayılır, çünkü programlar gerektiğinde onu alır.
* Birkaç klasöre bağlanmış bir dosya sistemi bir kez bildirilir. Sunucusu bir saniye içinde yanıt vermeyen bir ağ klasörü için bilgi alınamadığı söylenir.
* AMD ekran kartları her şeyi bildirir. NVIDIA kartları bunu NVIDIA'nın kendi sürücüsü ve `nvidia-smi` programıyla yapar. Intel kartlarının çoğu ne kadar meşgul ya da sıcak olduklarını bildirmez.
* Kablosuz ağ NetworkManager'a ya da iwd'ye sorulur. İkisi de yoksa Auri yalnızca çekirdeğin bildiğini söyler; ağın adını da ancak `iw` programı kuruluysa söyler.

[Sıcaklık birimini](settings.md#resource_monitor.temperature_unit) ve [boyutların nasıl yazılacağını](settings.md#resource_monitor.size_notation) seçebilirsiniz.

<a id="WifiNotices"></a>

## Kablosuz Ağ Değiştiğinde

Bilgisayar bir kablosuz ağa bağlandığında ya da bağlantı kesildiğinde Auri bunu bir sesle ve "Ev ağına bağlandı" gibi bir iletiyle kendiliğinden bildirir.
Kablosuz aygıtlar etkinleştirildiğinde ya da devre dışı bırakıldığında da bildirir.
Bunun için NetworkManager ya da iwd gerekir.

[Wi-Fi bağlantı durumu bildirimi](settings.md#resource_monitor.wifi_notices) ayarıyla yalnızca iletiyi, yalnızca sesi, ikisini birden ya da hiçbirini seçersiniz.
