//! What a card shows from its page: the title, and the first image in the
//! Markdown, which the card puts on the left.

use std::fs;
use std::path::{Path, PathBuf};

/// The page's title: the front matter's `title`, or for the home page
/// (`content/_index.md`, whose title is "Latest posts") the site's title from
/// `config.toml`. Empty when there's none.
pub fn title(md_path: &Path, front_matter: &str) -> String {
    let is_home = md_path.file_name() == Some("_index.md".as_ref())
        && md_path.parent().and_then(Path::file_name) == Some("content".as_ref());
    let toml = if is_home {
        fs::read_to_string(site_root(md_path).join("config.toml")).unwrap_or_default()
    } else {
        front_matter.to_string()
    };
    toml.parse::<toml::Table>()
        .ok()
        .and_then(|table| Some(table.get("title")?.as_str()?.trim().to_string()))
        .unwrap_or_default()
}

/// The page's meta description: the front matter's `description` (for the
/// home page too), if it has one.
pub fn description(front_matter: &str) -> Option<String> {
    let table: toml::Table = front_matter.parse().ok()?;
    let description = table.get("description")?.as_str()?.trim();
    (!description.is_empty()).then(|| description.to_string())
}

/// The first image in `markdown` (a page's body), in document order: a
/// Markdown image, an `image` shortcode, or a `youtube`/`vimeo` shortcode's
/// thumbnail from `data/videos.toml` (`videos`). Remote images and fenced code
/// blocks are skipped. A `src` starting with `/` is in `static/`; any other is
/// next to the Markdown file. A local image that doesn't exist is an error.
pub fn first_image(
    markdown: &str,
    md_path: &Path,
    videos: &toml::Table,
) -> Result<Option<PathBuf>, String> {
    let root = site_root(md_path);
    // The fence character and length of the code block we're in, if any.
    let mut fence: Option<(char, usize)> = None;
    for line in markdown.lines() {
        let trimmed = line.trim_start();
        let run = |c: char| trimmed.chars().take_while(|&x| x == c).count();
        if let Some((c, len)) = fence {
            if run(c) >= len && trimmed.trim_start_matches(c).trim().is_empty() {
                fence = None;
            }
            continue;
        }
        if let Some(c) = ['`', '~'].into_iter().find(|&c| run(c) >= 3) {
            fence = Some((c, run(c)));
            continue;
        }

        for image in images_in(line) {
            let path = match image {
                Image::Src(src) if is_remote(&src) => continue,
                Image::Src(src) => match src.strip_prefix('/') {
                    Some(src) => root.join("static").join(src),
                    None => md_path.parent().unwrap_or(Path::new("")).join(src),
                },
                Image::Video { service, id } => {
                    let thumbnail = videos
                        .get(&format!("{}-{id}", service.to_lowercase()))
                        .and_then(|video| video.get("thumbnail")?.as_str())
                        .ok_or_else(|| {
                            format!("the {service} video {id} has no thumbnail in data/videos.toml")
                        })?;
                    root.join("static/video").join(thumbnail)
                }
            };
            if !path.is_file() {
                return Err(format!("its image {} doesn't exist", path.display()));
            }
            return Ok(Some(path));
        }
    }
    Ok(None)
}

/// The directory a page's `static/` and `config.toml` are in: the one that
/// holds its `content/` directory.
fn site_root(md_path: &Path) -> PathBuf {
    md_path
        .ancestors()
        .find(|dir| dir.file_name() == Some("content".as_ref()))
        .and_then(Path::parent)
        .unwrap_or(Path::new(""))
        .to_path_buf()
}

fn is_remote(src: &str) -> bool {
    let lower = src.to_ascii_lowercase();
    lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("//")
        || lower.starts_with("data:")
}

#[derive(Debug, PartialEq)]
enum Image {
    /// An image's `src`, as written.
    Src(String),
    /// A video, whose thumbnail is the image.
    Video { service: String, id: String },
}

/// The images in a line of Markdown, in the order they appear. Inline code
/// (`` `![alt](image.png)` ``) is skipped, like fenced code.
fn images_in(line: &str) -> Vec<Image> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < line.len() {
        let rest = &line[i..];
        if rest.starts_with('`') {
            i += code_span(rest);
            continue;
        }
        let image = if rest.starts_with("![") {
            markdown_image(rest)
        } else if rest.starts_with("{{<") {
            shortcode_image(rest)
        } else {
            None
        };
        if let Some((image, len)) = image {
            found.push(image);
            i += len;
        } else {
            i += rest.chars().next().map_or(1, char::len_utf8);
        }
    }
    found
}

