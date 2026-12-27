use copytool_core::{
    compute_page_placement, ColorMode, NUpMode, PagePlacement, PrintSettings, PrinterMarginsMm,
};
use cosmic_text::{Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache};
use image::imageops::{self, FilterType};
use image::{Rgba, RgbaImage};
use std::sync::{Mutex, OnceLock};

pub struct ComposedSheet {
    pub image: RgbaImage,
    pub placement: PagePlacement,
}

fn shared_font_system() -> &'static Mutex<FontSystem> {
    static FONT_SYS: OnceLock<Mutex<FontSystem>> = OnceLock::new();
    FONT_SYS.get_or_init(|| Mutex::new(FontSystem::new()))
}

/// Apply extra user rotation (0/90/180/270) to a raw page image.
pub fn apply_rotation(img: RgbaImage, deg: u16) -> RgbaImage {
    match deg % 360 {
        90 => imageops::rotate90(&img),
        180 => imageops::rotate180(&img),
        270 => imageops::rotate270(&img),
        _ => img,
    }
}

/// Backward-compatible wrapper without explicit sheet numbering.
pub fn compose_sheet(
    raw_pages: &[RgbaImage],
    settings: &PrintSettings,
    hw_margins: &PrinterMarginsMm,
    dpi_x: u32,
    dpi_y: u32,
) -> ComposedSheet {
    compose_sheet_with_meta(raw_pages, settings, hw_margins, dpi_x, dpi_y, None)
}

/// Composite 1, 2, or 4 pages (according to `settings.n_up`) onto a crisp white paper sheet
/// with rotation, margins, background whitening, brightness/contrast, color mode, invoice cut line,
/// watermark, page numbers, and mirror.
pub fn compose_sheet_with_meta(
    raw_pages: &[RgbaImage],
    settings: &PrintSettings,
    hw_margins: &PrinterMarginsMm,
    dpi_x: u32,
    dpi_y: u32,
    sheet_page_label: Option<(usize, usize)>,
) -> ComposedSheet {
    let zero_rots = vec![0u16; raw_pages.len()];
    compose_sheet_with_rotations(
        raw_pages,
        &zero_rots,
        settings,
        hw_margins,
        dpi_x,
        dpi_y,
        sheet_page_label,
    )
}

/// Compute the logical N-up content bounding box (in arbitrary consistent units such as px or pt)
/// so both sheet composition and Win32 GDI DEVMODE orientation always agree 100%.
pub fn compute_nup_content_size(first_w: f32, first_h: f32, n_up: NUpMode) -> (f32, f32) {
    match n_up {
        NUpMode::One => (first_w, first_h),
        NUpMode::Two => {
            if first_w > first_h {
                (first_w, first_h * 2.1)
            } else {
                (first_w * 2.1, first_h)
            }
        }
        NUpMode::Four => (first_w * 2.0, first_h * 2.0),
    }
}

