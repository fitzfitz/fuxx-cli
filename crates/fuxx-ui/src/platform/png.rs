//! An image as PNG, and a PNG's size from its header. Must not: know where the image comes from.

use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage};
use objc2_foundation::{NSData, NSDictionary};

/// The width and height a PNG's header gives, in pixels.
pub fn png_size(png: &[u8]) -> Option<(u32, u32)> {
    if png.len() < 24 || !png.starts_with(b"\x89PNG\r\n\x1a\n") || &png[12..16] != b"IHDR" {
        return None;
    }
    let number = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    Some((number(16), number(20)))
}

/// Encode an image as PNG (through its TIFF form, which every `NSImage` has).
pub fn png_bytes(image: &NSImage) -> Result<Vec<u8>, String> {
    png_of_tiff(&tiff_bytes(image)?)
}

/// The image's TIFF form, its pixels as they are: the quick half of `png_bytes`, for the thread that has the image.
pub fn tiff_bytes(image: &NSImage) -> Result<Vec<u8>, String> {
    let tiff = image
        .TIFFRepresentation()
        .ok_or("the screenshot has no bitmap form")?;
    Ok(tiff.to_vec())
}

/// The slow half, for any thread.
pub fn png_of_tiff(tiff: &[u8]) -> Result<Vec<u8>, String> {
    png_from_data(&NSData::with_bytes(tiff)).map_err(|e| format!("the screenshot {e}"))
}

/// Image `data` in any format macOS reads as a bitmap (TIFF, BMP, …) encoded as PNG, or what
/// went wrong ("isn't a bitmap", "couldn't be encoded as PNG"). Touches no window: it may run
/// off the main thread.
pub fn png_from_data(data: &NSData) -> Result<Vec<u8>, &'static str> {
    let bitmap = NSBitmapImageRep::imageRepWithData(data).ok_or("isn't a bitmap")?;
    // SAFETY: an empty properties dictionary is valid for every file type.
    let png = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }
    .ok_or("couldn't be encoded as PNG")?;
    Ok(png.to_vec())
}

#[cfg(test)]
#[path = "png_tests.rs"]
mod tests;
