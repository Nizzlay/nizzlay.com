//! The checks on the built site, each a function from a page (or the whole
//! site) to a list of problems. Add a check by writing the function and
//! listing it in PAGE_CHECKS or SITE_CHECKS; `run` applies them to the
//! indexable pages only, as nothing else is in the search results.

use crate::page::{Page, Site};
use serde_json::{json, Value};

/// The page about the author, whose og:type is "profile". Must match
/// config.toml's `extra.profile_page` ("pages/about.md").
pub const PROFILE_URL: &str = "/about/";

pub type PageCheck = fn(&str, &Page) -> Vec<String>;
pub type SiteCheck = fn(&Site) -> Vec<String>;

pub const PAGE_CHECKS: &[PageCheck] = &[og_type, one_h1, description_length, og_fields, ld_json, img_alt];
pub const SITE_CHECKS: &[SiteCheck] = &[sitemap_lastmod];

/// A blog post: `/blog/<slug>/`.
pub fn is_post(url: &str) -> bool {
    url.strip_prefix("/blog/")
        .and_then(|rest| rest.strip_suffix('/'))
        .is_some_and(|slug| !slug.is_empty() && !slug.contains('/'))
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
    let want = if is_post(url) {
        "article"
    } else if url == PROFILE_URL {
        "profile"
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

fn person() -> Value {
    json!({
        "@type": "Person", "@id": PERSON_ID, "name": "Niels Gouman",
        "givenName": "Niels", "familyName": "Gouman", "alternateName": "Nizzlay",
        "url": SITE,
        "sameAs": ["https://indieweb.social/@nizzlay", "https://www.linkedin.com/in/nielsgouman/"],
    })
}

/// The Open Graph fields that go with the og:type: `article:*` on posts and
/// `profile:*` on the profile page, and nothing of either elsewhere.
fn og_fields(url: &str, page: &Page) -> Vec<String> {
    let mut problems = Vec::new();
    let mut expect = |key: &str, want: Option<&str>| {
        let got = page.meta(key);
        if got != want {
            problems.push(format!("{url}: {key} is {got:?}, want {want:?}"));
        }
    };
    let post = is_post(url);
    let published = page.times.get("dt-published").map(String::as_str);
    let updated = page.times.get("dt-updated").map(String::as_str);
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

/// The JSON-LD: every block parses; a post is described by one BlogPosting,
/// the home page by the site and its author, `/about/` by a ProfilePage, and
/// no other page has any.
fn ld_json(url: &str, page: &Page) -> Vec<String> {
    let mut problems: Vec<String> = page
        .ld_errors
        .iter()
        .map(|e| format!("{url}: JSON-LD does not parse: {e}"))
        .collect();
    let want: Vec<Value> = if is_post(url) {
        match blog_posting(page) {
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
                    "@type": "WebSite", "@id": "https://nizzlay.com/#website", "url": SITE,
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
        vec![]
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

/// What a post's BlogPosting should say, from the rest of the page.
fn blog_posting(page: &Page) -> Option<Value> {
    let canonical = page.canonical.as_deref()?;
    let mut posting = json!({
        "@context": "https://schema.org",
        "@type": "BlogPosting",
        "headline": page.meta("og:title")?,
        "datePublished": page.times.get("dt-published")?,
        "inLanguage": page.lang,
        "url": canonical,
        "mainEntityOfPage": canonical,
        "author": {"@type": "Person", "@id": PERSON_ID, "name": "Niels Gouman", "url": SITE},
        "publisher": {"@id": PERSON_ID},
    });
    let optional = [
        (
            "dateModified",
            page.times.get("dt-updated").map(|t| json!(t)),
        ),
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

/// IndexNow (.github/workflows/IndexNow.yml) submits the sitemap's URLs by
/// their `<lastmod>`, so every URL needs one, a date (`YYYY-MM-DD`). The home
/// page and the blog list posts, so theirs is the newest post's date.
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
    let is_date = |d: &str| {
        d.len() == 10
            && d.char_indices().all(|(i, c)| match i {
                4 | 7 => c == '-',
                _ => c.is_ascii_digit(),
            })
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
            Some(d) if !is_date(d) => problems.push(format!(
                "sitemap.xml: {loc} has <lastmod> {d}, not YYYY-MM-DD"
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
        assert_eq!(img_alt("/a/", &Page::parse(r#"<img src=a alt="">"#)).len(), 1);
        assert_eq!(img_alt("/a/", &Page::parse(r#"<img src=a alt="  ">"#)).len(), 1);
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
        assert_eq!(ld_json("/now/", &page).len(), 1);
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
        assert_eq!(ld_json("/now/", &Page::parse(&html)).len(), 1);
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
    fn run_skips_what_is_not_indexable() {
        let mut site = site_with_sitemap("<urlset></urlset>", &[]);
        site.pages.insert("/now/".into(), Page::parse("<h1>x</h1>"));
        site.pages
            .insert("/404.html".into(), Page::parse("<p>no h1, no og:type"));
        assert_eq!(run(&site).len(), 1);
    }
}
