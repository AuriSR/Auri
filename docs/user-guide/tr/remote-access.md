<a id="RemoteAccess"></a>

# Uzaktan Erişim

Uzaktan Erişim ile yardım vermek ya da almak için başka bir bilgisayarı kontrol edebilir ya da başkasının sizinkini kontrol etmesine izin verebilirsiniz.
Auri, NVDA'nın Uzaktan Erişim protokolünü kullanır: diğer bilgisayarda Windows'ta NVDA, Linux'ta NVDA ya da Auri çalışabilir.
İki bilgisayar bir aktarma sunucusunda buluşur: herkese açık bir sunucu, ağınızdaki bir sunucu ya da Auri'nin sizin bilgisayarınızda barındırdığı bir sunucu.

Bilgisayarlardan biri kontrol eden bilgisayardır (ayar dosyasında leader): klavyesi diğer bilgisayarı yönetir ve diğer bilgisayarın ekran okuyucusunun söylediklerini duyar.
Diğeri kontrol edilen bilgisayardır (follower).

<a id="RemoteAccessGettingStarted"></a>

## Başlarken

Uzaktan Erişim, güvenliğiniz için varsayılan olarak kapalıdır.
Ayarların [Uzaktan erişim kategorisinde](settings.md#settings-remote) [Uzaktan Erişimi Etkinleştir](settings.md#remote.enabled) ayarını açın.
Kapalıyken komutları "Uzaktan erişim devre dışıyken eylem kullanılamaz" der.
Kapatmak, sürmekte olan bir oturumu sona erdirir.

<a id="RemoteAccessConnecting"></a>

## Bağlanmak

Auri+alt+R tuşuna basın ya da Auri menüsünün Uzaktan erişim alt menüsünde Bağlan... öğesini seçin.
"Başka bir bilgisayara bağlan" iletişim kutusu, en son yaptığınız bağlantının bilgileriyle doldurulmuş olarak açılır:

* Mod: "Bu bilgisayarın kontrol edilmesine izin ver" ya da "Başka bilgisayarı kontrol et".
* Sunucu: "Mevcut olanı kullan" ya da "Yerel olarak barındır".
* Ana bilgisayar: sunucunun adresi, ana bilgisayar ya da ana bilgisayar:bağlantı noktası biçiminde. Yerel olarak barındır seçiliyken bunun yerine Bağlantı noktası.
* Anahtar: oturumun anahtarı. İki bilgisayar da aynı anahtarı kullanmalıdır.
* Anahtar Oluştur: sunucudan yeni bir anahtar ister.
* Tamam ve İptal.

Kontrol edilen bilgisayar olarak bağlanıldığında Auri "Kontrol edilen bilgisayar olarak bağlanıldı" der.
Kontrol eden bilgisayar olarak bağlanıldığında "Bağlandı" der.
Bağlantıyı kesmek için Auri+alt+R tuşuna yeniden basın.
Kontrol edilen bilgisayarda Auri, [Kontrol edilirken bağlantı kesilmeden önce onay iste](settings.md#remote.confirm_disconnect_as_follower) kapalı değilse önce "Uzaktan erişim oturumunun bağlantısını kesmek istediğinizden emin misiniz?" diye sorar.

<a id="RemoteAccessHostLocally"></a>

## Bu Bilgisayarda Sunucu Barındırmak

"Yerel olarak barındır" seçiliyken aktarma sunucusunu Auri kendisi çalıştırır; başka bir bağlantı noktası seçmediyseniz 6837 numaralı bağlantı noktasında ve bilgisayarın bütün adreslerinde.
Auri sunucuya kendisi katılır; diğer bilgisayar sizin bilgisayarınızın adresine bağlanır.
Diğer bilgisayar bu bağlantı noktasından sizinkine ulaşabilmelidir.
Burada barındırılan bir sunucu için oluşturulan anahtar yedi basamaklıdır.

<a id="RemoteAccessCertificates"></a>

## Sunucu Sertifikaları

Bağlantılar şifrelenir.
Bir sunucunun sertifikası doğrulanamazsa Auri, NVDA'nın güvenlik uyarısını sunucunun parmak iziyle birlikte gösterir ve "Yine de bağlanmaya devam edilsin mi?" diye sorar.
Evet yanıtını verirseniz Auri o sunucu için o parmak izine bundan sonra güvenir.
Uzaktan erişim ayarlarındaki "Tüm güvenilir parmak izlerini sil", sorduktan sonra Auri'nin hepsini unutmasını sağlar.

<a id="RemoteAccessUsing"></a>

## Oturumu Kullanmak

Kontrol eden bilgisayarda:

* Auri+alt+sekme klavyeyi iki bilgisayar arasında değiştirir: "Uzak bilgisayarı yönet", "Yerel bilgisayarı yönet".
* Diğer bilgisayarı kontrol ederken Auri tuşu ve kısayolları da dahil her tuş oraya gider. Yalnızca Auri+alt+sekme ile kontrol+alt+delete sizin bilgisayarınızda kalır.
* Diğer bilgisayarın söylediklerini kendi dilinde, bip sesleri ve tarama kipi ile odak kipi sesleriyle birlikte duyarsınız.
* Uzaktakini sustur, diğer bilgisayarı burada susturur; yeniden duymak için onu tekrar seçin.
* [Yerel bilgisayar kontrol edilirken uzaktaki bilgisayarın sesini kapat](settings.md#remote.mute_on_local_control) açıkken, klavyeniz kendi bilgisayarınızı yönetirken diğer bilgisayarın sesi kapatılır: "Uzaktaki bilgisayarın sesi kapatıldı", "Uzaktan bağlantının sesi açıldı".
* Kontrol edilecek kimse kalmazsa ya da bağlantı koparsa klavye kendiliğinden sizin bilgisayarınıza döner.

Kontrol edilen bilgisayarda, diğer bilgisayardan gönderilen tuşlar burada yazılır; Auri'nin söylediği her şey de sesleriyle birlikte oraya gönderilir.

İki bilgisayar panoyu paylaşabilir:

* Panoyu gönder, panonuzdaki metni diğer bilgisayara gönderir: "Pano gönderildi".
* Diğer bilgisayardan gönderilen pano sizinkine konur: "Pano alındı".

Bağlantıyı kopyala, karşı tarafa göndermeniz için oturumun bağlantısını panoya koyar.

<a id="RemoteAccessBraille"></a>

## Oturumda Braille

Braille, NVDA'daki gibi paylaşılır.
Başka bir bilgisayarı kontrol ederken braille ekranınız diğer bilgisayarın gösterdiğini gösterir; ekranınızın tuşları ve braille klavyesi orada çalışır.
Kontrol edilen bir bilgisayar, onu kontrol eden bilgisayarların ekranlarından en küçüğüne göre yazar ve onların ekran tuşları kontrol edilen bilgisayarda çalışır.

<a id="RemoteAccessKeys"></a>

## Uzaktan Erişim Tuşları

| Ad | Tuş | Açıklama |
|---|---|---|
| Uzaktan erişimi aç veya kapat | Auri+alt+R | Bağlan iletişim kutusunu açar ya da bağlantıyı keser. |
| Kontrolü yerel ve uzak bilgisayar arasında değiştir | Auri+alt+sekme | Klavyenin yerel bilgisayarı mı yoksa uzak bilgisayarı mı kontrol edeceğini değiştirir. |
| Bağlan | yok | Bağlan iletişim kutusunu açar. |
| Bağlantıyı kes | yok | Oturumu sona erdirir. |
| Uzaktakini sustur | yok | Uzak bilgisayarın konuşmasını susturur ya da yeniden açar. |
| Panoyu gönder | yok | Panodaki metni uzak bilgisayara gönderir. |
| Bağlantıyı kopyala | yok | Oturumun bağlantısını panoya kopyalar. |
| Kontrol+alt+delete gönder | yok | Kontrol edilen bir Windows bilgisayarına kontrol+alt+delete gönderir. |

Aynı eylemler Auri menüsünün Uzaktan erişim alt menüsünde de bulunur; Ayarlar... öğesi de Uzaktan erişim ayarlarını açar.
O anda yapılamayan eylemler kullanılamaz olarak gösterilir.
Kontrol edilen bir Auri'ye kontrol+alt+delete gönderilemez: bu tuş Windows'a özgüdür.

<a id="RemoteAccessSettings"></a>

## Uzaktan Erişim Ayarları

[Uzaktan erişim kategorisi](settings.md#settings-remote) NVDA'nın ayarlarını NVDA'nın varsayılanlarıyla içerir:

* [Uzaktan Erişimi Etkinleştir](settings.md#remote.enabled), kapalı.
* [Kontrol edilirken bağlantı kesilmeden önce onay iste](settings.md#remote.confirm_disconnect_as_follower), açık.
* [Yerel bilgisayar kontrol edilirken uzaktaki bilgisayarın sesini kapat](settings.md#remote.mute_on_local_control), kapalı.
* [Auri Başlatıldıktan sonra otomatik olarak bağlan](settings.md#remote.autoconnect), kapalı; [Mod](settings.md#remote.mode), [Sunucu](settings.md#remote.server), [Ana bilgisayar](settings.md#remote.host) ya da [Bağlantı noktası](settings.md#remote.port) ve [Anahtar](settings.md#remote.key) ayarlarıyla birlikte.
* Tüm güvenilir parmak izlerini sil.

Bu ayarlar her konfigürasyon profilinde aynıdır.

<a id="RemoteAccessLinkFile"></a>

## Başlarken Oturuma Katılmak

NVDA'nın "Bağlantıyı kopyala" komutu `nvdaremote://host:port?key=...&mode=master` (ya da `mode=slave`) biçiminde bir bağlantı verir.
Auri başlarken böyle bir oturuma katılmak için bağlantıyı bir dosyaya kaydedin ve Auri'yi `auri --remote-link-file DOSYA` ile başlatın; dosya adı yerine `-` verirseniz bağlantı standart girdiden okunur.
Bağlantı hiçbir zaman komut satırının kendisinde verilmez; çünkü bilgisayarın her kullanıcısı komut satırlarını okuyabilir ve bağlantıdaki anahtar herkesi oturuma sokar.
