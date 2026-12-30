<a id="CommandLine"></a>

# Komut Satırı ve Otomasyon

Auri, `auri` programıdır.
Ardına bir şey yazılmadan çalıştırıldığında ekran okuyucuyu başlatır.
Ardına bir komut yazıldığında çalışan Auri ile konuşur ya da bir işi kendi başına yapar.
`auri --help` komutları listeler, `auri KOMUT --help` de birini açıklar.

<a id="CommandLineStarting"></a>

## Auri'yi Başlatmak

`auri` ve `auri run` ikisi de Auri'yi geçerli oturumda başlatır.
Auri zaten çalışıyorsa, yeni bir NVDA'nın yaptığı gibi yenisi onun yerini alır.

Auri root olarak başlamayı ve oturumda Orca çalışırken başlamayı reddeder.
Önce Orca'yı durdurun ya da ikisini birlikte çalıştırmak için Auri'yi `--alongside` ile başlatın.

<a id="CommandLineOptions"></a>

## Başlatma Seçenekleri

Bu seçenekler `auri` ya da `auri run` sözcüğünden sonra yazılır.
Bir seçeneğin karşılığı olan bir ayar varsa, siz o ayarı değiştirene kadar seçenek yapılandırma dosyasından önce gelir.

| Seçenek | Açıklama |
|---|---|
| `--config DOSYA` | Her zamanki yerine bu yapılandırma dosyasını okur. |
| `--safe-mode` | Varsayılan ayarlar ve kısayollarla başlar: hiçbir dosya okunmaz ve hiçbir şey kaydedilmez. |
| `--secure` | [Güvenli modda](applications.md#SecureMode) başlar. |
| `--disable-addons` | Hiçbir [eklentiyi](add-ons.md#AddOnsProblems) çalıştırmaz. Eklentiler kurulu kalır; devre dışı bırakılabilir ya da kaldırılabilir. |
| `--speech-module AD` | Speech Dispatcher'ın çıkış modülü. |
| `--speech-language KOD` | Konuşma dili, örneğin `tr` ya da `en`. |
| `--speech-rate N` | Konuşma hızı, -100 ile 100 arası. |
| `--no-autospawn` | Speech Dispatcher çalışmıyorsa onu başlatmaz. |
| `--auri-key TUŞ` | Auri tuşu: `insert`, `kp-insert` ya da `capslock`. Birden çok kez verilebilir. |
| `--layout AD` | Klavye düzeni: `desktop` (masa üstü) ya da `laptop` (dizüstü). |
| `--echo NE` | Yazarken seslendirme: `characters`, `words`, `both` ya da `none`. |
| `--no-keyboard` | Hiçbir tuşu almaz: Auri odağı söyler, ama komutları çalışmaz. |
| `--quiet-lifecycle` | "Auri hazır" ve "Auri kapanıyor" demez. |
| `--no-interface` | Auri'nin pencerelerini Auri ile birlikte başlatmaz; pencereler ilk gerektiklerinde başlar. |
| `--alongside` | Orca çalışırken de başlar. |
| `--remote-link-file DOSYA` | Başlarken DOSYA içindeki bağlantıyla bir [Uzaktan Erişim](remote-access.md#RemoteAccessLinkFile) oturumuna katılır. |
| `--automation DÜZEY` | Diğer programların Auri ile neler yapabileceği: `off`, `observe` ya da `control`. Bkz. [aşağısı](#ControlSocket). |
| `--debug-logging` | [Hata ayıklama modu](troubleshooting.md#DebugMode): Auri'nin yaptıklarını `auri-debug.log` dosyasına yazar. |
| `--log-level DÜZEY` | Auri'nin günlüğe ne kadar yazacağı: `error`, `warn` (varsayılan), `info`, `debug` ya da `trace`. |
| `--transcript DOSYA` | Auri'nin sunduklarını ve söylememeye karar verdiklerini DOSYA'ya yazar. |

<a id="SafeMode"></a>

## Varsayılan Ayarlarla Başlatmak

Ayarlarınız Auri'yi kullanmayı zorlaştırıyorsa Auri'yi `auri --safe-mode` ile başlatın.
Auri bu durumda varsayılan ayarlar ve varsayılan kısayollarla başlar; hiçbir yapılandırma dosyasını, profili ya da sözlüğü okumaz ve değiştirdiğiniz hiçbir şeyi kaydetmez.
Dosyalarınız olduğu gibi kalır.
Ayarlarınıza dönmek için Auri'yi yeniden normal biçimde başlatın.

<a id="CommandLineSubcommands"></a>

## Çalışan Auri İçin Komutlar

| Komut | Açıklama |
|---|---|
| `auri status` | Auri'nin çalışıp çalışmadığını, ne zamandır çalıştığını, hangi konuşmayı kullandığını, tuşlarının çalışıp çalışmadığını ve etkin programı söyler. |
| `auri quit` | Auri'yi sormadan durdurur. |
| `auri restart` | Auri'yi durdurur ve daha önce başlatıldığı gibi yeniden başlatır. `--debug` ile [hata ayıklama modunda](troubleshooting.md#DebugMode) başlatır. |
| `auri menu` | Auri menüsünü açar. |
| `auri settings` | Ayarları açar. |
| `auri shortcuts` | Girdi Hareketleri iletişim kutusunu açar. |
| `auri version` | Bu programın ve çalışan Auri'nin sürümünü söyler. |
| `auri automation status` | Programların çalışan Auri ile neler yapabileceğini söyler. |
| `auri command list` | Her komutu adı ve açıklamasıyla listeler. |
| `auri command describe KİMLİK` | Bir komutu açıklar. |
| `auri command run KİMLİK` | Bir komutu tuşuna basılmış gibi çalıştırır ve Auri'nin söylediklerini yazdırır. İki kez basmak için `--repeat 2` ekleyin. `--automation control` gerektirir. |
| `auri output` | Auri'nin söylediklerini her satır numarasıyla yazdırır. `--follow` Auri konuştukça yazdırmaya devam eder. `--automation observe` ya da `control` gerektirir. |
| `auri wait settled` | Auri her şeyi işleyip bir süre sessiz kalana kadar bekler. `--speech-finished` konuşmanın bitmesini de bekler. |

Çoğu, Auri'nin yanıtını JSON olarak yazdırmak için `--json` alır.
Çıktıları bir ekran okuyucuyla kolayca okunan düz satırlardır.

<a id="CommandLineConfig"></a>

## Yapılandırma Komutları

Bunlar çalışan bir Auri gerektirmez ve hiçbir dosyayı değiştirmez.

| Komut | Açıklama |
|---|---|
| `auri config path` | Yapılandırma dosyasının nerede olduğunu yazdırır. |
| `auri config check` | Yapılandırma dosyasındaki, kısayol dosyasındaki ve kendi çevirinizdeki her sorunu söyler. Sorun varsa 1 çıkış koduyla biter. |
| `auri config show` | Her ayarı, değerini ve dosyadan gelip gelmediğini yazdırır. |
| `auri config default` | Her ayarın varsayılan değerde olduğu, her birinin açıklamasıyla birlikte eksiksiz bir yapılandırma dosyası yazdırır. |

<a id="CommandLineOther"></a>

## Diğer Komutlar

| Komut | Açıklama |
|---|---|
| `auri speech-test` | Speech Dispatcher üzerinden bir cümle söyler ve bunun ne kadar sürdüğünü bildirir. Ekran okuyucuyu başlatmaz. |
| `auri sound-test` | Auri'nin seslerini art arda çalar. |
| `auri update check` | Auri'nin daha yeni bir sürümü olup olmadığını söyler. Bkz. [Auri'yi Güncellemek](installation.md#Updating). |
| `auri update install` | En yeni sürümü kurar; henüz indirilmediyse önce indirir. |
| `auri update download` | Onu yalnızca indirir. |
| `auri recover` | Düzgün kapanmayan bir Auri'nin klavyede bıraktığı bir değişikliği geri alır; örneğin artık kilitlemeyen büyük harf kilidini. |
| `auri wine setup [ÖNEK]`, `auri wine unsetup [ÖNEK]` | Auri'nin yardımcısını bir Wine önekine koyar ya da oradan kaldırır. Bkz. [Wine Altında Windows Programları](applications.md#Wine). |
| `auri wine list` | Bottles, Steam, Lutris ve Heroic'inkiler de içinde olmak üzere, var olan Wine öneklerini listeler. Bkz. [Wine Önekleri Penceresi](applications.md#WinePrefixes). |
| `auri wine run KOMUT` | Steam'den bir oyun gibi bir komutu, Wine altında çalıştırdığı şey Auri'yi bulacak biçimde çalıştırır. |
| `auri java status` | Çalışan Java programlarını listeler ve her biri için Auri'nin onu okuyup okumadığını söyler. Bkz. [Java Programları](applications.md#Java). |
| `auri java run KOMUT` | Bir komutu, başlattığı Java programlarının içinde Auri'nin yardımcısı baştan itibaren olacak biçimde çalıştırır. |
| `auri java attach PID` | Auri'nin yardımcısını o süreç numaralı Java programının içine hemen koyar. |
| `auri addon ...` | [Eklentileri](add-ons.md#AddOnsCommandLine) kurar, listeler ve kaldırır, eklenti yazmaya yarar: bkz. [Eklenti Yazmak](https://github.com/whoknowsla/Auri/blob/main/docs/developer/writing-add-ons.md). |
| `auri desktop register`, `auri desktop unregister` | MATE'te: Auri'yi masaüstünün oturum açarken başlayan ekran okuyucusu yapar ya da Orca'yı geri koyar. |
| `auri login-screen status` | Oturum açma ekranının Auri'yi başlatıp başlatmadığını söyler. |
| `auri login-screen enable`, `disable`, `copy-settings DOSYA` | Yönetici olarak: oturum açma ekranının Auri'yi başlatmasını sağlar, başlatmayı bıraktırır ya da DOSYA'daki ayarları kullanmasını sağlar. Bkz. [Oturum Açma Ekranı](installation.md#LoginScreen). |

<a id="ControlSocket"></a>

## Otomasyon ve Denetim Soketi

Çalışan Auri, yalnızca sizin kullanıcınızın kullanabildiği bir soketi dinler: `$XDG_RUNTIME_DIR/auri/control.sock`.
Yukarıdaki komutlar bu soketi kullanır; kendi programlarınız ve betikleriniz de kullanabilir.
Sokete ağdan erişilemez.

Bir programın neler yapabileceği, Auri'yi başlatırken `--automation` ile seçilir:

| Düzey | Çalıştırdığınız programlar şunları yapabilir |
|---|---|
| `off` (varsayılan) | Auri'nin çalışıp çalışmadığını ve sürümünü sormak, komutlarını listelemek, menüsünü ve pencerelerini açmak, onu durdurmak |
| `observe` | ayrıca Auri'nin söylediklerini okumak ve onu beklemek |
| `control` | ayrıca Auri'nin herhangi bir komutunu çalıştırmak |

`observe` ya da `control` seçiliyse Auri başlarken bunu bir kez söyler.
Düzey, Auri durana kadar kullanıcınızın her programı için geçerlidir; bu yüzden gerekmedikçe kapalı bırakın.
Hiçbir düzeyde bir program ayarları ya da kısayolları doğrudan değiştiremez: bu, Auri'nin kendi pencerelerine bırakılmıştır. Ancak `control` ile bir program herhangi bir komutu çalıştırabilir ve bazı komutlar, tuşları gibi, bir ayarı değiştirir.

<a id="EnvironmentVariables"></a>

## Ortam Değişkenleri

| Değişken | Etkisi |
|---|---|
| `AURI_BRAILLE=off` | Auri BRLTTY'nin ekranına karışmaz. |
| `AURI_WINE=off` | Auri Wine altındaki Windows programlarına karışmaz. |
| `AURI_JAVA=off` | Auri Java programlarına karışmaz. `AURI_JAVA=started` ile yalnızca `auri java run` ile başlatılanları okur. |
| `AURI_ORCA_SERVICE=off` | Auri Orca için yazılmış programlara yanıt vermez. |
| `AURI_SESSION_TYPE` | `x11` ya da `wayland`: Auri yanlış tahmin ederse oturumun türü. |
| `BRLAPI_HOST`, `BRLAPI_AUTH` | Her BRLTTY programında olduğu gibi BRLTTY'nin nerede olduğu ve anahtar dosyası. |
| `LOUIS_TABLE_PATH` | Ek liblouis braille tablolarının bulunduğu yer. |
