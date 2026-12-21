//! A page's TOML front matter (between the `+++` lines): finding it, and
//! setting `[extra] social_media_card` in it with toml_edit, which leaves the
//! rest of the file byte for byte as it was.

use std::ops::Range;
use toml_edit::{DocumentMut, Item, Table, Value};

/// Where the front matter is in a Markdown file: the text between the opening
/// `+++` line and the closing one, including its last newline. The body is
/// everything after the closing `+++` line.
pub fn split(markdown: &str) -> Option<(Range<usize>, &str)> {
    let start = markdown.find('\n')? + 1;
    if markdown[..start].trim_end() != "+++" {
        return None;
    }
    let mut pos = start;
    for line in markdown[start..].split_inclusive('\n') {
        if line.trim_end() == "+++" {
            return Some((start..pos, &markdown[pos + line.len()..]));
        }
        pos += line.len();
    }
    None
}

/// `front_matter` with `social_media_card = "<value>"` in its `[extra]` table.
/// A missing `[extra]` is added at the end, and an existing key is replaced.
/// The front matter must be valid TOML (main.rs has parsed it already).
pub fn set_card(front_matter: &str, value: &str) -> String {
    let mut doc: DocumentMut = front_matter
        .parse()
        .expect("the front matter is valid TOML");
    match doc.get_mut("extra").and_then(Item::as_table_like_mut) {
        Some(extra) => match extra.get_mut(KEY).and_then(Item::as_value_mut) {
            Some(old) if old.as_str() == Some(value) => return front_matter.to_string(),
            // Keeps the spacing and any comment around the old value.
            Some(old) => {
                let decor = old.decor().clone();
                *old = Value::from(value);
                *old.decor_mut() = decor;
            }
            None => {
                extra.insert(KEY, toml_edit::value(value));
            }
        },
        None => {
            let mut extra = Table::new();
            extra.insert(KEY, toml_edit::value(value));
            doc.insert("extra", Item::Table(extra));
        }
    }
    doc.to_string()
}

const KEY: &str = "social_media_card";

#[cfg(test)]
mod tests {
    use super::*;

    // The front matter of content/blog/fietsen-in-de-sneeuw.md: `[extra]` with
    // `lang`.
    const WITH_EXTRA: &str = r#"title = "Fietsen in de sneeuw"
date = "2010-12-20"
description = "Net als sneeuwkettingen voor een auto: bind tie-wraps om je fietsbanden voor grip in de sneeuw. Kopjes om en om, werkt niet als je velgremmen hebt."
aliases = ["/posts/fietsen-in-de-sneeuw/"]

[taxonomies]
tags = ["Lifehacking"]

[extra]
lang = "nl"
"#;

    // The front matter of content/blog/finally-an-svg.md: no `[extra]`, and
    // `[taxonomies]` last.
    const WITHOUT_EXTRA: &str = r#"title = "Finally, an SVG"
date = "2026-11-14"
description = "My avatar only ever existed as a bunch of pixels. Freelancers and online converters couldn't turn it into the SVG I wanted, but now I've managed."

[taxonomies]
tags = ["AI"]
"#;

    fn card_in(front_matter: &str) -> String {
        let table: toml::Table = front_matter.parse().expect("valid TOML");
        table["extra"]["social_media_card"]
            .as_str()
            .expect("a string")
            .to_string()
    }

    #[test]
    fn adds_the_key_to_an_existing_extra_table() {
        let result = set_card(WITH_EXTRA, "img/social_cards/blog_fietsen-in-de-sneeuw.jpg");
        assert_eq!(
            result,
            format!(
                "{WITH_EXTRA}social_media_card = \"img/social_cards/blog_fietsen-in-de-sneeuw.jpg\"\n"
            )
        );
        assert_eq!(
            card_in(&result),
            "img/social_cards/blog_fietsen-in-de-sneeuw.jpg"
        );
    }

    #[test]
    fn adds_an_extra_table_at_the_end_when_there_is_none() {
        let result = set_card(WITHOUT_EXTRA, "img/social_cards/blog_finally-an-svg.png");
        assert_eq!(
            result,
            format!(
                "{WITHOUT_EXTRA}\n[extra]\nsocial_media_card = \"img/social_cards/blog_finally-an-svg.png\"\n"
            )
        );
        assert_eq!(card_in(&result), "img/social_cards/blog_finally-an-svg.png");
    }

    #[test]
    fn a_second_call_replaces_the_key() {
        for front_matter in [WITH_EXTRA, WITHOUT_EXTRA] {
            let once = set_card(front_matter, "img/social_cards/a.png");
            let twice = set_card(&once, "img/social_cards/a.jpg");
            assert_eq!(twice, set_card(front_matter, "img/social_cards/a.jpg"));
            assert_eq!(card_in(&twice), "img/social_cards/a.jpg");
            // The same value again changes nothing.
            assert_eq!(set_card(&twice, "img/social_cards/a.jpg"), twice);
        }
    }

    #[test]
    fn finds_the_front_matter_and_the_body() {
        let markdown = format!("+++\n{WITH_EXTRA}+++\n\nThe body.\n");
        let (range, body) = split(&markdown).expect("front matter");
        assert_eq!(&markdown[range.clone()], WITH_EXTRA);
        assert_eq!(body, "\nThe body.\n");
        assert_eq!(&markdown[..range.start], "+++\n");
        assert!(split("No front matter.\n").is_none());
        assert!(split("+++\ntitle = \"Never closed\"\n").is_none());
    }
}
