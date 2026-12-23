use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageFormat {
    Jpeg,
    Png,
    Webp,
    Bmp,
    Tiff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResizeMode {
    Fit,
    Fill,
    Pad,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhotoPreset {
    pub name: String,
    pub width_mm: f64,
    pub height_mm: f64,
    pub dpi: f64,
}

impl PhotoPreset {
    pub fn one_inch() -> Self {
        Self {
            name: "1 inch".into(),
            width_mm: 25.0,
            height_mm: 35.0,
            dpi: 300.0,
        }
    }

    pub fn two_inch() -> Self {
        Self {
            name: "2 inch".into(),
            width_mm: 35.0,
            height_mm: 49.0,
            dpi: 300.0,
        }
    }

    pub fn pixel_dimensions(&self) -> Option<(u32, u32)> {
        if !self.width_mm.is_finite()
            || !self.height_mm.is_finite()
            || !self.dpi.is_finite()
            || self.width_mm <= 0.0
            || self.height_mm <= 0.0
            || self.dpi <= 0.0
        {
            return None;
        }
        let width = (self.width_mm / 25.4 * self.dpi).round();
        let height = (self.height_mm / 25.4 * self.dpi).round();
        if width > u32::MAX as f64 || height > u32::MAX as f64 {
            return None;
        }
        Some((width as u32, height as u32))
    }
}

#[derive(Debug, Clone)]
pub struct ImageProcessRequest {
    pub source: PathBuf,
    pub destination: PathBuf,
    pub output_format: ImageFormat,
    pub quality: Option<u8>,
    pub target_bytes: Option<u64>,
    pub pixel_size: Option<(u32, u32)>,
    pub resize_mode: ResizeMode,
}

pub trait ImageEngine {
    type Error;

    fn process(&self, request: ImageProcessRequest) -> Result<PathBuf, Self::Error>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_physical_photo_sizes_using_dpi() {
        assert_eq!(PhotoPreset::one_inch().pixel_dimensions(), Some((295, 413)));
        assert_eq!(PhotoPreset::two_inch().pixel_dimensions(), Some((413, 579)));
    }

    #[test]
    fn rejects_invalid_photo_dimensions() {
        let mut preset = PhotoPreset::one_inch();
        preset.dpi = 0.0;
        assert_eq!(preset.pixel_dimensions(), None);
    }
}
