<a id="Installing"></a>

# Auri'yi Kurmak ve Başlatmak

<a id="InstallingCommand"></a>

## Tek Komutla Kurmak

Bir uçbirim açın, şu satırı yazın ya da yapıştırın ve enter'a basın:

```sh
curl -fsSL https://github.com/whoknowsla/Auri/releases/latest/download/install.sh | sh
```

Debian 13, Ubuntu 24.04, Fedora 40, openSUSE Leap 16 ve Arch Linux ile bunların daha yeni sürümlerinde, x86_64 ve aarch64 işlemcilerde çalışır.

Kurucu:

* en yeni Auri'yi indirir ve indirdiğinin yayımlananla aynı olduğunu denetler;
* Auri'nin gerek duyduğu ama sizde olmayan paketleri söyler ve onları `sudo` ile kurmadan önce sorar;
* Auri'yi yalnızca sizin için, ev klasörünüzde `~/.local` altına kurar;
* oturumunuzun Wayland mı X11 mi olduğunu bulur ve söyler;
* bir Wayland oturumunda, onsuz Auri'nin tuşlarının orada çalışmadığı [tuş yardımcısını](#KeyHelper) ve pano için wl-clipboard'u kurar. Bunun için parolanız gerekir. Bir X11 oturumunda başka bir şey gerekmez;
* Auri'nin nasıl başlatılacağını söyler.

Hiçbir şeyi başlatmaz ve hiçbir ayarınızı değiştirmez. Söylediği her şey, satır satır gelen düz metindir; Orca ile izleyebilirsiniz. Bir soruda evet için y, hayır için n yazıp enter'a basın.

