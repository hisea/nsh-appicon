//! The icons' PNGs, in the size a package wants.

use std::{io::Cursor, path::Path};

use anyhow::{Context as _, bail};
use image::{ImageFormat, imageops::FilterType};

/// The square PNG at `path` as a PNG `size` pixels wide.
pub fn png(path: &Path, size: u32) -> anyhow::Result<Vec<u8>> {
    let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    let image = image::load_from_memory_with_format(&bytes, ImageFormat::Png)
        .with_context(|| format!("{} is not a PNG", path.display()))?;
    let (width, height) = (image.width(), image.height());
    if width != height {
        bail!("{} is {width}×{height}: an icon is square", path.display());
    }
    if width == size {
        return Ok(bytes);
    }
    let mut out = Cursor::new(Vec::new());
    image.resize_exact(size, size, FilterType::Lanczos3).write_to(&mut out, ImageFormat::Png)?;
    Ok(out.into_inner())
}
