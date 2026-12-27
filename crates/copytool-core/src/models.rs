use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentKind {
    Pdf,
    Image,
    Text,
    Office,
    Html,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Orientation {
    #[default]
    Auto,
    Portrait,
    Landscape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ScaleMode {
    #[default]
    Fit,
    Fill,
    Actual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ColorMode {
    #[default]
    Color,
    Grayscale,
    HighContrastBw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DuplexMode {
    #[default]
    Simplex,
    LongEdge,
    ShortEdge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum NUpMode {
    #[default]
    One,
    Two,
    Four,
}

impl NUpMode {
    pub fn per_sheet(self) -> usize {
        match self {
            NUpMode::One => 1,
            NUpMode::Two => 2,
            NUpMode::Four => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MarginPreset {
    None,
    Narrow,
    #[default]
    Normal,
    Wide,
    Custom,
}

impl MarginPreset {
    pub fn mm(self) -> f32 {
        match self {
            MarginPreset::None => 0.0,
            MarginPreset::Narrow => 5.0,
            MarginPreset::Normal => 10.0,
            MarginPreset::Wide => 18.0,
            MarginPreset::Custom => 10.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PrintQuality {
    Draft,
    #[default]
    Standard,
    High,
}

impl PrintQuality {
    pub fn max_dpi(self) -> u32 {
        match self {
            PrintQuality::Draft => 150,
            PrintQuality::Standard => 300,
            PrintQuality::High => 600,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PageSubset {
    #[default]
    All,
    Odd,
    Even,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaperSizeInfo {
    /// Win32 DMPAPER_* code (e.g., 9 = A4, 1 = Letter, 11 = A5)
    pub code: i16,
    pub name: String,
    pub width_mm: f32,
    pub height_mm: f32,
}

impl Default for PaperSizeInfo {
    fn default() -> Self {
        Self {
            code: 9,
            name: "A4 (210 × 297 mm)".to_string(),
            width_mm: 210.0,
            height_mm: 297.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrinterSeverity {
    Ready,
    Busy,
    Warning,
    Error,
    Offline,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrinterMarginsMm {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Default for PrinterMarginsMm {
    fn default() -> Self {
        Self {
            left: 4.2,
            top: 4.2,
            right: 4.2,
            bottom: 4.2,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrinterInfo {
    pub name: String,
    pub driver_name: String,
    pub port_name: String,
    pub is_default: bool,
    pub is_virtual: bool,
    pub severity: PrinterSeverity,
    pub status_text: String,
    pub supports_color: bool,
    pub supports_duplex: bool,
    pub max_copies: u32,
    pub dpi_x: u32,
    pub dpi_y: u32,
    pub paper_sizes: Vec<PaperSizeInfo>,
    pub default_paper_code: i16,
    pub hardware_margins_mm: PrinterMarginsMm,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrintSettings {
    pub printer_name: String,
    pub paper_code: i16,
    pub paper_width_mm: f32,
    pub paper_height_mm: f32,
    pub copies: u32,
    pub orientation: Orientation,
    pub scale_mode: ScaleMode,
    pub color_mode: ColorMode,
    pub duplex: DuplexMode,
    pub n_up: NUpMode,
    pub margin_preset: MarginPreset,
    /// Optional page range string like "1-3, 5" (empty means all pages)
    #[serde(default)]
    pub page_range: String,
    /// Filter odd/even pages (useful for manual duplex)
    #[serde(default)]
    pub page_subset: PageSubset,
    /// Print pages from last to first
    #[serde(default)]
    pub reverse_order: bool,
    /// Collate copies (1-2-3, 1-2-3 instead of 1-1, 2-2, 3-3)
    #[serde(default = "default_true")]
    pub collate: bool,
    /// Render resolution quality preset
    #[serde(default)]
    pub print_quality: PrintQuality,
    /// Custom margin in mm when margin_preset == Custom
    #[serde(default = "default_custom_margin")]
    pub custom_margin_mm: f32,
    /// Skip visually blank pages automatically
    #[serde(default)]
    pub skip_blank_pages: bool,
    /// Rotate additional degrees (0, 90, 180, 270)
    #[serde(default)]
    pub extra_rotation_deg: u16,
    /// Flip horizontally (for heat-transfer / transparency printing)
    #[serde(default)]
    pub mirror_horizontal: bool,
    /// Brightness adjustment (-50..=50)
    #[serde(default)]
    pub brightness: i32,
    /// Contrast adjustment (-50..=50)
    #[serde(default)]
    pub contrast: i32,
    /// Optional diagonal watermark text (empty = disabled)
    #[serde(default)]
    pub watermark_text: String,
    /// Watermark opacity percentage (5..=60)
    #[serde(default = "default_watermark_opacity")]
    pub watermark_opacity: u8,
    /// Stamp subtle page numbers ("1 / N") at bottom center of each sheet
    #[serde(default)]
    pub show_page_numbers: bool,
    /// Photo/scan background whitening (去灰底漂白增强)
    #[serde(default)]
    pub whiten_background: bool,
    /// Draw a subtle dashed center cut line between 2-up halves (电子发票居中裁剪虚线)
    #[serde(default)]
    pub invoice_cut_line: bool,
    /// 1-based page numbers visually excluded from preview & printing
    #[serde(default)]
    pub excluded_pages: Vec<usize>,
    /// Per-page extra rotation overrides (1-based page number -> 0|90|180|270)
    #[serde(default)]
    pub per_page_rotations: HashMap<usize, u16>,
}

fn default_true() -> bool {
    true
}

fn default_custom_margin() -> f32 {
    10.0
}

fn default_watermark_opacity() -> u8 {
    16
}

impl Default for PrintSettings {
    fn default() -> Self {
        Self {
            printer_name: String::new(),
            paper_code: 9, // A4
            paper_width_mm: 210.0,
            paper_height_mm: 297.0,
            copies: 1,
            orientation: Orientation::Auto,
            scale_mode: ScaleMode::Fit,
            color_mode: ColorMode::Color,
            duplex: DuplexMode::Simplex,
            n_up: NUpMode::One,
            margin_preset: MarginPreset::Normal,
            page_range: String::new(),
            page_subset: PageSubset::All,
            reverse_order: false,
            collate: true,
            print_quality: PrintQuality::Standard,
            custom_margin_mm: 10.0,
            skip_blank_pages: false,
            extra_rotation_deg: 0,
            mirror_horizontal: false,
            brightness: 0,
            contrast: 0,
            watermark_text: String::new(),
            watermark_opacity: 16,
            show_page_numbers: false,
            whiten_background: false,
            invoice_cut_line: false,
            excluded_pages: Vec::new(),
            per_page_rotations: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageMeta {
    pub index: usize,
    pub width_pt: f32,
    pub height_pt: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedDocumentInfo {
    pub id: String,
    pub file_name: String,
    pub source_path: PathBuf,
    pub kind: DocumentKind,
    pub page_count: usize,
    pub pages: Vec<PageMeta>,
    pub sha256: String,
    pub file_size_bytes: u64,
    pub warning: Option<String>,
    #[serde(default)]
    pub thumbnail_data_url: Option<String>,
    /// True if document geometry or filename matches a Chinese electronic invoice (电子发票)
    #[serde(default)]
    pub is_likely_invoice: bool,
    /// True if source file is a spreadsheet (.xls/.xlsx/.et/.csv)
    #[serde(default)]
    pub is_spreadsheet: bool,
    pub loaded_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrintProgressEvent {
    pub job_id: String,
    pub doc_id: String,
    pub file_name: String,
    pub current_page: usize,
    pub total_pages: usize,
    pub stage: String,
    pub message: String,
    pub finished: bool,
    pub error: Option<String>,
}

/// Parse a user-supplied page range string like "1-3, 5, 7-9" into 0-based sorted unique page indices.
pub fn parse_page_range(range_str: &str, total_pages: usize) -> Result<Vec<usize>, String> {
    if total_pages == 0 {
        return Ok(Vec::new());
    }
    let trimmed = range_str.trim();
    if trimmed.is_empty() {
        return Ok((0..total_pages).collect());
    }

    let mut result = Vec::new();
    for part in trimmed.split([',', '，', ';']) {
        let token = part.trim();
        if token.is_empty() {
            continue;
        }
        if let Some((a, b)) = token.split_once('-') {
            let start: usize = a
                .trim()
                .parse()
                .map_err(|_| format!("页码格式无效: '{}'", token))?;
            let end: usize = if b.trim().is_empty() {
                total_pages
            } else {
                b.trim()
                    .parse()
                    .map_err(|_| format!("页码格式无效: '{}'", token))?
            };
            if start == 0 || end == 0 || start > end || start > total_pages {
                return Err(format!(
                    "页码范围 '{}' 超出文档总页数 (1-{})",
                    token, total_pages
                ));
            }
            let clamped_end = end.min(total_pages);
            for p in start..=clamped_end {
                if !result.contains(&(p - 1)) {
                    result.push(p - 1);
                }
            }
        } else {
            let page: usize = token
                .parse()
                .map_err(|_| format!("页码格式无效: '{}'", token))?;
            if page == 0 || page > total_pages {
                return Err(format!(
                    "页码 '{}' 超出文档总页数 (1-{})",
                    token, total_pages
                ));
            }
            if !result.contains(&(page - 1)) {
                result.push(page - 1);
            }
        }
    }

    if result.is_empty() {
        return Ok((0..total_pages).collect());
    }
    Ok(result)
}

/// Apply odd/even subset and reverse order on top of a resolved 0-based page list.
pub fn resolve_print_pages(
    range_str: &str,
    total_pages: usize,
    subset: PageSubset,
    reverse_order: bool,
) -> Result<Vec<usize>, String> {
    let mut pages = parse_page_range(range_str, total_pages)?;
    match subset {
        PageSubset::All => {}
        PageSubset::Odd => {
            // 1-based odd pages => 0-based index % 2 == 0
            pages.retain(|&idx| idx % 2 == 0);
        }
        PageSubset::Even => {
            // 1-based even pages => 0-based index % 2 == 1
            pages.retain(|&idx| idx % 2 == 1);
        }
    }
    if reverse_order {
        pages.reverse();
    }
    Ok(pages)
}

/// Apply odd/even subset, per-page exclusions (1-based), and reverse order.
pub fn resolve_print_pages_filtered(
    range_str: &str,
    total_pages: usize,
    subset: PageSubset,
    reverse_order: bool,
    excluded_1based: &[usize],
) -> Result<Vec<usize>, String> {
    let mut pages = resolve_print_pages(range_str, total_pages, subset, reverse_order)?;
    if !excluded_1based.is_empty() {
        pages.retain(|&idx| !excluded_1based.contains(&(idx + 1)));
    }
    Ok(pages)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_page_range() {
        assert_eq!(parse_page_range("", 5).unwrap(), vec![0, 1, 2, 3, 4]);
        assert_eq!(parse_page_range("1, 3-4", 5).unwrap(), vec![0, 2, 3]);
        assert_eq!(parse_page_range("2，5", 5).unwrap(), vec![1, 4]);
        assert_eq!(parse_page_range("3-", 5).unwrap(), vec![2, 3, 4]);
        assert!(parse_page_range("0", 5).is_err());
        assert!(parse_page_range("6", 5).is_err());
        assert_eq!(
            resolve_print_pages_filtered("", 5, PageSubset::All, false, &[2, 4]).unwrap(),
            vec![0, 2, 4]
        );
    }
}