/// Composite 1, 2, or 4 pages with individual per-page extra rotations (degrees: 0/90/180/270).
pub fn compose_sheet_with_rotations(
    raw_pages: &[RgbaImage],
    page_extra_rotations: &[u16],
    settings: &PrintSettings,
    hw_margins: &PrinterMarginsMm,
    dpi_x: u32,
    dpi_y: u32,
    sheet_page_label: Option<(usize, usize)>,
) -> ComposedSheet {
    assert!(!raw_pages.is_empty(), "compose_sheet requires at least 1 page");

    let rotated: Vec<RgbaImage> = raw_pages
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let per_rot = page_extra_rotations.get(i).copied().unwrap_or(0);
            let mut img = apply_rotation(p.clone(), (settings.extra_rotation_deg + per_rot) % 360);
            if settings.whiten_background {
                apply_background_whitening(&mut img);
            }
            img
        })
        .collect();

    let first = &rotated[0];
    let (content_w, content_h) =
        compute_nup_content_size(first.width() as f32, first.height() as f32, settings.n_up);

    let placement = compute_page_placement(
        content_w,
        content_h,
        settings.paper_width_mm,
        settings.paper_height_mm,
        settings.orientation,
        settings.scale_mode,
        settings.margin_preset,
        settings.custom_margin_mm,
        hw_margins,
        dpi_x,
        dpi_y,
    );

    let mut sheet = RgbaImage::from_pixel(
        placement.sheet_width_px,
        placement.sheet_height_px,
        Rgba([255, 255, 255, 255]),
    );

    match settings.n_up {
        NUpMode::One => {
            blit_scaled(
                &mut sheet,
                &rotated[0],
                placement.dst_x,
                placement.dst_y,
                placement.dst_w,
                placement.dst_h,
            );
        }
        NUpMode::Two | NUpMode::Four => {
            let ml_px = ((placement.paper.margin_left_mm / 25.4) * dpi_x as f32).round() as i32;
            let mt_px = ((placement.paper.margin_top_mm / 25.4) * dpi_y as f32).round() as i32;
            let mr_px = ((placement.paper.margin_right_mm / 25.4) * dpi_x as f32).round() as i32;
            let mb_px = ((placement.paper.margin_bottom_mm / 25.4) * dpi_y as f32).round() as i32;

            let area_w = (placement.sheet_width_px as i32 - ml_px - mr_px).max(20) as u32;
            let area_h = (placement.sheet_height_px as i32 - mt_px - mb_px).max(20) as u32;
            let gap = ((4.0 / 25.4) * dpi_x as f32).round().max(4.0) as u32;

            let (cols, rows) = match settings.n_up {
                NUpMode::Two => {
                    if placement.paper.is_landscape {
                        (2u32, 1u32)
                    } else {
                        (1u32, 2u32)
                    }
                }
                NUpMode::Four => (2u32, 2u32),
                NUpMode::One => (1, 1),
            };

            let cell_w = (area_w.saturating_sub(gap * (cols - 1))) / cols;
            let cell_h = (area_h.saturating_sub(gap * (rows - 1))) / rows;

            for (idx, page_img) in rotated.iter().enumerate().take((cols * rows) as usize) {
                let col = (idx as u32) % cols;
                let row = (idx as u32) / cols;
                let cx = ml_px + (col * (cell_w + gap)) as i32;
                let cy = mt_px + (row * (cell_h + gap)) as i32;

                let scale = (cell_w as f32 / page_img.width().max(1) as f32)
                    .min(cell_h as f32 / page_img.height().max(1) as f32);
                let dw = (page_img.width() as f32 * scale).round().max(1.0) as u32;
                let dh = (page_img.height() as f32 * scale).round().max(1.0) as u32;
                let dx = cx + ((cell_w as i32 - dw as i32) / 2);
                let dy = cy + ((cell_h as i32 - dh as i32) / 2);
                blit_scaled(&mut sheet, page_img, dx, dy, dw, dh);
            }
        }
    }

    // Brightness & Contrast adjustments (skip if both 0 for speed)
    if settings.brightness != 0 || settings.contrast != 0 {
        apply_brightness_contrast(&mut sheet, settings.brightness, settings.contrast);
    }

    // Software-level Color / Grayscale / High-Contrast B&W
    apply_color_mode(&mut sheet, settings.color_mode);

    // Optional subtle center dashed cut line for 2-up invoice sheets (电子发票居中裁剪虚线)
    if settings.invoice_cut_line && settings.n_up == NUpMode::Two {
        draw_invoice_cut_line(&mut sheet, placement.paper.is_landscape, dpi_x);
    }

    // Optional diagonal watermark
    let wm = settings.watermark_text.trim();
    if !wm.is_empty() {
        draw_diagonal_watermark(&mut sheet, wm, settings.watermark_opacity, dpi_x);
    }

    // Optional bottom-center page number
    if settings.show_page_numbers {
        if let Some((cur, total)) = sheet_page_label {
            draw_page_number_footer(&mut sheet, cur, total, dpi_y);
        }
    }

    // Optional horizontal mirror (transfer / iron-on printing)
    if settings.mirror_horizontal {
        imageops::flip_horizontal_in_place(&mut sheet);
    }

    ComposedSheet {
        image: sheet,
        placement,
    }
}

