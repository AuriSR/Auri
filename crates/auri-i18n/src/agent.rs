//! Auri Agent's words: what it tells the user, the texts of its windows,
//! and its settings. Auri's own: NVDA has no such part. The Turkish follows
//! NVDA's catalog where it has the same word (Tamam, İptal, Kapat).

use crate::settings::Words;
use crate::Language::{self, English, Turkish};

/// Why a provider could not be asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentFailure {
    KeyRefused,
    NotFound,
    Limit,
    Provider,
    Network,
    Timeout,
    Request,
    TooLong,
    Answer,
}

/// Something Auri Agent tells the user: said, and shown in the chat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentMessage<'a> {
    /// The agent is turned off in the settings.
    Disabled,
    /// No API key is kept for the provider chosen.
    NoKey {
        provider: &'a str,
    },
    /// A request was taken: the model is being asked.
    Working,
    /// Something was asked while a task is worked on.
    StillWorking,
    NothingToStop,
    Stopped,
    NewConversation,
    NoAnswerYet,
    Locked,
    Asleep,
    /// One of Auri's own windows stayed in front.
    OwnWindow,
    /// The provider could not be asked; `detail` is what it said itself, if anything.
    Failed {
        why: AgentFailure,
        detail: &'a str,
    },
    Declined,
    CutShort,
    StepLimit,
    Stuck,
    /// The question that waits was not answered in time.
    Unanswered,
    /// An answer came for a question that waits no more.
    QuestionGone,
    /// The task ended, and the model said nothing.
    NoAnswer,
}

/// The words for `message` in `language`.
pub fn agent_text(language: Language, message: &AgentMessage<'_>) -> String {
    use AgentMessage::*;
    let fixed = |en: &str, tr: &str| match language {
        English => en.to_string(),
        Turkish => tr.to_string(),
    };
    match message {
        Disabled => fixed(
            "Auri Agent is turned off. Turn it on in the settings, in the Auri Agent category.",
            "Auri Ajanı kapalı. Ayarlarda, Auri Ajanı kategorisinden açın.",
        ),
        NoKey { provider } => match language {
            English => format!("No API key is kept for {provider}. Enter one in the settings, in the Auri Agent category."),
            Turkish => format!("{provider} için kayıtlı API anahtarı yok. Ayarlarda, Auri Ajanı kategorisinden bir anahtar girin."),
        },
        Working => fixed("Auri Agent is working.", "Auri Ajanı çalışıyor."),
        StillWorking => fixed("Auri Agent is still working. Stop it first, or wait.", "Auri Ajanı hâlâ çalışıyor. Önce durdurun veya bekleyin."),
        NothingToStop => fixed("Auri Agent is not doing anything.", "Auri Ajanı bir şey yapmıyor."),
        Stopped => fixed("Auri Agent stopped.", "Auri Ajanı durduruldu."),
        NewConversation => fixed("New conversation.", "Yeni sohbet."),
        NoAnswerYet => fixed("Auri Agent has not answered anything yet.", "Auri Ajanı henüz bir yanıt vermedi."),
        Locked => fixed("Auri Agent does not work while the screen is locked.", "Ekran kilitliyken Auri Ajanı çalışmaz."),
        Asleep => fixed("Auri Agent does not work in an application that is in sleep mode.", "Auri Ajanı uyku kipindeki bir uygulamada çalışmaz."),
        OwnWindow => {
            fixed("Go to the window Auri Agent is to work in, then ask again.", "Auri Ajanının çalışacağı pencereye gidin, sonra yeniden sorun.")
        }
        Failed { why, detail } => {
            let said = match why {
                AgentFailure::KeyRefused => fixed("The provider refused the API key.", "Sağlayıcı API anahtarını reddetti."),
                AgentFailure::NotFound => fixed("The model or the address was not found.", "Model veya adres bulunamadı."),
                AgentFailure::Limit => {
                    fixed("The provider's limit was reached, or no credit is left.", "Sağlayıcının sınırına ulaşıldı veya kredi kalmadı.")
                }
                AgentFailure::Provider => fixed("The provider failed. Try again later.", "Sağlayıcı hata verdi. Daha sonra yeniden deneyin."),
                AgentFailure::Network => fixed("The provider could not be reached.", "Sağlayıcıya ulaşılamadı."),
                AgentFailure::Timeout => fixed("The model took too long to answer.", "Model yanıt vermekte çok gecikti."),
                AgentFailure::Request => fixed("The provider did not accept the request.", "Sağlayıcı isteği kabul etmedi."),
                AgentFailure::TooLong => {
                    fixed("The conversation is too long for the model. Start a new one.", "Sohbet model için çok uzun. Yeni bir sohbet başlatın.")
                }
                AgentFailure::Answer => fixed("The provider's answer could not be understood.", "Sağlayıcının yanıtı anlaşılamadı."),
            };
            if detail.trim().is_empty() {
                said
            } else {
                format!("{said} {}", detail.trim())
            }
        }
        Declined => fixed("The model declined the request.", "Model isteği geri çevirdi."),
        CutShort => fixed("The answer was cut short.", "Yanıt yarıda kesildi."),
        StepLimit => fixed(
            "The task took more steps than it may. Ask again to go on.",
            "Görev izin verilenden fazla adım sürdü. Devam etmek için yeniden sorun.",
        ),
        Stuck => fixed("Auri Agent kept trying the same steps and was stopped.", "Auri Ajanı aynı adımları deneyip durdu ve durduruldu."),
        Unanswered => fixed("The question was not answered.", "Soru yanıtlanmadı."),
        QuestionGone => fixed("That question no longer waits for an answer. Nothing was done.", "Bu soru artık yanıt beklemiyor. Hiçbir şey yapılmadı."),
        NoAnswer => fixed("Auri Agent finished without an answer.", "Auri Ajanı yanıt vermeden bitirdi."),
    }
}

