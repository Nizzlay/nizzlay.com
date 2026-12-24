//! The checks on the built site, each a function from a page (or the whole
//! site) to a list of problems. Add a check by writing the function and
//! listing it in PAGE_CHECKS or SITE_CHECKS; `run` applies them to the
//! indexable pages only, as nothing else is in the search results.

use crate::page::{Page, Site};
use serde_json::{json, Value};
use std::path::Path;

/// The page about the author, whose og:type is "profile". Must match
/// config.toml's `extra.profile_page` ("pages/about.md").
pub const PROFILE_URL: &str = "/about/";

pub type PageCheck = fn(&str, &Page) -> Vec<String>;
pub type SiteCheck = fn(&Site) -> Vec<String>;

pub const PAGE_CHECKS: &[PageCheck] = &[
    og_type,
    one_h1,
    description_length,
    og_fields,
    og_title,
    ld_json,
    img_alt,
    ld_image,
];
pub const SITE_CHECKS: &[SiteCheck] = &[sitemap_lastmod, social_cards];

/// A blog post: `/blog/<slug>/`.
pub fn is_post(url: &str) -> bool {
    url.strip_prefix("/blog/")
        .and_then(|rest| rest.strip_suffix('/'))
        .is_some_and(|slug| !slug.is_empty() && !slug.contains('/'))
}

/// An article, by spec: a blog post, or any other page with a date (the
/// templates emit `article:published_time` for a page with a `date`). A dated
/// standalone page, such as a privacy policy, is an article too.
pub fn is_dated(url: &str, page: &Page) -> bool {
    is_post(url) || page.meta("article:published_time").is_some()
}

/// The publication and modification dates a dated page should state. A post
/// shows them in its h-entry markup, which the meta tags have to match; a
/// standalone page shows no h-entry (info-page.html), so the meta tags are
/// the only source.
fn dates<'a>(url: &str, page: &'a Page) -> (Option<&'a str>, Option<&'a str>) {
    if is_post(url) {
        (
            page.times.get("dt-published").map(String::as_str),
            page.times.get("dt-updated").map(String::as_str),
        )
    } else {
        (
            page.meta("article:published_time"),
            page.meta("article:modified_time"),
        )
    }
}

/// Zola's page for an alias: a redirect, whose meta refresh sits inside
/// `<noscript>`, which a parser reads as text. Zola leaves the attribute's
/// quotes on in the version of the page without a script (an alias to a
/// section), so quotes are ignored.
pub fn is_alias(page: &Page) -> bool {
    page.raw
        .to_lowercase()
        .replace(['"', '\''], "")
        .contains("http-equiv=refresh")
}

pub fn is_indexable(url: &str, page: &Page) -> bool {
    !is_alias(page)
        && url != "/404.html"
        && !page
            .meta("robots")
            .is_some_and(|r| r.to_lowercase().contains("noindex"))
}

fn og_type(url: &str, page: &Page) -> Vec<String> {
    let want = if url == PROFILE_URL {
        "profile"
    } else if is_dated(url, page) {
        "article"
    } else {
        "website"
    };
    match page.meta("og:type") {
        Some(got) if got == want => vec![],
        Some(got) => vec![format!("{url}: og:type is \"{got}\", want \"{want}\"")],
        None => vec![format!("{url}: no og:type, want \"{want}\"")],
    }
}

fn one_h1(url: &str, page: &Page) -> Vec<String> {
    match page.h1 {
        1 => vec![],
        n => vec![format!("{url}: {n} <h1> elements, want 1")],
    }
}

/// Every `<img>` has a non-empty `alt`, for screen readers and image search.
fn img_alt(url: &str, page: &Page) -> Vec<String> {
    page.imgs
        .iter()
        .filter(|img| img.get("alt").is_none_or(|a| a.trim().is_empty()))
        .map(|img| {
            let src = img.get("src").map_or("(no src)", String::as_str);
            format!("{url}: <img src=\"{src}\"> has no alt text")
        })
        .collect()
}

fn description_length(url: &str, page: &Page) -> Vec<String> {
    match page.meta("description").map(|d| d.chars().count()) {
        Some(n) if !(110..=160).contains(&n) => {
            vec![format!(
                "{url}: meta description is {n} characters, want 110 to 160"
            )]
        }
        _ => vec![],
    }
}

const SITE: &str = "https://nizzlay.com/";
const PERSON_ID: &str = "https://nizzlay.com/#person";
const WEBSITE_ID: &str = "https://nizzlay.com/#website";

fn person() -> Value {
    json!({
        "@type": "Person", "@id": PERSON_ID, "name": "Niels Gouman",
        "givenName": "Niels", "familyName": "Gouman", "alternateName": "Nizzlay",
        "url": SITE,
        "sameAs": ["https://indieweb.social/@nizzlay", "https://www.linkedin.com/in/nielsgouman/"],
    })
}

/// The Open Graph fields that go with the og:type: `article:*` on articles and
/// `profile:*` on the profile page, and nothing of either elsewhere.
fn og_fields(url: &str, page: &Page) -> Vec<String> {
    let mut problems = Vec::new();
    let mut expect = |key: &str, want: Option<&str>| {
        let got = page.meta(key);
        if got != want {
            problems.push(format!("{url}: {key} is {got:?}, want {want:?}"));
        }
    };
    let post = is_dated(url, page);
    let (published, updated) = dates(url, page);
    expect("article:published_time", published.filter(|_| post));
    expect("article:modified_time", updated.filter(|_| post));
    expect(
        "article:author",
        post.then_some("https://nizzlay.com/about/"),
    );
    expect(
        "article:section",
        page.tags.first().map(String::as_str).filter(|_| post),
    );
    let profile = url == PROFILE_URL;
    expect("profile:first_name", profile.then_some("Niels"));
    expect("profile:last_name", profile.then_some("Gouman"));
    expect("profile:username", profile.then_some("Nizzlay"));

    let want_tags: Vec<&str> = if post {
        page.tags.iter().map(String::as_str).collect()
    } else {
        vec![]
    };
    if page.meta_all("article:tag") != want_tags {
        problems.push(format!(
            "{url}: article:tag is {:?}, want {want_tags:?}",
            page.meta_all("article:tag")
        ));
    }
    problems
}