Yeni bir sürüm çıktığında Auri size bildirir: bkz. [Auri'yi Güncellemek](#Updating). Aynı satırı yeniden çalıştırmak da Auri'yi günceller. Bir seçenek vermek için satırın sonuna `sh` yerine `sh -s --` ve seçeneği yazın. Seçenekler şunlardır:

* `--uninstall` Auri'yi kaldırır. Ayarlarınız `~/.config/auri` klasöründe kalır.
* `--yes` kurucunun soracağı her şeyi sormadan yapar.
* `--key-helper` şu an Wayland oturumunda olmasanız da tuş yardımcısını kurar, kapatılmışsa yeniden açar. `--no-key-helper` onu kurmaz.
* `--version` ve bir numara, en yenisi yerine o sürümü kurar.
* `--help` öbür seçenekleri sıralar.

Örneğin bu satır Auri'yi kaldırır:

```sh
curl -fsSL https://github.com/whoknowsla/Auri/releases/latest/download/install.sh | sh -s -- --uninstall
```

Ev klasörünüzdeki bir Auri [oturum açma ekranını](#LoginScreen) okuyamaz. Auri'yi bilgisayarın bütün kullanıcıları için `/usr/local` altına kurmak isterseniz satırı `sh` yerine `sudo sh` ile bitirin.

<a id="InstallingPackage"></a>

## Paketle Kurmak

Auri'nin her sürümü [Releases](https://github.com/whoknowsla/Auri/releases/latest) sayfasında paketler olarak da yayımlanır. Sisteminize ve işlemcinize uygun olanı indirin, sonra onu bulunduğu klasörden kurun. Auri'nin gerek duyduklarını paket yöneticisi kurar. Bu komutlarda indirdiğiniz dosyaların adlarını yazın:

* Debian ve Ubuntu: `sudo apt install ./auri_1.0.0_amd64.deb`
* Fedora: `sudo dnf install ./auri-1.0.0-1.x86_64.rpm`
* openSUSE: `sudo zypper install --allow-unsigned-rpm ./auri-1.0.0-1.x86_64.rpm`
* Arch Linux: `sudo pacman -U ./auri-1.0.0-1-x86_64.pkg.tar.zst`

Bir Wayland oturumu için `auri-inputd` paketini de aynı yolla kurun ve onu [aşağıdaki gibi](#KeyHelper) açın. Bu paketlerden birinden kurulan Auri de [kendini günceller](#Updating).

Paketi kurmak hiçbir şeyi başlatmaz ve hiçbir şeyi etkinleştirmez. `auri` ve `auri-ui` programlarını, uygulamalar menünüzün Erişilebilirlik grubunda bir "Auri" ögesini ve systemd'nin Auri'yi sizin için başlatabileceği bir hizmeti yerine koyar.

<a id="Updating"></a>

## Auri'yi Güncellemek

Auri günde bir kez yeni bir sürüm olup olmadığına bakar. Varsa hangi sürüm olduğunu söyleyen bir pencere açılır. Klavye, o sürümdeki yenilikleri her satırda bir tane olacak şekilde sıralayan bir metnin üzerindedir; böylece ne kuracağınızı bilirsiniz. Metni ok tuşlarıyla okuyun. Yenilikler İngilizcedir. Bir sürümü atladıysanız onun yenilikleri de oradadır. Ardından Tab tuşuyla şu düğmelere geçin:

* "Güncellemeyi indir" onu indirir. Auri ne kadarının indiğini söyler. Ardından kurmak için "Şimdi güncelle", sonra kurmak için "Güncellemeyi ertele" düğmesini seçin.
* "Daha sonra hatırlat" pencereyi kapatır. Auri bir gün sonra yeniden bildirir.
* "Kapat" da pencereyi kapatır; Auri bu sürümü bir daha kendiliğinden bildirmez.

Yeni bir sürüm olup olmadığına istediğiniz zaman kendiniz de bakabilirsiniz: Auri menüsünü açın, Yardım'a girin ve "Güncelleme kontrolü..." ögesini seçin.

Ertelediğiniz güncelleme kaybolmaz. Kurmak için Auri menüsünde "Bekleyen güncellemeyi kur" ögesini seçin. Auri başlarken de onu bildirir.

Güncelleme kurulurken bir pencere beklemenizi ister. Auri bilgisayarın bütün kullanıcıları için ya da paket olarak kuruluysa masaüstü önce yönetici parolasını sorar. Kurulum bitince yeni Auri kendiliğinden başlar ve "Auri hazır" der. Ayarlarınız olduğu gibi kalır.

Auri ana klasörünüzde kuruluysa ve kurucu [tuş yardımcısını](#KeyHelper) da kurduysa parola onu güncellemek için sorulur. Parola verilmezse, eski tuş yardımcısı yeni Auri ile çalıştığı sürece Auri'nin kendisi yine güncellenir. Çalışmıyorsa Auri bunu söyler ve hiçbir şey değiştirilmez.

Auri'yi bir uçbirimden de güncelleyebilirsiniz, örneğin pencereleri açılmadığında. `auri update check` yeni bir sürüm olup olmadığını ve yeniliklerini söyler, `auri update install` onu indirip kurar. Ardından `auri restart` komutunu çalıştırın.

Bilmenizde yarar var:

* Auri yeni sürümlere bakmak için sürümlerinin bulunduğu GitHub'a sorar. Sizin ya da bilgisayarınızın hakkında bir şey göndermez. Bunu kapatmak için Genel ayarlardaki [Otomatik güncelleme kontrolü](settings.md#update.auto_check) onay kutusunun işaretini kaldırın. Auri'nin başlarken ertelediğiniz güncellemeyi bildirip bildirmeyeceğini de ondan sonraki [Auri başladığında bekleyen güncelleme varsa bildir](settings.md#update.startup_notification) ayarı belirler.
* Auri, bir şey kurmadan önce indirileni sürümle birlikte yayımlanan sağlama toplamıyla karşılaştırır.
* Kaynağından derlediğiniz ya da dağıtımınızın paketinden kurduğunuz Auri kendini güncellemez; bu ögeler ve ayarlar onda bulunmaz. Fedora Silverblue gibi bir bütün olarak güncellenen sistemlerdeki paketler için de bu böyledir. Orada Auri'yi nasıl kurduysanız öyle güncelleyin.
* Size uzaktan erişimle yardım ediliyorsa Auri önce uyarır: bağlantı güncellemeyle birlikte kesilebilir.

<a id="Requirements"></a>

## Auri'nin Kullandıkları

Auri'ye GTK 4.14 ya da daha yenisi, masaüstünün erişilebilirlik veri yolu (at-spi2-core), ALSA, libxkbcommon, eSpeak NG ve masaüstünün konuşma sunucusu olan Speech Dispatcher gerekir. Bunları kurucu ve paketler sağlar.

Şunlar, kurarsanız Auri'ye bir şey katar:

* BRLTTY ve liblouis'in tabloları, Braille ekranlar için;
* Tesseract ve dillerinizin verileri, [içerik tanıma](content-recognition.md#ContentRecognition) için;
* wl-clipboard, bir Wayland oturumunda pano için;
* Wine, Windows programları için.

<a id="InstallingForYourself"></a>

## Kaynaktan Kurmak

Auri'yi kaynağından derlediyseniz `packaging/install.sh --build`, derlediğinizi kurucunun kurduğu yere kurar. Nasıl derleneceğini [geliştirici rehberi](../../developer/getting-started.md) anlatır (İngilizce).

<a id="KeyHelper"></a>

## Wayland için Tuş Yardımcısı

Bir Wayland oturumunda Auri'nin tuşları tuş yardımcısı `auri-inputd` üzerinden gelir. Ona yalnızca Wayland oturumunda ihtiyacınız vardır. Kurucu onu orada kurar ve açar. Auri'yi paketle kurduysanız `auri-inputd` paketini de kurun ve bir kez `sudo systemctl enable --now auri-inputd.service` ile açın. Kaynaktan derlediyseniz `sudo scripts/install-auri-inputd.sh` onu kurar ve başlatır.

Tuş yardımcısı hakkında bilmeniz gerekenler:

* Hiçbir zaman root olarak çalışmaz. Yalnızca oturumu önde olan kullanıcının ekran okuyucusuna hizmet eder.
* Hiçbir tuşu saklamaz ve kaydetmez.
* Klavye bir gün yanıt vermez olursa iki şift tuşunu basılı tutup escape tuşuna basın. Yardımcı, Auri ne yapıyor olursa olsun bütün klavyeleri hemen bırakır.
* Auri'nin tuşları çalışmadığında Auri nedenini söyler. Yardımcı yoksa "Auri klavye komutları kullanılamıyor: tuş yardımcısı auri-inputd kurulu değil ya da çalışmıyor" der. Yardımcı başlayınca Auri "Auri komutları açık" der ve tuşları çalışır.
* İki şift tuşu ve escape ile klavyeyi geri aldığınızda Auri komutları kapalı kalır. Yeniden açmak için Alt+F2 tuşlarına basın, `auri` yazın ve enter tuşuna basın.
* Auri komutları klavyelerinizden birinde çalışmıyorsa Auri bunu klavyenin adıyla bir kez söyler. Klavye aynı zamanda bir işaretleme aygıtıysa ya da onu başka bir program tutuyorsa böyle olur.
* Tuş yardımcısı, Auri için fare imlecini de hareket ettirir ve tıklar.
* Flatpak ya da Snap korumalı alanındaki programlara hizmet edilmez. Auri'yi, kendisi snap olan bir uçbirimden başlatmayın.

<a id="StartingAndQuitting"></a>

## Auri'yi Başlatmak ve Kapatmak

Auri'yi uygulamalar menünüzden "Auri"yi seçerek ya da bir uçbirimde veya masaüstünüzün çalıştır penceresinde `auri` yazarak başlatın. Auri "Auri hazır" der, ardından odakta ne olduğunu söyler. "Auri hazır" ve "Auri kapanıyor" sözlerini duymak istemiyorsanız Genel ayarlardaki [Auri başlarken ve kapanırken bildir](settings.md#general.announce_start_and_exit) seçeneğinin işaretini kaldırın.

Bilmeniz gereken birkaç şey:

* Auri'yi Chromium'dan ve Chromium üzerine kurulu öbür programlardan önce başlatın. Bu programlar erişilebilir olup olmayacaklarına başlarken karar verir. Çalışmakta olan böyle bir programın yeniden başlatılması gerektiğinde Auri bunu size söyler.
* Auri çalışırken onu yeniden başlatmak, NVDA'yı yeniden başlatmak gibi, çalışan Auri'nin yerini alır. Auri bir gün yanıt vermez olursa onu yeniden başlatmanız yeterlidir.
* Oturumunuzda Orca gibi başka bir ekran okuyucu çalışıyorsa Auri başlamaz. Yine de ikisini birlikte çalıştırmak için Auri'yi `auri --alongside` ile başlatın.
* Auri root olarak çalışmaz.

Auri'yi kapatmak için şunlardan birini yapın:

* Auri+Q tuşlarına basın;
* [Auri menüsünde](getting-started.md#AuriMenu) Çıkış'ı seçin;
* bir uçbirimde `auri quit` komutunu çalıştırın.

Auri+Q ve Çıkış, "Ne yapmak istersiniz?" diye soran bir pencere açar. Pencere açıldığında Kapat seçilidir; bu yüzden enter tuşuna basmak Auri'yi kapatır ve Auri "Auri kapanıyor" der. Aşağı ok tuşuyla başka bir şey seçebilirsiniz:

* "Yeniden başlat" Auri'yi yeniden başlatır, örneğin Auri'de bir şey artık gerektiği gibi çalışmadığında. Auri daha önce başlatıldığı gibi, sizin ayarlarınızla başlar ve "Auri hazır" der. Yenisi yerini alana kadar Auri okumayı sürdürür. Yenisi gelmezse "Auri yeniden başlatılamadı" der.
* "Hata ayıklama modunda yeniden başlat" Auri'yi yeniden başlatır ve bir şeyin neden ters gittiğini bulmak için yaptıklarını bir dosyaya kaydeder. Bkz. [Hata Ayıklama Modu](troubleshooting.md#DebugMode).
* "Bekleyen güncellemeyi kur", ertelediğiniz bir güncelleme beklerken listede yer alır.

Escape ya da İptal pencereyi kapatır ve Auri çalışmayı sürdürür.

Size sorulmasını istemiyorsanız Genel ayarlardaki [Auri kapatılırken çıkış seçeneklerini göster](settings.md#general.show_exit_options) seçeneğinin işaretini kaldırın. O zaman Auri+Q ve Çıkış Auri'yi hemen kapatır. `auri quit` hiçbir zaman sormaz; penceresi açılamadığında Auri de sormaz: Auri+Q tuşlarından sonra hiçbir şey olmazsa birkaç saniye sonra yeniden basın.

Auri'yi size sorulmadan hemen yeniden başlatmak için Auri+kontrol+Q tuşlarına basın ya da bir uçbirimde `auri restart` komutunu çalıştırın.

<a id="StartAfterSignIn"></a>

## Oturum Açtıktan Sonra Auri'yi Başlatmak

Auri'nin her oturum açışınızda başlaması için Genel ayarlardaki [Auri'yi oturum açtıktan sonra başlat](settings.md#general.start_after_sign_in) seçeneğini işaretleyin. Bu, `~/.config/autostart` klasörüne Auri için bir otomatik başlatma kaydı yazar; işareti kaldırmak bu kaydı kapatır.

Masaüstü oturumunuzu systemd başlatıyorsa bunun yerine `systemctl --user enable auri.service` komutunu da kullanabilirsiniz. Bu durumda systemd Auri'yi oturumla birlikte başlatır, Auri çöker ya da takılırsa yeniden başlatır; siz kapattığınızda ise başlatmaz. Bu iki yoldan yalnızca birini kullanın, ikisini birden değil. MATE'te oturumu systemd başlatmadığı için bu komutun etkisi olmaz: ayarı kullanın.

MATE masaüstünde `auri desktop register` ayrıca Auri'yi MATE'in kendi ekran okuyucusu olarak tanıtır; `auri desktop unregister` MATE'in kendi seçimini geri getirir.

<a id="LoginScreen"></a>

## Oturum Açma Ekranı

Auri, GNOME'un kullandığı GDM'in ve LightDM'in GTK karşılayıcısının oturum açma ekranını okuyabilir. Bunun için Auri'nin yönetici tarafından, bir paketle ya da `sudo` ile çalıştırılan kurucuyla kurulmuş olması gerekir; ev klasörünüze kurulmuş bir Auri reddedilir, çünkü oturum açma ekranı her parolayı duyar.

Ardından Genel ayarlardaki [Oturum açma ekranında Auri'yi kullan (Yönetici yetkisi gerekir)](settings.md#general.use_during_sign_in) seçeneğini işaretleyin. Bu seçenek yalnızca GDM ya da LightDM'in GTK karşılayıcısı kuruluysa gösterilir. Auri yönetici parolasını sorar ve oturum açma ekranının kullanması için kaydedilmiş ayarlarınızı ve kısayollarınızı kopyalar. Aynı işi bir uçbirimde `sudo auri login-screen enable --settings ~/.config/auri/config.toml` komutu yapar; `auri login-screen disable` bunu kapatır, `auri login-screen status` ise neyin ayarlı olduğunu söyler.

Oturum açma ekranında Auri güvenli kipte çalışır: ayarlarını okur ama hiçbir şey kaydetmez, menüde yalnızca Ayarlar, Fabrika ayarlarına dön, Auri hakkında ve Çıkış bulunur. Konuşma görüntüleyici, konuşma sözlükleri ve Girdi Hareketleri gibi dosyalarınızı açığa çıkarabilecek ya da değiştirebilecek şeyler "Eylem güvenli bağlamda kullanılamıyor" der.

GDM'in oturum açma ekranında Auri'nin kendi tuşları ve menüsü yoktur. Odaklanan ögeyi okur; bu yüzden sekme ve ok tuşlarıyla gezinin. Kullanıcı adı alanı da içinde olmak üzere her alanda yazdığınız her karakter için "yıldız" der ve alanda yazanı hiçbir zaman okumaz. Kaydedilmiş ayarlarınız bir sentezleyici ya da ses seçmiyorsa eSpeak NG ile konuşur. GDM'in kendi erişilebilirlik menüsünden ekran okuyucuyu açarsanız oturum açma ekranını Orca okur ve Auri kapanır. Bu ayardaki bir değişiklik, oturum açma ekranı bir sonraki kez başladığında, örneğin bilgisayar yeniden başlatıldıktan sonra geçerli olur.

Oturumunuz kilitlendiğinde Auri kilit ekranını okur; NVDA'daki gibi orada yalnızca birkaç güvenli komut çalışır.

<a id="SpeechCannotStart"></a>

## Konuşma Başlayamadığında

Auri başlarken Speech Dispatcher'a bağlanır, konuşma sunucusu çalışmıyorsa onu başlatır. Speech Dispatcher'a ulaşılamazsa Auri, NVDA'nın eSpeak NG'ye geri dönmesi gibi, kendisi eSpeak NG ile konuşur. Auri ancak ikisi de konuşamıyorsa vazgeçip kapanır.

Ekran okuyucuyu başlatmadan konuşmanızı denemek için `auri speech-test` komutunu çalıştırın. Bir cümle söyler.

Ayarlarda başlayamayan bir sentezleyici seçerseniz, konuşmakta olan sentezleyici konuşmayı sürdürür ve örneğin "eSpeak NG Sentezleyicisi yüklenemiyor." der.

Auri çalışırken eSpeak NG ya da Eloquence bozulursa da aynısı söylenir: sessiz geçen birkaç iletiden sonra onun yerine başka bir sentezleyici konuşur. Bir sentezleyici başka birinin yerine konuşurken gördüğünüz ve değiştirdiğiniz ses ayarları konuşanın ayarlarıdır. Kendi sentezleyiciniz yeniden çalıştığında onu auri+control+s ile yeniden seçin.
