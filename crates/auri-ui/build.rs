//! The user guide, made HTML for the interface to open: the pages written in
//! English and Turkish (docs/user-guide/<language>/), in the order their
//! SUMMARY.md lists them, as one page. The settings and the keys in it are
//! written from the program's own tables (crates/auri/src/guide_reference.rs),
//! so F1 in the settings window finds a place for every setting.

#[path = "guide/markdown.rs"]
mod markdown;

use std::fmt::Write;
use std::path::{Path, PathBuf};

const GUIDE: &str = "../../docs/user-guide";
/// Each language with the title of the guide and of what is in it.
const LANGUAGES: [(&str, &str, &str); 2] = [("en", "Auri User Guide", "Table of Contents"), ("tr", "Auri Kullanıcı Rehberi", "İçindekiler")];

fn main() {
    println!("cargo:rerun-if-changed={GUIDE}");
    println!("cargo:rerun-if-changed=guide/markdown.rs");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    // Every place of the guide with the page it is on.
    let mut anchors: Vec<(String, String)> = Vec::new();
    for (code, title, contents) in LANGUAGES {
        let dir = Path::new(GUIDE).join(code);
        println!("cargo:rerun-if-changed={}", dir.display());
        let read = |name: &str| {
            let path = dir.join(name);
            println!("cargo:rerun-if-changed={}", path.display());
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        };
        let summary = read("SUMMARY.md");
        let pages: Vec<&str> = summary.lines().filter_map(|l| l.split_once("](")?.1.strip_suffix(')')).collect();
        let on_disk = std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).filter_map(|e| e.ok()?.file_name().into_string().ok());
        for name in on_disk.filter(|n| n.ends_with(".md") && n != "SUMMARY.md") {
            assert!(pages.contains(&name.as_str()), "{code}: SUMMARY.md does not list {name}");
        }
        let mut text = String::new();
        let mut these: Vec<(String, String)> = Vec::new();
        for page in &pages {
            let words = read(page);
            these.extend(markdown::to_html(&words).1.into_iter().map(|(_, id, _)| (id, page.to_string())));
            text.push_str(&words);
            text.push('\n');
        }
        let (body, headings) = markdown::to_html(&text);
        // Every anchor once, and every link to one that is there.
        let mut seen = std::collections::HashSet::new();
        for (_, id, words) in &headings {
            assert!(!id.is_empty(), "{code}: the heading {words:?} has no anchor before it");
            assert!(seen.insert(id.clone()), "{code}: the anchor {id} is there twice");
        }
        for target in body.split("href=\"#").skip(1).filter_map(|rest| rest.split('"').next()) {
            assert!(seen.contains(target), "{code}: a link to #{target}, which is not in the guide");
        }
        if anchors.is_empty() {
            anchors = these;
        } else {
            assert_eq!(anchors, these, "the English and the Turkish guide have the same places, in the same order");
        }
        std::fs::write(out.join(format!("guide-{code}.html")), page(code, title, contents, &body, &headings)).expect("the guide written");
    }
    let list = anchors.iter().map(|a| format!("{a:?}")).collect::<Vec<_>>().join(", ");
    std::fs::write(out.join("guide_anchors.rs"), format!("/// The places of the user guide, each with the page it is on.\npub const ANCHORS: &[(&str, &str)] = &[{list}];\n")).expect("the anchors written");
}

/// A page of the guide: its title, what is in it, and the chapters.
fn page(code: &str, title: &str, contents: &str, body: &str, headings: &[markdown::Heading]) -> String {
    let mut toc = String::new();
    let mut open = 0;
    for (level, id, text) in headings.iter().filter(|(level, _, _)| (2..=3).contains(level)) {
        while open < *level - 1 {
            toc.push_str("<ul>\n");
            open += 1;
        }
        while open > *level - 1 {
            toc.push_str("</ul>\n");
            open -= 1;
        }
        let _ = writeln!(toc, "<li><a href=\"#{id}\">{}</a></li>", markdown::inline(text));
    }
    while open > 0 {
        toc.push_str("</ul>\n");
        open -= 1;
    }
    format!(
        "<!DOCTYPE html>\n<html lang=\"{code}\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width\">\n<title>{title}</title>\n<style>\nbody {{ font-family: sans-serif; max-width: 50em; margin: auto; padding: 1em; line-height: 1.5; }}\ntable {{ border-collapse: collapse; }}\nth, td {{ border: 1px solid #888; padding: 0.2em 0.5em; text-align: left; vertical-align: top; }}\ncode {{ font-size: 1.05em; }}\n</style>\n</head>\n<body>\n<h1>{title}</h1>\n<nav aria-label=\"{contents}\">\n<h2>{contents}</h2>\n{toc}</nav>\n<main>\n{body}</main>\n</body>\n</html>\n"
    )
}
