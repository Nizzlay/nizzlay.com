//! Turns a card's SVG into a 1200×630 PNG or JPEG of at most 300 KB.

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{self, fontdb};
use std::path::Path;
use std::sync::Arc;

/// A card's size, in pixels.
pub const WIDTH: u32 = 1200;
pub const HEIGHT: u32 = 630;

/// The most a card may weigh: 300 KB, counted as 300,000 bytes, so it holds
/// for 1,024-byte kilobytes too.
pub const MAX_BYTES: usize = 300_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Png,
    Jpeg,
}

impl Format {
    /// The card's file extension.
    pub fn ext(self) -> &'static str {
        match self {
            Format::Png => "png",
            Format::Jpeg => "jpg",
        }
    }
}

/// The format a card with `image` on it should have: JPEG for a photo (a
/// JPEG, including video thumbnails), PNG for anything else (PNG, GIF and SVG
/// sources, and the profile picture when there's no image).
pub fn card_format(image: Option<&Path>) -> Format {
    let ext = image
        .and_then(Path::extension)
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" => Format::Jpeg,
        _ => Format::Png,
    }
}

/// Renders `svg` with only the `fonts` given, and encodes it as `format`; a
/// PNG over 300 KB becomes a JPEG. Returns the bytes and the format they're in.
pub fn render(
    svg: &str,
    fonts: &fontdb::Database,
    format: Format,
) -> Result<(Vec<u8>, Format), String> {
    let pixmap = rasterize(svg, fonts)?;
    if format == Format::Png {
        let png = png(&pixmap)?;
        if png.len() <= MAX_BYTES {
            return Ok((png, Format::Png));
        }
    }
    let mut size = 0;
    for quality in (60..=80).rev().step_by(5) {
        let jpeg = jpeg(&pixmap, quality)?;
        if jpeg.len() <= MAX_BYTES {
            return Ok((jpeg, Format::Jpeg));
        }
        size = jpeg.len();
    }
    Err(format!(
        "its card is {} KB even as a JPEG of quality 60, over the 300 KB limit",
        size / 1000
    ))
}

/// The SVG's pixels.
pub(crate) fn rasterize(svg: &str, fonts: &fontdb::Database) -> Result<Pixmap, String> {
    let options = usvg::Options {
        fontdb: Arc::new(fonts.clone()),
        ..usvg::Options::default()
    };
    let tree = usvg::Tree::from_str(svg, &options)
        .map_err(|e| format!("can't read its card's SVG: {e}"))?;
    let mut pixmap = Pixmap::new(WIDTH, HEIGHT).expect("a card is a valid size");
    resvg::render(&tree, Transform::default(), &mut pixmap.as_mut());
    Ok(pixmap)
}

/// A PNG, optimised losslessly with oxipng. The options are fixed, and
/// oxipng is built without threads, so the same pixels give the same bytes.
fn png(pixmap: &Pixmap) -> Result<Vec<u8>, String> {
    let png = pixmap
        .encode_png()
        .map_err(|e| format!("can't encode its card as PNG: {e}"))?;
    let mut options = oxipng::Options::from_preset(2);
    options.strip = oxipng::StripChunks::Safe;
    oxipng::optimize_from_memory(&png, &options)
        .map_err(|e| format!("can't optimise its card's PNG: {e}"))
}

