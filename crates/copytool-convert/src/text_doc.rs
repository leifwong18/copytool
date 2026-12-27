use anyhow::{anyhow, Result};
use chardetng::EncodingDetector;
use copytool_core::PageMeta;
use cosmic_text::{Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache};
use image::{Rgba, RgbaImage};
use std::path::Path;
use std::sync::Mutex;

const A4_WIDTH_PT: f32 = 595.28;
const A4_HEIGHT_PT: f32 = 841.89;
const LINES_PER_PAGE: usize = 46;

pub struct TextDocument {
    title: String,
    page_texts: Vec<String>,
    font_sys: Mutex<FontSystem>,
}

impl TextDocument {
    pub fn from_path(path: &Path, title: &str) -> Result<Self> {
        let bytes = std::fs::read(path)?;
        let text = decode_bytes_auto(&bytes);
        Ok(Self::from_string(&text, title))
    }

    pub fn from_string(text: &str, title: &str) -> Self {
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        let page_texts = paginate_text(&normalized);
        let font_sys = FontSystem::new();
        Self {
            title: title.to_string(),
            page_texts,
            font_sys: Mutex::new(font_sys),
        }
    }

    pub fn pages(&self) -> Vec<PageMeta> {
        (0..self.page_texts.len())
            .map(|index| PageMeta {
                index,
                width_pt: A4_WIDTH_PT,
                height_pt: A4_HEIGHT_PT,
            })
            .collect()
    }

    pub fn render_page(&self, page_index: usize, target_dpi: u32) -> Result<RgbaImage> {
        let body = self
            .page_texts
            .get(page_index)
            .ok_or_else(|| anyhow!("文本页码越界"))?;

        let dpi = target_dpi.clamp(96, 600);
        let scale = dpi as f32 / 72.0;
        let width_px = (A4_WIDTH_PT * scale).round() as u32;
        let height_px = (A4_HEIGHT_PT * scale).round() as u32;

        let mut img = RgbaImage::from_pixel(width_px, height_px, Rgba([255, 255, 255, 255]));
        let mut font_system = self.font_sys.lock().unwrap();
        let mut swash_cache = SwashCache::new();

        let pad_x = (36.0 * scale).round();
        let pad_top = (34.0 * scale).round();
        let usable_w = (width_px as f32 - pad_x * 2.0).max(100.0);

        // Header
        let header_font = (9.5 * scale).max(10.0);
        let mut header_buf = Buffer::new(
            &mut font_system,
            Metrics::new(header_font, header_font * 1.4),
        );
        header_buf.set_size(&mut font_system, Some(usable_w), Some(header_font * 2.0));
        header_buf.set_text(
            &mut font_system,
            &format!(
                "{}   —   第 {} / {} 页",
                self.title,
                page_index + 1,
                self.page_texts.len()
            ),
            Attrs::new().family(Family::SansSerif),
            Shaping::Advanced,
        );
        header_buf.shape_until_scroll(&mut font_system, false);
        draw_buffer(
            &header_buf,
            &mut font_system,
            &mut swash_cache,
            &mut img,
            pad_x as i32,
            (pad_top * 0.5) as i32,
            Color::rgb(120, 128, 140),
        );

        // Subtle divider line under header
        let divider_y = (pad_top * 0.5 + header_font * 1.65) as u32;
        if divider_y < height_px {
            for x in (pad_x as u32)..((width_px as f32 - pad_x) as u32).min(width_px) {
                img.put_pixel(x, divider_y, Rgba([224, 228, 234, 255]));
            }
        }

        // Main Body
        let body_font = (11.0 * scale).max(12.0);
        let body_line = body_font * 1.52;
        let body_top = divider_y as f32 + (12.0 * scale);
        let body_h = (height_px as f32 - body_top - pad_top * 0.8).max(100.0);

        let mut buffer = Buffer::new(&mut font_system, Metrics::new(body_font, body_line));
        buffer.set_size(&mut font_system, Some(usable_w), Some(body_h));
        buffer.set_text(
            &mut font_system,
            body,
            Attrs::new().family(Family::SansSerif),
            Shaping::Advanced,
        );
        buffer.shape_until_scroll(&mut font_system, false);

        draw_buffer(
            &buffer,
            &mut font_system,
            &mut swash_cache,
            &mut img,
            pad_x as i32,
            body_top as i32,
            Color::rgb(26, 30, 36),
        );

        Ok(img)
    }
}

