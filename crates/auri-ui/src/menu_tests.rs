//! The tests of the menu: its items, its submenus, and that a closed one leaves nothing in memory.

use super::*;

#[test]
fn the_menu_has_nvdas_configuration_profiles_before_its_reset() {
    crate::testing::with_toolkit(|| {
        let (ctx, _asked) = crate::testing::interface();
        for (language, profiles, reset) in [
            (auri_i18n::Language::English, "Configuration profiles...", "Reset configuration to factory defaults"),
            (auri_i18n::Language::Turkish, "Konfigürasyon profilleri...", "Fabrika ayarlarına dön"),
        ] {
            ctx.language.set(language);
            open(&ctx, &ConfigDescription::default());
            let window = ctx.menu.borrow().clone().expect("the menu is open");
            let items: Vec<String> = crate::testing::everything_in(&window)
                .into_iter()
                .filter_map(|(_, w)| w.upgrade().and_then(|w| w.downcast::<gtk::Button>().ok()))
                .filter_map(|b| b.label().map(|l| l.to_string()))
                .collect();
            assert_eq!(items.len(), 10, "{items:?}");
            // NVDA's Tools after its Preferences (Remote Access, which NVDA has in Tools, at their end).
            assert_eq!(items[5], auri_i18n::ui(language, Ui::MenuTools));
            assert_eq!((items[6].as_str(), items[7].as_str()), (profiles, reset));
            // NVDA's Help menu, where its About is.
            assert_eq!(items[8], auri_i18n::ui(language, Ui::MenuHelp));
            ctx.close_menu();
        }
    });
}

#[test]
fn in_secure_mode_the_menu_has_none_of_what_nvda_blocks_there() {
    crate::testing::with_toolkit(|| {
        let (ctx, _asked) = crate::testing::interface();
        open(&ctx, &ConfigDescription { secure: true, ..Default::default() });
        let window = ctx.menu.borrow().clone().expect("the menu is open");
        let items: Vec<String> = crate::testing::everything_in(&window)
            .into_iter()
            .filter_map(|(_, w)| w.upgrade().and_then(|w| w.downcast::<gtk::Button>().ok()))
            .filter_map(|b| b.label().map(|l| l.to_string()))
            .collect();
        let text = |ui| auri_i18n::ui(auri_i18n::Language::English, ui);
        assert_eq!(items, [text(Ui::MenuSettings), text(Ui::MenuReset), text(Ui::MenuAbout), text(Ui::MenuExit)]);
        ctx.close_menu();
    });
}

#[test]
fn nvdas_help_menu_has_the_user_guide_and_about() {
    crate::testing::with_toolkit(|| {
        let (ctx, _asked) = crate::testing::interface();
        open(&ctx, &ConfigDescription::default());
        let window = ctx.menu.borrow().clone().expect("the menu is open");
        let shelf = window.child().and_downcast::<gtk::Box>().expect("the shelf of the menu");
        open_help(&ctx, &window, &shelf, "0.1.0");
        let sub = shelf.last_child().expect("the Help menu");
        fn labels(w: &gtk::Widget, out: &mut Vec<String>) {
            out.extend(w.downcast_ref::<gtk::Button>().and_then(|b| b.label()).map(|l| l.to_string()));
            let mut child = w.first_child();
            while let Some(c) = child {
                labels(&c, out);
                child = c.next_sibling();
            }
        }
        let mut items = Vec::new();
        labels(&sub, &mut items);
        let text = |ui| auri_i18n::ui(auri_i18n::Language::English, ui);
        assert_eq!(items, [text(Ui::MenuUserGuide), text(Ui::MenuAbout)]);
        drop((window, shelf, sub));
        ctx.close_menu();
    });
}

#[test]
fn a_closed_menu_leaves_nothing_in_memory() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        open(&ctx, &ConfigDescription::default());
        let window = ctx.menu.borrow().clone().expect("the menu is open");
        let shelf = window.child().and_downcast::<gtk::Box>().expect("the shelf of the menu");
        // Each submenu opened, and gone back from.
        open_dictionaries(&ctx, &window, &shelf);
        open_help(&ctx, &window, &shelf, "0.1.0");
        open_remote(&ctx, &window, &shelf);
        crate::testing::answer_all(&asked, |_| serde_json::to_value(RemoteDescription::default()).unwrap());
        let widgets = crate::testing::everything_in(&window);
        drop((window, shelf));
        ctx.close_menu();
        assert_eq!(crate::testing::left_alive(&widgets), Vec::<String>::new(), "what a closed menu left");
    });
}

#[test]
fn nvdas_tools_menu_has_the_speech_viewer_the_add_ons_the_agent_and_the_wine_prefixes() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        ctx.language.set(auri_i18n::Language::Turkish);
        open(&ctx, &ConfigDescription::default());
        let window = ctx.menu.borrow().clone().expect("the menu is open");
        let shelf = window.child().and_downcast::<gtk::Box>().expect("the shelf of the menu");
        open_tools(&ctx, &window, &shelf);
        crate::testing::answer_all(&asked, |_| serde_json::to_value(SpeechViewerPage::default()).unwrap());
        let sub = shelf.last_child().expect("the Tools menu");
        let items: Vec<gtk::Button> = std::iter::successors(sub.first_child(), |w| w.next_sibling()).filter_map(|w| w.downcast().ok()).collect();
        let labels: Vec<String> = items.iter().filter_map(|b| b.label()).map(|l| l.to_string()).collect();
        assert_eq!(labels, ["Konuşma görüntüleyici", "Eklentiler...", "Auri Ajanı...", "Wine önekleri..."]);
        // The item asks for the Add-ons window, which starts from what Auri says now.
        items[1].emit_clicked();
        assert_eq!(asked.try_recv().expect("Auri is asked").method(), "config.describe");
        // Auri Agent's asks Auri to open the chat, as the chat's key does: Auri knows which
        // application the user came from, whose conversation the chat is to show.
        items[2].emit_clicked();
        let open = asked.try_recv().expect("Auri is asked");
        assert_eq!(open.method(), "agent.open");
        assert!(asked.try_recv().is_err(), "the window waits for Auri");
        // An Auri that does not open it: the window comes all the same, from what Auri says now.
        open.answer(Err(crate::link::Failure::Unavailable("Auri Agent is not running".into())));
        assert_eq!(asked.try_recv().expect("Auri is asked").method(), "config.describe");
        drop((window, shelf, sub, items));
        ctx.close_menu();
    });
}