fn blit_scaled(
    dst: &mut RgbaImage,
    src: &RgbaImage,
    dst_x: i32,
    dst_y: i32,
    dst_w: u32,
    dst_h: u32,
) {
    let resized = if src.width() == dst_w && src.height() == dst_h {
        src.clone()
    } else {
        imageops::resize(src, dst_w, dst_h, FilterType::Lanczos3)
    };

    let sheet_w = dst.width() as i32;
    let sheet_h = dst.height() as i32;

    for sy in 0..(dst_h as i32) {
        let ty = dst_y + sy;
        if ty < 0 || ty >= sheet_h {
            continue;
        }
        for sx in 0..(dst_w as i32) {
            let tx = dst_x + sx;
            if tx < 0 || tx >= sheet_w {
                continue;
            }
            let p = *resized.get_pixel(sx as u32, sy as u32);
            if p[3] == 255 {
                dst.put_pixel(tx as u32, ty as u32, p);
            } else if p[3] > 0 {
                let a = p[3] as f32 / 255.0;
                let inv = 1.0 - a;
                let bg = *dst.get_pixel(tx as u32, ty as u32);
                dst.put_pixel(
                    tx as u32,
                    ty as u32,
                    Rgba([
                        (p[0] as f32 * a + bg[0] as f32 * inv).round() as u8,
                        (p[1] as f32 * a + bg[1] as f32 * inv).round() as u8,
                        (p[2] as f32 * a + bg[2] as f32 * inv).round() as u8,
                        255,
                    ]),
                );
            }
        }
    }
}