fn draw_buffer(
    buffer: &Buffer,
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    img: &mut RgbaImage,
    offset_x: i32,
    offset_y: i32,
    default_color: Color,
) {
    let img_w = img.width() as i32;
    let img_h = img.height() as i32;

    buffer.draw(font_system, swash_cache, default_color, |x, y, w, h, color| {
        let a = color.a();
        if a == 0 || w == 0 || h == 0 {
            return;
        }
        let px = x + offset_x;
        let py = y + offset_y;
        let alpha = a as f32 / 255.0;
        let inv = 1.0 - alpha;
        let sr = color.r() as f32;
        let sg = color.g() as f32;
        let sb = color.b() as f32;

        for dy in 0..(h as i32) {
            let cy = py + dy;
            if cy < 0 || cy >= img_h {
                continue;
            }
            for dx in 0..(w as i32) {
                let cx = px + dx;
                if cx < 0 || cx >= img_w {
                    continue;
                }
                let dst = img.get_pixel_mut(cx as u32, cy as u32);
                dst[0] = (sr * alpha + dst[0] as f32 * inv).round().clamp(0.0, 255.0) as u8;
                dst[1] = (sg * alpha + dst[1] as f32 * inv).round().clamp(0.0, 255.0) as u8;
                dst[2] = (sb * alpha + dst[2] as f32 * inv).round().clamp(0.0, 255.0) as u8;
                dst[3] = 255;
            }
        }
    });
}

/// Auto-detect encoding (UTF-8 BOM, UTF-16 BOM, UTF-8, GBK/GB18030, etc.) to eliminate garbled Chinese text.
pub fn decode_bytes_auto(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(&bytes[3..]).into_owned();
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let (cow, _, _) = encoding_rs::UTF_16LE.decode(&bytes[2..]);
        return cow.into_owned();
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let (cow, _, _) = encoding_rs::UTF_16BE.decode(&bytes[2..]);
        return cow.into_owned();
    }
    if let Ok(utf8) = std::str::from_utf8(bytes) {
        return utf8.to_string();
    }

    let mut detector = EncodingDetector::new();
    detector.feed(bytes, true);
    let enc = detector.guess(Some(b"cn"), true);
    let (cow, _, _) = enc.decode(bytes);
    cow.into_owned()
}

/// Estimate visual line wrapping so long paragraphs paginate cleanly without clipping at the page bottom.
fn paginate_text(text: &str) -> Vec<String> {
    let mut wrapped_lines: Vec<String> = Vec::new();
    const MAX_UNITS_PER_LINE: usize = 74;

    for raw_line in text.split('\n') {
        if raw_line.is_empty() {
            wrapped_lines.push(String::new());
            continue;
        }
        let mut current = String::new();
        let mut units = 0usize;
        for ch in raw_line.chars() {
            let w = if ch.is_ascii() { 1 } else { 2 };
            if units + w > MAX_UNITS_PER_LINE && !current.is_empty() {
                wrapped_lines.push(std::mem::take(&mut current));
                units = 0;
            }
            if ch == '\t' {
                current.push_str("    ");
                units += 4;
            } else {
                current.push(ch);
                units += w;
            }
        }
        wrapped_lines.push(current);
    }

    if wrapped_lines.is_empty() {
        return vec![String::new()];
    }

    wrapped_lines
        .chunks(LINES_PER_PAGE)
        .map(|chunk| chunk.join("\n"))
        .collect()
}
