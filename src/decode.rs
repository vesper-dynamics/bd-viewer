//! Decode regular files only, cap encoded/decoded size, preserve displayed pixels.
use crate::{
    catalog::extension,
    exif::{Exif, parse},
    pdf,
};
use bd_gui::ui::RenderImage;
use image::{
    AnimationDecoder, Frame, ImageDecoder, ImageFormat, ImageReader, RgbaImage,
    codecs::gif::GifDecoder,
};
use smallvec::SmallVec;
use std::{
    fs::File,
    io::{Cursor, Read},
    path::Path,
    sync::Arc,
};
const MAX_FILE: u64 = 64 * 1024 * 1024;
const MAX_PIXELS: u64 = 32_000_000;
const MAX_FRAMES: usize = 128;
const MAX_ANIMATION_PIXELS: u64 = 32_000_000;
#[derive(Clone, Debug)]
pub struct Loaded {
    pub image: Arc<RenderImage>,
    pub width: u32,
    pub height: u32,
    pub format: &'static str,
    pub bytes: u64,
    pub page: u32,
    pub pages: u32,
    pub exif: Exif,
    pub animation_limited: bool,
}
fn read(path: &Path) -> Result<Vec<u8>, String> {
    use rustix::fs::{Mode, OFlags};
    let fd = rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|e| e.to_string())?;
    let file = File::from(fd);
    let m = file.metadata().map_err(|e| e.to_string())?;
    if !m.is_file() || m.len() > MAX_FILE {
        return Err("Only regular files up to 64 MiB are supported".into());
    }
    let mut data = Vec::new();
    file.take(MAX_FILE + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() as u64 > MAX_FILE {
        return Err("File exceeds 64 MiB".into());
    }
    Ok(data)
}
fn limits() -> image::Limits {
    let mut l = image::Limits::default();
    l.max_image_width = Some(8192);
    l.max_image_height = Some(8192);
    l.max_alloc = Some(192 * 1024 * 1024);
    l
}
fn dimensions(w: u32, h: u32) -> Result<u64, String> {
    let pixels = u64::from(w) * u64::from(h);
    if w == 0 || h == 0 || w > 8192 || h > 8192 || pixels > MAX_PIXELS {
        Err("Image exceeds 8192 px edge or 32 MP limit".into())
    } else {
        Ok(pixels)
    }
}
fn bgra(mut buffer: RgbaImage) -> RgbaImage {
    for pixel in buffer.as_mut().as_chunks_mut::<4>().0 {
        pixel.swap(0, 2)
    }
    buffer
}
fn render(frames: SmallVec<[Frame; 1]>) -> Arc<RenderImage> {
    Arc::new(RenderImage::new(frames))
}
fn raster(
    data: &[u8],
    format: ImageFormat,
) -> Result<(Arc<RenderImage>, u32, u32, Exif, bool), String> {
    if format == ImageFormat::Gif {
        let mut decoder = GifDecoder::new(Cursor::new(data)).map_err(|e| e.to_string())?;
        decoder.set_limits(limits()).map_err(|e| e.to_string())?;
        let (w, h) = decoder.dimensions();
        let pixels = dimensions(w, h)?;
        let cap = MAX_FRAMES
            .min((MAX_ANIMATION_PIXELS / pixels) as usize)
            .max(1);
        let mut frames = SmallVec::new();
        let mut iter = decoder.into_frames();
        for frame in iter.by_ref().take(cap) {
            let frame = frame.map_err(|e| e.to_string())?;
            let delay = frame.delay();
            frames.push(Frame::from_parts(bgra(frame.into_buffer()), 0, 0, delay));
        }
        let limited = iter.next().is_some();
        if frames.is_empty() {
            return Err("GIF contains no readable frames".into());
        }
        return Ok((render(frames), w, h, Exif::default(), limited));
    }
    let mut reader = ImageReader::with_format(Cursor::new(data), format);
    reader.limits(limits());
    let mut decoder = reader.into_decoder().map_err(|e| e.to_string())?;
    let (w, h) = decoder.dimensions();
    dimensions(w, h)?;
    let exif = decoder
        .exif_metadata()
        .ok()
        .flatten()
        .map(|bytes| parse(&bytes))
        .unwrap_or_default();
    let orientation = decoder.orientation().ok();
    let mut image = image::DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    if let Some(o) = orientation {
        image.apply_orientation(o)
    }
    let pixels = image.into_rgba8();
    let (w, h) = pixels.dimensions();
    Ok((
        render(smallvec::smallvec![Frame::new(bgra(pixels))]),
        w,
        h,
        exif,
        false,
    ))
}
pub fn load(path: &Path, page: u32) -> Result<Loaded, String> {
    let data = read(path)?;
    let bytes = data.len() as u64;
    let (format, label) = match extension(path).as_str() {
        "png" => (ImageFormat::Png, "PNG"),
        "jpg" | "jpeg" => (ImageFormat::Jpeg, "JPEG"),
        "webp" => (ImageFormat::WebP, "WebP"),
        "gif" => (ImageFormat::Gif, "GIF"),
        "pdf" => {
            let (pages, png) = pdf::render(&data, page)?;
            let (image, width, height, _, _) = raster(&png, ImageFormat::Png)?;
            return Ok(Loaded {
                image,
                width,
                height,
                format: "PDF",
                bytes,
                page,
                pages,
                exif: Exif::default(),
                animation_limited: false,
            });
        }
        _ => return Err("Supported formats: PNG, JPEG, WebP, GIF, PDF".into()),
    };
    let (image, width, height, exif, animation_limited) = raster(&data, format)?;
    Ok(Loaded {
        image,
        width,
        height,
        format: label,
        bytes,
        page: 1,
        pages: 1,
        exif,
        animation_limited,
    })
}
pub fn rotate(mut loaded: Loaded, clockwise: bool) -> Result<Loaded, String> {
    let mut frames = SmallVec::new();
    for i in 0..loaded.image.frame_count() {
        let raw = loaded
            .image
            .as_bytes(i)
            .ok_or("Missing animation frame")?
            .to_vec();
        let buffer = RgbaImage::from_raw(loaded.width, loaded.height, raw)
            .ok_or("Invalid frame geometry")?;
        let buffer = if clockwise {
            image::imageops::rotate90(&buffer)
        } else {
            image::imageops::rotate270(&buffer)
        };
        frames.push(Frame::from_parts(buffer, 0, 0, loaded.image.delay(i)));
    }
    std::mem::swap(&mut loaded.width, &mut loaded.height);
    loaded.image = render(frames);
    Ok(loaded)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotates_exact_pixels_and_leaves_source_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pixels.png");
        RgbaImage::from_raw(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255])
            .unwrap()
            .save(&path)
            .unwrap();
        let original = std::fs::read(&path).unwrap();
        let a = load(&path, 1).unwrap();
        assert_eq!((a.width, a.height), (2, 1));
        let b = rotate(a.clone(), true).unwrap();
        assert_eq!((b.width, b.height), (1, 2));
        let c = rotate(b, false).unwrap();
        assert_eq!(a.image.as_bytes(0), c.image.as_bytes(0));
        assert_eq!(std::fs::read(&path).unwrap(), original);
        let linked = dir.path().join("linked.png");
        std::os::unix::fs::symlink(path, &linked).unwrap();
        assert!(load(&linked, 1).is_err());
    }
    #[test]
    fn gif_animation_and_rotation() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("animation.gif");
        let mut encoder =
            image::codecs::gif::GifEncoder::new(std::fs::File::create(&path).unwrap());
        encoder
            .encode_frames((0..2).map(|i| {
                Frame::new(RgbaImage::from_pixel(
                    3,
                    2,
                    image::Rgba([i * 100, 20, 30, 255]),
                ))
            }))
            .unwrap();
        drop(encoder);
        let a = load(&path, 1).unwrap();
        assert_eq!(a.image.frame_count(), 2);
        let b = rotate(a, true).unwrap();
        assert_eq!((b.width, b.height), (2, 3));
        assert_eq!(b.image.frame_count(), 2);
    }
}
