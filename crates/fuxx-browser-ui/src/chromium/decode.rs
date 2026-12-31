//! A picture of a page, as Chrome streams it (JPEG), made into what GPUI's `paint_surface` draws: by the Mac's own decoder,
//! into memory the graphics card reads as it is, so a page that moves costs next to nothing (measured 2026-12-31:
//! 0.4 ms of a core for 1800 × 1400, against 6.7 ms for a decoder in Rust, before its copy to the card).
//! Must not: know whose picture it is, or run on the main thread.

use std::ffi::c_void;
use std::ptr::{null, null_mut};

use core_foundation::base::{CFRelease, CFType, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::CFDictionary;
use core_foundation::number::CFNumber;
use core_foundation::string::CFString;
use core_video::pixel_buffer::{
    CVPixelBuffer, CVPixelBufferRef, kCVPixelBufferIOSurfacePropertiesKey,
    kCVPixelBufferMetalCompatibilityKey, kCVPixelBufferPixelFormatTypeKey,
    kCVPixelFormatType_420YpCbCr8BiPlanarFullRange,
};

/// Turns pictures of one size after another into buffers.
#[derive(Default)]
pub(super) struct Decoder {
    session: Option<Session>,
}

impl Decoder {
    /// The picture in `jpeg`; none when it isn't one.
    pub(super) fn decode(&mut self, jpeg: &[u8]) -> Option<Picture> {
        let size = size_of(jpeg)?;
        if self.session.as_ref().is_none_or(|s| s.size != size) {
            self.session = None;
            self.session = Session::new(size);
        }
        self.session.as_ref()?.decode(jpeg)
    }
}

/// A picture, ready to be drawn.
#[derive(Clone)]
pub(super) struct Picture(pub(super) CVPixelBuffer);

// SAFETY: a CVPixelBuffer is counted atomically, and nothing writes to this one once it is decoded.
unsafe impl Send for Picture {}

/// How large the picture in `jpeg` is, from its frame header.
fn size_of(jpeg: &[u8]) -> Option<(u16, u16)> {
    let mut rest = jpeg.strip_prefix(&[0xff, 0xd8])?;
    loop {
        let [0xff, kind, high, low, ..] = *rest else {
            return None;
        };
        let after = rest.get(2 + usize::from(u16::from_be_bytes([high, low]))..)?;
        // SOF0 to SOF15, but for the three of those numbers that are other tables.
        if matches!(kind, 0xc0..=0xcf) && !matches!(kind, 0xc4 | 0xc8 | 0xcc) {
            let side = |at: usize| Some(u16::from_be_bytes([*rest.get(at)?, *rest.get(at + 1)?]));
            let (height, width) = (side(5)?, side(7)?);
            return (width > 0 && height > 0).then_some((width, height));
        }
        rest = after;
    }
}

type Status = i32;
type Ref = *mut c_void;

/// A `CMTime`, of which only the size matters here.
#[repr(C)]
#[derive(Clone, Copy)]
struct Time([u64; 3]);

#[repr(C)]
struct Told {
    tell: extern "C" fn(Ref, Ref, Status, u32, CVPixelBufferRef, Time, Time),
    with: Ref,
}

/// `kCMVideoCodecType_JPEG`
const JPEG: u32 = u32::from_be_bytes(*b"jpeg");

#[link(name = "CoreMedia", kind = "framework")]
unsafe extern "C" {
    fn CMVideoFormatDescriptionCreate(
        allocator: *const c_void,
        codec: u32,
        width: i32,
        height: i32,
        extensions: *const c_void,
        out: *mut Ref,
    ) -> Status;
    fn CMBlockBufferCreateWithMemoryBlock(
        allocator: *const c_void,
        memory: *mut c_void,
        length: usize,
        block_allocator: *const c_void,
        source: *const c_void,
        offset: usize,
        data_length: usize,
        flags: u32,
        out: *mut Ref,
    ) -> Status;
    fn CMSampleBufferCreateReady(
        allocator: *const c_void,
        data: Ref,
        format: Ref,
        samples: isize,
        timings: isize,
        timing: *const c_void,
        sizes: isize,
        size: *const usize,
        out: *mut Ref,
    ) -> Status;
}

#[link(name = "VideoToolbox", kind = "framework")]
unsafe extern "C" {
    fn VTDecompressionSessionCreate(
        allocator: *const c_void,
        format: Ref,
        decoder: *const c_void,
        buffers: *const c_void,
        told: *const Told,
        out: *mut Ref,
    ) -> Status;
    fn VTDecompressionSessionDecodeFrame(
        session: Ref,
        sample: Ref,
        flags: u32,
        frame: Ref,
        info: *mut u32,
    ) -> Status;
    fn VTDecompressionSessionInvalidate(session: Ref);
}

unsafe extern "C" {
    /// Memory that isn't the buffer's to free.
    static kCFAllocatorNull: *const c_void;
}

/// Something of Core Foundation's that is let go of with this.
struct Held(Ref);

impl Held {
    /// What `make` puts at the place it is given.
    fn made(make: impl FnOnce(*mut Ref) -> Status) -> Option<Self> {
        let mut made = null_mut();
        let status = make(&mut made);
        (status == 0 && !made.is_null()).then_some(Self(made))
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        // SAFETY: made by a `…Create…` call, so it is this one's to let go of, once.
        unsafe { CFRelease(self.0) }
    }
}

struct Session {
    size: (u16, u16),
    format: Held,
    decoder: Held,
}

impl Session {
    fn new(size: (u16, u16)) -> Option<Self> {
        let (width, height) = (i32::from(size.0), i32::from(size.1));
        // SAFETY: every pointer is null where it may be, or lives through the call.
        let format = Held::made(|out| unsafe {
            CMVideoFormatDescriptionCreate(null(), JPEG, width, height, null(), out)
        })?;
        let buffers = buffers();
        let told = Told {
            tell: came,
            with: null_mut(),
        };
        // SAFETY: as above; `told` is copied.
        let decoder = Held::made(|out| unsafe {
            let buffers = buffers.as_concrete_TypeRef().cast();
            VTDecompressionSessionCreate(null(), format.0, null(), buffers, &told, out)
        })?;
        Some(Self {
            size,
            format,
            decoder,
        })
    }

    fn decode(&self, jpeg: &[u8]) -> Option<Picture> {
        let length = jpeg.len();
        // SAFETY: the memory is only read, isn't freed by the block (`kCFAllocatorNull`), and outlives it: decoding is
        // done when the call below returns.
        let block = Held::made(|out| unsafe {
            CMBlockBufferCreateWithMemoryBlock(
                null(),
                jpeg.as_ptr().cast_mut().cast(),
                length,
                kCFAllocatorNull,
                null(),
                0,
                length,
                0,
                out,
            )
        })?;
        // SAFETY: one sample, its size at `length`, no times.
        let sample = Held::made(|out| unsafe {
            CMSampleBufferCreateReady(
                null(),
                block.0,
                self.format.0,
                1,
                0,
                null(),
                1,
                &length,
                out,
            )
        })?;
        let mut picture: Option<Picture> = None;
        // SAFETY: no flags, so `came` is called before this returns, with `picture`'s place.
        let status = unsafe {
            let place = (&raw mut picture).cast();
            VTDecompressionSessionDecodeFrame(self.decoder.0, sample.0, 0, place, null_mut())
        };
        picture.filter(|_| status == 0)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: a session, still held.
        unsafe { VTDecompressionSessionInvalidate(self.decoder.0) }
    }
}

/// The buffers GPUI can draw (`paint_surface`), shared with the graphics card.
fn buffers() -> CFDictionary<CFString, CFType> {
    // SAFETY: Core Video's own names, there for as long as the program.
    let key = |name| unsafe { CFString::wrap_under_get_rule(name) };
    let shared: CFDictionary<CFString, CFType> = CFDictionary::from_CFType_pairs(&[]);
    let format = CFNumber::from(kCVPixelFormatType_420YpCbCr8BiPlanarFullRange as i32);
    unsafe {
        CFDictionary::from_CFType_pairs(&[
            (key(kCVPixelBufferPixelFormatTypeKey), format.as_CFType()),
            (
                key(kCVPixelBufferIOSurfacePropertiesKey),
                shared.as_CFType(),
            ),
            (
                key(kCVPixelBufferMetalCompatibilityKey),
                CFBoolean::true_value().as_CFType(),
            ),
        ])
    }
}

extern "C" fn came(
    _: Ref,
    place: Ref,
    status: Status,
    _: u32,
    made: CVPixelBufferRef,
    _: Time,
    _: Time,
) {
    if status == 0 && !made.is_null() {
        // SAFETY: `place` is `decode`'s, which waits for this; the buffer is counted once more to be kept.
        unsafe {
            let buffer = CVPixelBuffer::wrap_under_get_rule(made);
            *place.cast::<Option<Picture>>() = Some(Picture(buffer));
        }
    }
}

#[cfg(test)]
#[path = "decode_tests.rs"]
mod tests;
