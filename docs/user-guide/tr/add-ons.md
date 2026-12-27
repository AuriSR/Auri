<a id="AddOns"></a>

# Eklentiler

Eklentiler, Auri'nin yaptıklarına yenilerini ekleyen küçük programlardır: tuşlarıyla birlikte yeni komutlar, bir şey olduğunda söylenenler ve kendi ayarları.
Herkes Rust programlama diliyle bir eklenti yazabilir; bkz. [Eklenti Yazmak](https://github.com/whoknowsla/Auri/blob/main/docs/developer/writing-add-ons.md).

Eklenti bir programdır.
Başlattığınız her program gibi bu bilgisayarda sizin yetkilerinizle çalışır; bu yüzden eklentileri yalnızca güvendiğiniz kişilerden kurun.
Auri ayrıca bir eklentinin Auri üzerinden öğrenebileceklerini sınırlar: bir eklentiyi kurmadan önce Auri size onun hangi izinleri istediğini söyler.

Eklentiler oturum açma ekranında, [güvenli modda](applications.md#SecureMode) ve [varsayılan ayarlarla başlatıldığında](command-line.md#SafeMode) çalışmaz.

<a id="AddOnsInstalling"></a>

## Eklenti Kurmak

Bir eklenti, adı `.auri-addon` ile biten tek bir dosyadır.
Kurmanın üç yolu vardır:

* [Eklentiler penceresinde](#AddOnsWindow) "Dış kaynaktan kur" düğmesine basın ve dosyayı seçin.
* Auri çalışırken dosyayı dosya yöneticinizde açın.
* Bir uçbirimde: `auri addon install DOSYA`.

Auri dosyanın içine, ondan hiçbir şey çalıştırmadan bakar ve sorar: "Bu eklentiyi kurmak istediğinize emin misiniz? Yalnızca güvenilir kaynaklardan temin ettiğiniz eklentileri kurmanızı öneririz."
Soru ayrıca eklentinin adını, sürümünü ve yazarını, eklentinin hangi izinleri istediğini ve kurulu bir sürüm varsa hangisinin yerini alacağını söyler.
Evet eklentiyi kurar; Hayır ve escape kurmaz.
Soru kendiliğinden geldiğinde (dosya yöneticisinde ya da bir uçbirimde açılan bir dosya), başka bir pencereye basılan bir tuş hiçbir şey kurmasın diye ilk önce Hayır seçilidir: Evet'e Shift+Tab ile gidilir.

Eklenti hemen çalışır: Auri'yi yeniden başlatmak gerekmez.
Ardından Eklentiler penceresi onu listede seçili olarak gösterir.

Burada çalışamayacak bir eklenti kurulmaz ve Auri nedenini söyler: daha yeni bir Auri gerektirir ya da bu bilgisayarın işlemcisi için programı yoktur.

<a id="AddOnsWindow"></a>

## Eklentiler Penceresi

Pencereyi [Auri menüsünden](getting-started.md#AuriMenu) açın: Araçlar, ardından "Eklentiler...".
Eklentiler komutu da onu açar; bir tuşu yoktur, ama [Girdi Hareketleri](getting-started.md#InputGestures) ile ona bir tuş verebilirsiniz.

"Kurulu eklentiler" listesinde her eklenti için bir satır vardır: adı, durumu ve sürümü, örneğin "Greeter, Etkin, sürüm 1.0.0".
Durum şunlardan biridir:

* Etkin: eklenti çalışıyor.
* Devre dışı: kurulu ama çalışmıyor.
* Uyumsuz: bu Auri ile çalışamaz.
* Çalışmıyor: başlatılamadı ya da kendiliğinden durdu.
* Etkin, çalıştırılmıyor: Auri eklentiler devre dışı bırakılarak başlatıldı.

Tab listeden Ayrıntılar alanına geçer; bu, ok tuşlarıyla okuduğunuz salt okunur bir metindir: eklentinin açıklaması, durumu ve neden çalışmadığı, sürümü, yazarı ve ana sayfası, izinleri, komutları ve bu sürümde değişenler.

Ayrıntılardan sonra düğmeler gelir:

* Etkinleştir: devre dışı bir eklentiyi çalıştırır, çalışmayan bir eklentiyi yeniden başlatır.
* Devre dışı bırak: eklentiyi durdurur. Eklenti kurulu kalır.
* Kaldır ya da listede delete tuşu: sorduktan sonra eklentiyi ayarlarıyla birlikte kaldırır. Varsayılan yanıt Hayır'dır.
* Yardım: eklentinin belgelerini gösterir.
* Ayarlar...: eklentinin ayarları varsa ve eklenti çalışıyorsa [eklentinin ayarlarını](#AddOnsSettings) açar.
* Dış kaynaktan kur: bir dosyadan eklenti kurar.
* Kapat ya da escape.

Bir eklentinin üzerinde enter, uygulama tuşu ya da şift+F10 aynı eylemleri içeren bir menü açar.
Her eylemden sonra odak eklentinin satırına döner; böylece yeni durumunu duyarsınız.

<a id="AddOnsCommands"></a>

## Eklenti Komutları ve Tuşları

Bir eklentinin komutları [Girdi Hareketleri](getting-started.md#InputGestures) iletişim kutusunda eklentinin adı altında listelenir; orada Auri'nin kendi komutlarında olduğu gibi onlara tuş verebilir, tuşlarını değiştirebilir ya da kaldırabilirsiniz.
Girdi yardımı (Auri+1) bu komutların adlarını ve açıklamalarını söyler.

Bir eklenti bir komutu için tuş önerebilir.
Auri bu tuşu komuta yalnızca başka hiçbir komut onu kullanmıyorsa verir: bir eklenti Auri'den ya da sizden asla tuş alamaz.
Önerilen bir tuş doluysa Auri hangi komutların tuşsuz kaldığını söyler; onlara Girdi Hareketleri ile tuş verebilirsiniz.

Bir komut yalnızca belirli programlar için olabilir; başka yerde tuşu hiçbir şey yapmaz ve Auri bir şey söylemez.

İzin verilmiş bir eklenti, ikinci bir tuşla tamamlanan bir komut için klavyeyi bir süreliğine alabilir.
O zaman her tuş eklentiye gider ve tuşla başka hiçbir şey olmaz.
Eklenti ne yaparsa yapsın escape klavyeyi her zaman size geri verir; girdi yardımı ve kilit ekranı da öyle.

Bir eklenti size bir pencerede bir şey sorabilir: düğmeli bir soru, bir satır metin ya da bir listeden seçim.
Böyle bir pencerenin başlığı, soran eklentinin adıyla biter.
Escape pencereyi yanıtsız kapatır.

<a id="AddOnsSettings"></a>

## Eklenti Ayarları

Bir eklentinin ayarları olabilir.
Eklentiler penceresinde eklentiyi seçin ve "Ayarlar..." düğmesine basın.
Açılan pencereyi Auri, eklentinin bildirdiklerinden oluşturur: onay kutuları, seçim listeleri, sayılar ve metin alanları.
Tamam ya da enter değiştirdiklerinizi kaydeder ve eklentiye bildirir; İptal ve escape hiçbir şeyi değiştirmez.

<a id="AddOnsProblems"></a>

## Bir Eklenti Sorun Çıkardığında

Eklenti Auri'den ayrı çalışır.
Çalışmayı durdurduğunda Auri onsuz devam eder ve bir kez "AD eklentisi çalışmayı durdurdu" der; komutları "Bu komutun eklentisi çalışmıyor" der.
Yeniden başlatmak için Eklentiler penceresinde Etkinleştir düğmesine basın.

Bir eklenti Auri'yi kullanmayı zorlaştırıyorsa Auri'yi `auri --disable-addons` ile başlatın.
O zaman hiçbir eklenti çalıştırılmaz ve Eklentiler penceresi "Uyarı: Auri eklentiler devre dışı bırakılarak başlatıldı" notuyla açılır; böylece sorun çıkaran eklentiyi devre dışı bırakabilir ya da kaldırabilirsiniz.
`auri addon disable KİMLİK` ve `auri addon remove KİMLİK` aynı işi bir uçbirimden, Auri çalışsa da çalışmasa da yapar.

<a id="AddOnsCommandLine"></a>

## Komut Satırındaki Eklenti Komutları

| Komut | Açıklama |
|---|---|
| `auri addon list` | Kurulu eklentileri durumlarıyla listeler. `--json` bunları JSON olarak yazdırır. |
| `auri addon info KİMLİK-YA-DA-DOSYA` | Bir eklentinin ne olduğunu ve hangi izinleri istediğini söyler: kurulu bir eklenti ya da bir dosya. Bir ad önce kurulu bir eklenti olarak alınır; bir dosyayı yoluyla (`./clock`) ya da `.auri-addon` uzantısıyla yazın. |
| `auri addon install DOSYA` | Sorduktan sonra bir eklenti kurar. `--yes` sormaz. |
| `auri addon remove KİMLİK` | Bir eklentiyi, ayarlarını ve komutlarına verdiğiniz kısayolları kaldırır. |
| `auri addon enable KİMLİK` | Bir eklentiyi etkinleştirir. |
| `auri addon disable KİMLİK` | Bir eklentiyi devre dışı bırakır. |

KİMLİK, eklentinin `auri addon list` komutunun gösterdiği kimliğidir.
Çalışan bir Auri bu komutlara hemen uyar ve komut bunu söyler.
`--config DOSYA` ile başlatılan bir Auri eklentilerini o dosyanın yanında tutar; komutlar ise her zamanki ayarlarınızın yanındaki eklentileri değiştirir ve çalışan Auri kendi eklentilerini başka yerde tutuyorsa bunu söyler.
Eklenti yazanlar için olan komutlar [Eklenti Yazmak](https://github.com/whoknowsla/Auri/blob/main/docs/developer/writing-add-ons.md) bölümündedir.

<a id="AddOnsFiles"></a>

## Eklenti Dosyaları

Eklentiler ayarlarınızın yanında, `~/.config/auri/` (ya da `$XDG_CONFIG_HOME/auri/`) klasöründe tutulur:

* `addons/KİMLİK/`: her eklenti için bir klasör; programı, belgeleri ve öteki dosyalarıyla.
* `addons-data/KİMLİK/`: bir eklentinin kendisi için tuttuğu dosyalar. Eklenti güncellendiğinde kalır, kaldırıldığında silinir.
* `addons-state.toml`: hangi eklentilerin devre dışı olduğu ve her eklentinin ayarları.

Auri eklentileri yalnızca size ait olan ve başka kimsenin yazamadığı klasörlerden çalıştırır.
Ayarlar dosyası başkalarının yazabildiği bir yerde verildiğinde, örneğin `auri --config /tmp/auri.toml`, Auri eklentisiz çalışır.
