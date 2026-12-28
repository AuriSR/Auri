//! The words in the name of a button or a menu item that say that pressing
//! it matters: it sends, deletes, buys, pays, publishes, installs or signs
//! out. The buttons of a program are in the language of the desktop, not in
//! Auri's, so every name is compared with the words of all languages. They
//! are written as they are compared (see `folded`).

/// Words that stand by themselves in the name.
pub(super) const RISKY_WORDS: &[&[&str]] = &[
    // English
    &[
        "send", "submit", "delete", "remove", "erase", "discard", "buy", "purchase", "pay", "order", "checkout", "confirm", "publish", "post", "share",
        "install", "uninstall", "format", "overwrite", "reset", "unsubscribe", "transfer",
    ],
    // Turkish, also as it is typed without its own letters
    &[
        "gonder", "gönder", "sil", "kaldir", "ode", "öde", "siparis", "sipariş", "onayla", "yayimla", "yayinla", "paylas", "paylaş", "kur", "sifirla",
    ],
    // Arabic
    &["إرسال", "أرسل", "حذف", "إزالة", "مسح", "شراء", "دفع", "ادفع", "تأكيد", "نشر", "مشاركة", "تثبيت", "استبدال", "تحويل"],
    // Bulgarian
    &[
        "изпрати", "изпращане", "изтрий", "изтриване", "премахни", "премахване", "купи", "плати", "плащане", "поръчай", "поръчка", "потвърди",
        "потвърждаване", "публикувай", "публикуване", "сподели", "споделяне", "инсталирай", "инсталиране", "деинсталирай", "деинсталиране",
        "форматиране", "презапиши", "нулиране",
    ],
    // Catalan
    &["envia", "suprimeix", "elimina", "esborra", "descarta", "compra", "paga", "confirma", "publica", "comparteix", "sobreescriu", "restableix"],
    // Croatian and Serbian, the latter in both its scripts
    &[
        "pošalji", "izbriši", "obriši", "ukloni", "odbaci", "kupi", "naruči", "potvrdi", "objavi", "podijeli", "podeli", "instaliraj", "deinstaliraj",
        "formatiraj", "prepiši", "resetiraj", "resetuj", "odjavi", "пошаљи", "избриши", "обриши", "уклони", "одбаци", "наручи", "потврди", "објави",
        "подели", "инсталирај", "деинсталирај", "форматирај", "одјави",
    ],
    // Czech and Slovak
    &[
        "odeslat", "odoslať", "poslat", "poslať", "smazat", "zmazať", "vymazat", "vymazať", "odstranit", "odstrániť", "zahodit", "zahodiť", "koupit",
        "kúpiť", "zaplatit", "zaplatiť", "objednat", "objednať", "potvrdit", "potvrdiť", "publikovat", "publikovať", "zveřejnit", "zverejniť",
        "sdílet", "zdieľať", "nainstalovat", "nainštalovať", "instalovat", "inštalovať", "odinstalovat", "odinštalovať", "naformátovat", "naformátovať",
        "přepsat", "prepísať", "resetovat", "resetovať", "odhlásit", "odhlásiť",
    ],
    // Danish, Norwegian and Swedish
    &[
        "slet", "slett", "fjern", "kassér", "forkast", "køb", "kjøp", "betal", "bestil", "bestill", "bekræft", "bekreft", "publicer", "publiser", "udgiv",
        "installer", "afinstaller", "avinstaller", "formater", "overskriv", "nulstil", "tilbakestill", "overfør", "skicka", "radera", "köp", "betala",
        "beställ", "bekräfta", "publicera", "dela", "installera", "avinstallera", "formatera", "återställ", "överför",
    ],
    // Dutch
    &[
        "verzenden", "versturen", "verwijderen", "weggooien", "kopen", "betalen", "bestellen", "bevestigen", "publiceren", "plaatsen", "delen",
        "installeren", "deïnstalleren", "formatteren", "overschrijven", "resetten", "overmaken", "uitloggen", "afmelden",
    ],
    // Finnish
    &["lähetä", "poista", "tuhoa", "hylkää", "osta", "maksa", "tilaa", "vahvista", "julkaise", "jaa", "asenna", "alusta", "korvaa", "nollaa"],
    // French
    &[
        "envoyer", "supprimer", "effacer", "retirer", "abandonner", "acheter", "payer", "commander", "confirmer", "publier", "partager", "installer",
        "désinstaller", "formater", "écraser", "réinitialiser", "transférer", "déconnexion",
    ],
    // German
    &[
        "senden", "absenden", "abschicken", "löschen", "entfernen", "verwerfen", "kaufen", "bezahlen", "zahlen", "bestellen", "bestätigen",
        "veröffentlichen", "teilen", "installieren", "deinstallieren", "formatieren", "überschreiben", "zurücksetzen", "überweisen", "kündigen", "abmelden",
    ],
    // Greek
    &[
        "αποστολή", "διαγραφή", "κατάργηση", "αφαίρεση", "απόρριψη", "αγορά", "πληρωμή", "παραγγελία", "επιβεβαίωση", "δημοσίευση", "κοινοποίηση",
        "εγκατάσταση", "απεγκατάσταση", "διαμόρφωση", "αντικατάσταση", "επαναφορά", "αποσύνδεση",
    ],
    // Hebrew
    &[
        "שלח", "שליחה", "מחק", "מחיקה", "הסר", "הסרה", "קנה", "קנייה", "רכישה", "שלם", "תשלום", "הזמן", "פרסם", "פרסום", "שתף", "שיתוף", "התקן", "התקנה",
        "אפס", "איפוס", "התנתק", "התנתקות",
    ],
    // Hungarian
    &[
        "küldés", "elküldés", "törlés", "törlése", "eltávolítás", "eltávolítása", "elvetés", "elvetése", "vásárlás", "fizetés", "megrendelés", "rendelés",
        "megerősítés", "közzététel", "megosztás", "telepítés", "telepítése", "felülírás", "felülírása", "visszaállítás", "átutalás", "kijelentkezés",
    ],
    // Italian
    &[
        "invia", "elimina", "cancella", "rimuovi", "scarta", "acquista", "compra", "paga", "ordina", "conferma", "pubblica", "condividi", "installa",
        "disinstalla", "formatta", "sovrascrivi", "ripristina", "trasferisci", "disconnetti",
    ],
    // Persian
    &["ارسال", "فرستادن", "خرید", "پرداخت", "سفارش", "تأیید", "تایید", "انتشار", "نصب", "بازنویسی", "بازنشانی"],
    // Polish
    &[
        "wyślij", "usuń", "skasuj", "odrzuć", "kup", "zapłać", "zamów", "potwierdź", "opublikuj", "udostępnij", "zainstaluj", "instaluj", "odinstaluj",
        "formatuj", "sformatuj", "nadpisz", "zresetuj", "resetuj", "przelej", "wyloguj",
    ],
    // Portuguese, Spanish and Galician
    &[
        "enviar", "excluir", "apagar", "eliminar", "remover", "borrar", "suprimir", "quitar", "descartar", "comprar", "mercar", "pagar", "encomendar",
        "confirmar", "publicar", "compartilhar", "partilhar", "compartir", "instalar", "desinstalar", "formatar", "formatear", "sobrescrever",
        "sobrescribir", "redefinir", "repor", "restablecer", "transferir",
    ],
    // Romanian
    &[
        "trimite", "șterge", "elimină", "renunță", "cumpără", "plătește", "comandă", "confirmă", "publică", "distribuie", "partajează", "instalează",
        "dezinstalează", "formatează", "suprascrie", "resetează", "deconectare",
    ],
    // Russian and Ukrainian
    &[
        "отправить", "удалить", "стереть", "купить", "оплатить", "заплатить", "заказать", "подтвердить", "опубликовать", "поделиться", "установить",
        "форматировать", "отформатировать", "перезаписать", "сбросить", "надіслати", "відправити", "видалити", "вилучити", "стерти", "купити",
        "оплатити", "замовити", "підтвердити", "опублікувати", "поширити", "поділитися", "встановити", "форматувати", "перезаписати", "скинути",
    ],
    // Vietnamese
    &["gửi", "xóa", "xoá", "mua", "gỡ"],
];

