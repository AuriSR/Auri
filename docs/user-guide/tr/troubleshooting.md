<a id="Troubleshooting"></a>

# Sorun Giderme

<a id="TroubleshootingSilent"></a>

## Auri Hiçbir Şey Söylemiyorsa

* Auri'nin çalıştığını denetleyin: bir uçbirimde `auri status`. Çalışmıyorsa `auri` ile başlatın.
* Konuşma kapatılmış olabilir. Auri+S konuşma modları arasında dolaşır: konuşma, isteğe bağlı, kapalı ve bipleme. Auri her zaman konuşma moduyla başlar.
* Program uyku kipinde olabilir; uyku kipinde Auri o program hakkında bir şey söylemez. Uyandırmak için o programda Auri+şift+S (dizüstü: Auri+şift+Z) tuşuna basın.
* Auri okuyamadığı şey hakkında bir şey söylemez: tahminde bulunmaz.
* Chrome, Edge ya da bir Electron programı gibi Chromium tabanlı ve Auri'den önce başlatılmış bir program okunamaz. Auri başlarken bunu size söyler: "... erişilebilir değil çünkü Auri'den önce başlatıldı. Kapatıp yeniden başlatın."
* Hiçbir erişilebilirlik bilgisi sunmayan bir program yalnızca pencere başlığıyla okunur. Bkz. [Erişilebilirlik Bilgisi Sunmayan Pencereler](applications.md#WindowsWithoutAccessibility).

<a id="TroubleshootingKeys"></a>

## Auri'nin Tuşları Çalışmıyorsa

* Açık bir menü, bir parola sorusu ya da bir ekran kilidi gibi başka bir program bütün klavyeyi tutarken Auri'nin tuşları Auri'ye ulaşamaz.
* İki şift tuşu ile escape birlikte acil durum tuş birleşimidir: Auri klavyeyi hemen bırakır ve "Klavye serbest bırakıldı. Auri yeniden başlatılana kadar Auri komutları kapalı" der. Odağı söylemeye devam eder. Tuşlarını geri almak için Auri'yi yeniden başlatın.
* Wayland oturumunda Auri'nin tuşları için tuş yardımcısı `auri-inputd` gerekir. Yardımcı olmadan Auri "Auri klavye komutları kullanılamıyor: tuş yardımcısı auri-inputd kurulu değil ya da çalışmıyor" der ve odağı söylemeye devam eder. Tuş yardımcısı için bkz. [Auri'yi Kurmak](installation.md#Installing). Yardımcı çalışmaya başladığı anda Auri "Auri komutları açık" der.
* Büyük harf kilidi Auri tuşuyken Auri sonlandırıldıysa büyük harf kilidi artık kilitlemeyebilir. `auri recover` bunu düzeltir; Auri de bir sonraki başlayışında bunu kendiliğinden yapar.

<a id="TroubleshootingBusLost"></a>

## Erişilebilirlik Veri Yolu Bağlantısı Koptuğunda

Auri programlar hakkındaki her şeyi erişilebilirlik veri yolu üzerinden öğrenir.
Veri yoluyla bağlantısı koparsa Auri "Erişilebilirlik bağlantısı koptu" der ve yeniden dener: önce yarım saniye sonra, ardından her seferinde daha uzun bekleyerek, en çok on saniyeye kadar.
Bu sırada kendi tuşları çalışmaya devam eder.
Yeniden bağlandığında Auri "Erişilebilirlik bağlantısı yeniden kuruldu" der ve nerede olduğunuzu söyler.

Bu genellikle veri yolundaki bir program kendisine gönderilenleri okumayı bıraktığında olur: veri yolu bu durumda birçok programın bağlantısını birden keser.
Bağlantı geri geldikten sonra Auri, veri yolunda kimlerin olduğunu durum klasöründeki (`~/.local/state/auri/`) `accessibility-bus-lost.txt` dosyasına yazar.
Bu dosya, soruna yol açan programı bulmanıza yardımcı olabilir.

Veri yolunun kendisi bütün programlar için bozulduysa onu bilgisayarı yeniden başlatmadan yeniden başlatabilirsiniz:

`systemctl --user restart at-spi-dbus-bus.service`

Auri yeni veri yoluna kendiliğinden bağlanır.
Bundan önce başlatılmış programların yeniden başlatılması gerekir.

<a id="TroubleshootingSpeech"></a>

## Konuşma Sunucusuna Ulaşılamıyorsa

Auri normalde Speech Dispatcher üzerinden konuşur.
Auri başlarken Speech Dispatcher'a ulaşılamazsa Auri, NVDA'nın eSpeak NG'ye geri dönmesi gibi kendi içindeki eSpeak NG ile konuşur ve günlük bunun nedenini yazar.
Auri yalnızca ikisi de konuşamazsa kapanır; bu durumda 4 çıkış koduyla biter.

* `auri speech-test` Speech Dispatcher üzerinden bir cümle söyler ve bunun çalışıp çalışmadığını size bildirir.
* Auri+kontrol+S ile [başka bir sentezleyici seçebilirsiniz](speech.md#SelectSynthesizer), örneğin konuşma sunucusu gerektirmeyen, Auri'nin içindeki eSpeak NG'yi.
* Başlatılamayan bir sentezleyici seçerseniz önceki sentezleyici konuşmaya devam eder ve "eSpeak NG Sentezleyicisi yüklenemiyor." (ya da başlatılamayanın adıyla) der.

<a id="DebugMode"></a>

## Hata Ayıklama Modu

Bir şey tekrar tekrar ters gittiğinde hata ayıklama modu Auri'nin neler yaptığını kaydeder; böylece siz ya da size yardım eden biri nedenini bulabilir.

1. Auri+Q tuşlarına basın, "Hata ayıklama modunda yeniden başlat" seçeneğini seçin ve enter tuşuna basın. Bir uçbirimde `auri restart --debug` komutu da aynısını yapar.
2. Auri yeniden başlar, "Hata ayıklama modu" der ve dosyanın nerede olduğunu söyler.
3. Ters giden şeyi yapın.
4. Auri+Q tuşlarına basın, "Yeniden başlat" seçeneğini seçin ve enter tuşuna basın. Auri normal haline döner ve dosya tamamlanmış olur.

Dosyanın adı `auri-debug.log`. `~/.local/state/auri/` klasöründe ya da Genel ayarlardaki [Hata ayıklama günlüğünün klasörü](settings.md#general.debug_log_folder) seçeneğinde belirlediğiniz klasördedir. Auri dosyayı oraya kaydedemezse `~/.local/state/auri/` klasörünü kullanır ve başlarken bunu söyler. Bir önceki seferin dosyası `auri-debug.old.log` adıyla saklanır.

Dosyada programlardan hangi olayların geldiği, hangi komutların çalıştığı, odakta ne tür bir nesnenin olduğu, Auri'nin ne zaman konuştuğu ve neden sustuğu yazar. Ekranınızdaki metin, Auri'nin söyledikleri ve yazdıklarınız dosyada yer almaz. Kullandığınız programların adları ve hangi ayarları değiştirdiğiniz ise yazar, ama onlara verdiğiniz değerler yazmaz.

Oturum açma ekranında hata ayıklama modu yoktur.

<a id="TroubleshootingLogs"></a>

## Günlükler

Auri günlüğünü standart hataya yazar.
Varsayılan olarak yalnızca uyarıları ve hataları yazar; `--log-level info` ya da `--log-level debug` daha fazlasını yazar.

* Auri systemd kullanıcı birimiyle başlatıldıysa (bkz. [Oturum Açtıktan Sonra Auri'yi Başlatmak](installation.md#StartAfterSignIn)) günlük journal'a gider: `journalctl --user -u auri.service`.
* Bir uçbirimden başlatıldıysa günlük uçbirimde görünür. Yeni bir Auri çalışanın yerini aldığından, günlüğü bir dosyada tutmak için istediğiniz zaman bir uçbirimden yeni bir Auri başlatabilirsiniz; örneğin `auri --log-level debug 2> ~/auri.log`.

<a id="TroubleshootingFiles"></a>

## Dosyaların Yeri

Auri'nin ayarları `~/.config/auri/` (ya da `$XDG_CONFIG_HOME/auri/`) klasöründedir:

* `config.toml`: ayarlarınız. Yalnızca varsayılanlardan farklı olanları tutar ve elle düzenlenebilir.
* `keymap.toml`: değiştirdiğiniz kısayollar.
* `profiles/` ve `profile-triggers.toml`: [konfigürasyon profilleriniz](configuration-profiles.md#ProfilesFiles).
* `dictionaries/` ve `symbols-DİL.dic`: konuşma sözlükleriniz ve sembolleriniz.
* `translations/`: üzerinde çalıştığınız bir [Auri çevirisi](https://github.com/whoknowsla/Auri/blob/main/docs/developer/translating.md).
* `addons/` ve `addons-state.toml`: [eklentileriniz](add-ons.md#AddOnsFiles) ve ayarları.

Auri'nin bir çalışmadan ötekine hatırladıkları `~/.local/state/auri/` (ya da `$XDG_STATE_HOME/auri/`) klasöründedir:

* `config.last-good.toml`: hiçbir sorun olmadan okunan son yapılandırma dosyasının bir kopyası.
* `accessibility-bus-lost.txt`: bağlantı en son koptuğunda veri yolunda kimlerin olduğu.
* `remote/`: Uzaktan Erişim'in son bağlantısı, güvenilen parmak izleri ve burada barındırılan sunucunun sertifikası.

`auri config path` yapılandırma dosyasının nerede olduğunu yazdırır.

<a id="TroubleshootingConfig"></a>

## Yapılandırma Dosyasındaki Sorunlar

Yapılandırma dosyasındaki hiçbir şey Auri'nin başlamasını ve konuşmasını engelleyemez.
Yanlış bir değer yalnızca kendi ayarını etkiler, o ayar varsayılan değerini alır ve Auri başlarken bir kez şunu söyler: "Yapılandırma dosyasında 2 sorun var. Dinlemek için auri config check komutunu çalıştırın".
Ardından `auri config check` her sorunu söyler.
Hiç okunamayan bir dosya silinmez; adı `config.toml.broken-` ve ardından saat olacak biçimde değiştirilir ve varsayılanlar kullanılır.

<a id="ExitCodes"></a>

## Çıkış Kodları

Auri'nin kendisi kapandığında çıkış kodu nedenini söyler:

| Kod | Anlamı |
|---|---|
| 0 | Auri normal biçimde kapandı. |
| 2 | Yanlış bir seçenek verildi ya da Auri root olarak başlatıldı. |
| 3 | Auri zaten çalışıyor ve çalışan durdurulamadı. |
| 4 | Hiçbir şey konuşamıyor: ne Speech Dispatcher ne eSpeak NG. |
| 5 | Erişilebilirlik veri yoluna ulaşılamıyor. |
| 6 | Orca çalışıyor. Yine de başlatmak için `--alongside` kullanın. |

Çalışan Auri ile konuşan komutlar şu kodlarla biter:

| Kod | Anlamı |
|---|---|
| 0 | Yapıldı. |
| 1 | Başarısız oldu. |
| 2 | Yanlış bir seçenek ya da bilinmeyen bir komut. |
| 8 | Auri çalışmıyor. |
| 9 | İzin verilmiyor: Auri'yi daha yüksek bir `--automation` düzeyiyle başlatın. |
| 10 | Zaman aşımı. |
| 11 | Auri meşgul, yanıt vermiyor ya da bunu sunmuyor. |

<a id="ResettingConfiguration"></a>

## Konfigürasyonu Sıfırlamak

* Auri'yi ayarlarınız olmadan denemek için onu [varsayılan ayarlarla başlatın](command-line.md#SafeMode). Hiçbir şey değişmez.
* Her ayarı varsayılanına döndürmek için Auri menüsünde "Fabrika ayarlarına dön" öğesini seçin ve Evet yanıtını verin. Auri "Fabrika ayarlarına dönüldü" der. Bu, bütün konfigürasyon profillerini de devre dışı bırakır; ama profillerinizi ve kısayollarınızı korur.
* Kısayollarınızı geri almak için Girdi Hareketleri iletişim kutusundaki "Fabrika ayarlarına sıfırla" düğmesini kullanın.
* Tamamen baştan başlamak için Auri'yi durdurun ve `~/.config/auri/` klasörünü başka bir yere taşıyın. Auri varsayılanlarla başlar; saklamak istediklerinizi geri kopyalayabilirsiniz.
