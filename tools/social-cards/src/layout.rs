//! The card's design: an SVG template that render.rs turns into an image, and
//! the wrapping of the title and description it needs. All of it is inside the
//! safe area (x 60–1140, y 60–570) of a 1200×630 card, which platforms that
//! crop the card leave in view.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use resvg::usvg::fontdb;
use std::path::Path;
use std::sync::Arc;
use ttf_parser::Face;

/// The fonts, built into the binary so it works from any directory.
pub const INTER_BOLD: &[u8] = include_bytes!("../fonts/Inter-Bold.ttf");
pub const INTER_REGULAR: &[u8] = include_bytes!("../fonts/Inter-Regular.ttf");
pub const NOTO_COLOR_EMOJI: &[u8] = include_bytes!("../fonts/Noto-COLRv1.ttf");

// The site's colours.
const BACKGROUND: &str = "#161d21";
const TEXT: &str = "#ffffff";
const ACCENT: &str = "#ef7f1a";

/// The safe area's edges.
const LEFT: f32 = 60.0;
const TOP: f32 = 60.0;
const BOTTOM: f32 = 570.0;

/// The image: a square in the left half, as high as the safe area.
const IMAGE_SIZE: f32 = 510.0;
const IMAGE_RADIUS: f32 = 24.0;

/// The title, in the right half, and its column's width.
const TITLE_X: f32 = 630.0;
const TITLE_WIDTH: f32 = 510.0;
const TITLE_SIZE: f32 = 56.0;
const TITLE_LINE_HEIGHT: f32 = 68.0;
const TITLE_MAX_LINES: usize = 5;

/// The page's description, under a title of at most 2 lines (a longer title
/// leaves too little room), in the title's column.
const DESCRIPTION_COLOR: &str = "#b0b0b0";
const DESCRIPTION_SIZE: f32 = 28.0;
const DESCRIPTION_LINE_HEIGHT: f32 = 38.0;
const DESCRIPTION_MAX_LINES: usize = 6;
const DESCRIPTION_MAX_TITLE_LINES: usize = 2;
/// The space between the title's last line and the description.
const DESCRIPTION_GAP: f32 = 20.0;

/// The footer: an accent bar and the site's name, at the bottom of the
/// safe area, under the title.
const BAR_WIDTH: f32 = 6.0;
const BAR_HEIGHT: f32 = 48.0;
const SITE_NAME: &str = "Nizzlay.com";
const SITE_NAME_SIZE: f32 = 32.0;
const SITE_NAME_GAP: f32 = 18.0;
/// The least space between the text above the footer and the footer.
const FOOTER_GAP: f32 = 24.0;

const EMOJI_FAMILY: &str = "Noto Color Emoji";

/// A database with only the three built-in fonts, so the fonts installed on
/// a machine can't change a card.
pub fn font_database() -> fontdb::Database {
    let mut db = fontdb::Database::new();
    for font in [INTER_BOLD, INTER_REGULAR, NOTO_COLOR_EMOJI] {
        db.load_font_source(fontdb::Source::Binary(Arc::new(font)));
    }
    db
}

/// Inter Bold and Noto Color Emoji, the title's fonts, in the order they're
/// tried for a character.
pub(crate) fn title_faces() -> [Face<'static>; 2] {
    [
        Face::parse(INTER_BOLD, 0).expect("Inter Bold is a font"),
        Face::parse(NOTO_COLOR_EMOJI, 0).expect("Noto Color Emoji is a font"),
    ]
}

/// Joiners and variation selectors: they change how the characters around
/// them are drawn, and take no space themselves.
fn is_zero_width(c: char) -> bool {
    matches!(c, '\u{200D}' | '\u{FE0E}' | '\u{FE0F}')
}

/// Which of `fonts` draws `c`: the first that has it.
fn font_for(c: char, fonts: &[&Face]) -> Option<usize> {
    fonts.iter().position(|face| face.glyph_index(c).is_some())
}

/// How wide `text` is at `size`, by the advance of each character in the
/// first of `fonts` that has it.
pub fn measure(text: &str, fonts: &[&Face], size: f32) -> Result<f32, char> {
    text.chars()
        .map(|c| {
            if is_zero_width(c) {
                return Ok(0.0);
            }
            let face = fonts[font_for(c, fonts).ok_or(c)?];
            let glyph = face.glyph_index(c).ok_or(c)?;
            let advance = face.glyph_hor_advance(glyph).unwrap_or(0);
            Ok(f32::from(advance) * size / f32::from(face.units_per_em()))
        })
        .sum()
}