/// The page's own title, from `<title>`: the site's name (og:site_name) comes
/// first or last, depending on tabi's `invert_title_order`, with the separator
/// token between it and the title. The separator is whatever one
/// whitespace-delimited token sits there, so any `extra.separator` works and a
/// title that contains the separator itself stays whole. A title that is just
/// the site's name (the home page) is its own page title.
fn title_without_site<'a>(title: &'a str, site: &str) -> Option<&'a str> {
    if title == site {
        return Some(title);
    }
    if let Some(rest) = title.strip_suffix(site) {
        return rest
            .trim_end()
            .rsplit_once(char::is_whitespace)
            .map(|(head, _)| head.trim_end());
    }
    if let Some(rest) = title.strip_prefix(site) {
        return rest
            .trim_start()
            .split_once(char::is_whitespace)
            .map(|(_, tail)| tail.trim_start());
    }
    None
}

/// `og:title` is the page's title as `<title>` shows it, without the site's
/// name and separator. A page without a `<title>`, an `og:title` or an
/// `og:site_name` has nothing to compare.
fn og_title(url: &str, page: &Page) -> Vec<String> {
    let (Some(title), Some(og), Some(site)) = (
        page.title.as_deref(),
        page.meta("og:title"),
        page.meta("og:site_name"),
    ) else {
        return vec![];
    };
    match title_without_site(title, site) {
        Some(want) if want == og => vec![],
        Some(want) => vec![format!(
            "{url}: og:title is {og:?}, want {want:?} (from <title> {title:?})"
        )],
        None => vec![format!(
            "{url}: <title> {title:?} doesn't start or end with the site name {site:?}"
        )],
    }
}

/// The JSON-LD: every block parses; a post is described by one BlogPosting,
/// the home page by the site and its author, `/about/` by a ProfilePage, and
/// every other page by one block of a page type (see `standalone_ld`).
fn ld_json(url: &str, page: &Page) -> Vec<String> {
    let mut problems: Vec<String> = page
        .ld_errors
        .iter()
        .map(|e| format!("{url}: JSON-LD does not parse: {e}"))
        .collect();
    let want: Vec<Value> = if is_dated(url, page) {
        match blog_posting(url, page) {
            Some(posting) => vec![posting],
            None => {
                problems.push(format!(
                    "{url}: no canonical link or title for the BlogPosting"
                ));
                return problems;
            }
        }
    } else if url == "/" {
        vec![json!({
            "@context": "https://schema.org",
            "@graph": [
                {
                    "@type": "WebSite", "@id": WEBSITE_ID, "url": SITE,
                    "name": "Nizzlay", "inLanguage": "en", "publisher": {"@id": PERSON_ID},
                },
                person(),
            ],
        })]
    } else if url == PROFILE_URL {
        vec![json!({
            "@context": "https://schema.org",
            "@type": "ProfilePage", "url": "https://nizzlay.com/about/", "mainEntity": person(),
        })]
    } else {
        problems.extend(standalone_ld(url, page));
        return problems;
    };
    // Parse errors are reported above; compare what did parse.
    if page.ld != want {
        problems.push(format!(
            "{url}: JSON-LD is {}, want {}",
            Value::Array(page.ld.clone()),
            Value::Array(want)
        ));
    }
    problems
}

/// The types a page other than the home page, a post and the profile page
/// may have: `[extra] schema_type` on a standalone page (default WebPage), and
/// CollectionPage on sections and taxonomy pages.
const PAGE_TYPES: &[&str] = &["WebPage", "ContactPage", "AboutPage", "CollectionPage"];

/// What every other page's one JSON-LD block says: a page type, the page's own
/// URL as `@id` and `url`, its og:title as `name`, the website it is part of,
/// and the meta description when it has one.
fn standalone_ld(url: &str, page: &Page) -> Vec<String> {
    let [block] = page.ld.as_slice() else {
        // Blocks that did not parse are reported by the caller.
        return if page.ld.is_empty() && !page.ld_errors.is_empty() {
            vec![]
        } else {
            vec![format!(
                "{url}: want exactly one JSON-LD block, found {}",
                page.ld.len()
            )]
        };
    };
    let mut problems = Vec::new();
    let kind = block["@type"].as_str();
    if !kind.is_some_and(|k| PAGE_TYPES.contains(&k)) {
        problems.push(format!(
            "{url}: JSON-LD @type is {kind:?}, want one of {PAGE_TYPES:?}"
        ));
    }
    let mut expect = |key: &str, got: Option<&str>, want: Option<&str>| {
        if got != want {
            problems.push(format!("{url}: JSON-LD {key} is {got:?}, want {want:?}"));
        }
    };
    let canonical = page.canonical.as_deref();
    expect("@id", block["@id"].as_str(), canonical);
    expect("url", block["url"].as_str(), canonical);
    expect("name", block["name"].as_str(), page.meta("og:title"));
    expect(
        "isPartOf.@id",
        block["isPartOf"]["@id"].as_str(),
        Some(WEBSITE_ID),
    );
    if let Some(description) = page.meta("description") {
        expect(
            "description",
            block["description"].as_str(),
            Some(description),
        );
    }
    problems
}

/// What a post's BlogPosting should say, from the rest of the page.
fn blog_posting(url: &str, page: &Page) -> Option<Value> {
    let (published, updated) = dates(url, page);
    let canonical = page.canonical.as_deref()?;
    let mut posting = json!({
        "@context": "https://schema.org",
        "@type": "BlogPosting",
        "headline": page.meta("og:title")?,
        "datePublished": published?,
        "inLanguage": page.lang,
        "url": canonical,
        "mainEntityOfPage": canonical,
        "author": {"@type": "Person", "@id": PERSON_ID, "name": "Niels Gouman", "url": SITE},
        "publisher": {"@id": PERSON_ID},
    });
    let optional = [
        ("dateModified", updated.map(|t| json!(t))),
        ("description", page.meta("description").map(|d| json!(d))),
        ("articleSection", page.tags.first().map(|t| json!(t))),
        (
            "keywords",
            (!page.tags.is_empty()).then(|| json!(page.tags)),
        ),
        ("image", page.meta("og:image").map(|i| json!(i))),
    ];
    for (key, value) in optional {
        if let Some(value) = value {
            posting[key] = value;
        }
    }
    Some(posting)
}

/// The most a card may weigh, the same limit as tools/social-cards (WhatsApp
/// only shows a large preview for an image under 300 KB), and its size.
const CARD_MAX_BYTES: u64 = 300_000;
const CARD_SIZE: (usize, usize) = (1200, 630);

