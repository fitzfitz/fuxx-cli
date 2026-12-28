use super::*;
use gpui::{ClipboardString, ExternalPaths};

fn item(entries: Vec<ClipboardEntry>) -> Option<ClipboardItem> {
    Some(ClipboardItem { entries })
}

fn text(s: &str) -> ClipboardEntry {
    ClipboardEntry::String(ClipboardString::new(s.to_string()))
}

fn image(format: ImageFormat) -> gpui::Image {
    gpui::Image::from_bytes(format, b"made-up".to_vec())
}

#[test]
fn files_win_over_the_names_finder_puts_beside_them() {
    let paths = vec![
        PathBuf::from("/tmp/shot.png"),
        PathBuf::from("/tmp/notes.md"),
    ];
    let finder = item(vec![
        ClipboardEntry::ExternalPaths(ExternalPaths(paths.clone().into())),
        text("shot.png\rnotes.md"),
    ]);
    assert_eq!(pasted(finder), Pasted::Paths(paths));
}

#[test]
fn text_wins_over_an_image_and_is_joined() {
    let both = item(vec![
        text("Fix "),
        ClipboardEntry::Image(image(ImageFormat::Png)),
        text("this"),
    ]);
    assert_eq!(pasted(both), Pasted::Text("Fix this".into()));
}

#[test]
fn an_image_alone_is_the_first_image() {
    let two = item(vec![
        ClipboardEntry::Image(image(ImageFormat::Tiff)),
        ClipboardEntry::Image(image(ImageFormat::Png)),
    ]);
    assert_eq!(pasted(two), Pasted::Image(image(ImageFormat::Tiff)));
}

#[test]
fn an_empty_clipboard_or_empty_parts_paste_nothing() {
    assert_eq!(pasted(None), Pasted::Nothing);
    assert_eq!(pasted(item(Vec::new())), Pasted::Nothing);
    let empty = item(vec![
        text(""),
        ClipboardEntry::ExternalPaths(ExternalPaths(Default::default())),
    ]);
    assert_eq!(pasted(empty), Pasted::Nothing);
}

#[test]
fn the_agents_formats_are_taken_tiff_and_bmp_made_png_the_rest_refused() {
    assert_eq!(image_take(ImageFormat::Png), ImageTake::As("image/png"));
    assert_eq!(image_take(ImageFormat::Jpeg), ImageTake::As("image/jpeg"));
    assert_eq!(image_take(ImageFormat::Gif), ImageTake::As("image/gif"));
    assert_eq!(image_take(ImageFormat::Webp), ImageTake::As("image/webp"));
    assert_eq!(image_take(ImageFormat::Tiff), ImageTake::ToPng);
    assert_eq!(image_take(ImageFormat::Bmp), ImageTake::ToPng);
    assert_eq!(image_take(ImageFormat::Svg), ImageTake::Refuse("SVG"));
    assert_eq!(image_take(ImageFormat::Ico), ImageTake::Refuse("ICO"));
    assert_eq!(image_take(ImageFormat::Pnm), ImageTake::Refuse("PNM"));
}

#[test]
fn the_notices_say_what_happened_in_plain_words() {
    assert_eq!(
        NOTHING_TO_PASTE,
        "Nothing to paste: the clipboard has no text, image or file fuxx can use."
    );
    assert_eq!(
        cant_paste("SVG"),
        "fuxx can't paste SVG images. Try PNG or JPEG."
    );
    assert_eq!(
        UNREADABLE_IMAGE,
        "Couldn't read that image from the clipboard."
    );
}

#[test]
fn tiff_and_bmp_are_made_png_of_the_same_size() {
    use fuxx_ui::platform::png::png_size;
    let png = to_png(&tiff_3x2()).expect("the TIFF read");
    assert_eq!(png_size(&png), Some((3, 2)), "a PNG of the TIFF's size");
    let png = to_png(&bmp_2x1()).expect("the BMP read");
    assert_eq!(png_size(&png), Some((2, 1)), "a PNG of the BMP's size");
}

#[test]
fn bytes_that_are_no_image_leave_the_notice() {
    assert_eq!(
        to_png(b"not an image at all"),
        Err(UNREADABLE_IMAGE.to_string())
    );
    assert_eq!(to_png(&[]), Err(UNREADABLE_IMAGE.to_string()));
}
