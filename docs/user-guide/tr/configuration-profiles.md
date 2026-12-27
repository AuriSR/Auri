<a id="ConfigurationProfiles"></a>

# Konfigürasyon Profilleri

Bazen farklı durumlarda farklı ayarlar istersiniz: bir programda daha yavaş bir ses, düzelti yaparken daha çok biçim bilgisi.
Konfigürasyon profilleri bunu NVDA'daki gibi yapmanızı sağlar.

Bir profil yalnızca onu düzenlerken değiştirdiğiniz ayarları tutar.
Geri kalan her şey normal konfigürasyonunuzdan gelir.
Bir profil elle ya da bir tetikleyiciyle etkinleştirilebilir: belirli bir programa geçtiğinizde ya da tümünü oku okurken.

Çoğu ayar bir profilde farklı olabilir.
Şunlar her zaman normal konfigürasyondan alınır: Genel, Uzaktan erişim ve Auri Ajanı kategorileri, Ekran Perdesi ayarları, konuşma görüntüleyicinin Auri başlarken açılıp açılmayacağı ve Klavye ve Fare kategorisinde Auri tuşları ile Auri'nin tuşları hiç alıp almayacağı.

<a id="ProfilesDialog"></a>

## Konfigürasyon Profilleri İletişim Kutusu

