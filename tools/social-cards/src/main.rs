//! Renders a social media card for each page: a 1200×630 image with the
//! page's first image (or the profile picture), its title, its description
//! when the title is short, and "Nizzlay.com".
//! It saves the card as static/img/social_cards/<name>.png or .jpg, and sets
//! it as `[extra] social_media_card` in the page's front matter, which tabi
//! uses for og:image and twitter:image.
//!
//! This replaces osc.garden's approach, which takes a screenshot of each page
//! in a headless browser, with a rendered design: no browser, the same bytes
//! for the same page every time, and the card includes the page's image.
//!
//! Usage, from the repo root: social-cards [--all | <file.md>...]
//! It handles content/_index.md, content/blog/_index.md, content/blog/*.md
//! and content/pages/*.md (except content/pages/_index.md), skips drafts and
//! pages with `render = false`, and ignores any other file. `--all` is every
//! file it handles. For each page it prints the card's path, and the page's
//! path only when it rewrote the page (a page whose front matter is already
//! right isn't printed, so staging doesn't take along edits the owner left
//! unstaged), one per line (and a card it deleted, see write_card), so the
//! pre-commit hook can stage them. It exits 1 naming the file and the problem
//! when a card can't be made.

mod front_matter;
mod layout;
mod render;
mod source;

use render::Format;
use std::fs;
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

/// Where the cards go, and how the front matter refers to them (relative to
/// `static/`).
const CARD_DIR: &str = "static/img/social_cards";
const CARD_URL_DIR: &str = "img/social_cards";

/// The image on a card for a page that has none.
const PROFILE_PICTURE: &str = "static/img/profile.svg";

const VIDEOS: &str = "data/videos.toml";

/// The card's name for the page `md`: its path under `content/` without
/// `.md`, with `/` → `_`. An `_index` is named after its directory, or `index`
/// for `content/_index.md`.
pub fn card_name(md: &Path) -> String {
    let parts = parts(md);
    let under_content = match parts.iter().rposition(|part| part == "content") {
        Some(i) => &parts[i + 1..],
        None => &parts[..],
    };
    let mut names = under_content.to_vec();
    if let Some(file) = names.pop() {
        let stem = file.strip_suffix(".md").unwrap_or(&file);
        if stem != "_index" {
            names.push(stem.to_string());
        }
    }
    if names.is_empty() {
        "index".to_string()
    } else {
        names.join("_")
    }
}

