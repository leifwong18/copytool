use crate::text_doc::TextDocument;
use image::{Rgba, RgbaImage};

/// Generates a rich calibration & alignment test sheet image (A4 @ 150 DPI = 1240×1754)
/// including margin frame, color bars, grayscale gradient ramp, and crisp Chinese/English text.
pub fn generate_test_page_image(printer_name: &str, dpi_x: u32, dpi_y: u32) -> RgbaImage {
    let header_text = format!(
        "CopyTool 打印机校准与兼容性测试页\n\
         ==================================================\n\
         目标打印机：{printer_name}\n\
         驱动物理分辨率：{dpi_x} × {dpi_y} DPI\n\
         --------------------------------------------------\n\
         【中文字体清晰度测试】\n\
         床前明月光，疑是地上霜。举头望明月，低头思故乡。\n\
         电子发票 / 合同印章 / 证件复印 / 表格排版 —— 所见即所得！\n\n\
         【English & Numbers Legibility】\n\
         The quick brown fox jumps over the lazy dog. 0123456789\n\
         ABCDEFGHIJKLMNOPQRSTUVWXYZ  abcdefghijklmnopqrstuvwxyz\n\n\
         【使用检查项】\n\
         1. 请确认下方四条彩色色块与十级灰度条过渡自然。\n\
         2. 请确认四周蓝色校准边框完整无缺角（如有裁切请调大页边距）。\n\
         3. 若勾选“黑白省墨”或“清晰黑白”，彩色条将自动转为纯灰度输出。"
    );

    let text_doc = TextDocument::from_string(&header_text, "CopyTool 测试页");
    let mut img = text_doc
        .render_page(0, 150)
        .unwrap_or_else(|_| RgbaImage::from_pixel(1240, 1754, Rgba([255, 255, 255, 255])));

    let w = img.width();
    let h = img.height();

    // Draw crisp margin calibration frame (40px inset)
    let inset = 36u32;
    let border_color = Rgba([37, 99, 235, 255]);
    for t in 0..3u32 {
        for x in inset..(w - inset) {
            img.put_pixel(x, inset + t, border_color);
            img.put_pixel(x, h - inset - 1 - t, border_color);
        }
        for y in inset..(h - inset) {
            img.put_pixel(inset + t, y, border_color);
            img.put_pixel(w - inset - 1 - t, y, border_color);
        }
    }

    // Draw corner crosshair markers
    let cross_len = 24u32;
    let cross_color = Rgba([220, 38, 38, 255]);
    for d in 0..cross_len {
        img.put_pixel(inset + d, inset, cross_color);
        img.put_pixel(inset, inset + d, cross_color);
        img.put_pixel(w - inset - 1 - d, inset, cross_color);
        img.put_pixel(w - inset - 1, inset + d, cross_color);
        img.put_pixel(inset + d, h - inset - 1, cross_color);
        img.put_pixel(inset, h - inset - 1 - d, cross_color);
        img.put_pixel(w - inset - 1 - d, h - inset - 1, cross_color);
        img.put_pixel(w - inset - 1, h - inset - 1 - d, cross_color);
    }

    // Draw CMYK + RGB color swatch bars in lower section
    let swatches = [
        Rgba([0, 160, 233, 255]),   // Cyan
        Rgba([228, 0, 127, 255]),   // Magenta
        Rgba([255, 210, 0, 255]),   // Yellow
        Rgba([20, 20, 24, 255]),    // Key Black
        Rgba([239, 68, 68, 255]),   // Red
        Rgba([16, 185, 129, 255]),  // Green
        Rgba([37, 99, 235, 255]),   // Blue
    ];
    let bar_y0 = (h as f32 * 0.62) as u32;
    let bar_h = 110u32;
    let margin_x = 110u32;
    let usable_w = w.saturating_sub(margin_x * 2);
    let sw_w = usable_w / swatches.len() as u32;

    for (i, &col) in swatches.iter().enumerate() {
        let x0 = margin_x + i as u32 * sw_w + 6;
        let x1 = (margin_x + (i as u32 + 1) * sw_w).saturating_sub(6);
        for y in bar_y0..(bar_y0 + bar_h).min(h - inset) {
            for x in x0..x1.min(w - inset) {
                img.put_pixel(x, y, col);
            }
        }
    }

    // Draw 10-step grayscale calibration ramp below color bars
    let gray_y0 = bar_y0 + bar_h + 44;
    let gray_h = 90u32;
    let steps = 10u32;
    let step_w = usable_w / steps;
    for s in 0..steps {
        let v = ((s as f32 / (steps - 1) as f32) * 255.0).round() as u8;
        let col = Rgba([v, v, v, 255]);
        let x0 = margin_x + s * step_w;
        let x1 = (margin_x + (s + 1) * step_w).min(w - inset);
        for y in gray_y0..(gray_y0 + gray_h).min(h - inset) {
            for x in x0..x1 {
                img.put_pixel(x, y, col);
            }
        }
        // Subtle 1px outline around each gray block
        let outline = Rgba([160, 166, 176, 255]);
        for x in x0..x1 {
            img.put_pixel(x, gray_y0, outline);
            img.put_pixel(x, (gray_y0 + gray_h - 1).min(h - 1), outline);
        }
        for y in gray_y0..(gray_y0 + gray_h).min(h - inset) {
            img.put_pixel(x0, y, outline);
            img.put_pixel(x1.saturating_sub(1), y, outline);
        }
    }

    img
}