/// What a step that waits for the user's word does, as Auri knows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentStep<'a> {
    Activate {
        target: &'a str,
    },
    Focus {
        target: &'a str,
    },
    /// `text`: `None` when it goes into a password field.
    SetText {
        target: &'a str,
        text: Option<&'a str>,
    },
    TypeText {
        text: Option<&'a str>,
    },
    PressKey {
        keys: &'a str,
        times: u8,
    },
    ClickObject {
        target: &'a str,
        right: bool,
        double: bool,
    },
    ClickPoint {
        x: i32,
        y: i32,
        right: bool,
        double: bool,
        /// The text recognized at the point, when there is one.
        text: Option<&'a str>,
    },
    RunCommand {
        name: &'a str,
    },
}

/// The question whether a step may be done: what the model says it is
/// for (`note`, the model's own words), and what is done.
pub fn agent_approval(language: Language, note: &str, step: &AgentStep<'_>) -> String {
    use AgentStep::*;
    let hidden = match language {
        English => "text that is not shown",
        Turkish => "gösterilmeyen bir metin",
    };
    let click = |right: bool, double: bool| match (language, right, double) {
        (English, true, _) => "Right click",
        (English, false, true) => "Double click",
        (English, false, false) => "Click",
        (Turkish, true, _) => "Sağ tıkla",
        (Turkish, false, true) => "Çift tıkla",
        (Turkish, false, false) => "Tıkla",
    };
    let does = match (language, step) {
        (English, Activate { target }) => format!("Activate: {target}"),
        (Turkish, Activate { target }) => format!("Etkinleştir: {target}"),
        (English, Focus { target }) => format!("Move the focus to: {target}"),
        (Turkish, Focus { target }) => format!("Odağı taşı: {target}"),
        (English, SetText { target, text }) => format!("Write into {target}: {}", text.unwrap_or(hidden)),
        (Turkish, SetText { target, text }) => format!("Şuraya yaz, {target}: {}", text.unwrap_or(hidden)),
        (English, TypeText { text }) => format!("Type: {}", text.unwrap_or(hidden)),
        (Turkish, TypeText { text }) => format!("Yaz: {}", text.unwrap_or(hidden)),
        (English, PressKey { keys, times: 0 | 1 }) => format!("Press the key: {keys}"),
        (Turkish, PressKey { keys, times: 0 | 1 }) => format!("Tuşa bas: {keys}"),
        (English, PressKey { keys, times }) => format!("Press the key {times} times: {keys}"),
        (Turkish, PressKey { keys, times }) => format!("Tuşa {times} kez bas: {keys}"),
        (_, ClickObject { target, right, double }) => format!("{}: {target}", click(*right, *double)),
        (English, ClickPoint { x, y, right, double, text: None }) => format!("{} at the point {x}, {y} of the window", click(*right, *double)),
        (Turkish, ClickPoint { x, y, right, double, text: None }) => format!("{}: pencerenin {x}, {y} noktası", click(*right, *double)),
        (English, ClickPoint { x, y, right, double, text: Some(text) }) => {
            format!("{} on the recognized text \"{text}\", at the point {x}, {y} of the window", click(*right, *double))
        }
        (Turkish, ClickPoint { x, y, right, double, text: Some(text) }) => {
            format!("{}: tanınan \"{text}\" metni, pencerenin {x}, {y} noktası", click(*right, *double))
        }
        (English, RunCommand { name }) => format!("Run Auri's command: {name}"),
        (Turkish, RunCommand { name }) => format!("Auri komutunu çalıştır: {name}"),
    };
    let note = note.trim();
    match (language, note.is_empty()) {
        (English, true) => format!("Auri Agent asks to do a step.\n{does}"),
        (Turkish, true) => format!("Auri Ajanı bir adım yapmak istiyor.\n{does}"),
        (English, false) => format!("Auri Agent asks to do a step.\n{does}\nIt says: {note}"),
        (Turkish, false) => format!("Auri Ajanı bir adım yapmak istiyor.\n{does}\nAjanın açıklaması: {note}"),
    }
}