/// Every page that isn't an alias, the 404 and the noindex pages included,
/// has a card that's ready to be shown large, and says what it is:
/// - `og:image` is a file of the site, a PNG or JPEG whose content matches
///   its extension, exactly 1200x630 and at most 300 KB;
/// - `twitter:card` is `summary_large_image`, and the card's alt text (for
///   `og:image` and `twitter:image`) is the page's title;
/// - robots is `max-image-preview:large`, which lets Google show the card
///   large (in Discover, for example), or `noindex, follow` when the page is
///   not indexable.
fn social_cards(site: &Site) -> Vec<String> {
    let mut problems = Vec::new();
    for (url, page) in site.pages.iter().filter(|(_, page)| !is_alias(page)) {
        problems.extend(card_problems(&site.dir, url, page));
    }
    problems
}

fn card_problems(dir: &Path, url: &str, page: &Page) -> Vec<String> {
    let mut problems = Vec::new();
    match page.meta("og:image") {
        None => problems.push(format!("{url}: no og:image")),
        Some(image) => {
            if let Err(problem) = check_card_file(dir, image) {
                problems.push(format!("{url}: og:image {image}: {problem}"));
            }
        }
    }
    if page.meta("twitter:card") != Some("summary_large_image") {
        problems.push(format!(
            "{url}: twitter:card is {:?}, want \"summary_large_image\"",
            page.meta("twitter:card")
        ));
    }
    let title = page.meta("og:title");
    for key in ["og:image:alt", "twitter:image:alt"] {
        if title.is_none() || page.meta(key) != title {
            problems.push(format!(
                "{url}: {key} is {:?}, want the og:title {title:?}",
                page.meta(key)
            ));
        }
    }
    let want = if is_indexable(url, page) {
        "max-image-preview:large"
    } else {
        "noindex, follow"
    };
    if page.meta("robots") != Some(want) {
        problems.push(format!(
            "{url}: robots is {:?}, want {want:?}",
            page.meta("robots")
        ));
    }
    problems
}

/// The file of a card's URL, found in the site directory without its `?h=`.
fn check_card_file(dir: &Path, image: &str) -> Result<(), String> {
    let path = image
        .strip_prefix(SITE)
        .ok_or("not on this site")?
        .split(['?', '#'])
        .next()
        .unwrap_or_default();
    let bytes = std::fs::read(dir.join(path)).map_err(|e| format!("can't be read: {e}"))?;
    let extension = path.rsplit('.').next().unwrap_or_default();
    match (imagesize::image_type(&bytes), extension) {
        (Ok(imagesize::ImageType::Png), "png") => {}
        (Ok(imagesize::ImageType::Jpeg), "jpg") => {}
        (Ok(_) | Err(_), _) => return Err(format!("is not a {extension} file")),
    }
    let size = imagesize::blob_size(&bytes).map_err(|e| format!("has no size: {e}"))?;
    if (size.width, size.height) != CARD_SIZE {
        return Err(format!("is {}x{}, want 1200x630", size.width, size.height));
    }
    if bytes.len() as u64 > CARD_MAX_BYTES {
        return Err(format!("is {} bytes, over {CARD_MAX_BYTES}", bytes.len()));
    }
    Ok(())
}

/// A post's BlogPosting names the same card as its og:image, as the same
/// absolute URL (tabi resolves a relative card path against the page's
/// directory, the JSON-LD has to do the same).
fn ld_image(url: &str, page: &Page) -> Vec<String> {
    if !is_dated(url, page) {
        return vec![];
    }
    let image = page
        .ld
        .iter()
        .find(|block| block["@type"] == "BlogPosting")
        .and_then(|block| block["image"].as_str());
    if image == page.meta("og:image") {
        vec![]
    } else {
        vec![format!(
            "{url}: BlogPosting image is {image:?}, want the og:image {:?}",
            page.meta("og:image")
        )]
    }
}

/// IndexNow (.github/workflows/IndexNow.yml) submits the sitemap's URLs by
/// their `<lastmod>`, so every URL needs one: a date (`YYYY-MM-DD`), or a date
/// and time with a time zone (`YYYY-MM-DDThh:mm[:ss]` plus `Z` or `±hh:mm`),
/// as Zola writes a page's `updated` (2026-12-21T15:54:00Z). The home page and
/// the blog list posts, so theirs is the newest post's date.
fn sitemap_lastmod(site: &Site) -> Vec<String> {
    let Ok(xml) = std::fs::read_to_string(site.dir.join("sitemap.xml")) else {
        return vec!["sitemap.xml: can't be read".to_string()];
    };
    let newest_post = site
        .pages
        .iter()
        .filter(|(url, _)| is_post(url))
        .filter_map(|(_, page)| page.times.get("dt-published"))
        .filter_map(|time| time.get(..10))
        .max();
    // `d` stands for a digit; every other character must match itself.
    let shaped = |s: &str, pattern: &str| {
        s.len() == pattern.len()
            && s.chars().zip(pattern.chars()).all(|(c, p)| {
                if p == 'd' {
                    c.is_ascii_digit()
                } else {
                    c == p
                }
            })
    };
    let is_lastmod = |d: &str| {
        if !d.is_ascii() {
            return false;
        }
        if shaped(d, "dddd-dd-dd") {
            return true;
        }
        let (clock, zoned) = match d.strip_suffix('Z') {
            Some(clock) => (clock, true),
            None if d.len() > 6 => {
                let (clock, zone) = d.split_at(d.len() - 6);
                (
                    clock,
                    shaped(&zone[1..], "dd:dd") && zone.starts_with(['+', '-']),
                )
            }
            None => return false,
        };
        zoned && (shaped(clock, "dddd-dd-ddTdd:dd") || shaped(clock, "dddd-dd-ddTdd:dd:dd"))
    };

    let mut problems = Vec::new();
    for entry in xml.split("<url>").skip(1) {
        let tag = |name: &str| {
            let (_, rest) = entry.split_once(&format!("<{name}>"))?;
            Some(rest.split_once(&format!("</{name}>"))?.0.trim())
        };
        let loc = tag("loc").unwrap_or("(no <loc>)");
        match tag("lastmod") {
            None => problems.push(format!("sitemap.xml: {loc} has no <lastmod>")),
            Some(d) if !is_lastmod(d) => problems.push(format!(
                "sitemap.xml: {loc} has <lastmod> {d}, not YYYY-MM-DD or YYYY-MM-DDThh:mm±hh:mm"
            )),
            Some(d) => {
                let is_list = [SITE.to_string(), format!("{SITE}blog/")];
                if is_list.iter().any(|l| l == loc) && Some(d) != newest_post {
                    problems.push(format!(
                        "sitemap.xml: {loc} has <lastmod> {d}, but the newest post is from {}",
                        newest_post.unwrap_or("(no posts)")
                    ));
                }
            }
        }
    }
    problems
}

