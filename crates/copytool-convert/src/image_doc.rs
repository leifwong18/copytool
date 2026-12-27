use anyhow::{anyhow, Result};
use copytool_core::PageMeta;
use image::{DynamicImage, RgbaImage};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

pub struct ImageDocument {
    image: RgbaImage,
}

impl ImageDocument {
    pub fn from_path(path: &Path) -> Result<Self> {
        let dyn_img = image::open(path)?;
        let oriented = apply_exif_orientation(path, dyn_img);
        Ok(Self {
            image: oriented.to_rgba8(),
        })
    }

    pub fn from_rgba(image: RgbaImage) -> Self {
        Self { image }
    }

    pub fn pages(&self) -> Vec<PageMeta> {
        // Map image dimensions assuming 96 DPI -> PDF points (72 pt/in) for consistent layout proportions
        let (w, h) = self.image.dimensions();
        vec![PageMeta {
            index: 0,
            width_pt: (w as f32) * 72.0 / 96.0,
            height_pt: (h as f32) * 72.0 / 96.0,
        }]
    }

    pub fn render_page(&self, page_index: usize) -> Result<RgbaImage> {
        if page_index != 0 {
            return Err(anyhow!("图片只有 1 页"));
        }
        Ok(self.image.clone())
    }
}

fn apply_exif_orientation(path: &Path, img: DynamicImage) -> DynamicImage {
    let orientation = (|| -> Option<u32> {
        let file = File::open(path).ok()?;
        let mut reader = BufReader::new(file);
        let exif = exif::Reader::new().read_from_container(&mut reader).ok()?;
        let field = exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY)?;
        field.value.get_uint(0)
    })();

    match orientation {
        Some(2) => img.fliph(),
        Some(3) => img.rotate180(),
        Some(4) => img.flipv(),
        Some(5) => img.rotate90().fliph(),
        Some(6) => img.rotate90(),
        Some(7) => img.rotate270().fliph(),
        Some(8) => img.rotate270(),
        _ => img,
    }
}