/// Wraps `text` greedily by words into lines at most `max_width` wide, each
/// character measured with the first of `fonts` that has it. When it takes
/// more than `max_lines`, the last line ends in "…". The error is a character
/// none of the fonts has.
pub fn wrap(
    text: &str,
    fonts: &[&Face],
    size: f32,
    max_width: f32,
    max_lines: usize,
) -> Result<Vec<String>, char> {
    let fits = |line: &str| Ok::<_, char>(measure(line, fonts, size)? <= max_width);
    // Every character has to have a font, even in the part cut off.
    measure(text, fonts, size)?;

    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let joined = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if fits(&joined)? {
            line = joined;
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        // The word starts a line, and is split where it's wider than one.
        for c in word.chars() {
            line.push(c);
            if line.chars().count() > 1 && !fits(&line)? {
                line.pop();
                lines.push(std::mem::replace(&mut line, c.to_string()));
            }
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }

    if lines.len() > max_lines {
        lines.truncate(max_lines);
        let last = lines.pop().unwrap_or_default();
        lines.push(ellipsize(&last, fits)?);
    }
    Ok(lines)
}

/// `line` ending in "…", dropping words from its end (or characters, from a
/// single word) until it fits.
fn ellipsize(line: &str, fits: impl Fn(&str) -> Result<bool, char>) -> Result<String, char> {
    let mut text = line.to_string();
    loop {
        let kept = text.trim_end_matches(|c: char| c.is_whitespace() || ",;:-–—".contains(c));
        let candidate = format!("{kept}…");
        if kept.is_empty() || fits(&candidate)? {
            return Ok(candidate);
        }
        let cut = match kept.rfind(' ') {
            Some(space) => space,
            None => kept.len() - kept.chars().next_back().map_or(0, char::len_utf8),
        };
        text.truncate(cut);
    }
}

/// The image at `path` as a `data:` URI, to put in the SVG.
pub fn data_uri(path: &Path) -> Result<String, String> {
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => return Err(format!("can't put {} on a card", path.display())),
    };
    let bytes = std::fs::read(path).map_err(|e| format!("can't read {}: {e}", path.display()))?;
    Ok(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}

/// The card's SVG, for a page titled `title`, with its `description` if it
/// has one, and the image `image_href` (a `data:` URI). The description only
/// shows under a title of at most 2 lines. The title and description are
/// centred together in the space above the footer. The error names a
/// character in the title or description that no font has.
pub fn card_svg(
    title: &str,
    description: Option<&str>,
    image_href: &str,
) -> Result<String, String> {
    let [bold, noto] = title_faces();
    let regular = Face::parse(INTER_REGULAR, 0).expect("Inter Regular is a font");
    let title_fonts = [&bold, &noto];
    let description_fonts = [&regular, &noto];
    let missing = |what: &'static str| {
        move |c: char| {
            format!(
                "its {what} has {c} (U+{:04X}), which neither Inter nor Noto Color Emoji has",
                c as u32
            )
        }
    };

    let title_lines = wrap(
        title,
        &title_fonts,
        TITLE_SIZE,
        TITLE_WIDTH,
        TITLE_MAX_LINES,
    )
    .map_err(missing("title"))?;
    let description_lines = match description {
        // Wrapped (and so checked) even when it doesn't show, so a card
        // doesn't start failing when its title gets shorter.
        Some(description) => {
            let lines = wrap(
                description,
                &description_fonts,
                DESCRIPTION_SIZE,
                TITLE_WIDTH,
                DESCRIPTION_MAX_LINES,
            )
            .map_err(missing("description"))?;
            if title_lines.len() <= DESCRIPTION_MAX_TITLE_LINES {
                lines
            } else {
                Vec::new()
            }
        }
        None => Vec::new(),
    };

    let footer_top = BOTTOM - BAR_HEIGHT;
    let text_bottom = footer_top - FOOTER_GAP;
    let title_height = title_lines.len() as f32 * TITLE_LINE_HEIGHT;
    let description_height = match description_lines.len() {
        0 => 0.0,
        lines => DESCRIPTION_GAP + lines as f32 * DESCRIPTION_LINE_HEIGHT,
    };
    let title_top = TOP + (text_bottom - TOP - title_height - description_height) / 2.0;
    let description_top = title_top + title_height + DESCRIPTION_GAP;

    let title_svg = tspans(
        &title_lines,
        &title_fonts,
        TITLE_SIZE,
        title_top,
        TITLE_LINE_HEIGHT,
    );
    let description_svg = if description_lines.is_empty() {
        String::new()
    } else {
        let lines = tspans(
            &description_lines,
            &description_fonts,
            DESCRIPTION_SIZE,
            description_top,
            DESCRIPTION_LINE_HEIGHT,
        );
        format!(
            "<text font-family=\"Inter, {EMOJI_FAMILY}\" font-weight=\"400\" font-size=\"{DESCRIPTION_SIZE}\" fill=\"{DESCRIPTION_COLOR}\">{lines}</text>\n"
        )
    };

    let site_name_x = TITLE_X + BAR_WIDTH + SITE_NAME_GAP;
    let site_name_y = footer_top + (BAR_HEIGHT + cap_height(&regular, SITE_NAME_SIZE)) / 2.0;
    Ok(format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1200" height="630" viewBox="0 0 1200 630">
<rect width="1200" height="630" fill="{BACKGROUND}"/>
<clipPath id="image"><rect x="{LEFT}" y="{TOP}" width="{IMAGE_SIZE}" height="{IMAGE_SIZE}" rx="{IMAGE_RADIUS}"/></clipPath>
<image x="{LEFT}" y="{TOP}" width="{IMAGE_SIZE}" height="{IMAGE_SIZE}" preserveAspectRatio="xMidYMid slice" clip-path="url(#image)" xlink:href="{image_href}"/>
<text font-family="Inter, {EMOJI_FAMILY}" font-weight="700" font-size="{TITLE_SIZE}" fill="{TEXT}">{title_svg}</text>
{description_svg}<rect x="{TITLE_X}" y="{footer_top}" width="{BAR_WIDTH}" height="{BAR_HEIGHT}" fill="{ACCENT}"/>
<text x="{site_name_x}" y="{site_name_y:.2}" font-family="Inter" font-weight="400" font-size="{SITE_NAME_SIZE}" fill="{ACCENT}">{SITE_NAME}</text>
</svg>
"##
    ))
}

