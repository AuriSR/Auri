<a id="Tables"></a>

# Tablolar

Auri web sayfalarındaki tabloları hücre hücre okur ve tabloda nerede olduğunuzu söyler.
Aynı tuşlar LibreOffice Writer belgelerindeki tablolarda da hücreler arasında dolaşır (bkz. [Uygulamalar](applications.md#Applications)).

Sonraki veya önceki tabloya atlamak için T ve şift+T tuşlarına basın.
Auri tablonun başlık yazısını veya adını, boyutunu ("4 satır ve 3 sütun") ve ilk satırını söyler.

<a id="TableNavigation"></a>

## Tablo Dolaşım Tuşları

| Ad | Tuş | Açıklama |
|---|---|---|
| Sonraki sütun | kontrol+alt+sağ ok | Satırdaki sonraki hücreye gider. |
| Önceki sütun | kontrol+alt+sol ok | Satırdaki önceki hücreye gider. |
| Sonraki satır | kontrol+alt+aşağı ok | Alttaki hücreye gider. |
| Önceki satır | kontrol+alt+yukarı ok | Üstteki hücreye gider. |
| İlk sütun | kontrol+alt+home | Satırın ilk hücresine gider. |
| Son sütun | kontrol+alt+end | Satırın son hücresine gider. |
| İlk satır | kontrol+alt+önceki sayfa | Sütunun ilk hücresine gider. |
| Son satır | kontrol+alt+sonraki sayfa | Sütunun son hücresine gider. |
| Satırı oku | Auri+kontrol+alt+sol ok | Yer değiştirmeden satırın tümünü okur. |
| Sütunu oku | Auri+kontrol+alt+yukarı ok | Yer değiştirmeden sütunun tümünü okur. |
| Satırı buradan itibaren oku | Auri+kontrol+alt+sağ ok | Satırı geçerli hücreden son hücresine kadar, okuma konumunu da taşıyarak okur. |
| Sütunu buradan itibaren oku | Auri+kontrol+alt+aşağı ok | Sütunu geçerli hücreden aşağıya, son hücresine kadar, okuma konumunu da taşıyarak okur. |

Bir satırı veya sütunu buradan itibaren okurken konuşmayı durdurursanız o an okunan hücrede kalırsınız ve tablo tuşları oradan devam eder.

Tablonun kenarında Auri "Tablo sınırı" der ve hücreyi yeniden okur.
Bir tablonun dışında tablo tuşları "Bir tablo hücresinde değil" der.

Virgül tablonun sonunun ötesine, şift+virgül tablonun başına gider.

MATE gibi bazı masaüstleri kontrol+alt+yön tuşlarını başka bir çalışma alanına gitmek için kendileri kullanır.
X11 oturumunda bu tuşlar o zaman Auri'ye değil, masaüstüne gider.
Onları tablolarda kullanmak için, masaüstünün klavye kısayollarında (MATE'in Kontrol Merkezi'nde "Klavye Kısayolları") bu tuşları çalışma alanlarından kaldırın.

<a id="TableReporting"></a>

## Auri'nin Tablolarda Söyledikleri

Başka bir hücreye gittiğinizde Auri önce neyin değiştiğini, sonra içeriği söyler:

* satır değiştiyse satırın başlığını ve numarasını ("satır 2")
* sütun değiştiyse sütunun başlığını ve numarasını ("sütun 3")
* birkaç satır veya sütun kaplayan bir hücre için nereye kadar uzandığını ("3 sütununa kadar")

Bir tabloya girdiğinizde Auri tablonun boyutunu, ilk hücre için de hem satırını hem sütununu söyler.
Bir başlık hücresi de diğer hücreler gibi yeri ve metniyle okunur.

Hücredeki linkler ve kontroller yerlerinde söylenir: "satır 2, link, source".
Enter, hücredeki linki doğrudan izler; bkz. [Etkinleştirme ve Kontrollerle Çalışma](browse-mode.md#BrowseActivating).

Bu, yalnızca tablo tuşlarıyla değil, yön tuşlarıyla veya hepsini okuma sırasında bir hücreye girdiğinizde de olur.

Birkaç sütun kaplayan bir hücreden aşağı inip geri çıktığınızda, bulunduğunuz sütunda kalırsınız.

Bir sayfa tablonun gerçek boyutunu bildirdiğinde, örneğin satırlarının yalnızca bir kısmını gösteren uzun bir tabloda, Auri sayfanın verdiği sayıları kullanır.
Tabloyu sıralayan bir sütun başlığı "a'dan z'ye sıralı", "z'den A'ya sıralı" veya "sıralı" der.

<a id="TableHeaders"></a>

## Tablo Başlıkları ve Koordinatlar

[Belgeler ayarlarındaki](settings.md#settings-formatting) iki ayar, bir hücrede ne duyacağınızı belirler:

* [başlıklar](settings.md#formatting.table_headers): hangi başlıkların söyleneceği: satırın ve sütunun başlıkları (varsayılan), yalnızca satırın, yalnızca sütunun ya da hiçbiri.
* [Hücre koordinatları](settings.md#formatting.cell_coordinates): "satır 2" ve "sütun 3" gibi bilgilerin söylenip söylenmeyeceği.

İkisi de kapalıyken bir hücre yalnızca içeriğini söyler.
Girdiğiniz bir tablo yine de boyutunu söyler.

<a id="LayoutTables"></a>

## Düzen Tabloları

Bazı sayfalar tabloları veri tutmak için değil, yalnızca içeriklerini yerleştirmek için kullanır.
Varsayılan olarak Auri bunları tablo saymaz: T tuşu onları bulmaz, tablo tuşları onları atlar ve hücreleri düz metin olarak okunur.

Bunları tablo saymak için [Düzen tablolarını göster](settings.md#browse.layout_tables) ayarını açın.
Tuşu olmayan bir "Düzen tablolarını aç veya kapat" komutu da vardır; "düzen tabloları açık" veya "düzen tabloları kapalı" der ve seçiminizi saklar.
Chromium düzen tablolarını hiç tablo olarak bildirmez; bu yüzden orada bunlar hiçbir zaman tablo değildir.