/// The length of the code span that `text` starts with: a run of backticks,
/// up to the next run of as many. Without one, it's only the backticks, which
/// are then plain text.
fn code_span(text: &str) -> usize {
    let ticks = text.len() - text.trim_start_matches('`').len();
    let mut i = ticks;
    while let Some(start) = text[i..].find('`').map(|j| i + j) {
        let run = text[start..].len() - text[start..].trim_start_matches('`').len();
        if run == ticks {
            return start + run;
        }
        i = start + run;
    }
    ticks
}

/// The Markdown image `![alt](src "title")` that `text` starts with, and its
/// length.
fn markdown_image(text: &str) -> Option<(Image, usize)> {
    // The alt text can contain brackets, as long as they're balanced.
    let mut depth = 0;
    let mut close = None;
    for (i, c) in text.char_indices().skip(1) {
        match c {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(i);
                    break;
                }
            }
            _ => {}
        }
    }
    let after = &text[close? + 1..];
    let target = after.strip_prefix('(')?.trim_start();
    let src = match target.strip_prefix('<') {
        Some(rest) => &rest[..rest.find('>')?],
        None => &target[..target.find(|c: char| c.is_whitespace() || c == ')')?],
    };
    let end = text.len() - after.len() + after.find(')')? + 1;
    Some((Image::Src(src.to_string()), end))
}

/// The `image`, `youtube` or `vimeo` shortcode that `text` starts with, and
/// its length.
fn shortcode_image(text: &str) -> Option<(Image, usize)> {
    let end = text.find(">}}")? + 3;
    let inner = text[3..end - 3].trim().trim_end_matches('/');
    let name_len = inner
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(inner.len());
    let (name, args) = inner.split_at(name_len);
    let image = match name {
        "image" => Image::Src(attribute(args, "src")?),
        "youtube" | "vimeo" => Image::Video {
            service: name.to_string(),
            id: attribute(args, "id")?,
        },
        _ => return None,
    };
    Some((image, end))
}