/// How tall capitals are in `face` at `size`.
fn cap_height(face: &Face, size: f32) -> f32 {
    let em = f32::from(face.units_per_em());
    let units = face.capital_height().map_or(em * 0.7, f32::from);
    units * size / em
}

/// A `<tspan>` per line in the title's column, the first line's box at `top`.
/// Each baseline puts the line's capitals in the middle of its line box.
fn tspans(lines: &[String], fonts: &[&Face], size: f32, top: f32, line_height: f32) -> String {
    let baseline = (line_height + cap_height(fonts[0], size)) / 2.0;
    let mut svg = String::new();
    for (i, line) in lines.iter().enumerate() {
        let y = top + i as f32 * line_height + baseline;
        svg.push_str(&format!(r#"<tspan x="{TITLE_X}" y="{y:.2}">"#));
        svg.push_str(&with_emoji_spans(line, fonts));
        svg.push_str("</tspan>");
    }
    svg
}

/// `line`, escaped for XML, with each run of emoji in a `<tspan>` of its own
/// with the emoji font. resvg falls back to another font per character, which
/// breaks up sequences such as 👨‍💻 (man, joiner, laptop); a run in the
/// emoji font is shaped as a whole.
fn with_emoji_spans(line: &str, fonts: &[&Face]) -> String {
    let mut svg = String::new();
    let mut in_emoji = false;
    for c in line.chars() {
        // A joiner or variation selector stays with the run it's in.
        if !is_zero_width(c) {
            let emoji = font_for(c, fonts).is_some_and(|font| font > 0);
            if emoji && !in_emoji {
                svg.push_str(&format!(r#"<tspan font-family="{EMOJI_FAMILY}">"#));
            } else if !emoji && in_emoji {
                svg.push_str("</tspan>");
            }
            in_emoji = emoji;
        }
        match c {
            '&' => svg.push_str("&amp;"),
            '<' => svg.push_str("&lt;"),
            '>' => svg.push_str("&gt;"),
            _ => svg.push(c),
        }
    }
    if in_emoji {
        svg.push_str("</tspan>");
    }
    svg
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrap_title(title: &str) -> Result<Vec<String>, char> {
        let [inter, noto] = title_faces();
        wrap(title, &[&inter, &noto], 56.0, 510.0, 5)
    }

    #[test]
    fn every_line_fits() {
        let [inter, noto] = title_faces();
        let lines = wrap_title("Shortcat: Nóg productiever met je toetsenbord").unwrap();
        assert!(lines.len() > 1, "{lines:?}");
        for line in &lines {
            let width = measure(line, &[&inter, &noto], 56.0).unwrap();
            assert!(width <= 510.0, "{line:?} is {width} wide");
        }
        assert_eq!(
            lines.join(" "),
            "Shortcat: Nóg productiever met je toetsenbord"
        );
    }

    #[test]
    fn a_long_title_ends_in_an_ellipsis_on_the_fifth_line() {
        let [inter, noto] = title_faces();
        let title = "Lorem ipsum dolor sit amet ".repeat(15);
        let title = &title[..400];
        let lines = wrap_title(title).unwrap();
        assert_eq!(lines.len(), 5, "{lines:?}");
        assert!(lines[4].ends_with('…'), "{lines:?}");
        for line in &lines {
            assert!(measure(line, &[&inter, &noto], 56.0).unwrap() <= 510.0);
        }
    }

    #[test]
    fn a_short_title_has_no_ellipsis() {
        assert_eq!(wrap_title("Now").unwrap(), vec!["Now".to_string()]);
    }

    #[test]
    fn emoji_wrap_without_error() {
        let lines = wrap_title("Hi, I'm Niels! 👋 and 👨‍💻").unwrap();
        assert_eq!(lines.join(" "), "Hi, I'm Niels! 👋 and 👨‍💻");
    }

    #[test]
    fn joiners_and_variation_selectors_have_no_width() {
        let [inter, noto] = title_faces();
        let fonts = [&inter, &noto];
        assert_eq!(measure("\u{200D}\u{FE0E}\u{FE0F}", &fonts, 56.0), Ok(0.0));
        assert_eq!(
            measure("☹\u{FE0F}", &fonts, 56.0),
            measure("☹", &fonts, 56.0)
        );
    }

    #[test]
    fn a_character_no_font_has_is_an_error() {
        assert_eq!(wrap_title("Egyptian 𓀀 hieroglyphs"), Err('𓀀'));
    }

    #[test]
    fn a_word_wider_than_a_line_is_split() {
        let [inter, noto] = title_faces();
        let lines = wrap_title(&"W".repeat(30)).unwrap();
        assert!(lines.len() > 1, "{lines:?}");
        for line in &lines {
            assert!(measure(line, &[&inter, &noto], 56.0).unwrap() <= 510.0);
        }
    }

    // content/blog/finally-an-svg.md's description: 145 characters.
    const DESCRIPTION: &str = "My avatar only ever existed as a bunch of pixels. \
        Freelancers and online converters couldn't turn it into the SVG I wanted, \
        but now I've managed.";

    const IMAGE: &str = "data:image/png;base64,";

    /// The lines of the `<text>` with `fill` in a card's SVG, with their
    /// baselines (for text without emoji or escapes).
    fn lines_in(svg: &str, fill: &str) -> Vec<(f32, String)> {
        let Some(text) = svg
            .split("<text ")
            .find(|text| text.contains(&format!(r#"fill="{fill}">"#)))
        else {
            return Vec::new();
        };
        let text = &text[..text.find("</text>").unwrap()];
        text.split(r#"<tspan x="630" y=""#)
            .skip(1)
            .map(|tspan| {
                let (y, rest) = tspan.split_once('"').unwrap();
                let content = &rest[1..rest.find("</tspan>").unwrap()];
                (y.parse().unwrap(), content.to_string())
            })
            .collect()
    }

    fn description_lines(svg: &str) -> Vec<String> {
        lines_in(svg, "#b0b0b0")
            .into_iter()
            .map(|(_, line)| line)
            .collect()
    }

    fn regular_faces() -> [Face<'static>; 2] {
        [
            Face::parse(INTER_REGULAR, 0).unwrap(),
            Face::parse(NOTO_COLOR_EMOJI, 0).unwrap(),
        ]
    }

    #[test]
    fn a_short_title_gets_its_description() {
        assert_eq!(DESCRIPTION.chars().count(), 145);
        let svg = card_svg("Finally, an SVG", Some(DESCRIPTION), IMAGE).unwrap();
        assert_eq!(lines_in(&svg, "#ffffff").len(), 1);
        let lines = description_lines(&svg);
        assert!((2..=6).contains(&lines.len()), "{lines:?}");
        let [inter, noto] = regular_faces();
        for line in &lines {
            let width = measure(line, &[&inter, &noto], 28.0).unwrap();
            assert!(width <= 510.0, "{line:?} is {width} wide");
        }
        assert_eq!(lines.join(" "), DESCRIPTION);
        assert!(svg.contains(r##"font-weight="400" font-size="28" fill="#b0b0b0""##));
    }

    #[test]
    fn a_long_description_ends_in_an_ellipsis_on_the_sixth_line() {
        let description = "Lorem ipsum dolor sit amet ".repeat(15);
        let svg = card_svg("Now", Some(&description[..400]), IMAGE).unwrap();
        let lines = description_lines(&svg);
        assert_eq!(lines.len(), 6, "{lines:?}");
        assert!(lines[5].ends_with('…'), "{lines:?}");
    }

    #[test]
    fn a_title_of_three_lines_gets_no_description() {
        let title = "Een wekker waar je écht wakker van wordt";
        let svg = card_svg(title, Some(DESCRIPTION), IMAGE).unwrap();
        assert_eq!(lines_in(&svg, "#ffffff").len(), 3);
        assert!(description_lines(&svg).is_empty());
        assert!(!svg.contains("My avatar"));
        // Two lines still get it.
        let svg = card_svg("Fietsen in de sneeuw", Some(DESCRIPTION), IMAGE).unwrap();
        assert_eq!(lines_in(&svg, "#ffffff").len(), 2);
        assert!(!description_lines(&svg).is_empty());
    }

    #[test]
    fn a_page_without_a_description_gets_none() {
        let svg = card_svg("Now", None, IMAGE).unwrap();
        assert!(description_lines(&svg).is_empty());
        assert!(!svg.contains("#b0b0b0"));
    }

    #[test]
    fn the_title_and_description_are_centred_above_the_footer() {
        let svg = card_svg("Fietsen in de sneeuw", Some(DESCRIPTION), IMAGE).unwrap();
        let title = lines_in(&svg, "#ffffff");
        let description = lines_in(&svg, "#b0b0b0");
        let [inter, _] = title_faces();
        let cap = |size: f32| {
            f32::from(inter.capital_height().unwrap()) * size / f32::from(inter.units_per_em())
        };
        // Line boxes: 68 px for the title, 38 px for the description, with
        // the capitals in the middle.
        let top = title[0].0 - (68.0 + cap(56.0)) / 2.0;
        let title_bottom = title.last().unwrap().0 - (68.0 + cap(56.0)) / 2.0 + 68.0;
        let description_top = description[0].0 - (38.0 + cap(28.0)) / 2.0;
        let bottom = description.last().unwrap().0 - (38.0 + cap(28.0)) / 2.0 + 38.0;
        assert!((description_top - title_bottom - 20.0).abs() < 0.01);
        // Centred in y 60–498: the space above the footer (y 522), less a
        // 24 px gap.
        assert!(
            ((top - 60.0) - (498.0 - bottom)).abs() < 0.01,
            "{top} {bottom}"
        );
    }

    #[test]
    fn the_most_text_stays_above_the_footer() {
        // Two title lines and six description lines.
        let description = "Lorem ipsum dolor sit amet ".repeat(15);
        let svg = card_svg("Fietsen in de sneeuw", Some(&description), IMAGE).unwrap();
        let title = lines_in(&svg, "#ffffff");
        let description = lines_in(&svg, "#b0b0b0");
        assert_eq!((title.len(), description.len()), (2, 6));
        assert!(title[0].0 - 56.0 >= 60.0);
        // The last baseline, plus Inter's descender at 28 px (about 7 px).
        assert!(description.last().unwrap().0 + 7.0 < 522.0);
    }

    #[test]
    fn a_description_character_no_font_has_is_an_error() {
        let err = card_svg("Now", Some("Egyptian 𓀀 hieroglyphs"), IMAGE).unwrap_err();
        assert!(err.contains("description") && err.contains('𓀀'), "{err}");
        // Even when the title is too long for the description to show, so a
        // card doesn't start failing when its title gets shorter.
        let title = "Een wekker waar je écht wakker van wordt";
        assert!(card_svg(title, Some("Egyptian 𓀀"), IMAGE).is_err());
    }

    #[test]
    fn the_footer_says_nizzlay_com() {
        let svg = card_svg("Now", None, IMAGE).unwrap();
        assert!(svg.contains(">Nizzlay.com</text>"), "{svg}");
    }

    #[test]
    fn the_title_is_escaped() {
        let svg = card_svg("Tom & Jerry <3", None, "data:image/png;base64,").unwrap();
        assert!(svg.contains("Tom &amp; Jerry &lt;3"), "{svg}");
    }
}
