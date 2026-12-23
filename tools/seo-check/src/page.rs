//! Reads a built page's HTML into the few things the checks look at, and
//! loads all the pages of a built site, keyed by URL path. Parsing once here
//! keeps the checks short, and lets them be tested on small inline pages.

use scraper::{Html, Selector};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub struct Page {
    /// The HTML as it was, for what a parser hides (a meta refresh inside
    /// `<noscript>` is text to it).
    pub raw: String,
    /// The text of `<title>`, when the page has one.
    pub title: Option<String>,
    /// `<meta>` tags as (lowercased name, property or http-equiv, content).
    pub meta: Vec<(String, String)>,
    /// How many `<h1>` the page has.
    pub h1: usize,
    /// The attributes of every `<img>`.
    pub imgs: Vec<BTreeMap<String, String>>,
    /// The text of the `a.p-category` links, a post's tags.
    pub tags: Vec<String>,
    /// The JSON-LD blocks that parsed.
    pub ld: Vec<serde_json::Value>,
    /// What was wrong with the JSON-LD blocks that didn't.
    pub ld_errors: Vec<String>,
    /// `dt-published` / `dt-updated` to their `datetime`.
    pub times: BTreeMap<String, String>,
    /// `<html lang>`, empty when missing.
    pub lang: String,
    /// `<link rel=canonical>`'s href.
    pub canonical: Option<String>,
}

fn selector(css: &str) -> Selector {
    Selector::parse(css).expect("a valid selector")
}

impl Page {
    pub fn parse(html: &str) -> Page {
        let doc = Html::parse_document(html);

        let meta = doc
            .select(&selector("meta"))
            .filter_map(|m| {
                let el = m.value();
                let key = el
                    .attr("name")
                    .or_else(|| el.attr("property"))
                    .or_else(|| el.attr("http-equiv"))?;
                Some((key.to_lowercase(), el.attr("content")?.to_string()))
            })
            .collect();

        let imgs = doc
            .select(&selector("img"))
            .map(|img| {
                img.value()
                    .attrs()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect()
            })
            .collect();

        let tags = doc
            .select(&selector("a.p-category"))
            .map(|a| a.text().collect::<String>().trim().to_string())
            .collect();

        let mut ld = Vec::new();
        let mut ld_errors = Vec::new();
        for script in doc.select(&selector(r#"script[type="application/ld+json"]"#)) {
            let text = script.text().collect::<String>();
            match serde_json::from_str(&text) {
                Ok(value) => ld.push(value),
                Err(e) => ld_errors.push(e.to_string()),
            }
        }

        let mut times = BTreeMap::new();
        for class in ["dt-published", "dt-updated"] {
            let found = doc
                .select(&selector(&format!("time.{class}")))
                .chain(doc.select(&selector(&format!(".{class}[datetime]"))))
                .find_map(|t| t.value().attr("datetime"));
            if let Some(datetime) = found {
                times.insert(class.to_string(), datetime.to_string());
            }
        }

        Page {
            raw: html.to_string(),
            title: doc
                .select(&selector("title"))
                .next()
                .map(|t| t.text().collect::<String>()),
            meta,
            h1: doc.select(&selector("h1")).count(),
            imgs,
            tags,
            ld,
            ld_errors,
            times,
            lang: doc
                .select(&selector("html"))
                .next()
                .and_then(|h| h.value().attr("lang"))
                .unwrap_or("")
                .to_string(),
            canonical: doc
                .select(&selector(r#"link[rel="canonical"]"#))
                .next()
                .and_then(|l| l.value().attr("href"))
                .map(str::to_string),
        }
    }

    /// The first `<meta>` with this (lowercase) name, property or http-equiv.
    pub fn meta(&self, key: &str) -> Option<&str> {
        self.meta_all(key).into_iter().next()
    }

    pub fn meta_all(&self, key: &str) -> Vec<&str> {
        self.meta
            .iter()
            .filter(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
            .collect()
    }
}

pub struct Site {
    pub dir: PathBuf,
    /// URL path to page: `blog/x/index.html` is `/blog/x/`, `404.html` is
    /// `/404.html`.
    pub pages: BTreeMap<String, Page>,
}

fn collect_html(dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_html(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "html") {
            out.push(path);
        }
    }
    Ok(())
}

fn url_of(relative: &Path) -> String {
    let path = relative.to_string_lossy().replace('\\', "/");
    match path.strip_suffix("index.html") {
        Some(dir) if dir.is_empty() || dir.ends_with('/') => format!("/{dir}"),
        _ => format!("/{path}"),
    }
}

impl Site {
    pub fn load(dir: &Path) -> io::Result<Site> {
        let mut files = Vec::new();
        collect_html(dir, &mut files)?;
        let mut pages = BTreeMap::new();
        for file in files {
            let url = url_of(file.strip_prefix(dir).expect("inside the site directory"));
            pages.insert(url, Page::parse(&fs::read_to_string(&file)?));
        }
        Ok(Site {
            dir: dir.to_path_buf(),
            pages,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_follow_the_paths() {
        assert_eq!(url_of(Path::new("index.html")), "/");
        assert_eq!(url_of(Path::new("blog/x/index.html")), "/blog/x/");
        assert_eq!(url_of(Path::new("404.html")), "/404.html");
    }

    #[test]
    fn parse_reads_the_basics() {
        let page = Page::parse(
            r#"<html lang=nl><meta property="og:type" content=article><h1>A</h1>
            <a class=p-category>tag </a><time class=dt-published datetime=2020-01-02></time>
            <link rel=canonical href=https://x/><img src=a.png alt=b>"#,
        );
        assert_eq!(page.lang, "nl");
        assert_eq!(page.title, None);
        assert_eq!(page.meta("og:type"), Some("article"));
        assert_eq!(page.h1, 1);
        assert_eq!(page.tags, ["tag"]);
        assert_eq!(page.times["dt-published"], "2020-01-02");
        assert_eq!(page.canonical.as_deref(), Some("https://x/"));
        assert_eq!(page.imgs[0]["alt"], "b");
    }
}