/// The value of `name="…"` (or `'…'`) in a shortcode's arguments.
fn attribute(args: &str, name: &str) -> Option<String> {
    let mut rest = args;
    while let Some(i) = rest.find(name) {
        let before = rest[..i].chars().next_back();
        let after = rest[i + name.len()..].trim_start();
        rest = &rest[i + name.len()..];
        if before.is_some_and(|c| !c.is_whitespace()) {
            continue;
        }
        let Some(value) = after.strip_prefix('=') else {
            continue;
        };
        let value = value.trim_start();
        let quote = value.chars().next().filter(|&c| c == '"' || c == '\'')?;
        let value = &value[1..];
        return Some(value[..value.find(quote)?].to_string());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A site in a temp dir, with content/blog/post.md and the given files
    /// under static/.
    struct Site {
        root: PathBuf,
    }

    impl Site {
        fn new(name: &str, files: &[&str]) -> Site {
            let root =
                std::env::temp_dir().join(format!("social-cards-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("content/blog")).unwrap();
            for file in files {
                let path = root.join("static").join(file);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, b"").unwrap();
            }
            Site { root }
        }

        fn post(&self) -> PathBuf {
            self.root.join("content/blog/post.md")
        }

        fn first_image(&self, markdown: &str) -> Result<Option<PathBuf>, String> {
            first_image(markdown, &self.post(), &videos())
        }

        fn static_file(&self, file: &str) -> Option<PathBuf> {
            Some(self.root.join("static").join(file))
        }
    }

    impl Drop for Site {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn videos() -> toml::Table {
        r#"
            ["youtube-8XDrnvUKsEE"]
            title = "Eneco eRadiator"
            thumbnail = "eneco-eradiator.jpg"
        "#
        .parse()
        .unwrap()
    }

    #[test]
    fn a_markdown_image() {
        let site = Site::new("markdown", &["x.png"]);
        assert_eq!(
            site.first_image("Text.\n\n![An image](/x.png)\n"),
            Ok(site.static_file("x.png"))
        );
    }

    #[test]
    fn an_image_shortcode() {
        let site = Site::new("shortcode", &["x.png"]);
        assert_eq!(
            site.first_image("Text.\n\n{{< image src=\"/x.png\" alt=\"An image\" />}}\n"),
            Ok(site.static_file("x.png"))
        );
    }

    #[test]
    fn a_video_gives_its_thumbnail() {
        let site = Site::new("video", &["video/eneco-eradiator.jpg"]);
        assert_eq!(
            site.first_image("Text.\n\n{{< youtube id=\"8XDrnvUKsEE\" />}}\n"),
            Ok(site.static_file("video/eneco-eradiator.jpg"))
        );
    }

    #[test]
    fn images_come_in_document_order() {
        let site = Site::new("order", &["a.png", "b.png"]);
        assert_eq!(
            site.first_image("{{< image src=\"/a.png\" />}} ![B](/b.png)\n"),
            Ok(site.static_file("a.png"))
        );
        assert_eq!(
            site.first_image("![B](/b.png) {{< image src=\"/a.png\" />}}\n"),
            Ok(site.static_file("b.png"))
        );
    }

    #[test]
    fn a_remote_image_is_skipped() {
        let site = Site::new("remote", &["x.png"]);
        assert_eq!(
            site.first_image(
                "![Remote](https://example.com/a.png)\n\
                 {{< image src=\"http://example.com/b.png\" />}}\n\
                 ![Local](/x.png)\n"
            ),
            Ok(site.static_file("x.png"))
        );
    }

    #[test]
    fn an_image_in_a_fenced_code_block_is_skipped() {
        let site = Site::new("fenced", &["x.png"]);
        assert_eq!(
            site.first_image("```markdown\n![An image](/x.png)\n```\n"),
            Ok(None)
        );
        assert_eq!(
            site.first_image("~~~\n{{< image src=\"/x.png\" />}}\n~~~\nText.\n"),
            Ok(None)
        );
    }

    #[test]
    fn an_image_in_inline_code_is_skipped() {
        let site = Site::new("inline-code", &["x.png"]);
        // As in content/blog/avif-and-webp-only-when-it-helps.md.
        assert_eq!(
            site.first_image(
                "Images are `![alt](image.png)`, and ``{{< image src=\"/a.png\" />}}``.\n\
                 ![Real](/x.png)\n"
            ),
            Ok(site.static_file("x.png"))
        );
        // A backtick that isn't closed is just a backtick.
        assert_eq!(
            site.first_image("It's a ` ![Real](/x.png)\n"),
            Ok(site.static_file("x.png"))
        );
    }

    #[test]
    fn no_image() {
        let site = Site::new("none", &[]);
        assert_eq!(
            site.first_image("Just text, and a [link](/x/).\n"),
            Ok(None)
        );
    }

    #[test]
    fn a_missing_local_image_is_an_error() {
        let site = Site::new("missing", &[]);
        let err = site.first_image("![Gone](/missing.png)\n").unwrap_err();
        assert!(err.contains("missing.png"), "{err}");
    }

    #[test]
    fn a_relative_src_is_next_to_the_markdown_file() {
        let site = Site::new("relative", &[]);
        fs::write(site.root.join("content/blog/here.png"), b"").unwrap();
        assert_eq!(
            site.first_image("![Here](here.png)\n"),
            Ok(Some(site.root.join("content/blog/here.png")))
        );
    }

    #[test]
    fn the_description_comes_from_the_front_matter() {
        assert_eq!(
            description("title = \"A\"\ndescription = \" What it's about. \"\n"),
            Some("What it's about.".to_string())
        );
        assert_eq!(description("title = \"A\"\n"), None);
        assert_eq!(description("title = \"A\"\ndescription = \"\"\n"), None);
    }

    #[test]
    fn the_title_comes_from_the_front_matter() {
        assert_eq!(
            title(
                Path::new("content/blog/a.md"),
                "title = \"Shortcat: Nóg productiever\"\n"
            ),
            "Shortcat: Nóg productiever"
        );
    }

    #[test]
    fn the_home_page_title_comes_from_config_toml() {
        let site = Site::new("home", &[]);
        fs::write(site.root.join("config.toml"), "title = \"Nizzlay\"\n").unwrap();
        assert_eq!(
            title(
                &site.root.join("content/_index.md"),
                "title = \"Latest posts\"\n"
            ),
            "Nizzlay"
        );
    }
}