/// All problems, one line each, in URL order.
pub fn run(site: &Site) -> Vec<String> {
    let mut problems = Vec::new();
    for (url, page) in &site.pages {
        if is_indexable(url, page) {
            for check in PAGE_CHECKS {
                problems.extend(check(url, page));
            }
        }
    }
    for check in SITE_CHECKS {
        problems.extend(check(site));
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    fn og(url: &str, kind: &str) -> Vec<String> {
        let page = Page::parse(&format!(
            r#"<meta property="og:type" content="{kind}"><h1>x</h1>"#
        ));
        og_type(url, &page)
    }

    #[test]
    fn og_type_per_kind_of_page() {
        assert!(og("/blog/a-post/", "article").is_empty());
        assert!(og("/about/", "profile").is_empty());
        assert!(og("/now/", "website").is_empty());
        assert!(og("/", "website").is_empty());
        assert_eq!(og("/now/", "article").len(), 1);
        assert_eq!(og("/blog/", "article").len(), 1);
        assert_eq!(og("/about/", "article").len(), 1);
    }

    fn og_title_problems(title: &str, og: &str) -> Vec<String> {
        let page = Page::parse(&format!(
            r#"<title>{title}</title><meta property="og:title" content="{og}">
            <meta property="og:site_name" content="Nizzlay">"#
        ));
        og_title("/x/", &page)
    }

    #[test]
    fn og_title_follows_the_title() {
        // A section sharing the site's name: the bug this check is for.
        let problems = og_title_problems("Blog \u{2022} Nizzlay", "Nizzlay");
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("want \"Blog\""), "{problems:?}");
        assert!(og_title_problems("Blog \u{2022} Nizzlay", "Blog").is_empty());
    }

    #[test]
    fn og_title_ignores_which_separator_the_site_uses() {
        assert!(og_title_problems("Blog | Nizzlay", "Blog").is_empty());
        assert_eq!(og_title_problems("Blog | Nizzlay", "Nizzlay").len(), 1);
        assert!(og_title_problems("Blog - Nizzlay", "Blog").is_empty());
    }

    #[test]
    fn og_title_with_the_site_name_first() {
        assert!(og_title_problems("Nizzlay \u{2022} Blog", "Blog").is_empty());
        assert_eq!(
            og_title_problems("Nizzlay \u{2022} Blog", "Nizzlay").len(),
            1
        );
    }

    #[test]
    fn og_title_keeps_a_separator_inside_the_page_title() {
        assert!(og_title_problems("A \u{2022} B \u{2022} Nizzlay", "A \u{2022} B").is_empty());
        assert_eq!(
            og_title_problems("A \u{2022} B \u{2022} Nizzlay", "A").len(),
            1
        );
    }

    #[test]
    fn og_title_on_the_home_page_is_the_whole_title() {
        assert!(og_title_problems("Nizzlay", "Nizzlay").is_empty());
        assert_eq!(og_title_problems("Nizzlay", "Home").len(), 1);
    }

    #[test]
    fn og_title_needs_a_title_og_title_and_site_name() {
        let site = r#"<meta property="og:site_name" content="Nizzlay">"#;
        assert!(og_title(
            "/x/",
            &Page::parse(&format!("<title>A \u{2022} Nizzlay</title>{site}"))
        )
        .is_empty());
        assert!(og_title(
            "/x/",
            &Page::parse(&format!(r#"<meta property="og:title" content="A">{site}"#))
        )
        .is_empty());
        assert!(og_title(
            "/x/",
            &Page::parse(r#"<title>A</title><meta property="og:title" content="A">"#)
        )
        .is_empty());
        // A title without the site's name can't be read.
        assert_eq!(og_title_problems("Other", "Other").len(), 1);
    }

    #[test]
    fn a_missing_og_type_is_a_problem() {
        assert_eq!(og_type("/now/", &Page::parse("<h1>x</h1>")).len(), 1);
    }

    #[test]
    fn exactly_one_h1() {
        assert_eq!(one_h1("/a/", &Page::parse("<p>none")).len(), 1);
        assert!(one_h1("/a/", &Page::parse("<h1>a</h1>")).is_empty());
        assert_eq!(one_h1("/a/", &Page::parse("<h1>a</h1><h1>b</h1>")).len(), 1);
    }

    #[test]
    fn images_need_alt_text() {
        assert!(img_alt("/a/", &Page::parse(r#"<img src=a alt="a cat">"#)).is_empty());
        assert!(img_alt("/a/", &Page::parse("<p>no images")).is_empty());
        assert_eq!(img_alt("/a/", &Page::parse("<img src=a>")).len(), 1);
        assert_eq!(
            img_alt("/a/", &Page::parse(r#"<img src=a alt="">"#)).len(),
            1
        );
        assert_eq!(
            img_alt("/a/", &Page::parse(r#"<img src=a alt="  ">"#)).len(),
            1
        );
    }

    fn described(chars: usize) -> Page {
        Page::parse(&format!(
            r#"<meta name=description content="{}">"#,
            "é".repeat(chars)
        ))
    }

    #[test]
    fn description_length_bounds() {
        assert_eq!(description_length("/a/", &described(109)).len(), 1);
        assert!(description_length("/a/", &described(110)).is_empty());
        assert!(description_length("/a/", &described(160)).is_empty());
        assert_eq!(description_length("/a/", &described(161)).len(), 1);
        assert!(description_length("/a/", &Page::parse("<p>none")).is_empty());
    }

    #[test]
    fn alias_pages_are_found_in_the_raw_html() {
        let alias = Page::parse(
            r#"<!doctype html><meta charset=utf-8><title>Redirect</title><script>window.location="https://nizzlay.com/about/"</script><noscript><meta content="0; url=https://nizzlay.com/about/" http-equiv=refresh></noscript><a href=https://nizzlay.com/about/>Click</a>"#,
        );
        assert!(is_alias(&alias));
        assert!(!is_alias(&Page::parse("<h1>x</h1>")));
        let quoted = Page::parse(r#"<meta http-equiv="refresh" content="0; url=https://x/">"#);
        assert!(is_alias(&quoted));
        assert!(!is_indexable("/old/", &alias));
    }

    #[test]
    fn noindex_and_404_are_not_indexable() {
        let noindex = Page::parse(r#"<meta name=robots content="noindex, nofollow">"#);
        assert!(!is_indexable("/tags/x/", &noindex));
        assert!(!is_indexable("/404.html", &Page::parse("<h1>x</h1>")));
        assert!(is_indexable("/now/", &Page::parse("<h1>x</h1>")));
    }

    #[test]
    fn posts_are_blog_slugs() {
        assert!(is_post("/blog/x/"));
        assert!(!is_post("/blog/"));
        assert!(!is_post("/blog/page/2/"));
        assert!(!is_post("/about/"));
    }

    /// A dated standalone page, as the templates render it: the dates are in
    /// the meta tags only, as info-page.html has no h-entry.
    const DATED_HEAD: &str = r#"<html lang=en><link rel=canonical href="https://nizzlay.com/privacy/">
        <meta property="og:title" content="Privacy"><meta property="og:type" content="article">
        <meta property="article:published_time" content="2023-10-31">
        <meta property="article:modified_time" content="2024-01-02">
        <meta property="article:author" content="https://nizzlay.com/about/">"#;
    const DATED_LD: &str = r#"<script type="application/ld+json">{"@context":"https://schema.org","@type":"BlogPosting",
        "headline":"Privacy","datePublished":"2023-10-31","dateModified":"2024-01-02","inLanguage":"en",
        "url":"https://nizzlay.com/privacy/","mainEntityOfPage":"https://nizzlay.com/privacy/",
        "author":{"@type":"Person","@id":"https://nizzlay.com/#person","name":"Niels Gouman","url":"https://nizzlay.com/"},
        "publisher":{"@id":"https://nizzlay.com/#person"}}</script>"#;

    #[test]
    fn a_dated_standalone_page_is_an_article() {
        let page = Page::parse(&format!("{DATED_HEAD}<h1>x</h1>{DATED_LD}"));
        assert!(is_dated("/privacy/", &page));
        assert!(og_type("/privacy/", &page).is_empty());
        assert!(og_fields("/privacy/", &page).is_empty());
        assert!(ld_json("/privacy/", &page).is_empty());
        assert!(ld_image("/privacy/", &page).is_empty());
        // Its BlogPosting is required, not just allowed.
        let bare = Page::parse(&format!("{DATED_HEAD}<h1>x</h1>"));
        assert_eq!(ld_json("/privacy/", &bare).len(), 1);
        let website = Page::parse(
            &format!("{DATED_HEAD}<h1>x</h1>{DATED_LD}")
                .replace("content=\"article\"", "content=\"website\""),
        );
        assert_eq!(og_type("/privacy/", &website).len(), 1);
    }

    /// A standalone page's head: canonical, og:title and a description.
    const STANDALONE_HEAD: &str = r#"<html lang=en><link rel=canonical href="https://nizzlay.com/now/">
        <meta property="og:title" content="Now"><meta property="og:type" content="website">
        <meta name=description content="What I am up to">"#;

    fn standalone_json(kind: &str, url: &str) -> String {
        format!(
            r#"<script type="application/ld+json">{{"@context":"https://schema.org","@type":"{kind}",
            "@id":"{url}","url":"{url}","name":"Now","description":"What I am up to","inLanguage":"en",
            "isPartOf":{{"@type":"WebSite","@id":"https://nizzlay.com/#website","name":"Nizzlay","url":"https://nizzlay.com/"}},
            "author":{{"@type":"Person","@id":"https://nizzlay.com/#person","name":"Niels Gouman","url":"https://nizzlay.com/"}}}}</script>"#
        )
    }

    fn standalone(ld: &str) -> Page {
        Page::parse(&format!("{STANDALONE_HEAD}<h1>x</h1>{ld}"))
    }

    #[test]
    fn an_undated_standalone_page_is_a_webpage() {
        let page = standalone(&standalone_json("WebPage", "https://nizzlay.com/now/"));
        assert!(!is_dated("/now/", &page));
        assert!(og_type("/now/", &page).is_empty());
        assert!(og_fields("/now/", &page).is_empty());
        assert!(ld_json("/now/", &page).is_empty());
    }

    #[test]
    fn a_standalone_page_without_json_ld_is_a_problem() {
        let problems = ld_json("/now/", &standalone(""));
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("exactly one"), "{problems:?}");
    }

    #[test]
    fn a_standalone_page_has_exactly_one_block() {
        let ld = standalone_json("WebPage", "https://nizzlay.com/now/");
        let problems = ld_json("/now/", &standalone(&format!("{ld}{ld}")));
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("exactly one"), "{problems:?}");
    }

    #[test]
    fn a_standalone_page_names_its_own_url() {
        let wrong = standalone(&standalone_json("WebPage", "https://nizzlay.com/uses/"));
        // Both @id and url are wrong.
        assert_eq!(ld_json("/now/", &wrong).len(), 2);
    }

    #[test]
    fn a_standalone_page_has_the_og_title_as_its_name() {
        let ld =
            standalone_json("WebPage", "https://nizzlay.com/now/").replace("\"Now\"", "\"Then\"");
        let problems = ld_json("/now/", &standalone(&ld));
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("/now/: JSON-LD name"), "{problems:?}");
    }

    #[test]
    fn a_standalone_page_is_part_of_the_website() {
        let ld = standalone_json("WebPage", "https://nizzlay.com/now/")
            .replace("nizzlay.com/#website", "nizzlay.com/#site");
        let problems = ld_json("/now/", &standalone(&ld));
        assert_eq!(problems.len(), 1);
        assert!(
            problems[0].contains("/now/: JSON-LD isPartOf.@id"),
            "{problems:?}"
        );
    }

    #[test]
    fn a_standalone_page_has_the_meta_description() {
        let ld = standalone_json("WebPage", "https://nizzlay.com/now/")
            .replace("What I am up to", "Something else");
        let problems = ld_json("/now/", &standalone(&ld));
        assert_eq!(problems.len(), 1);
        assert!(
            problems[0].contains("/now/: JSON-LD description"),
            "{problems:?}"
        );
        // Without a meta description, none is required.
        let no_description = standalone_json("WebPage", "https://nizzlay.com/now/")
            .replace(r#""description":"What I am up to","#, "");
        let html =
            STANDALONE_HEAD.replace(r#"<meta name=description content="What I am up to">"#, "");
        let page = Page::parse(&format!("{html}<h1>x</h1>{no_description}"));
        assert!(ld_json("/now/", &page).is_empty());
    }

    #[test]
    fn a_contact_page_is_allowed() {
        let ld = standalone_json("ContactPage", "https://nizzlay.com/now/");
        assert!(ld_json("/now/", &standalone(&ld)).is_empty());
    }

    #[test]
    fn a_section_is_a_collectionpage() {
        let head = STANDALONE_HEAD
            .replace("/now/", "/blog/")
            .replace("\"Now\"", "\"Blog\"");
        let ld = standalone_json("CollectionPage", "https://nizzlay.com/blog/")
            .replace("\"Now\"", "\"Blog\"");
        let page = Page::parse(&format!("{head}<h1>x</h1>{ld}"));
        assert!(ld_json("/blog/", &page).is_empty());
    }

    #[test]
    fn a_standalone_page_of_another_type_is_a_problem() {
        let ld = standalone_json("Article", "https://nizzlay.com/now/");
        let problems = ld_json("/now/", &standalone(&ld));
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("/now/: JSON-LD @type"), "{problems:?}");
    }

    const POST_HEAD: &str = r#"<html lang=nl><link rel=canonical href="https://nizzlay.com/blog/a/">
        <meta property="og:title" content="A post"><meta name=description content="About it">"#;
    const POST_META: &str = r#"<meta property="article:published_time" content="2020-01-02">
        <meta property="article:author" content="https://nizzlay.com/about/">"#;
    const POST_BODY: &str = r#"<time class=dt-published datetime=2020-01-02></time>
        <a class=p-category>One</a><a class=p-category>Two</a>"#;

    fn person() -> Value {
        super::person()
    }

    fn post_ld(extra: &str) -> String {
        format!(
            r#"<script type="application/ld+json">{{"@context":"https://schema.org","@type":"BlogPosting",
            "headline":"A post","datePublished":"2020-01-02","inLanguage":"nl",
            "url":"https://nizzlay.com/blog/a/","mainEntityOfPage":"https://nizzlay.com/blog/a/",
            "description":"About it","articleSection":"One","keywords":["One","Two"],
            "author":{{"@type":"Person","@id":"https://nizzlay.com/#person","name":"Niels Gouman","url":"https://nizzlay.com/"}},
            "publisher":{{"@id":"https://nizzlay.com/#person"}}{extra}}}</script>"#
        )
    }

    fn post_meta_full() -> String {
        format!(
            r#"{POST_META}<meta property="article:section" content="One">
            <meta property="article:tag" content="One"><meta property="article:tag" content="Two">"#
        )
    }

    #[test]
    fn a_post_has_its_article_fields() {
        let good = Page::parse(&format!("{POST_HEAD}{}{POST_BODY}", post_meta_full()));
        assert!(og_fields("/blog/a/", &good).is_empty());
        let missing = Page::parse(&format!("{POST_HEAD}{POST_BODY}"));
        assert_eq!(og_fields("/blog/a/", &missing).len(), 4);
    }

    #[test]
    fn modified_time_follows_the_updated_date() {
        let body = format!(r#"{POST_BODY}<time class=dt-updated datetime=2021-03-04></time>"#);
        let without = Page::parse(&format!("{POST_HEAD}{}{body}", post_meta_full()));
        assert_eq!(og_fields("/blog/a/", &without).len(), 1);
        let with = Page::parse(&format!(
            r#"{POST_HEAD}{}<meta property="article:modified_time" content="2021-03-04">{body}"#,
            post_meta_full()
        ));
        assert!(og_fields("/blog/a/", &with).is_empty());
    }

    #[test]
    fn a_post_without_tags_has_no_section() {
        let page = Page::parse(&format!(
            r#"{POST_HEAD}{POST_META}<time class=dt-published datetime=2020-01-02></time>"#
        ));
        assert!(og_fields("/blog/a/", &page).is_empty());
        let stray = Page::parse(&format!(
            r#"{POST_HEAD}{POST_META}<meta property="article:section" content="One">
            <time class=dt-published datetime=2020-01-02></time>"#
        ));
        assert_eq!(og_fields("/blog/a/", &stray).len(), 1);
    }

    #[test]
    fn the_profile_page_has_profile_fields_and_nothing_else_does() {
        let profile = Page::parse(
            r#"<meta property="profile:first_name" content=Niels>
            <meta property="profile:last_name" content=Gouman>
            <meta property="profile:username" content=Nizzlay>"#,
        );
        assert!(og_fields("/about/", &profile).is_empty());
        assert_eq!(og_fields("/now/", &profile).len(), 3);
        assert_eq!(og_fields("/about/", &Page::parse("<p>")).len(), 3);
    }

    #[test]
    fn other_pages_have_no_article_fields() {
        let page = Page::parse(r#"<meta property="article:author" content="x">"#);
        assert_eq!(og_fields("/now/", &page).len(), 1);
        assert!(og_fields("/now/", &Page::parse("<p>")).is_empty());
    }

    #[test]
    fn a_post_has_one_blogposting() {
        let good = Page::parse(&format!("{POST_HEAD}{POST_BODY}{}", post_ld("")));
        assert!(ld_json("/blog/a/", &good).is_empty());
        assert_eq!(
            ld_json("/blog/a/", &Page::parse(&format!("{POST_HEAD}{POST_BODY}"))).len(),
            1
        );
        let twice = Page::parse(&format!("{POST_HEAD}{POST_BODY}{0}{0}", post_ld("")));
        assert_eq!(ld_json("/blog/a/", &twice).len(), 1);
        let wrong = post_ld("").replace("A post", "Another");
        let wrong = Page::parse(&format!("{POST_HEAD}{POST_BODY}{wrong}"));
        assert_eq!(ld_json("/blog/a/", &wrong).len(), 1);
    }

    #[test]
    fn blogposting_has_date_modified_and_image_when_the_page_does() {
        let head =
            format!(r#"{POST_HEAD}<meta property="og:image" content="https://nizzlay.com/c.png">"#);
        let body = format!(r#"{POST_BODY}<time class=dt-updated datetime=2021-03-04></time>"#);
        let extra = r#","dateModified":"2021-03-04","image":"https://nizzlay.com/c.png""#;
        let good = Page::parse(&format!("{head}{body}{}", post_ld(extra)));
        assert!(ld_json("/blog/a/", &good).is_empty());
        let missing = Page::parse(&format!("{head}{body}{}", post_ld("")));
        assert_eq!(ld_json("/blog/a/", &missing).len(), 1);
    }

    #[test]
    fn invalid_json_ld_is_a_problem() {
        let page = Page::parse(r#"<script type="application/ld+json">{oops</script>"#);
        let problems = ld_json("/now/", &page);
        assert!(problems.iter().any(|p| p.contains("does not parse")));
    }

    #[test]
    fn the_home_page_has_a_site_and_a_person() {
        let graph = json!({"@context": "https://schema.org", "@graph": [
            {"@type": "WebSite", "@id": "https://nizzlay.com/#website", "url": "https://nizzlay.com/",
             "name": "Nizzlay", "inLanguage": "en", "publisher": {"@id": "https://nizzlay.com/#person"}},
            person()]});
        let html = format!(r#"<script type="application/ld+json">{graph}</script>"#);
        assert!(ld_json("/", &Page::parse(&html)).is_empty());
        assert_eq!(ld_json("/", &Page::parse("<p>")).len(), 1);
        // The home page's graph is not a standalone page's block.
        assert!(!ld_json("/now/", &Page::parse(&html)).is_empty());
    }

    #[test]
    fn the_profile_page_has_a_profilepage() {
        let ld = json!({"@context": "https://schema.org", "@type": "ProfilePage",
            "url": "https://nizzlay.com/about/", "mainEntity": person()});
        let html = format!(r#"<script type="application/ld+json">{ld}</script>"#);
        assert!(ld_json("/about/", &Page::parse(&html)).is_empty());
        assert_eq!(ld_json("/about/", &Page::parse("<p>")).len(), 1);
    }

    /// A site in a temp directory with the given sitemap and one post per
    /// `dt-published` date.
    fn site_with_sitemap(sitemap: &str, published: &[&str]) -> Site {
        let dir = std::env::temp_dir().join(format!(
            "seo-check-sitemap-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("sitemap.xml"), sitemap).unwrap();
        let mut site = Site {
            dir,
            pages: Default::default(),
        };
        for (i, date) in published.iter().enumerate() {
            let html = format!("<time class=dt-published datetime={date}></time>");
            site.pages
                .insert(format!("/blog/post-{i}/"), Page::parse(&html));
        }
        site
    }

    fn sitemap(entries: &[(&str, Option<&str>)]) -> String {
        let urls: String = entries
            .iter()
            .map(|(loc, lastmod)| match lastmod {
                Some(d) => format!("<url><loc>{loc}</loc><lastmod>{d}</lastmod></url>"),
                None => format!("<url><loc>{loc}</loc></url>"),
            })
            .collect();
        format!(r#"<?xml version="1.0"?><urlset xmlns="x">{urls}</urlset>"#)
    }

    #[test]
    fn every_sitemap_url_has_a_lastmod_and_the_lists_have_the_newest_posts() {
        let published = ["2024-05-01", "2025-03-09T10:00:00+01:00", "2023-01-01"];
        let good = sitemap(&[
            ("https://nizzlay.com/", Some("2025-03-09")),
            ("https://nizzlay.com/blog/", Some("2025-03-09")),
            ("https://nizzlay.com/now/", Some("2020-01-01")),
        ]);
        assert!(sitemap_lastmod(&site_with_sitemap(&good, &published)).is_empty());

        let missing = sitemap(&[
            ("https://nizzlay.com/", Some("2025-03-09")),
            ("https://nizzlay.com/blog/", Some("2025-03-09")),
            ("https://nizzlay.com/now/", None),
        ]);
        assert_eq!(
            sitemap_lastmod(&site_with_sitemap(&missing, &published)).len(),
            1
        );

        let malformed = sitemap(&[
            ("https://nizzlay.com/", Some("2025-03-09")),
            ("https://nizzlay.com/blog/", Some("2025-03-09")),
            ("https://nizzlay.com/now/", Some("2020-1-1")),
        ]);
        assert_eq!(
            sitemap_lastmod(&site_with_sitemap(&malformed, &published)).len(),
            1
        );

        let stale = sitemap(&[
            ("https://nizzlay.com/", Some("2024-05-01")),
            ("https://nizzlay.com/blog/", Some("2025-03-09")),
        ]);
        assert_eq!(
            sitemap_lastmod(&site_with_sitemap(&stale, &published)).len(),
            1
        );
    }

    #[test]
    fn a_lastmod_may_have_a_time_with_its_time_zone() {
        let published = ["2025-03-09"];
        let lists = [
            ("https://nizzlay.com/", Some("2025-03-09")),
            ("https://nizzlay.com/blog/", Some("2025-03-09")),
        ];
        let with = |lastmod: &str| {
            let mut entries = lists.to_vec();
            entries.push(("https://nizzlay.com/now/", Some(lastmod)));
            sitemap_lastmod(&site_with_sitemap(&sitemap(&entries), &published))
        };
        for good in [
            "2026-12-21T15:54:00+01:00",
            "2026-12-21T15:54+02:00",
            "2026-12-21T14:54:00Z",
        ] {
            assert!(with(good).is_empty(), "{good}");
        }
        for bad in [
            "2026-12-21T15:54:00",
            "2026-12-21T15:54:00+0100",
            "2026-12-21 15:54+01:00",
            "2026-12-21T15+01:00",
        ] {
            assert_eq!(with(bad).len(), 1, "{bad}");
        }
    }

    /// A site in a temp directory with the given files (path under the site,
    /// bytes) and pages (URL, HTML), named after the test.
    fn card_site(name: &str, files: &[(&str, Vec<u8>)], pages: &[(&str, &str)]) -> Site {
        let dir = std::env::temp_dir().join(format!("seo-check-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (path, bytes) in files {
            let file = dir.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, bytes).unwrap();
        }
        let mut site = Site {
            dir,
            pages: Default::default(),
        };
        for (url, html) in pages {
            site.pages.insert(url.to_string(), Page::parse(html));
        }
        site
    }

    /// The header of a PNG that says it is `w` x `h`, padded to `len` bytes.
    fn png(w: u32, h: u32, len: usize) -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        bytes.extend(w.to_be_bytes());
        bytes.extend(h.to_be_bytes());
        bytes.extend([8, 2, 0, 0, 0]);
        bytes.resize(len, 0);
        bytes
    }

    /// The same for a JPEG, which has the size in its start-of-frame marker.
    fn jpeg(w: u16, h: u16) -> Vec<u8> {
        let mut bytes = vec![0xFF, 0xD8, 0xFF, 0xC0, 0, 17, 8];
        bytes.extend(h.to_be_bytes());
        bytes.extend(w.to_be_bytes());
        bytes.extend([3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]);
        bytes
    }

    /// A page with a card and everything else about it that's right.
    fn card_page(image: &str, robots: &str) -> String {
        format!(
            r#"<meta name="robots" content="{robots}"><meta property="og:title" content="T">
            <meta property="og:image" content="{image}"><meta name="twitter:card" content="summary_large_image">
            <meta property="og:image:alt" content="T"><meta name="twitter:image:alt" content="T">"#
        )
    }

    fn cards(name: &str, files: &[(&str, Vec<u8>)], html: &str) -> Vec<String> {
        social_cards(&card_site(name, files, &[("/x/", html)]))
    }

    const CARD: &str = "https://nizzlay.com/img/card.png?h=0123456789abcdef";
    const MAX: &str = "max-image-preview:large";

    #[test]
    fn a_page_with_a_good_card_has_no_problems() {
        let files = [("img/card.png", png(1200, 630, 1000))];
        assert!(cards("good-png", &files, &card_page(CARD, MAX)).is_empty());
        let files = [("img/card.jpg", jpeg(1200, 630))];
        let image = "https://nizzlay.com/img/card.jpg?h=0123456789abcdef";
        assert!(cards("good-jpg", &files, &card_page(image, MAX)).is_empty());
    }

    #[test]
    fn the_card_must_exist_and_be_a_real_1200_by_630_image_under_300_kb() {
        let bad: [(&str, Vec<u8>); 5] = [
            ("wrong size", png(1200, 600, 1000)),
            ("too big", png(1200, 630, 300_001)),
            ("jpeg named png", jpeg(1200, 630)),
            ("not an image", b"hello".to_vec()),
            ("a webp", b"RIFF\0\0\0\0WEBPVP8 ".to_vec()),
        ];
        for (what, bytes) in bad {
            let files = [("img/card.png", bytes)];
            let got = cards(
                &format!("bad-{}", what.replace(' ', "-")),
                &files,
                &card_page(CARD, MAX),
            );
            assert_eq!(got.len(), 1, "{what}: {got:?}");
        }
        assert_eq!(cards("missing-file", &[], &card_page(CARD, MAX)).len(), 1);
        assert_eq!(
            cards(
                "no-og-image",
                &[],
                "<meta name=robots content=max-image-preview:large>"
            )
            .len(),
            4
        );
    }

    #[test]
    fn a_page_needs_a_large_summary_card_and_alt_texts_that_are_its_title() {
        let files = [("img/card.png", png(1200, 630, 1000))];
        let page = card_page(CARD, MAX);
        for (broken, name) in [
            (page.replace("summary_large_image", "summary"), "summary"),
            (
                page.replace(
                    r#"og:image:alt" content="T""#,
                    r#"og:image:alt" content="x""#,
                ),
                "og-alt",
            ),
            (
                page.replace(
                    r#"twitter:image:alt" content="T""#,
                    r#"twitter:image:alt" content="""#,
                ),
                "tw-alt",
            ),
        ] {
            assert_eq!(cards(name, &files, &broken).len(), 1, "{name}");
        }
    }

    #[test]
    fn robots_is_max_image_preview_when_indexable_and_noindex_follow_when_not() {
        let files = [("img/card.png", png(1200, 630, 1000))];
        for (robots, ok) in [
            (MAX, true),
            ("noindex, follow", true),
            ("noindex", false),
            ("max-image-preview:large, index", false),
            ("max-image-preview:standard", false),
        ] {
            let got = cards("robots", &files, &card_page(CARD, robots));
            assert_eq!(got.is_empty(), ok, "{robots}: {got:?}");
        }
        let no_robots = card_page(CARD, MAX).replace("robots", "generator");
        assert_eq!(cards("no-robots", &files, &no_robots).len(), 1);
    }

    #[test]
    fn aliases_have_no_card_but_the_404_and_noindex_pages_do() {
        let files = [("img/card.png", png(1200, 630, 1000))];
        let alias = r#"<noscript><meta http-equiv="refresh" content="0; url=/x/"></noscript>"#;
        let site = card_site(
            "alias-404",
            &files,
            &[
                ("/old/", alias),
                ("/404.html", &card_page(CARD, "noindex, follow")),
                ("/tags/a/", "<meta name=robots content='noindex, follow'>"),
            ],
        );
        let got = social_cards(&site);
        assert_eq!(got.len(), 4, "{got:?}");
        assert!(got.iter().all(|p| p.starts_with("/tags/a/")));
    }

    #[test]
    fn a_blogposting_image_is_the_og_image() {
        let page = |ld: &str| {
            Page::parse(&format!(
                r#"<meta property="og:image" content="https://nizzlay.com/a.png">
                <script type="application/ld+json">{ld}</script>"#
            ))
        };
        let url = "/blog/x/";
        let good = r#"{"@type":"BlogPosting","image":"https://nizzlay.com/a.png"}"#;
        assert!(ld_image(url, &page(good)).is_empty());
        let other = r#"{"@type":"BlogPosting","image":"https://nizzlay.com/blog/x/a.png"}"#;
        assert_eq!(ld_image(url, &page(other)).len(), 1);
        let none = r#"{"@type":"BlogPosting"}"#;
        assert_eq!(ld_image(url, &page(none)).len(), 1);
        assert!(ld_image("/now/", &page(other)).is_empty());
    }

    #[test]
    fn run_skips_what_is_not_indexable() {
        let files = [
            ("img/card.png", png(1200, 630, 1000)),
            ("sitemap.xml", b"<urlset></urlset>".to_vec()),
        ];
        let mut site = card_site("run-skips", &files, &[]);
        let now = format!("<h1>x</h1>{}", card_page(CARD, MAX));
        site.pages.insert("/now/".into(), Page::parse(&now));
        // No h1 and no og:type: not checked, as it's not in search results.
        let not_found = format!("<p>{}", card_page(CARD, "noindex, follow"));
        site.pages
            .insert("/404.html".into(), Page::parse(&not_found));
        // /now/ has no og:type and no JSON-LD; the 404 has neither and is
        // not reported.
        let got = run(&site);
        assert_eq!(got.len(), 2, "{got:?}");
        assert!(got.iter().all(|p| p.starts_with("/now/")), "{got:?}");
    }
}