/// Local illumination-normalized background whitening ("拍照去灰底漂白增强").
/// Removes uneven shadows and grey paper cast from phone-captured documents/exams/IDs
/// while preserving dark text sharpness and red/blue official stamps.
pub fn apply_background_whitening(img: &mut RgbaImage) {
    let w = img.width();
    let h = img.height();
    if w < 8 || h < 8 {
        return;
    }

    // 1. Estimate smooth local paper illumination via downsampled blur (~1/12 scale)
    let bg_w = (w / 12).clamp(16, 160);
    let bg_h = (h / 12).clamp(16, 160);
    let small = imageops::resize(img, bg_w, bg_h, FilterType::Triangle);

    // 2. Separable 5-tap box blur on the small map to average out text strokes and estimate local paper white
    let mut tmp = small.clone();
    for y in 0..bg_h {
        for x in 0..bg_w {
            let mut max_r = 0u16;
            let mut max_g = 0u16;
            let mut max_b = 0u16;
            let mut sum_r = 0u32;
            let mut sum_g = 0u32;
            let mut sum_b = 0u32;
            let mut cnt = 0u32;
            let x0 = x.saturating_sub(2);
            let x1 = (x + 2).min(bg_w - 1);
            for sx in x0..=x1 {
                let p = *small.get_pixel(sx, y);
                max_r = max_r.max(p[0] as u16);
                max_g = max_g.max(p[1] as u16);
                max_b = max_b.max(p[2] as u16);
                sum_r += p[0] as u32;
                sum_g += p[1] as u32;
                sum_b += p[2] as u32;
                cnt += 1;
            }
            // Blend 65% local max + 35% mean -> tracks paper color reliably even near dense text
            let r = ((max_r as u32 * 65 + (sum_r / cnt) * 35) / 100).min(255) as u8;
            let g = ((max_g as u32 * 65 + (sum_g / cnt) * 35) / 100).min(255) as u8;
            let b = ((max_b as u32 * 65 + (sum_b / cnt) * 35) / 100).min(255) as u8;
            tmp.put_pixel(x, y, Rgba([r, g, b, 255]));
        }
    }
    let mut bg_small = tmp.clone();
    for y in 0..bg_h {
        for x in 0..bg_w {
            let mut max_r = 0u16;
            let mut max_g = 0u16;
            let mut max_b = 0u16;
            let mut sum_r = 0u32;
            let mut sum_g = 0u32;
            let mut sum_b = 0u32;
            let mut cnt = 0u32;
            let y0 = y.saturating_sub(2);
            let y1 = (y + 2).min(bg_h - 1);
            for sy in y0..=y1 {
                let p = *tmp.get_pixel(x, sy);
                max_r = max_r.max(p[0] as u16);
                max_g = max_g.max(p[1] as u16);
                max_b = max_b.max(p[2] as u16);
                sum_r += p[0] as u32;
                sum_g += p[1] as u32;
                sum_b += p[2] as u32;
                cnt += 1;
            }
            let r = ((max_r as u32 * 65 + (sum_r / cnt) * 35) / 100).min(255) as u8;
            let g = ((max_g as u32 * 65 + (sum_g / cnt) * 35) / 100).min(255) as u8;
            let b = ((max_b as u32 * 65 + (sum_b / cnt) * 35) / 100).min(255) as u8;
            bg_small.put_pixel(x, y, Rgba([r, g, b, 255]));
        }
    }

    // 3. Bilinear-sample bg_small on the fly (zero full-res bg_full allocation -> saves ~140 MB at 600 DPI!)
    let sx_scale = (bg_w - 1) as f32 / (w - 1).max(1) as f32;
    let sy_scale = (bg_h - 1) as f32 / (h - 1).max(1) as f32;

    for y in 0..h {
        let gy = y as f32 * sy_scale;
        let y0 = (gy.floor() as u32).min(bg_h - 1);
        let y1 = (y0 + 1).min(bg_h - 1);
        let fy = gy - y0 as f32;
        let inv_fy = 1.0 - fy;

        for x in 0..w {
            let p = img.get_pixel_mut(x, y);
            if p[3] < 16 {
                continue;
            }
            let gx = x as f32 * sx_scale;
            let x0 = (gx.floor() as u32).min(bg_w - 1);
            let x1 = (x0 + 1).min(bg_w - 1);
            let fx = gx - x0 as f32;
            let inv_fx = 1.0 - fx;

            let p00 = *bg_small.get_pixel(x0, y0);
            let p10 = *bg_small.get_pixel(x1, y0);
            let p01 = *bg_small.get_pixel(x0, y1);
            let p11 = *bg_small.get_pixel(x1, y1);

            let w00 = inv_fx * inv_fy;
            let w10 = fx * inv_fy;
            let w01 = inv_fx * fy;
            let w11 = fx * fy;

            let bg_r = (p00[0] as f32 * w00
                + p10[0] as f32 * w10
                + p01[0] as f32 * w01
                + p11[0] as f32 * w11)
                .max(60.0);
            let bg_g = (p00[1] as f32 * w00
                + p10[1] as f32 * w10
                + p01[1] as f32 * w01
                + p11[1] as f32 * w11)
                .max(60.0);
            let bg_b = (p00[2] as f32 * w00
                + p10[2] as f32 * w10
                + p01[2] as f32 * w01
                + p11[2] as f32 * w11)
                .max(60.0);

            let bg_luma = 0.299 * bg_r + 0.587 * bg_g + 0.114 * bg_b;

            let nr = (p[0] as f32 / bg_r * 255.0).clamp(0.0, 255.0);
            let ng = (p[1] as f32 / bg_g * 255.0).clamp(0.0, 255.0);
            let nb = (p[2] as f32 / bg_b * 255.0).clamp(0.0, 255.0);

            // Detect colorful ink (e.g. red official seal / blue signature) so we preserve chroma
            let max_c = nr.max(ng).max(nb);
            let min_c = nr.min(ng).min(nb);
            let chroma = max_c - min_c;
            let luma = 0.299 * nr + 0.587 * ng + 0.114 * nb;

            if luma > 224.0 && chroma < 24.0 {
                // Pure clean white background (saves toner!)
                p[0] = 255;
                p[1] = 255;
                p[2] = 255;
            } else if bg_luma > 75.0 {
                // Stretch midtones toward crisp white/black while keeping stamps vivid
                let boost = |v: f32| -> u8 {
                    let s = ((v - 115.0) * 1.28 + 115.0).clamp(0.0, 255.0);
                    s.round() as u8
                };
                p[0] = boost(nr);
                p[1] = boost(ng);
                p[2] = boost(nb);
            }
        }
    }
}