/// A JPEG of `quality` (1–100). The background is opaque, so the
/// premultiplied pixels are the plain ones.
fn jpeg(pixmap: &Pixmap, quality: u8) -> Result<Vec<u8>, String> {
    let mut jpeg = Vec::new();
    let mut encoder = jpeg_encoder::Encoder::new(&mut jpeg, quality);
    encoder.set_optimized_huffman_tables(true);
    encoder
        .encode(
            pixmap.data(),
            WIDTH as u16,
            HEIGHT as u16,
            jpeg_encoder::ColorType::Rgba,
        )
        .map_err(|e| format!("can't encode its card as JPEG: {e}"))?;
    Ok(jpeg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{self, card_svg, font_database, measure};
    use base64::Engine;

    /// A PNG of `width`×`height` from `pixel(x, y)`, as a `data:` URI.
    fn png_uri(width: u32, height: u32, pixel: impl Fn(u32, u32) -> [u8; 3]) -> String {
        let mut pixmap = Pixmap::new(width, height).unwrap();
        for (i, px) in pixmap.data_mut().chunks_exact_mut(4).enumerate() {
            let i = i as u32;
            let [r, g, b] = pixel(i % width, i / width);
            px.copy_from_slice(&[r, g, b, 255]);
        }
        let png = pixmap.encode_png().unwrap();
        format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(png)
        )
    }

    fn grey_uri() -> String {
        png_uri(4, 4, |_, _| [128, 128, 128])
    }

    /// The width and height in a PNG's IHDR chunk.
    fn png_size(png: &[u8]) -> (u32, u32) {
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let n = |i: usize| u32::from_be_bytes(png[i..i + 4].try_into().unwrap());
        (n(16), n(20))
    }

    /// The width and height in a JPEG's start-of-frame segment.
    fn jpeg_size(jpeg: &[u8]) -> (u32, u32) {
        assert_eq!(&jpeg[..2], [0xFF, 0xD8]);
        let mut i = 2;
        while i + 9 < jpeg.len() {
            assert_eq!(jpeg[i], 0xFF);
            let marker = jpeg[i + 1];
            let len = u16::from_be_bytes([jpeg[i + 2], jpeg[i + 3]]) as usize;
            if matches!(marker, 0xC0..=0xC3) {
                let n = |j: usize| u16::from_be_bytes([jpeg[j], jpeg[j + 1]]) as u32;
                return (n(i + 7), n(i + 5));
            }
            i += 2 + len;
        }
        panic!("no start of frame");
    }

    #[test]
    fn photos_are_jpeg_and_everything_else_png() {
        assert_eq!(card_format(Some(Path::new("x.jpg"))), Format::Jpeg);
        assert_eq!(card_format(Some(Path::new("x.jpeg"))), Format::Jpeg);
        assert_eq!(card_format(Some(Path::new("static/X.JPG"))), Format::Jpeg);
        assert_eq!(card_format(Some(Path::new("x.png"))), Format::Png);
        assert_eq!(card_format(Some(Path::new("x.gif"))), Format::Png);
        assert_eq!(card_format(Some(Path::new("x.svg"))), Format::Png);
        assert_eq!(card_format(None), Format::Png);
    }

    #[test]
    fn emoji_are_drawn_in_colour() {
        let fonts = font_database();
        let with = rasterize(&card_svg("Hi 👋", None, &grey_uri()).unwrap(), &fonts).unwrap();
        let without = rasterize(&card_svg("Hi", None, &grey_uri()).unwrap(), &fonts).unwrap();

        // Where the emoji goes: right of "Hi ", in the title's column, above
        // the footer (whose orange text would count as colour).
        let [inter, noto] = layout::title_faces();
        let left = 630.0 + measure("Hi ", &[&inter, &noto], 56.0).unwrap();
        let right = 630.0 + measure("Hi 👋", &[&inter, &noto], 56.0).unwrap();
        let coloured = |pixels: &[u8]| {
            let mut count = 0;
            for y in 60..522 {
                for x in left as usize..right as usize {
                    let i = (y * WIDTH as usize + x) * 4;
                    let px = &pixels[i..i + 3];
                    let spread = px.iter().max().unwrap() - px.iter().min().unwrap();
                    if spread > 80 {
                        count += 1;
                    }
                }
            }
            count
        };
        assert!(
            coloured(with.data()) > 500,
            "{} coloured pixels",
            coloured(with.data())
        );
        assert_eq!(coloured(without.data()), 0);
    }

    #[test]
    fn a_card_with_the_profile_picture_is_a_small_png() {
        let profile = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../static/img/profile.svg");
        let svg = card_svg(
            "Finally, an SVG",
            None,
            &layout::data_uri(&profile).unwrap(),
        )
        .unwrap();
        let (bytes, format) = render(&svg, &font_database(), Format::Png).unwrap();
        assert_eq!(format, Format::Png);
        assert_eq!(png_size(&bytes), (WIDTH, HEIGHT));
        assert!(bytes.len() <= MAX_BYTES, "{} bytes", bytes.len());
    }

    #[test]
    fn a_png_over_300_kb_becomes_a_jpeg() {
        // Noise doesn't compress, so as a PNG the card is far over 300 KB.
        let mut state = 0x2545_F491_4F6C_DD1Du64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let noise: Vec<[u8; 3]> = (0..600 * 600)
            .map(|_| {
                let [r, g, b, ..] = next().to_le_bytes();
                [r, g, b]
            })
            .collect();
        let uri = png_uri(600, 600, |x, y| noise[(y * 600 + x) as usize]);
        let svg = card_svg("Noise", None, &uri).unwrap();
        let (bytes, format) = render(&svg, &font_database(), Format::Png).unwrap();
        assert_eq!(format, Format::Jpeg);
        assert_eq!(jpeg_size(&bytes), (WIDTH, HEIGHT));
        assert!(bytes.len() <= MAX_BYTES, "{} bytes", bytes.len());
    }

    #[test]
    fn a_photo_card_is_a_jpeg() {
        let svg = card_svg("A photo", None, &grey_uri()).unwrap();
        let (bytes, format) = render(&svg, &font_database(), Format::Jpeg).unwrap();
        assert_eq!(format, Format::Jpeg);
        assert_eq!(jpeg_size(&bytes), (WIDTH, HEIGHT));
    }

    #[test]
    fn the_same_svg_gives_the_same_bytes() {
        let fonts = font_database();
        let svg = card_svg(
            "Same 👋 every time",
            Some("And a description, with 🚲 too."),
            &grey_uri(),
        )
        .unwrap();
        for format in [Format::Png, Format::Jpeg] {
            assert_eq!(
                render(&svg, &fonts, format).unwrap(),
                render(&svg, &fonts, format).unwrap()
            );
        }
    }
}