/// Parts of the name: names of more than one word, and the languages that
/// write no spaces between words.
pub(super) const RISKY_PHRASES: &[&str] = &[
    "sign out", "log out", "place order", "satin al", "cikis yap", "çikiş yap", "oturumu kapat",
    // Arabic, Persian and Hebrew
    "إلغاء التثبيت", "إعادة تعيين", "تسجيل الخروج", "پاک کردن", "اشتراک‌گذاری", "هم‌رسانی", "خروج از", "בצע הזמנה",
    // Catalan, Galician, Portuguese and Spanish
    "instal·la", "tanca la sessió", "pechar sesión", "realizar pedido", "cerrar sesión", "terminar sessão", "encerrar sessão", "finalizar compra",
    // Croatian and Serbian, Danish, Norwegian and Swedish, Dutch, Finnish, French, Greek
    "odjavi se", "log ud", "log af", "logg ut", "logg av", "logga ut", "ta bort", "skriv över", "log uit", "kirjaudu ulos", "se déconnecter", "κοινή χρήση",
    // Russian and Ukrainian, Vietnamese
    "оформить заказ", "выйти из", "вийти з", "thanh toán", "đặt hàng", "xác nhận", "xuất bản", "đăng bài", "chia sẻ", "ghi đè", "đặt lại", "đăng xuất",
    // Chinese
    "发送", "提交", "删除", "移除", "清除", "丢弃", "购买", "付款", "支付", "下单", "发布", "发表", "分享", "安装", "卸载", "格式化", "覆盖", "重置", "转账", "退出登录", "注销",
    "傳送", "送出", "刪除", "捨棄", "購買", "結帳", "下單", "發布", "發佈", "發表", "安裝", "覆寫", "重設", "轉帳", "登出",
    // Japanese
    "送信", "削除", "消去", "破棄", "購入", "支払", "注文", "公開", "投稿", "共有", "インストール", "フォーマット", "上書き", "リセット", "振込", "送金", "ログアウト", "サインアウト",
    // Korean
    "보내기", "전송", "삭제", "제거", "지우기", "구매", "구입", "결제", "주문", "게시", "공유", "설치", "포맷", "덮어쓰기", "초기화", "재설정", "이체", "송금", "로그아웃",
];

/// Whole names: a word that is common in another language where it means
/// nothing of the kind (Danish and Norwegian "del", share, is Spanish "of the").
pub(super) const RISKY_NAMES: &[&str] = &["del"];
