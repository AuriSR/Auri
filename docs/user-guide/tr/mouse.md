<a id="Mouse"></a>

# Fare

Fareyi hareket ettirdiğinizde Auri fare imlecinin altında ne olduğunu söyler. Wayland oturumu için [aşağıya](#MouseWayland) da bakın.

<a id="MouseTracking"></a>

## Fare İzleme

Varsayılan olarak Auri, fare imleci metnin üzerinden geçerken imlecin altındaki paragrafı okur. Metni olmayan bir nesne adı, değeri ve açıklamasıyla söylenir. Aynı nesnenin aynı parçası iki kez söylenmez; yeni bir nesne de söylenmekte olanı keser. Fare izleme açıkken sol ya da sağ fare düğmesine basmak konuşmayı durdurur.

Ayarların [Klavye ve Fare](settings.md#settings-keyboard) kategorisinde şu seçenekler vardır. Masaüstü düzeninde Auri+kontrol+M bu kategoriyi doğrudan açar.

* [Fare izlemeyi etkinleştir](settings.md#mouse.tracking): fare imleci hareket ettikçe altında olanı söyler. Varsayılan olarak açık.
* [Metin birim çözünürlüğü](settings.md#mouse.text_unit): fare imlecinin altındaki metnin ne kadarının söyleneceği: karakter, sözcük, satır ya da paragraf. Varsayılan paragraftır.
* [Fare imlecinin üzerine geldiği nesneyi seslendir](settings.md#mouse.report_object): fare imlecinin geldiği nesneyi, odak söylenir gibi, metninden önce söyler. Varsayılan olarak kapalı.
* [Fare şekil değişikliklerini bildir](settings.md#mouse.report_shape): fare imlecinin yeni şeklini söyler, örneğin "düzenleme imleci", "bağlantı imleci" ya da "meşgul imleci". Varsayılan olarak kapalı.
* [Diğer uygulamalardan fare girdisini yok say](settings.md#mouse.ignore_injected): başka programların gönderdiği hareketleri ve tıklamaları değil, yalnızca gerçek farenin hareketlerini ve tıklamalarını takip eder. Varsayılan olarak kapalı.

Nesneler ve Auri İmleci kategorisindeki [Fare imlecini takip et](settings.md#review.follow_mouse) ayarı, fare imleci hareket ettikçe Auri İmlecini altındaki nesneye götürür.

<a id="MouseCommands"></a>

## Fare Komutları

| Ad | Masaüstü tuşu | Dizüstü tuşu | Açıklama |
|---|---|---|---|
| Fare izleme | Auri+M | Auri+şift+M | Fare izlemeyi açar ya da kapatır: "Fare izleme kapalı". |
| Fare metin birim çözünürlüğü | yok | yok | Fare imlecinin altında söylenen metin birimini bir sonrakine değiştirir. |
| Sol fare kilidi | şift+numaratör bölü | Auri+kontrol+aç köşeli parantez | Sol fare düğmesini fare imlecinin bulunduğu yerde basılı olarak kilitler: "Sol fare kilitli". Bırakmak için yeniden basın: "Sol fare kilitli değil". |
| Sağ fare kilidi | şift+numaratör çarpı | Auri+kontrol+şift+kapa köşeli parantez | Sağ fare düğmesini basılı olarak kilitler: "Sağ fare düğmesi kilitli". Bırakmak için yeniden basın: "Sağ fare düğmesinin kilidi açıldı". |
| Yukarı kaydır | yok | yok | Fare imlecinin bulunduğu yerde fare tekerleğini bir adım yukarı çevirir. |
| Aşağı kaydır | yok | yok | Fare imlecinin bulunduğu yerde fare tekerleğini bir adım aşağı çevirir. |
| Sola kaydır | yok | yok | Fare imlecinin bulunduğu yerde fare tekerleğini bir adım sola çevirir. |
| Sağa kaydır | yok | yok | Fare imlecinin bulunduğu yerde fare tekerleğini bir adım sağa çevirir. |

Bir şeyi sürüklemek için sol düğmeyi basılı olarak kilitleyin, fare imlecini taşıyın ve bırakmak için kilit tuşuna yeniden basın. Masaüstü düzeninde şift+numaratör bölü ve şift+numaratör çarpı yalnızca numara kilidi kapalıyken çalışır.

NVDA'dakinden farklı olarak numaratör bölü ve numaratör çarpı, fare imlecinin bulunduğu yere değil, [Auri İmlecinin](auri-cursor.md#ReviewAndFocus) üzerinde bulunduğu ögeye tıklar. Fare imlecinin bulunduğu yere tıklamak için önce Auri+numaratör çarpı (dizüstü düzeninde Auri+şift+N) ile Auri İmlecini oraya getirin, sonra numaratör bölü (dizüstü düzeninde Auri+7) tuşuna basın. Fare imlecini Auri İmlecine taşımak için Auri+numaratör bölü (dizüstü düzeninde Auri+9) tuşlarına basın.

<a id="MouseWayland"></a>

## Wayland Oturumunda Fare

Bir Wayland oturumunda fare imlecinin nerede olduğunu yalnızca bazı masaüstleri söyler: 50 sürümünden başlayarak GNOME, KDE Plasma 6 ve 1.11 sürümünden başlayarak sway. Auri orada fare imlecinin altında ne olduğunu söyler ve Auri İmlecini ona getirir. Öbür masaüstlerinde bunun komutları "Wayland oturumunda kullanılamaz" der.

Hiçbir masaüstü bundan fazlasını söylemez. Bu yüzden bir Wayland oturumunda:

* Bir fare düğmesine basmak konuşmayı durdurmaz.
* [Fare şekil değişikliklerini bildir](settings.md#mouse.report_shape) ve [Diğer uygulamalardan fare girdisini yok say](settings.md#mouse.ignore_injected) hiçbir şey yapmaz.

GNOME'da Java programlarında ve Wine altındaki Windows programlarında fare imlecinin altında ne olduğu söylenmez. GNOME ekranı yüzde 100'den büyük çizerken X11 için yazılmış programlarda da böyledir.

Fare imlecini taşıyan ya da tıklayan her şey Auri'nin [tuş yardımcısı](installation.md#KeyHelper) üzerinden çalışır: Auri İmlecinin üzerinde bulunduğu ögeye tıklamak, fare imlecini ona taşımak, fare düğmelerinin kilitleri ve tekerlek. Tıklamak için Auri'nin pencerenin ekranda nerede olduğunu bilmesi gerekir. GNOME, KDE Plasma ve sway bunu söyler. Öbür masaüstlerinde Auri, başka bir şeye tıklamaktansa hiçbir şeye tıklamaz. Tuş yardımcısı çalışmıyorken bu komutlar da "Wayland oturumunda kullanılamaz" der.