/// Draw a subtle dashed center cut line between the two halves of a 2-up sheet (电子发票裁剪线).
fn draw_invoice_cut_line(sheet: &mut RgbaImage, is_landscape: bool, dpi: u32) {
    let sw = sheet.width();
    let sh = sheet.height();
    let dash = ((3.5 / 25.4) * dpi as f32).round().max(4.0) as u32;
    let gap = ((2.5 / 25.4) * dpi as f32).round().max(3.0) as u32;
    let period = dash + gap;
    let thickness = ((0.25 / 25.4) * dpi as f32).round().max(1.0) as u32;
    let color = Rgba([150, 158, 170, 255]);

    if is_landscape {
        // Vertical dashed line down center X
        let cx = sw / 2;
        let margin = (sh / 24).max(8);
        for y in margin..(sh.saturating_sub(margin)) {
            if (y - margin) % period < dash {
                for t in 0..thickness {
                    let x = (cx + t).min(sw - 1);
                    sheet.put_pixel(x, y, color);
                }
            }
        }
    } else {
        // Horizontal dashed line across center Y (standard A4 portrait 2-up e-invoices)
        let cy = sh / 2;
        let margin = (sw / 24).max(8);
        for x in margin..(sw.saturating_sub(margin)) {
            if (x - margin) % period < dash {
                for t in 0..thickness {
                    let y = (cy + t).min(sh - 1);
                    sheet.put_pixel(x, y, color);
                }
            }
        }
    }
}

pub fn apply_brightness_contrast(img: &mut RgbaImage, brightness: i32, contrast: i32) {
    let b = (brightness.clamp(-50, 50) as f32) * 2.55;
    let c_norm = contrast.clamp(-50, 50) as f32 / 50.0; // -1.0 .. 1.0
    let factor = if c_norm >= 0.0 {
        1.0 + c_norm * 1.4
    } else {
        (1.0 + c_norm * 0.7).max(0.25)
    };

    let mut lut = [0u8; 256];
    for (i, slot) in lut.iter_mut().enumerate() {
        let v = ((i as f32 - 128.0) * factor + 128.0 + b)
            .round()
            .clamp(0.0, 255.0);
        *slot = v as u8;
    }

    for p in img.pixels_mut() {
        // Keep pure white paper background clean when only darkening/brightening modestly
        if p[0] >= 253 && p[1] >= 253 && p[2] >= 253 && brightness >= 0 {
            continue;
        }
        p[0] = lut[p[0] as usize];
        p[1] = lut[p[1] as usize];
        p[2] = lut[p[2] as usize];
    }
}

/// Software-level color processing so grayscale & high-contrast B&W work identically in preview
/// and on every printer driver regardless of driver quirks.
pub fn apply_color_mode(img: &mut RgbaImage, mode: ColorMode) {
    match mode {
        ColorMode::Color => {}
        ColorMode::Grayscale => {
            for p in img.pixels_mut() {
                let luma = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                p[0] = luma;
                p[1] = luma;
                p[2] = luma;
            }
        }
        ColorMode::HighContrastBw => {
            for p in img.pixels_mut() {
                let luma = 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32;
                let adjusted = if luma > 232.0 {
                    255.0
                } else if luma < 75.0 {
                    0.0
                } else {
                    ((luma - 128.0) * 1.45 + 128.0).clamp(0.0, 255.0)
                } as u8;
                p[0] = adjusted;
                p[1] = adjusted;
                p[2] = adjusted;
            }
        }
    }
}