/// A text of Auri Agent's windows. A mnemonic is written with `_`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentUi<'a> {
    MenuItem,
    ChatTitle,
    /// The list of what was said.
    Conversation,
    Message,
    Send,
    Stop,
    NewConversation,
    /// Who said a line of the chat.
    You {
        text: &'a str,
    },
    Agent {
        text: &'a str,
    },
    Step {
        text: &'a str,
    },
    /// The line under the chat: who is asked.
    Asking {
        provider: &'a str,
        model: &'a str,
    },
    WorkingStatus,
    QuestionTitle,
    ApprovalTitle,
    Allow,
    AllowTask,
    Deny,
    Answer,
    /// The settings category: the key of the provider chosen.
    ApiKey {
        provider: &'a str,
    },
    SaveKey,
    ForgetKey,
    KeyKept,
    KeyKeptUntilExit,
    NoKeyKept,
    KeySaved,
    KeyForgotten,
    KeyNotSaved,
    NoKeyNeeded,
    Test,
    TestWorks {
        models: usize,
    },
    TestTitle,
    /// What leaves the computer.
    Privacy,
}

/// The words for `text` in `language`.
pub fn agent_ui(language: Language, text: AgentUi<'_>) -> String {
    use AgentUi::*;
    let fixed = |en: &str, tr: &str| match language {
        English => en.to_string(),
        Turkish => tr.to_string(),
    };
    match text {
        MenuItem => fixed("Auri Agent...", "Auri Ajanı..."),
        ChatTitle => fixed("Auri Agent", "Auri Ajanı"),
        Conversation => fixed("Conversation", "Sohbet"),
        Message => fixed("_Message:", "_Mesaj:"),
        Send => fixed("_Send", "_Gönder"),
        Stop => fixed("S_top", "_Durdur"),
        NewConversation => fixed("_New conversation", "_Yeni sohbet"),
        You { text } => match language {
            English => format!("You: {text}"),
            Turkish => format!("Siz: {text}"),
        },
        Agent { text } => match language {
            English => format!("Agent: {text}"),
            Turkish => format!("Ajan: {text}"),
        },
        Step { text } => match language {
            English => format!("Step: {text}"),
            Turkish => format!("Adım: {text}"),
        },
        Asking { provider, model } => format!("{provider}, {model}"),
        WorkingStatus => fixed("Working...", "Çalışıyor..."),
        QuestionTitle => fixed("Auri Agent asks", "Auri Ajanı soruyor"),
        ApprovalTitle => fixed("Allow Auri Agent's step?", "Auri Ajanının adımına izin verilsin mi?"),
        // No access keys on these two: a key on its way to another window allows nothing.
        Allow => fixed("Allow", "İzin ver"),
        AllowTask => fixed("Allow all steps of this task", "Bu görevin tüm adımlarına izin ver"),
        Deny => fixed("_Deny", "_Reddet"),
        Answer => fixed("_Answer:", "_Yanıt:"),
        ApiKey { provider } => match language {
            English => format!("API _key for {provider}:"),
            Turkish => format!("{provider} için API _anahtarı:"),
        },
        SaveKey => fixed("Sa_ve key", "Anahtarı _kaydet"),
        ForgetKey => fixed("_Forget key", "Anahtarı _unut"),
        KeyKept => fixed("A key is kept in the keyring.", "Anahtar zincirinde kayıtlı bir anahtar var."),
        KeyKeptUntilExit => fixed(
            "A key is kept until Auri exits: no keyring answered.",
            "Anahtar Auri kapanana kadar tutuluyor: anahtar zinciri yanıt vermedi.",
        ),
        NoKeyKept => fixed("No key is kept.", "Kayıtlı anahtar yok."),
        KeySaved => fixed("The key was saved in the keyring.", "Anahtar, anahtar zincirine kaydedildi."),
        KeyForgotten => fixed("The key was forgotten.", "Anahtar unutuldu."),
        KeyNotSaved => fixed("The key could not be saved.", "Anahtar kaydedilemedi."),
        NoKeyNeeded => fixed("This provider needs no API key.", "Bu sağlayıcı API anahtarı gerektirmez."),
        Test => fixed("_Test the connection", "Bağlantıyı _sına"),
        TestWorks { models } => match language {
            English => format!("The connection works. The provider offers {models} models."),
            Turkish => format!("Bağlantı çalışıyor. Sağlayıcı {models} model sunuyor."),
        },
        TestTitle => fixed("Auri Agent", "Auri Ajanı"),
        Privacy => fixed(
            "When you ask the agent something, what the window in front shows is sent to the provider chosen here. With Ollama it stays on this computer. The API keys are kept in the keyring, never in the configuration file.",
            "Ajana bir şey sorduğunuzda, öndeki pencerenin gösterdikleri burada seçilen sağlayıcıya gönderilir. Ollama ile bu bilgisayarda kalır. API anahtarları yapılandırma dosyasında değil, anahtar zincirinde tutulur.",
        ),
    }
}

