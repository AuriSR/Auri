//! Tests of the addresses of pages: which pages keep their place, and the
//! places kept for them.

use super::kept::{keep, MAX_KEPT};
use super::*;
use auri_testkit::{node, MockProvider};

#[test]
fn places_are_kept_for_pages_of_the_web_and_files_only() {
    for kept in ["http://a.example/", "https://a.example/x", "ftp://a.example/f", "ftps://a.example/f", "file:///tmp/a.html"] {
        assert!(kept_across_loads(kept), "{kept}");
    }
    for not in ["imap://mail.example/INBOX/1", "about:blank", "data:text/html,x", "chrome://settings"] {
        assert!(!kept_across_loads(not), "{not}");
    }
}

#[test]
fn the_oldest_page_is_forgotten_first() {
    let mut kept = Kepts::default();
    for n in 0..=MAX_KEPT {
        kept.insert((Arc::from(":1.1"), format!("https://a.example/{n}")), Kept { position: vec![n as i32], offset: None, generation: n as u64 });
    }
    assert_eq!(kept.by_page.len(), MAX_KEPT);
    assert!(!kept.by_page.contains_key(&(Arc::from(":1.1"), "https://a.example/0".to_string())));
    assert!(kept.by_page.contains_key(&(Arc::from(":1.1"), format!("https://a.example/{MAX_KEPT}"))));
}

/// The work that keeps the place of an older move can end after that of a
/// newer one (Enter on a link keeps the place at once while it still asks):
/// the newer place stays.
#[tokio::test]
async fn the_place_of_an_older_move_does_not_replace_a_newer_one() {
    let p = MockProvider::new();
    let page = p.add(node(20), None, Role::Document, "Guide", &[]);
    p.set_address(&page, "https://a.example/guide");
    let first = p.add(node(21), Some(&page), Role::Paragraph, "The first paragraph.", &[]);
    let second = p.add(node(22), Some(&page), Role::Paragraph, "The second paragraph.", &[]);
    let (at_first, at_second) = (p.position(&first, &page).await.unwrap(), p.position(&second, &page).await.unwrap());
    let kept = Mutex::new(Kepts::default());
    keep(&p, &kept, &page, &second, Some(4), 7).await;
    keep(&p, &kept, &page, &first, Some(0), 5).await;
    let place = lock(&kept).by_page[&(page.app.clone(), "https://a.example/guide".to_string())].clone();
    assert_eq!((place.position, place.offset, place.generation), (at_second, Some(4), 7));
    // The address the page gave is the one asked for the newer move too.
    assert_eq!(lock(&kept).address.as_ref().map(|(_, _, generation)| *generation), Some(7));
    // A newer move replaces it.
    keep(&p, &kept, &page, &first, Some(2), 8).await;
    let place = lock(&kept).by_page[&(page.app.clone(), "https://a.example/guide".to_string())].clone();
    assert_eq!((place.position, place.offset), (at_first, Some(2)));
}