/// The names in a path, without `.` and the like.
fn parts(path: &Path) -> Vec<String> {
    path.components()
        .filter_map(|component| match component {
            Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect()
}

/// Whether `md` is one of the files the tool handles.
fn handles(md: &Path) -> bool {
    let parts = parts(md);
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    match parts[..] {
        ["content", "_index.md"] => true,
        ["content", "pages", "_index.md"] => false,
        ["content", "blog" | "pages", file] => file.ends_with(".md"),
        _ => false,
    }
}

/// Every file the tool handles, for `--all`.
fn all_pages() -> Result<Vec<PathBuf>, String> {
    let mut pages = vec![
        PathBuf::from("content/_index.md"),
        PathBuf::from("content/blog/_index.md"),
    ];
    for dir in ["content/blog", "content/pages"] {
        let mut files = Vec::new();
        for entry in fs::read_dir(dir).map_err(|e| format!("can't list {dir}: {e}"))? {
            let path = entry.map_err(|e| format!("can't list {dir}: {e}"))?.path();
            if handles(&path) && path.file_name() != Some("_index.md".as_ref()) {
                files.push(path);
            }
        }
        files.sort();
        pages.extend(files);
    }
    Ok(pages)
}

/// Saves the card `bytes` as `<dir>/<name>.<ext>` and prints its path, without
/// touching the file when it already has these bytes. A card in the other
/// format (`.jpg` for a `.png`, and the other way round) is deleted, and its
/// path printed too, so the hook stages the deletion.
fn write_card(
    dir: &Path,
    name: &str,
    bytes: &[u8],
    format: Format,
    out: &mut impl Write,
) -> Result<(), String> {
    let other_format = match format {
        Format::Png => Format::Jpeg,
        Format::Jpeg => Format::Png,
    };
    let card = dir.join(format!("{name}.{}", format.ext()));
    let other = dir.join(format!("{name}.{}", other_format.ext()));

    if fs::read(&card).ok().as_deref() != Some(bytes) {
        fs::create_dir_all(dir).map_err(|e| format!("can't create {}: {e}", dir.display()))?;
        fs::write(&card, bytes).map_err(|e| format!("can't write {}: {e}", card.display()))?;
    }
    print_path(out, &card)?;
    if other.exists() {
        fs::remove_file(&other).map_err(|e| format!("can't delete {}: {e}", other.display()))?;
        print_path(out, &other)?;
    }
    Ok(())
}

fn print_path(out: &mut impl Write, path: &Path) -> Result<(), String> {
    writeln!(out, "{}", path.display()).map_err(|e| format!("can't print: {e}"))
}

/// Makes the card for the page `md`, unless it's a draft or not rendered,
/// and sets it in the page's front matter.
fn make_card(
    md: &Path,
    videos: &toml::Table,
    fonts: &resvg::usvg::fontdb::Database,
    out: &mut impl Write,
) -> Result<(), String> {
    let markdown = fs::read_to_string(md).map_err(|e| format!("can't read it: {e}"))?;
    let (range, body) = front_matter::split(&markdown).ok_or("it has no +++ front matter")?;
    let front_matter = &markdown[range.clone()];
    let table: toml::Table = front_matter
        .parse()
        .map_err(|e| format!("its front matter isn't valid TOML: {e}"))?;
    let is = |key: &str, value: bool| table.get(key).and_then(toml::Value::as_bool) == Some(value);
    if is("draft", true) || is("render", false) {
        return Ok(());
    }

    let title = source::title(md, front_matter);
    if title.is_empty() {
        return Err("it has no title".to_string());
    }
    let image = source::first_image(body, md, videos)?;
    let shown = image
        .clone()
        .unwrap_or_else(|| PathBuf::from(PROFILE_PICTURE));
    let description = source::description(front_matter);
    let svg = layout::card_svg(&title, description.as_deref(), &layout::data_uri(&shown)?)?;
    let (bytes, format) = render::render(&svg, fonts, render::card_format(image.as_deref()))?;

    let name = card_name(md);
    write_card(Path::new(CARD_DIR), &name, &bytes, format, out)?;
    let card = format!("{CARD_URL_DIR}/{name}.{}", format.ext());
    let updated = format!(
        "{}{}{}",
        &markdown[..range.start],
        front_matter::set_card(front_matter, &card),
        &markdown[range.end..]
    );
    rewrite_page(md, &markdown, &updated, out)
}

/// Writes the page when its text changed, and only then prints its path, so
/// the hook stages only the pages the tool rewrote: staging a page whose
/// front matter is already right would commit any unstaged edits of it
/// (after `git add -p`, say).
fn rewrite_page(
    md: &Path,
    markdown: &str,
    updated: &str,
    out: &mut impl Write,
) -> Result<(), String> {
    if updated == markdown {
        return Ok(());
    }
    fs::write(md, updated).map_err(|e| format!("can't write it: {e}"))?;
    print_path(out, md)
}

/// data/videos.toml, which has the thumbnails of the videos in posts.
fn videos() -> Result<toml::Table, String> {
    match fs::read_to_string(VIDEOS) {
        Ok(text) => text.parse().map_err(|e| format!("{VIDEOS}: {e}")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(toml::Table::new()),
        Err(e) => Err(format!("{VIDEOS}: {e}")),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let pages = match args.as_slice() {
        [all] if all == "--all" => match all_pages() {
            Ok(pages) => pages,
            Err(e) => {
                eprintln!("social-cards: {e}");
                return ExitCode::FAILURE;
            }
        },
        _ if args.iter().any(|arg| arg.starts_with("--")) => {
            eprintln!("Usage: social-cards [--all | <file.md>...]");
            return ExitCode::from(2);
        }
        _ => args
            .iter()
            .map(PathBuf::from)
            .filter(|md| handles(md))
            .collect(),
    };
    if pages.is_empty() {
        return ExitCode::SUCCESS;
    }

    let videos = match videos() {
        Ok(videos) => videos,
        Err(e) => {
            eprintln!("social-cards: {e}");
            return ExitCode::FAILURE;
        }
    };
    let fonts = layout::font_database();
    let mut out = io::stdout().lock();
    let mut failed = false;
    for md in &pages {
        if let Err(e) = make_card(md, &videos, &fonts, &mut out) {
            eprintln!("social-cards: {}: {e}", md.display());
            failed = true;
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_names() {
        assert_eq!(
            card_name(Path::new("content/blog/boring-metro.md")),
            "blog_boring-metro"
        );
        assert_eq!(
            card_name(Path::new("content/pages/about.md")),
            "pages_about"
        );
        assert_eq!(card_name(Path::new("content/blog/_index.md")), "blog");
        assert_eq!(card_name(Path::new("content/_index.md")), "index");
    }

    #[test]
    fn which_files() {
        for md in [
            "content/_index.md",
            "content/blog/_index.md",
            "content/blog/boring-metro.md",
            "content/pages/about.md",
            "./content/pages/now.md",
        ] {
            assert!(handles(Path::new(md)), "{md}");
        }
        for md in [
            "content/pages/_index.md",
            "content/projects/cool_project.md",
            "content/blog/2024/nested.md",
            "content/blog/notes.txt",
            "README.md",
        ] {
            assert!(!handles(Path::new(md)), "{md}");
        }
    }

    #[test]
    fn only_a_rewritten_page_is_printed() {
        let dir = std::env::temp_dir().join(format!("social-cards-{}-page", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let md = dir.join("post.md");
        fs::write(&md, "old").unwrap();

        let mut out = Vec::new();
        rewrite_page(&md, "old", "old", &mut out).unwrap();
        assert!(out.is_empty());
        assert_eq!(fs::read_to_string(&md).unwrap(), "old");

        rewrite_page(&md, "old", "new", &mut out).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            format!("{}\n", md.display())
        );
        assert_eq!(fs::read_to_string(&md).unwrap(), "new");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_card_in_another_format_is_deleted() {
        let dir = std::env::temp_dir().join(format!("social-cards-{}-write", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("blog_post.jpg"), b"old").unwrap();

        let mut out = Vec::new();
        write_card(&dir, "blog_post", b"new", Format::Png, &mut out).unwrap();

        assert_eq!(fs::read(dir.join("blog_post.png")).unwrap(), b"new");
        assert!(!dir.join("blog_post.jpg").exists());
        assert_eq!(
            String::from_utf8(out).unwrap(),
            format!(
                "{}\n{}\n",
                dir.join("blog_post.png").display(),
                dir.join("blog_post.jpg").display()
            )
        );
        fs::remove_dir_all(&dir).unwrap();
    }
}
