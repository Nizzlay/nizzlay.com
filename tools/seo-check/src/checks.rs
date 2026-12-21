//! The checks on the built site, each a function from a page (or the whole
//! site) to a list of problems. Add a check by writing the function and
//! listing it in PAGE_CHECKS or SITE_CHECKS; `run` applies them to the
//! indexable pages only, as nothing else is in the search results.

use crate::page::{Page, Site};

/// The page about the author, whose og:type is "profile".
pub const PROFILE_URL: &str = "/about/";

pub type PageCheck = fn(&str, &Page) -> Vec<String>;
pub type SiteCheck = fn(&Site) -> Vec<String>;

pub const PAGE_CHECKS: &[PageCheck] = &[og_type, one_h1, description_length];
pub const SITE_CHECKS: &[SiteCheck] = &[];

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

    #[test]
    fn run_skips_what_is_not_indexable() {
        let mut site = Site {
            dir: Default::default(),
            pages: Default::default(),
        };
        site.pages.insert("/now/".into(), Page::parse("<h1>x</h1>"));
        site.pages
            .insert("/404.html".into(), Page::parse("<p>no h1, no og:type"));
        assert_eq!(run(&site).len(), 1);
    }
}
