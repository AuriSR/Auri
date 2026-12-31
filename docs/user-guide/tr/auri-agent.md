<a id="AuriAgent"></a>

# Auri Ajanı

Auri Ajanı, Auri'nin içinde, öndeki pencerede sizin için çalışan bir yardımcıdır.
Ne istediğinizi bir sohbete kendi sözlerinizle yazarsınız: "Oynat düğmesine bas", "bu pencerede ne yazıyor?", "adımı yaz ve ilk kutuyu işaretle".
Ajan pencereyi Auri'nin okuduğu gibi okur, adımları yapar (düğmeleri etkinleştirir, yazar, tuşlara basar, tıklar), her adımı yaparken söyler ve ne olduğunu size anlatır.

Birçok oyun, bazı oynatıcılar ve kurulum programları gibi ekran okuyucuya hiçbir şey sunmayan pencerelerde de çalışır.
Orada pencerenin gösterdiği metni [İçerik Tanıma](content-recognition.md#ContentRecognition) gibi tanır ve metnin bulunduğu yere tıklar.

Ajan bir dil modelidir.
Auri'nin kendi modeli yoktur: modeli kimin çalıştıracağını siz seçersiniz; internetteki bir sağlayıcı (Claude, OpenAI, Gemini) ya da bu bilgisayardaki [Ollama](https://ollama.com).
Bir model pencereyi yanlış okuyabilir ya da yanlış bir adım yapabilir; Auri'nin denetimi sizde nasıl tuttuğunu [Adımlar ve Sorular](#AgentSteps) bölümünde bulabilirsiniz.

Auri Ajanı siz açana kadar kapalıdır.
Oturum açma ekranında ve [güvenli modda](applications.md#SecureMode), ekran kilitliyken ve [uyku kipindeki](getting-started.md#FirstKeys) bir uygulamada çalışmaz.

<a id="AgentSetup"></a>

## Kurulum

Ayarların [Auri Ajanı kategorisini](settings.md#settings-agent) açın ve:

1. [Auri Ajanını etkinleştir](settings.md#agent.enabled) ayarını açın.
1. [Sağlayıcı](settings.md#agent.provider) ayarını seçin.
1. İnternetteki bir sağlayıcı için API anahtarınızı "API anahtarı" alanına yazın ve "Anahtarı kaydet" düğmesine basın (veya alanda Enter'a basın). Anahtarlığınız kilitliyse önce parolasını sorar. Anahtarı sağlayıcının web sitesinden alırsınız; ajanın kullandıkları için sağlayıcı sizden ücret alır.
1. "Bağlantıyı sına" düğmesine basın: Auri sağlayıcıdan modellerini ister ve bunun çalışıp çalışmadığını söyler.

Ollama ile anahtar gerekmez: Ollama'yı kurun, araç kullanabilen bir model indirin ([Ollama modeli](settings.md#agent.ollama_model) ayarında başka bir model yazmadıkça Auri `qwen3:8b` modelini ister) ve sağlayıcı olarak Ollama'yı seçin.
Kendi bilgisayarınızdaki bir model, sağlayıcıların modellerinden daha yavaştır ve daha çok hata yapar; buna karşılık hiçbir şey bilgisayardan çıkmaz.

API anahtarı masaüstünüzün anahtar zincirinde (masaüstünüzün parolaları sakladığı yerde) tutulur, asla Auri'nin yapılandırma dosyasında değil; anahtar Tamam ile değil, hemen kaydedilir ya da kaldırılır.
Bir anahtar varsa ayarlar penceresi sağlayıcı için bir anahtarın ayarlı olduğunu söyler ve alan ortadan kalkar. Anahtarın kendisi hiçbir zaman gösterilmez. "API anahtarını kaldır" sorduktan sonra onu siler ve başka bir anahtar için alan geri gelir.
Hiçbir anahtar zinciri yanıt vermiyorsa anahtar yalnızca Auri kapanana kadar tutulur ve Auri bunu söyler.
Auri başlarken `ANTHROPIC_API_KEY`, `OPENAI_API_KEY` ya da `GEMINI_API_KEY` ortam değişkeni ayarlıysa ve kayıtlı bir anahtar yoksa Auri onu kullanır; ayarlar penceresi de bunu söyler.

Bir model adı yazmadıkça Auri, işi en düşük fiyata iyi yaptığını gördüğü modeli ister: bu satırlar yazılırken Claude için Claude Haiku 5.5.
Daha güçlü bir model istediğinizde sağlayıcının model ayarına adını yazın.

<a id="AgentAsking"></a>

## Soru Sormak

Ajanın çalışmasını istediğiniz pencereye gidin, sonra Auri+alt+A tuşlarına basın.
Sohbet, odak mesaj alanında olarak açılır.
Ne istediğinizi yazın ve giriş tuşuna basın.

Sohbet hemen kapanır; böylece geldiğiniz pencere yeniden öndedir: ajan onda çalışır.
Auri önce "Auri Ajanı çalışıyor." der, sonra her adımı ("Kaydet düğmesine basılıyor"), sonra ajanın yanıtını söyler.
Ajan çalışırken başka bir şey yapabilirsiniz, ama öndeki pencereye dokunmayın: ajan hangi pencere öndeyse onda işlem yapar.

Sohbeti açmak için yeniden Auri+alt+A tuşlarına basın.
Sohbet bütün konuşmayı tutar: yazdıklarınız "Siz:", her adım "Adım:", her yanıt "Ajan:" ile başlar.
Mesaj alanından şift+sekme sohbet metnine gider; imleç en yeni yanıtın başındadır, onu her metin gibi yön tuşlarıyla okuyun.
Mesaj alanının altında pencere, sorulan sağlayıcının ve modelin adını verir.

Sonra yazdıklarınız aynı konuşmayı sürdürür: ajan ne yaptığını ve ne söylediğinizi hatırlar, böylece "şimdi ikincisi" ya da "o düğme ne yaptı?" yazabilirsiniz.
Sohbetteki "Yeni sohbet" baştan başlar; başka bir işe geçtiğinizde bunu yapın, çünkü uzun bir konuşma her mesajda daha pahalıya gelir.

Her uygulamanın kendi sohbeti vardır.
Başka bir uygulamada açtığınız sohbet boş başlar, böylece başka bir uygulamaya geçtiğinizde "Yeni sohbet" gerekmez; sohbeti bir uygulamada yeniden açtığınızda da orada konuşulanlar geri gelir.
Sohbeti en son kullandığınız uygulamaların sohbetleri, Auri kapanana kadar saklanır.
Ajan çalışırken sohbet, nerede açarsanız açın, üzerinde çalışılan görevi gösterir.
Bir uygulamadan ötekine geçen işler için her şeyde tek sohbet istiyorsanız [Her uygulama için ayrı sohbet](settings.md#agent.per_application) ayarını kapatın.

Escape sohbeti hiçbir şey göndermeden kapatır.
Sohbet, Auri menüsünün Araçlar alt menüsünde de bulunur.
Her yanıttan sonra sohbetin kendiliğinden açılmasını istiyorsanız [Ajan yanıt verdiğinde sohbeti geri getir](settings.md#agent.chat_returns) ayarını açın.

<a id="AgentSteps"></a>

## Adımlar ve Sorular

Ajan önemli bir adım yapmadan önce Auri size sorar: bir pencere adımın ne olduğunu ve ajanın bunu ne için yaptığını söyler; düğmeleri "İzin ver", "Bu görevin tüm adımlarına izin ver" ve "Reddet"tir.
Odak "Reddet" düğmesindedir ve Escape reddeder; yanlışlıkla basılan bir tuş hiçbir şeye izin vermez. On dakika içinde yanıt vermezseniz veya ajanı durdurursanız soru kendiliğinden kapanır.
Bir adım, basılan şeyin adı öyle söylüyorsa (Gönder, Sil, Satın al, Yayımla ve benzerleri, Auri'nin konuştuğu bütün dillerde) ya da model adımın geri alınamayacağını kendisi söylüyorsa önemlidir.
Pencerenin, hiçbir metnin tanınmadığı bir yerine tıklamak da sorulur, çünkü orada ne olduğunu kimse söyleyemez.

[Adımlardan önce sor](settings.md#agent.permission) ayarı bunu değiştirir: "Her adımdan önce" her adımı sorar, "Hiçbir zaman" hiçbirini sormaz.
Ne seçerseniz seçin, ajan bir parola alanına yazmadan önce Auri her zaman sorar ve oraya yazılacak olan gösterilmez, söylenmez.
Bir parola alanında ne olduğu ajana hiçbir zaman söylenmez.

Ajan ilerleyemediğinde size kendisi de bir şey sorabilir: birkaç şeyden hangisini kastettiğinizi ya da yalnızca sizin bildiğiniz bir metni.
Sorusu kendi penceresinde açılır; pencereyi kapatmak ajana yanıt vermediğinizi söyler.

Ajanı istediğiniz an durdurmak için Auri+alt+şift+A tuşlarına basın.
O ana kadar yaptıkları yapılmış kalır; Auri "Auri Ajanı durduruldu." der.
Ajan, [Bir görevin en çok adım sayısı](settings.md#agent.max_steps) dolduğunda ve bir yere varmadan aynı adımı yinelediğinde kendiliğinden de durur.

<a id="AgentAbilities"></a>

## Ajan Neler Yapabilir

* Öndeki pencereyi okur: nesnelerini adları, türleri, değerleri ve durumlarıyla, ve bir nesnenin metnini.
* Bir nesneyi etkinleştirir, odağı ona taşır, bir alana yazar, metin yazar, tuşlara ve tuş bileşimlerine basar.
* Fareyle bir nesneye ya da pencerenin bir yerine tıklar. Bir Wayland oturumunda tıklamak için [tuş yardımcısı](installation.md#KeyHelper) ve GNOME, KDE Plasma ve sway gibi pencerenin yerini söyleyen bir masaüstü gerekir.
* Tesseract kuruluysa pencerenin gösterdiği metni tanır ([İçerik Tanıma](content-recognition.md#ContentRecognition) bölümüne bakın).
* [Pencere görüntülerine izin ver](settings.md#agent.screenshots) ayarını açarsanız pencerenin görüntüsüne bakar. Başta kapalıdır: bir görüntü penceredeki her şeyi gösterir ve metinden pahalıdır.
* Auri'nin komutlarını çalıştırır, örneğin durum çubuğunu okumak için. Auri'yi kapatamaz ya da yeniden başlatamaz, uyku kipini ya da ekran perdesini değiştiremez, Uzaktan Erişimi ya da eklentileri kullanamaz.
* Size bir soru sorar ve hâlâ yüklenen bir pencere için bir an bekler.

Tek bir pencerede çalışır: öndeki pencerede.
Program başlatamaz, pencere değiştiremez (sizin de basabileceğiniz tuşlar dışında) ve Auri'nin kendi pencerelerini hiçbir zaman okumaz, onlarda işlem yapmaz.

[Ajan için talimatlarınız](settings.md#agent.instructions) ayarına ona bir kez söylemek istediklerinizi yazın: size nasıl hitap edeceğini, neleri aklında tutacağını.
Ajan, yazdığınız dilde yanıt verir.

<a id="AgentPrivacy"></a>

## Gizlilik ve Ücret

Ajana bir şey sorduğunuzda Auri seçtiğiniz sağlayıcıya şunları gönderir: yazdığınızı, o ana kadarki konuşmayı ve öndeki pencerenin sunduklarını (nesnelerinin adları, değerleri ve durumları, ajanın okuduğu ya da tanıdığı metin ve izin verdiyseniz görüntüler).
Parola alanlarındaki metin hiçbir zaman gönderilmez.
Bu bilgisayardaki Ollama ile hiçbir şey bilgisayardan çıkmaz.
Siz sormadıkça hiçbir şey gönderilmez; Auri Ajanı kapalıyken hiçbir şey gönderilmez.

İçeriğini sağlayıcının görmemesi gereken bir pencere hakkında ajana soru sormayın.
Bir sağlayıcının aldıklarıyla ne yaptığı kendi koşullarında yazar.

Sağlayıcı, gönderilen ve yanıtlanan için ücret alır.
Sıradan bir pencere hakkındaki bir istek, Auri'nin seçtiği modelle bir sentin küçük bir bölümü kadar tutar; uzun konuşmalar, büyük pencereler, görüntüler ve daha yüksek bir [Düşünme çabası](settings.md#agent.effort) daha pahalıdır.
Bir penceredeki metin ajan için bir emir değildir: Auri modele pencerelerin gösterdiklerini içerik olarak görmesini söyler ve önemli adımlardan önce size sorar.
Yine de ajanın bir web sayfası ya da bir yabancıdan gelen bir ileti hakkında söylediklerine, sayfanın kendisine göstereceğiniz özeni gösterin.

<a id="AgentKeys"></a>

## Auri Ajanı Tuşları

| Ad | Tuş | Açıklama |
|---|---|---|
| Auri Ajanı sohbeti | Auri+alt+A | Auri Ajanı ile sohbeti açar. |
| Auri Ajanını durdur | Auri+alt+şift+A | Auri Ajanının yaptığı işi durdurur. |
| Auri Ajanı ile yeni sohbet | yok | Sohbeti unutur ve yenisini başlatır. |
| Auri Ajanının son yanıtı | yok | Son yanıtı yeniden söyler. |

Tuşu olmayan komutlara [Girdi Hareketleri](getting-started.md#InputGestures) penceresinden bir tuş verilebilir.