const fn words(key: &'static str, english: &'static str, turkish: &'static str, description: &'static str) -> Words {
    Words { key, category: "agent", label: (english, turkish), description }
}

/// The settings of the Auri Agent category.
pub(crate) const SETTINGS: &[Words] = &[
    words(
        "agent.enabled",
        "Enable Auri Agent",
        "Auri Ajanını etkinleştir",
        "Auri Ajanının kullanılıp kullanılamayacağı: öndeki pencereyi okuyan ve sizin için orada çalışan bir dil modeli. O penceredekiler aşağıda seçilen sağlayıcıya gönderilir.",
    ),
    words("agent.provider", "Provider", "Sağlayıcı", "Modeli kimin çalıştırdığı: Claude (Anthropic), OpenAI, Gemini (Google) veya modeli bu bilgisayarda çalıştıran Ollama."),
    words("agent.anthropic_model", "Claude model", "Claude modeli", "Sorulan Claude modeli; boşsa Auri'nin seçtiği (claude-haiku-5-5)."),
    words("agent.openai_model", "OpenAI model", "OpenAI modeli", "Sorulan OpenAI modeli; boşsa Auri'nin seçtiği (gpt-6.1-terra)."),
    words("agent.gemini_model", "Gemini model", "Gemini modeli", "Sorulan Gemini modeli; boşsa Auri'nin seçtiği (gemini-4-hydrogen)."),
    words("agent.ollama_model", "Ollama model", "Ollama modeli", "Ollama'nın çalıştırdığı model; boşsa Auri'nin seçtiği (qwen3:8b)."),
    words(
        "agent.openai_address",
        "OpenAI address",
        "OpenAI adresi",
        "OpenAI API'sinin sorulduğu yer, aynı API'yi başka yerde sunan bir hizmet için; boşsa OpenAI. https:// ile başlamalıdır.",
    ),
    words(
        "agent.ollama_address",
        "Ollama address",
        "Ollama adresi",
        "Ollama'nın çalıştığı yer; boşsa bu bilgisayar (http://localhost:11434). Başka bir bilgisayar https:// ile verilmelidir.",
    ),
    words(
        "agent.ollama_context",
        "Ollama context size (tokens)",
        "Ollama bağlam boyutu (belirteç)",
        "Ollama modelinin aklında tuttuğu belirteç sayısı. Fazlası daha uzun pencereleri okur ve daha çok bellek ister.",
    ),
    words(
        "agent.effort",
        "Thinking effort",
        "Düşünme çabası",
        "Modelin harekete geçmeden önce ne kadar düşündüğü. Yükseği daha yavaştır ve daha pahalıdır; otomatik, Auri'nin her sağlayıcıda en düşük fiyata işe yaradığını gördüğü düzeydir.",
    ),
    words(
        "agent.permission",
        "Ask before steps",
        "Adımlardan önce sor",
        "Ajan bir adım yapmadan önce Auri'nin ne zaman sorduğu: her adımdan önce, önemli adımlardan önce (gönderme, silme, satın alma, yayımlama) veya hiçbir zaman. Parola alanına yazmadan önce her zaman sorulur.",
    ),
    words("agent.speak_steps", "Speak each step", "Her adımı söyle", "Ajan bir adım yaparken adımın söylenip söylenmeyeceği."),
    words(
        "agent.chat_returns",
        "Bring the chat back when the agent has answered",
        "Ajan yanıt verdiğinde sohbeti geri getir",
        "Ajan yanıt verdiğinde sohbet penceresinin kendiliğinden yeniden açılıp açılmayacağı. Kapalıyken yanıt söylenir ve sohbet tuşuyla açıldığında orada durur.",
    ),
    words(
        "agent.per_application",
        "A conversation of its own for each application",
        "Her uygulama için ayrı sohbet",
        "Her uygulamanın ajanla kendi sohbetinin olup olmayacağı: başka bir uygulamada açılan sohbet boş başlar ve bir uygulamada konuşulanlar, sohbet o uygulamada yeniden açıldığında yine oradadır. Kapalıyken tüm uygulamalar için tek bir sohbet vardır.",
    ),
    words(
        "agent.screenshots",
        "Allow pictures of the window",
        "Pencere görüntülerine izin ver",
        "Ajanın, ekran okuyucuya hiçbir şey sunmayan pencereler için öndeki pencerenin görüntüsünü modele gönderip gönderemeyeceği.",
    ),
    words("agent.max_steps", "Most steps of a task", "Bir görevin en çok adım sayısı", "Ajan durmadan önce bir görevin en çok kaç tur sürebileceği."),
    words("agent.timeout", "Answer timeout (seconds)", "Yanıt zaman aşımı (saniye)", "Modelin yanıt vermesi için tanınan süre, saniye olarak."),
    words(
        "agent.instructions",
        "Your instructions for the agent",
        "Ajan için talimatlarınız",
        "Auri'nin kendi talimatlarının yanında ajana söyledikleriniz: size nasıl hitap edeceği, neleri aklında tutacağı.",
    ),
];