Bu iletişim kutusunu Auri+kontrol+P ile ya da [Auri menüsündeki](getting-started.md#AuriMenu) "Konfigürasyon profilleri..." ile açın.

Listede "(normal konfigürasyon)" ve profilleriniz bulunur.
Etkin olan her profilin ardından Auri profilin nasıl etkin olduğunu söyler: "İş (düzenleniyor, manuel)", "Gedit (tetiklendi)".
İletişim kutusu açıldığında düzenlemekte olduğunuz profil seçilidir.

* Manuel etkinleştir, etkin bir profil için Manuel devre dışı bırak: aşağıya bakın. Listede enter tuşu da aynı işi yapar. Ardından iletişim kutusu kapanır.
* Yeni: bir profil oluşturur.
* Yeniden Adlandır ya da F2: seçili profili yeniden adlandırır.
* Sil ya da delete tuşu: sorduktan sonra seçili profili siler.
* Tetikleyiciler...: Profil Tetikleyicileri iletişim kutusunu açar.
* Tüm tetikleyicileri geçici olarak devre dışı bırak: bir onay kutusu.
* Kapat ya da escape.

Listede uygulama tuşu ya da şift+F10 aynı eylemleri içeren bir bağlam menüsü açar.

<a id="ProfilesCreating"></a>

## Profil Oluşturmak

Yeni düğmesine basın.
Yeni Profil iletişim kutusunda adı "Profil adı:" alanına yazın ve "Bu profili şunun için kullan:" altında şunlardan birini seçin:

* Manuel etkinleştirme: profili kendiniz etkinleştirirsiniz.
* Aktif uygulama: profil, geldiğiniz programdayken etkindir; örneğin "Aktif uygulama (gedit)".
* Tümünü oku: profil, tümünü oku okurken etkindir.

Bir ad yazmadıysanız bir tetikleyici seçmek adı sizin için doldurur.
Tetikleyicinin zaten bir profili varsa Auri, tetikleyicinin yeni profile taşınacağı konusunda sizi uyarır.
Manuel etkinleştirilen bir profil için Auri, düzenleyebilmeniz için profili şimdi etkinleştirmek isteyip istemediğinizi sorar.

<a id="ProfilesManual"></a>

## Manuel Etkinleştirme

Bir profil seçin ve Manuel etkinleştir düğmesine basın.
Profilin ayarları artık tetiklenen profillerin üstünde geçerlidir ve değiştirdiğiniz her ayar bu profile kaydedilir.
Profilin tutmadığı ayarlar yine tetiklenen profillerden ve normal konfigürasyondan gelir.
Geri dönmek için profili yeniden seçin ve Manuel devre dışı bırak düğmesine basın.
Aynı anda yalnızca bir profil elle etkinleştirilebilir.

<a id="ProfilesTriggers"></a>

## Tetikleyiciler

Tetikleyiciler... düğmesi Profil Tetikleyicileri iletişim kutusunu açar.
Listesinde tetikleyiciler bulunur: geçerli program, profili olan programlar ve tümünü oku.
Bir tetikleyici seçin, ardından Profil listesinden onun profilini seçin; profil istemiyorsanız "(normal konfigürasyon)" seçin.

* Bir programın profili, Auri o programda bir şey söylemeden önce geçerli olur. Programlar erişilebilirlik veri yolunda verdikleri adla tanınır.
* Tümünü oku profili her türlü tümünü okuma için geçerlidir: düzenleme imlecinin, tarama kipinin, yüklenen bir sayfanın, bir tablonun satırının ya da sütununun ve Auri İmlecinin tümünü okuması. Tümünü okuma nasıl biterse bitsin profil de onunla biter.

Tetiklenen birkaç profil aynı anda etkin olabilir; en son tetiklenen geçerli olur.
Profiller değişirken Auri bir şey söylemez.

Ayarlar gibi Auri'nin kendi pencerelerinden biri odaktayken tetikleyiciler bekler: geldiğiniz programın profili geçerli kalır ve düzenlediğiniz profil odur.

<a id="ProfilesEditing"></a>

## Profil Düzenlemek

Değiştirdiğiniz her ayar en üstteki profile kaydedilir:

* varsa elle etkinleştirdiğiniz profil;
* yoksa en son tetiklenen profil;
* o da yoksa normal konfigürasyon.

Ayarlar penceresinin başlığı düzenlediğiniz profili söyler; örneğin "Auri Ayarları: Konuşma (Gedit)" ya da "(normal konfigürasyon)".
Başka bir kategori seçtiğinizde profil değişmişse Auri "Gedit profili düzenleniyor" der.
Konuşma ayarları halkası gibi komutlarla yapılan değişiklikler de aynı profile gider.

Her değişiklik hemen kaydedilir.
NVDA'dan farklı olarak "Konfigürasyonu kaydet" ve "Kaydedilmiş konfigürasyona dön" yoktur.

Tümünü oku profilini düzenlemek için önce onu elle etkinleştirin.

<a id="ProfilesDisablingTriggers"></a>

## Tetikleyicileri Geçici Olarak Devre Dışı Bırakmak

Örneğin normal konfigürasyonunuzu düzenlerken tetiklenen profillerin devreye girmesini durdurmak için Konfigürasyon Profilleri iletişim kutusundaki "Tüm tetikleyicileri geçici olarak devre dışı bırak" onay kutusunu işaretleyin.
Bu, Auri yeniden başlatılana kadar sürer.

<a id="ProfilesCommands"></a>

## Profil Komutları

| Ad | Tuş | Açıklama |
|---|---|---|
| Konfigürasyon profilleri | Auri+kontrol+P | Konfigürasyon Profilleri iletişim kutusunu gösterir. |
| Tüm tetikleyicileri geçici olarak devre dışı bırak | yok | Tetikleyicileri kapatır ve açar: "Konfigürasyon Profilleri tetikleyicisi devre dışı". |
| Geçerli konfigürasyon profilinin adını bildir | yok | Hangi profilin etkin olduğunu söyler: "Gedit konfigürasyon profili etkin", "normal konfigürasyon profili etkin". |

Her profilin, Girdi Hareketleri iletişim kutusunun Konfigürasyon profilleri kategorisinde kendi komutu da vardır: "İş konfigürasyon profilini Etkinleştirir veya devre dışı bırakır".
O profili her yerden açıp kapatmak için komuta bir tuş atayın: "İş profili etkin", "İş profili devre dışı".
Profili yeniden adlandırdığınızda tuş profille kalır; profili sildiğinizde tuş da kaldırılır.

<a id="ProfilesFiles"></a>

## Profil Dosyaları

Profiller yapılandırma dosyasının yanında tutulur: her profil `~/.config/auri/profiles/` klasöründe kendi dosyasında, tetikleyiciler ise `~/.config/auri/profile-triggers.toml` dosyasında.
Auri menüsündeki "Fabrika ayarlarına dön" bütün profilleri devre dışı da bırakır, ama onları silmez.
Auri [varsayılan ayarlarla başlatıldığında](command-line.md#SafeMode) hiçbir profil okunmaz.
