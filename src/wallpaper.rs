//! Bound image decoding independently of the preference store, then build a
//! small preview from the reviewed bytes. No image file is ever modified.
use bd_theme::settings::{
    MAX_WALLPAPER_DIMENSION, MAX_WALLPAPER_PIXELS, ThemeStore, Wallpaper, WallpaperCandidate,
    WallpaperFile,
};
use image::{ImageDecoder, ImageFormat, ImageReader, RgbaImage};
use std::{io::Cursor, path::Path};

fn decoder(bytes: &[u8]) -> Result<impl ImageDecoder + '_, String> {
    let format = image::guess_format(bytes).map_err(|_| "Unknown image format.")?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
    ) {
        return Err("Wallpaper supports PNG, JPEG and WebP only.".into());
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_WALLPAPER_DIMENSION);
    limits.max_image_height = Some(MAX_WALLPAPER_DIMENSION);
    limits.max_alloc = Some(192 * 1024 * 1024);
    reader.limits(limits);
    let decoder = reader
        .into_decoder()
        .map_err(|_| "Cannot safely decode wallpaper.")?;
    let (w, h) = decoder.dimensions();
    if w == 0
        || h == 0
        || w > MAX_WALLPAPER_DIMENSION
        || h > MAX_WALLPAPER_DIMENSION
        || u64::from(w) * u64::from(h) > MAX_WALLPAPER_PIXELS
    {
        return Err("Wallpaper exceeds 8192 px edge or 32 Mi-pixel limit.".into());
    }
    Ok(decoder)
}
pub struct Preview {
    pub file: WallpaperFile,
    pub pixels: RgbaImage,
}
/// The entry point for explicit preview of one user-selected absolute path.
pub fn prepare(path: &Path) -> Result<Preview, String> {
    let (candidate, bytes) = WallpaperCandidate::read(path).map_err(|e| e.to_string())?;
    let decoder = decoder(&bytes)?;
    let (w, h) = decoder.dimensions();
    let file = candidate.with_dimensions(w, h).map_err(|e| e.to_string())?;
    let pixels = image::DynamicImage::from_decoder(decoder)
        .map_err(|_| "Cannot decode wallpaper pixels.")?
        .thumbnail(w.min(1200), h.min(800))
        .into_rgba8();
    file.verify_identity().map_err(|e| e.to_string())?;
    Ok(Preview { file, pixels })
}
pub fn saved() -> Result<Option<Wallpaper>, String> {
    ThemeStore::user()
        .ok_or("No absolute shared configuration directory.")?
        .read_wallpaper()
        .map_err(|_| "Shared wallpaper preference unavailable or invalid.".into())
}
/// Freeze the exact previously observed preference and reviewed choice. The
/// owner writes only the wallpaper field under the shared appearance lock.
#[derive(Clone)]
pub struct Review {
    pub expected: Option<Wallpaper>,
    pub choice: Wallpaper,
}
impl Review {
    pub fn persist(&self, store: &ThemeStore) -> Result<(), String> {
        if let Wallpaper::Image(file) = &self.choice {
            let bytes = file.read_verified().map_err(|e| e.to_string())?;
            let decoder = decoder(&bytes)?;
            if decoder.dimensions() != (file.width(), file.height()) {
                return Err("Reviewed wallpaper dimensions changed.".into());
            }
        }
        store
            .write_wallpaper(self.expected.as_ref(), &self.choice)
            .map_err(|e| e.to_string())
    }
}
/// Disposable gradient/stripes fixture, generated without touching any file.
pub fn fixture_pixels() -> RgbaImage {
    RgbaImage::from_fn(640, 360, |x, y| {
        let p = ((x as f32 / 640.) * 0.8 + (y as f32 / 360.) * 0.2).clamp(0., 1.);
        let wave = (x as i32 - y as i32 / 2 + 600) % 180 < 65;
        image::Rgba([
            (24. + p * 55. + if wave { 22. } else { 0. }) as u8,
            (16. + p * 34.) as u8,
            (42. + p * 88. + if wave { 28. } else { 0. }) as u8,
            255,
        ])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_decoders_and_reviewed_store_only_use_disposable_images() {
        let temp = tempfile::tempdir().unwrap();
        let store = ThemeStore::at(temp.path().join("settings.json"));
        let original = fixture_pixels();
        for (index, ext) in ["png", "jpg", "webp"].into_iter().enumerate() {
            let path = temp.path().join(format!("wall-{index}.{ext}"));
            image::DynamicImage::ImageRgba8(original.clone())
                .to_rgb8()
                .save(&path)
                .unwrap();
            let preview = prepare(&path).unwrap();
            assert_eq!((preview.file.width(), preview.file.height()), (640, 360));
            assert_eq!(preview.pixels.dimensions(), (640, 360));
            assert!(!store.path().exists());
        }
        let preview = prepare(&temp.path().join("wall-0.png")).unwrap();
        let chosen = Wallpaper::Image(preview.file);
        let plan = Review {
            expected: None,
            choice: chosen.clone(),
        };
        plan.persist(&store).unwrap();
        assert_eq!(store.read_wallpaper().unwrap(), Some(chosen.clone()));
        assert!(plan.persist(&store).is_err());
        std::fs::write(temp.path().join("wall-0.png"), b"invalid").unwrap();
        let stale = Review {
            expected: Some(chosen.clone()),
            choice: chosen.clone(),
        };
        assert!(stale.persist(&store).is_err());
        Review {
            expected: Some(chosen),
            choice: Wallpaper::Default,
        }
        .persist(&store)
        .unwrap();
        assert_eq!(store.read_wallpaper().unwrap(), Some(Wallpaper::Default));
    }
    #[test]
    fn corrupt_signature_is_not_a_reviewable_image() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("bad.png");
        std::fs::write(&path, b"\x89PNG\r\n\x1a\nnot-an-image").unwrap();
        assert!(prepare(&path).is_err());
    }
}