fn draw_diagonal_watermark(sheet: &mut RgbaImage, text: &str, opacity_pct: u8, dpi: u32) {
    let scale = (dpi as f32 / 72.0).max(1.0);
    let font_size = (34.0 * scale).clamp(24.0, 220.0);
    let stamp_w = ((sheet.width() as f32) * 0.9).round().max(120.0) as u32;
    let stamp_h = (font_size * 2.0).round().max(48.0) as u32;

    let mut stamp = RgbaImage::from_pixel(stamp_w, stamp_h, Rgba([0, 0, 0, 0]));
    {
        let mut fs = shared_font_system().lock().unwrap();
        let mut cache = SwashCache::new();
        let mut buf = Buffer::new(&mut fs, Metrics::new(font_size, font_size * 1.3));
        buf.set_size(&mut fs, Some(stamp_w as f32), Some(stamp_h as f32));
        buf.set_text(
            &mut fs,
            text,
            Attrs::new().family(Family::SansSerif),
            Shaping::Advanced,
        );
        buf.shape_until_scroll(&mut fs, false);

        // Compute rendered text bounding box width to center inside stamp
        let mut max_x = 0i32;
        buf.draw(&mut fs, &mut cache, Color::rgb(90, 100, 120), |x, _y, w, _h, c| {
            if c.a() > 0 {
                max_x = max_x.max(x + w as i32);
            }
        });
        let shift_x = ((stamp_w as i32 - max_x).max(0)) / 2;
        let shift_y = ((stamp_h as i32 - font_size as i32).max(0)) / 3;

        buf.draw(&mut fs, &mut cache, Color::rgb(80, 92, 112), |x, y, w, h, c| {
            let a = c.a();
            if a == 0 {
                return;
            }
            for dy in 0..(h as i32) {
                let cy = y + shift_y + dy;
                if cy < 0 || cy >= stamp_h as i32 {
                    continue;
                }
                for dx in 0..(w as i32) {
                    let cx = x + shift_x + dx;
                    if cx < 0 || cx >= stamp_w as i32 {
                        continue;
                    }
                    let dst = stamp.get_pixel_mut(cx as u32, cy as u32);
                    dst[0] = c.r();
                    dst[1] = c.g();
                    dst[2] = c.b();
                    dst[3] = dst[3].max(a);
                }
            }
        });
    }

    // Blend rotated (-30 deg) watermark onto center of sheet
    let alpha_mul = (opacity_pct.clamp(5, 60) as f32) / 100.0;
    let angle = -30.0_f32.to_radians();
    let cos_a = angle.cos();
    let sin_a = angle.sin();
    let cx_sheet = sheet.width() as f32 / 2.0;
    let cy_sheet = sheet.height() as f32 / 2.0;
    let cx_stamp = stamp_w as f32 / 2.0;
    let cy_stamp = stamp_h as f32 / 2.0;

    let sw = sheet.width() as i32;
    let sh = sheet.height() as i32;

    for sy in 0..stamp_h {
        for sx in 0..stamp_w {
            let sp = *stamp.get_pixel(sx, sy);
            if sp[3] == 0 {
                continue;
            }
            let dx = sx as f32 - cx_stamp;
            let dy = sy as f32 - cy_stamp;
            let tx = (cx_sheet + dx * cos_a - dy * sin_a).round() as i32;
            let ty = (cy_sheet + dx * sin_a + dy * cos_a).round() as i32;
            if tx < 0 || tx >= sw || ty < 0 || ty >= sh {
                continue;
            }
            let a = (sp[3] as f32 / 255.0) * alpha_mul;
            let inv = 1.0 - a;
            let dst = sheet.get_pixel_mut(tx as u32, ty as u32);
            dst[0] = (sp[0] as f32 * a + dst[0] as f32 * inv).round() as u8;
            dst[1] = (sp[1] as f32 * a + dst[1] as f32 * inv).round() as u8;
            dst[2] = (sp[2] as f32 * a + dst[2] as f32 * inv).round() as u8;
        }
    }
}