/// The labels of the choices.
pub(crate) const CHOICES: &[(&str, &str, &str, &str)] = &[
    ("agent.provider", "anthropic", "Claude (Anthropic)", "Claude (Anthropic)"),
    ("agent.provider", "openai", "OpenAI", "OpenAI"),
    ("agent.provider", "gemini", "Gemini (Google)", "Gemini (Google)"),
    ("agent.provider", "ollama", "Ollama (on this computer)", "Ollama (bu bilgisayarda)"),
    ("agent.effort", "automatic", "Automatic", "Otomatik"),
    ("agent.effort", "low", "Low", "Düşük"),
    ("agent.effort", "medium", "Medium", "Orta"),
    ("agent.effort", "high", "High", "Yüksek"),
    ("agent.permission", "always", "Before every step", "Her adımdan önce"),
    ("agent.permission", "risky", "Before steps that matter", "Önemli adımlardan önce"),
    ("agent.permission", "automatic", "Never", "Hiçbir zaman"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{choice_label, setting_category, setting_category_name, setting_label};

    #[test]
    fn the_agent_speaks_both_languages() {
        assert_eq!(agent_text(English, &AgentMessage::Stopped), "Auri Agent stopped.");
        assert_eq!(agent_text(Turkish, &AgentMessage::NewConversation), "Yeni sohbet.");
        assert_eq!(
            agent_text(English, &AgentMessage::NoKey { provider: "Claude (Anthropic)" }),
            "No API key is kept for Claude (Anthropic). Enter one in the settings, in the Auri Agent category."
        );
        // What the provider said itself follows Auri's words.
        let failed = AgentMessage::Failed { why: AgentFailure::NotFound, detail: "model: no-such-model" };
        assert_eq!(agent_text(English, &failed), "The model or the address was not found. model: no-such-model");
        assert_eq!(agent_text(Turkish, &AgentMessage::Failed { why: AgentFailure::Network, detail: " " }), "Sağlayıcıya ulaşılamadı.");
    }

    #[test]
    fn a_step_that_waits_is_asked_about_as_auri_knows_it_and_as_the_model_says_it() {
        let asked = agent_approval(English, "Send the form", &AgentStep::Activate { target: "Send, button" });
        assert_eq!(asked, "Auri Agent asks to do a step.\nActivate: Send, button\nIt says: Send the form");
        // What goes into a password field is never shown.
        let secret = agent_approval(English, "", &AgentStep::SetText { target: "Password", text: None });
        assert_eq!(secret, "Auri Agent asks to do a step.\nWrite into Password: text that is not shown");
        let turkish = agent_approval(Turkish, "", &AgentStep::PressKey { keys: "control+s", times: 1 });
        assert_eq!(turkish, "Auri Ajanı bir adım yapmak istiyor.\nTuşa bas: control+s");
        assert!(
            agent_approval(English, "", &AgentStep::ClickPoint { x: 4, y: 5, right: false, double: true, text: None }).contains("Double click at the point 4, 5")
        );
    }

    #[test]
    fn the_settings_of_the_agent_are_in_a_category_of_their_own() {
        assert_eq!(setting_category("agent.provider"), "agent");
        assert_eq!(
            (setting_category_name(English, "agent"), setting_category_name(Turkish, "agent")),
            ("Auri Agent".to_string(), "Auri Ajanı".to_string())
        );
        assert_eq!(setting_label(Turkish, "agent.enabled"), "Auri Ajanını etkinleştir");
        assert_eq!(choice_label(English, "agent.permission", "risky"), "Before steps that matter");
        assert_eq!(choice_label(Turkish, "agent.provider", "ollama"), "Ollama (bu bilgisayarda)");
        assert_eq!(agent_ui(English, AgentUi::Send), "_Send");
    }
}
