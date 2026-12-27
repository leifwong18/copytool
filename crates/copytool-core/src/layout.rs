use crate::models::{MarginPreset, Orientation, PrinterMarginsMm, ScaleMode};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaperGeometry {
    pub width_mm: f32,
    pub height_mm: f32,
    pub is_landscape: bool,
    pub margin_left_mm: f32,
    pub margin_top_mm: f32,
    pub margin_right_mm: f32,
    pub margin_bottom_mm: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PagePlacement {
    pub paper: PaperGeometry,
    /// Placement rectangle on the paper in pixels for target DPI
    pub sheet_width_px: u32,
    pub sheet_height_px: u32,
    pub dst_x: i32,
    pub dst_y: i32,
    pub dst_w: u32,
    pub dst_h: u32,
    pub crop_needed: bool,
}

/// Resolve whether a sheet should be landscape given content dimensions and user orientation preference.
pub fn resolve_is_landscape(
    content_w: f32,
    content_h: f32,
    orientation: Orientation,
) -> bool {
    match orientation {
        Orientation::Portrait => false,
        Orientation::Landscape => true,
        Orientation::Auto => content_w > content_h * 1.05,
    }
}

/// Compute exact paper geometry and content placement rectangle (mm -> target DPI pixels).
#[allow(clippy::too_many_arguments)]
pub fn compute_page_placement(
    content_w: f32,
    content_h: f32,
    base_paper_w_mm: f32,
    base_paper_h_mm: f32,
    orientation: Orientation,
    scale_mode: ScaleMode,
    margin_preset: MarginPreset,
    custom_margin_mm: f32,
    hw_margins: &PrinterMarginsMm,
    dpi_x: u32,
    dpi_y: u32,
) -> PagePlacement {
    let short_mm = base_paper_w_mm.min(base_paper_h_mm).max(20.0);
    let long_mm = base_paper_w_mm.max(base_paper_h_mm).max(20.0);

    let is_landscape = resolve_is_landscape(content_w, content_h, orientation);
    let (sheet_w_mm, sheet_h_mm) = if is_landscape {
        (long_mm, short_mm)
    } else {
        (short_mm, long_mm)
    };

    let preset_mm = if margin_preset == MarginPreset::Custom {
        custom_margin_mm.clamp(0.0, 50.0)
    } else {
        margin_preset.mm()
    };
    // Respect hardware unprintable margins unless user explicitly chose None (borderless)
    let (ml, mt, mr, mb) = if margin_preset == MarginPreset::None {
        (0.0, 0.0, 0.0, 0.0)
    } else {
        (
            preset_mm.max(hw_margins.left),
            preset_mm.max(hw_margins.top),
            preset_mm.max(hw_margins.right),
            preset_mm.max(hw_margins.bottom),
        )
    };

    let mm_to_px_x = |mm: f32| ((mm / 25.4) * dpi_x as f32).round().max(1.0) as u32;
    let mm_to_px_y = |mm: f32| ((mm / 25.4) * dpi_y as f32).round().max(1.0) as u32;

    let sheet_width_px = mm_to_px_x(sheet_w_mm);
    let sheet_height_px = mm_to_px_y(sheet_h_mm);

    let area_x = ((ml / 25.4) * dpi_x as f32).round() as i32;
    let area_y = ((mt / 25.4) * dpi_y as f32).round() as i32;
    let area_w = ((sheet_w_mm - ml - mr).max(10.0) / 25.4 * dpi_x as f32).round().max(1.0);
    let area_h = ((sheet_h_mm - mt - mb).max(10.0) / 25.4 * dpi_y as f32).round().max(1.0);

    let cw = content_w.max(1.0);
    let ch = content_h.max(1.0);

    let (dst_w_f, dst_h_f, crop_needed) = match scale_mode {
        ScaleMode::Fit => {
            let scale = (area_w / cw).min(area_h / ch);
            (cw * scale, ch * scale, false)
        }
        ScaleMode::Fill => {
            let scale = (area_w / cw).max(area_h / ch);
            (cw * scale, ch * scale, true)
        }
        ScaleMode::Actual => {
            // Treat content_w/h as PDF points (72 pt = 1 inch)
            let w_px = (cw / 72.0) * dpi_x as f32;
            let h_px = (ch / 72.0) * dpi_y as f32;
            (w_px, h_px, w_px > area_w || h_px > area_h)
        }
    };

    let dst_w = dst_w_f.round().max(1.0) as u32;
    let dst_h = dst_h_f.round().max(1.0) as u32;
    let dst_x = area_x + ((area_w - dst_w as f32) / 2.0).round() as i32;
    let dst_y = area_y + ((area_h - dst_h as f32) / 2.0).round() as i32;

    PagePlacement {
        paper: PaperGeometry {
            width_mm: sheet_w_mm,
            height_mm: sheet_h_mm,
            is_landscape,
            margin_left_mm: ml,
            margin_top_mm: mt,
            margin_right_mm: mr,
            margin_bottom_mm: mb,
        },
        sheet_width_px,
        sheet_height_px,
        dst_x,
        dst_y,
        dst_w,
        dst_h,
        crop_needed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_auto_landscape_for_wide_image() {
        let p = compute_page_placement(
            1920.0,
            1080.0,
            210.0,
            297.0,
            Orientation::Auto,
            ScaleMode::Fit,
            MarginPreset::Normal,
            10.0,
            &PrinterMarginsMm::default(),
            300,
            300,
        );
        assert!(p.paper.is_landscape);
        assert!(p.sheet_width_px > p.sheet_height_px);
        assert!(!p.crop_needed);
    }

    #[test]
    fn test_portrait_for_a4_pdf() {
        let p = compute_page_placement(
            595.0,
            842.0,
            210.0,
            297.0,
            Orientation::Auto,
            ScaleMode::Fit,
            MarginPreset::Normal,
            10.0,
            &PrinterMarginsMm::default(),
            300,
            300,
        );
        assert!(!p.paper.is_landscape);
        assert!(p.sheet_height_px > p.sheet_width_px);
    }
}