fn draw_page_number_footer(sheet: &mut RgbaImage, current: usize, total: usize, dpi: u32) {
    let scale = (dpi as f32 / 72.0).max(1.0);
    let font_size = (9.5 * scale).clamp(10.0, 56.0);
    let label = format!("- {} / {} -", current, total);
    let box_w = (160.0 * scale).min(sheet.width() as f32);
    let box_h = font_size * 1.8;

    let mut fs = shared_font_system().lock().unwrap();
    let mut cache = SwashCache::new();
    let mut buf = Buffer::new(&mut fs, Metrics::new(font_size, font_size * 1.3));
    buf.set_size(&mut fs, Some(box_w), Some(box_h));
    buf.set_text(
        &mut fs,
        &label,
        Attrs::new().family(Family::SansSerif),
        Shaping::Advanced,
    );
    buf.shape_until_scroll(&mut fs, false);

    let mut max_x = 0i32;
    buf.draw(&mut fs, &mut cache, Color::rgb(100, 108, 120), |x, _y, w, _h, c| {
        if c.a() > 0 {
            max_x = max_x.max(x + w as i32);
        }
    });

    let origin_x = ((sheet.width() as i32 - max_x) / 2).max(0);
    let origin_y = (sheet.height() as i32 - (22.0 * scale).round() as i32).max(0);
    let sw = sheet.width() as i32;
    let sh = sheet.height() as i32;

    buf.draw(&mut fs, &mut cache, Color::rgb(95, 103, 115), |x, y, w, h, c| {
        let a = c.a();
        if a == 0 {
            return;
        }
        let alpha = a as f32 / 255.0;
        let inv = 1.0 - alpha;
        for dy in 0..(h as i32) {
            let cy = origin_y + y + dy;
            if cy < 0 || cy >= sh {
                continue;
            }
            for dx in 0..(w as i32) {
                let cx = origin_x + x + dx;
                if cx < 0 || cx >= sw {
                    continue;
                }
                let dst = sheet.get_pixel_mut(cx as u32, cy as u32);
                dst[0] = (c.r() as f32 * alpha + dst[0] as f32 * inv).round() as u8;
                dst[1] = (c.g() as f32 * alpha + dst[1] as f32 * inv).round() as u8;
                dst[2] = (c.b() as f32 * alpha + dst[2] as f32 * inv).round() as u8;
            }
        }
    });
}

/// Detects whether a page is visually blank (e.g. > 99.85% nearly-white pixels).
pub fn is_visually_blank(img: &RgbaImage) -> bool {
    let total = (img.width() as usize) * (img.height() as usize);
    if total == 0 {
        return true;
    }
    let step = (total / 25000).max(1);
    let mut sampled = 0usize;
    let mut non_white = 0usize;

    for (idx, p) in img.pixels().enumerate() {
        if idx % step != 0 {
            continue;
        }
        sampled += 1;
        if p[3] > 20 && (p[0] < 244 || p[1] < 244 || p[2] < 244) {
            non_white += 1;
        }
    }
    if sampled == 0 {
        return true;
    }
    (non_white as f32 / sampled as f32) < 0.0015
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_background_whitening_preserves_ink_and_red_stamp() {
        // Simulate a dim greyish phone photo (172,175,180) with dark text and a red stamp
        let mut img = RgbaImage::from_pixel(160, 160, Rgba([172, 175, 180, 255]));
        for y in 40..50 {
            for x in 30..100 {
                img.put_pixel(x, y, Rgba([28, 30, 34, 255]));
            }
        }
        for y in 90..115 {
            for x in 90..115 {
                img.put_pixel(x, y, Rgba([185, 38, 35, 255]));
            }
        }

        apply_background_whitening(&mut img);

        // Background corner should become pure toner-saving white
        assert_eq!(*img.get_pixel(5, 5), Rgba([255, 255, 255, 255]));
        // Dark ink stays crisp dark
        let ink = *img.get_pixel(50, 45);
        assert!(ink[0] < 60 && ink[1] < 60 && ink[2] < 60);
        // Red stamp keeps vivid red channel far above green/blue
        let stamp = *img.get_pixel(100, 100);
        assert!(stamp[0] > 180 && stamp[0] > stamp[1] + 90);
    }
}
