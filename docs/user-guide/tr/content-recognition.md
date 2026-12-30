<a id="ContentRecognition"></a>

# İçerik Tanıma

Bazı programlar Auri'nin okuyamadığı metinler gösterir: metin içeren bir resim, bir oyun, erişilebilirlik bilgisi sunmayan bir pencere.
İçerik tanıma, bu tür metinleri bir optik karakter tanıma (OCR) programı olan Tesseract ile ekrandan okur.
NVDA'nın Windows OCR özelliği gibi çalışır.

Kullanmak için dağıtımınızdan Tesseract'ı ve gereken dillerin verilerini kurun.
Tesseract ya da dilin verisi eksikse Auri "OCR mevcut değil" der ve hangisinin eksik olduğunu söyler.

<a id="OcrRecognize"></a>

## Tanıma

İçerik tanıma, ekranda nesne sunucusunun bulunduğu yeri, yani [Auri İmlecinin](auri-cursor.md#AuriCursor) üzerinde bulunduğu nesneyi okur.
Auri İmleci varsayılan olarak odağı izlediğinden çoğu zaman yalnızca odağı hareket ettirmeniz yeterlidir.
Bütün bir pencereyi tanımak için önce nesne dolaşımıyla Auri İmlecini pencereye götürün.

| Ad | Tuş | Açıklama |
|---|---|---|
| OCR ile tanı | Auri+R | Nesne sunucusunun içeriğini tanır. |
| Sonraki OCR dili | yok | Tanıma dilini Tesseract'ın sahip olduğu sonraki dile geçirir ve seçimi saklar. |
| OCR otomatik yenileme | yok | Bir tanıma sonucunun otomatik olarak yenilenmesini açar ya da kapatır. |

Auri "Tanınıyor" der ve Tesseract işini bitirdiğinde sonuç görünür.
Büyük bir alan biraz zaman alabilir; Auri bu sırada normal çalışır ve yeni bir tanıma, bitmemiş olanın yerini alır.
Nesne ekranda değilse Auri "İçerik görünür değil" der.
Tanıma başarısız olursa Auri "Tanıma başarısız" der.

<a id="OcrWayland"></a>

## Wayland Oturumunda

Bir Wayland oturumunda hiçbir program ekrana kendi başına bakamaz. Auri görüntüyü masaüstünden ister.
İlk seferinde GNOME, programların ekranın görüntüsünü almasına izin verip vermediğinizi sorar. Auri soruyu okur: sekme tuşuyla izin veren düğmeye gidip enter'a basın. GNOME yanıtı hatırlar.
İzin vermediyseniz ya da masaüstü Auri'nin sormasına izin vermediyse Auri "OCR mevcut değil: masaüstü ekran görüntüsüne izin vermedi" der.
Auri, sway ve benzeri masaüstlerinde kuruluysa `grim` programını kullanır ve hiçbir şey sorulmaz.

Masaüstü her görüntüyü bir dosyaya, GNOME'da resimler klasörünüze bırakır. Auri dosyayı okur okumaz siler.

Masaüstü bir pencerenin nerede olduğunu programlara söylemiyorsa Auri nesne yerine bütün ekranı tanır.
GNOME, KDE Plasma ve sway dışındaki masaüstlerinde böyle bir sonucun sözcükleri okunabilir, ama onlara tıklanamaz.

<a id="OcrResult"></a>

## Sonucu Okumak

Sonuç küçük bir belgedir: Auri "Sonuç, belge" der ve ilk satırını okur.
Onu bir metin gibi okursunuz:

| Ad | Tuş | Açıklama |
|---|---|---|
| Sonuç: sonraki satır | aşağı ok | Sonraki satıra gider. |
| Sonuç: önceki satır | yukarı ok | Önceki satıra gider. |
| Sonuç: sonraki karakter | sağ ok | Sonraki karaktere gider. |
| Sonuç: önceki karakter | sol ok | Önceki karaktere gider. |
| Sonuç: sonraki sözcük | kontrol+sağ ok | Sonraki sözcüğe gider. |
| Sonuç: önceki sözcük | kontrol+sol ok | Önceki sözcüğe gider. |
| Sonuç: satır başı | home | Satırın başına gider. |
| Sonuç: satır sonu | end | Satırın sonuna gider. |
| Sonuç: en üst | kontrol+home | Sonucun başına gider. |
| Sonuç: en alt | kontrol+end | Sonucun sonuna gider. |
| Sonuç: etkinleştir | enter, aralık veya numaratör enter | İmlecin bulunduğu sözcüğün ortasına tıklar; örneğin tanınan bir düğmeye basmak için. |
| Sonuç: kapat | escape | Sonuçtan çıkar. Auri odağı yeniden söyler. |
| Belgeyi güncelle | Auri+F5 | Aynı alanı yerinizi koruyarak yeniden tanır. |

Geçerli satırı okuyan tuş (Auri+yukarı ok, dizüstü düzeninde Auri+L) sonucun satırını okur.
[Tümünü oku](text.md#SayAll) sonucu bulunduğunuz satırdan itibaren okur.
Sonuçta arama yapılamaz: Auri "Bu belge için desteklenmiyor" der.
Braille ekran sonucun satırını içindeki imleçle gösterir; hücreye taşıma tuşları imleci taşır ya da bir sözcüğe tıklar.

Odağı başka bir yere götürmek de sonucu kapatır.
Bir sonucun içindeyken yeniden tanıma yapmak "Zaten içerik tanıma sonucu gösteriliyor" dedirtir.

<a id="OcrLanguages"></a>

## Tanıma Dili

[Tanıma dili](settings.md#ocr.language), Tesseract'ın okuduğu dildir.
Ayarlanmamışsa Auri, Tesseract'ta verisi varsa kendi dilini, yoksa Tesseract'ın sahip olduğu ilk dili kullanır.
Sonraki OCR dili komutu Tesseract'ta kurulu diller arasında dolaşır.
Bunların hangileri olduğunu görmek için bir uçbirimde `tesseract --list-langs` komutunu çalıştırın.

<a id="OcrRefresh"></a>

## Yenileme ve Tümünü Okuma

* [Tanınan içeriği düzenli olarak yenile](settings.md#ocr.auto_refresh): bir sonucu okurken sonuç saniye buçukta bir yeniden tanınır ve yeni satırlar söylenir. Bu, altyazılar gibi sürekli değişen içerikte işe yarar. Bu ayar açıkken Auri+F5 "İçerik tanıma sonucu zaten otomatik olarak güncelleniyor" der.
* [Sonuç penceresinde otomatik olarak tümünü oku](settings.md#ocr.auto_say_all): sonuç, görünür görünmez baştan sona okunur.

İkisi de varsayılan olarak kapalıdır ve [Görsellik ve OCR kategorisindedir](settings.md#settings-vision).
