pub mod compose;
pub mod docx_fallback;
pub mod image_doc;
pub mod office_conv;
pub mod pdf_worker;
pub mod test_page;
pub mod text_doc;

use anyhow::{anyhow, bail, Context, Result};
use chrono::Utc;
use copytool_core::safety::{compute_bytes_sha256, compute_file_sha256};
use copytool_core::{DocumentKind, LoadedDocumentInfo, PageMeta};
use image::imageops::FilterType;
use image::{ImageEncoder, RgbaImage};
use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

use crate::image_doc::ImageDocument;
use crate::pdf_worker::PdfWorker;
use crate::text_doc::TextDocument;

#[derive(Clone)]
enum SingleDocHandle {
    Image(Arc<ImageDocument>),
    Pdf {
        pdf_path: PathBuf,
        meta: PageMeta,
        page_index: usize,
    },
    Text(Arc<TextDocument>),
}

enum DocBackend {
    Image(Arc<ImageDocument>),
    Pdf {
        pdf_path: PathBuf,
        pages: Vec<PageMeta>,
        /// Optional temporary converted PDF to clean up on drop
        _temp_guard: Option<TempFileGuard>,
    },
    Text(Arc<TextDocument>),
    Merged {
        pages: Vec<(SingleDocHandle, usize)>,
        /// Keep temp PDF guards alive while merged document exists
        _guards: Vec<Arc<TempFileGuard>>,
    },
}

struct TempFileGuard(PathBuf);
impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

struct StoredDoc {
    info: LoadedDocumentInfo,
    backend: DocBackend,
    temp_guard: Option<Arc<TempFileGuard>>,
}

const MAX_PREVIEW_CACHE_ENTRIES: usize = 24;

pub struct DocumentManager {
    pdf_worker: PdfWorker,
    docs: Mutex<HashMap<String, StoredDoc>>,
    preview_cache: Mutex<HashMap<(String, usize, u32), Arc<RgbaImage>>>,
    temp_dir: PathBuf,
}

impl DocumentManager {
    pub fn new(pdfium_search_dirs: Vec<PathBuf>) -> Self {
        let temp_dir = std::env::temp_dir().join("copytool_cache");
        let _ = std::fs::create_dir_all(&temp_dir);
        Self {
            pdf_worker: PdfWorker::start(pdfium_search_dirs),
            docs: Mutex::new(HashMap::new()),
            preview_cache: Mutex::new(HashMap::new()),
            temp_dir,
        }
    }

    pub fn is_pdfium_available(&self) -> bool {
        self.pdf_worker.is_available()
    }

    /// Supported file extensions (lowercase without dot)
    pub fn is_supported_extension(ext: &str) -> bool {
        matches!(
            ext,
            "pdf"
                | "jpg"
                | "jpeg"
                | "png"
                | "webp"
                | "bmp"
                | "gif"
                | "tif"
                | "tiff"
                | "ico"
                | "txt"
                | "md"
                | "markdown"
                | "log"
                | "csv"
                | "json"
                | "xml"
                | "yaml"
                | "yml"
                | "toml"
                | "ini"
                | "cfg"
                | "conf"
                | "rs"
                | "py"
                | "js"
                | "ts"
                | "jsx"
                | "tsx"
                | "c"
                | "cpp"
                | "h"
                | "java"
                | "go"
                | "sql"
                | "sh"
                | "ps1"
                | "bat"
                | "doc"
                | "docx"
                | "rtf"
                | "wps"
                | "xls"
                | "xlsx"
                | "et"
                | "ppt"
                | "pptx"
                | "dps"
        )
    }

    pub fn load_file(&self, path: &Path) -> Result<LoadedDocumentInfo> {
        if !path.exists() || !path.is_file() {
            bail!("文件不存在或无法读取: {}", path.display());
        }
        let meta = std::fs::metadata(path)?;
        let file_size_bytes = meta.len();
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("未命名文件")
            .to_string();

        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();

        let sha256 = compute_file_sha256(path)?;
        let id = Uuid::new_v4().to_string();

        let kind = detect_kind(path, &ext);
        let mut warning: Option<String> = None;
        let mut temp_guard: Option<Arc<TempFileGuard>> = None;

        let (backend, pages) = match kind {
            DocumentKind::Image => {
                let doc = ImageDocument::from_path(path)
                    .with_context(|| format!("无法解码图片文件 {}", file_name))?;
                let pages = doc.pages();
                (DocBackend::Image(Arc::new(doc)), pages)
            }
            DocumentKind::Pdf => {
                let pages = self
                    .pdf_worker
                    .inspect_pdf(path)
                    .with_context(|| format!("无法解析 PDF 文件 {}", file_name))?;
                (
                    DocBackend::Pdf {
                        pdf_path: path.to_path_buf(),
                        pages: pages.clone(),
                        _temp_guard: None,
                    },
                    pages,
                )
            }
            DocumentKind::Text => {
                let doc = TextDocument::from_path(path, &file_name)
                    .with_context(|| format!("无法读取文本文件 {}", file_name))?;
                let pages = doc.pages();
                (DocBackend::Text(Arc::new(doc)), pages)
            }
            DocumentKind::Office => {
                let out_pdf = self.temp_dir.join(format!("office_{}.pdf", id));
                match office_conv::convert_office_to_pdf(path, &out_pdf) {
                    Ok(()) => {
                        let pages = self
                            .pdf_worker
                            .inspect_pdf(&out_pdf)
                            .with_context(|| "Office 转换后的 PDF 解析失败")?;
                        temp_guard = Some(Arc::new(TempFileGuard(out_pdf.clone())));
                        (
                            DocBackend::Pdf {
                                pdf_path: out_pdf,
                                pages: pages.clone(),
                                _temp_guard: None,
                            },
                            pages,
                        )
                    }
                    Err(conv_err) => {
                        if ext == "docx" {
                            if let Ok(extracted) = docx_fallback::extract_docx_text(path) {
                                warning = Some(format!(
                                    "本机未检测到 Office/WPS，已自动使用内置纯文本模式打开 ({})",
                                    conv_err
                                ));
                                let doc = TextDocument::from_string(&extracted, &file_name);
                                let pages = doc.pages();
                                (DocBackend::Text(Arc::new(doc)), pages)
                            } else {
                                return Err(anyhow!(
                                    "无法转换 Office 文档 '{}': {}",
                                    file_name,
                                    conv_err
                                ));
                            }
                        } else {
                            return Err(anyhow!(
                                "无法转换 Office 文档 '{}': {}",
                                file_name,
                                conv_err
                            ));
                        }
                    }
                }
            }
            DocumentKind::Html => {
                let doc = TextDocument::from_path(path, &file_name)?;
                let pages = doc.pages();
                (DocBackend::Text(Arc::new(doc)), pages)
            }
        };

        let is_spreadsheet = matches!(ext.as_str(), "xls" | "xlsx" | "et" | "csv");
        let is_likely_invoice = detect_likely_invoice(&file_name, &pages);

        let info = LoadedDocumentInfo {
            id: id.clone(),
            file_name,
            source_path: path.to_path_buf(),
            kind,
            page_count: pages.len(),
            pages,
            sha256,
            file_size_bytes,
            warning,
            thumbnail_data_url: None,
            is_likely_invoice,
            is_spreadsheet,
            loaded_at: Utc::now(),
        };

        let mut guard = self.docs.lock().unwrap();
        guard.insert(
            id,
            StoredDoc {
                info: info.clone(),
                backend,
                temp_guard,
            },
        );
        Ok(info)
    }

    pub fn load_clipboard_image(&self, rgba: RgbaImage) -> Result<LoadedDocumentInfo> {
        let id = Uuid::new_v4().to_string();
        let file_name = format!("剪贴板截图_{}.png", Utc::now().format("%H%M%S"));
        let temp_path = self.temp_dir.join(format!("clip_{}.png", id));
        rgba.save(&temp_path)?;
        let raw_bytes = std::fs::read(&temp_path)?;
        let sha256 = compute_bytes_sha256(&raw_bytes);
        let file_size_bytes = raw_bytes.len() as u64;

        let doc = ImageDocument::from_rgba(rgba);
        let pages = doc.pages();

        let info = LoadedDocumentInfo {
            id: id.clone(),
            file_name,
            source_path: temp_path,
            kind: DocumentKind::Image,
            page_count: pages.len(),
            pages,
            sha256,
            file_size_bytes,
            warning: None,
            thumbnail_data_url: None,
            is_likely_invoice: false,
            is_spreadsheet: false,
            loaded_at: Utc::now(),
        };

        let mut guard = self.docs.lock().unwrap();
        guard.insert(
            id,
            StoredDoc {
                info: info.clone(),
                backend: DocBackend::Image(Arc::new(doc)),
                temp_guard: None,
            },
        );
        Ok(info)
    }

    pub fn load_clipboard_text(&self, text: &str) -> Result<LoadedDocumentInfo> {
        let id = Uuid::new_v4().to_string();
        let file_name = format!("剪贴板文本_{}.txt", Utc::now().format("%H%M%S"));
        let temp_path = self.temp_dir.join(format!("clip_{}.txt", id));
        std::fs::write(&temp_path, text)?;
        let sha256 = compute_bytes_sha256(text.as_bytes());
        let file_size_bytes = text.len() as u64;

        let doc = TextDocument::from_string(text, &file_name);
        let pages = doc.pages();

        let info = LoadedDocumentInfo {
            id: id.clone(),
            file_name,
            source_path: temp_path,
            kind: DocumentKind::Text,
            page_count: pages.len(),
            pages,
            sha256,
            file_size_bytes,
            warning: None,
            thumbnail_data_url: None,
            is_likely_invoice: false,
            is_spreadsheet: false,
            loaded_at: Utc::now(),
        };

        let mut guard = self.docs.lock().unwrap();
        guard.insert(
            id,
            StoredDoc {
                info: info.clone(),
                backend: DocBackend::Text(Arc::new(doc)),
                temp_guard: None,
            },
        );
        Ok(info)
    }

    /// Generate a diagnostic & calibration test page and register it as a printable document.
    pub fn load_test_page(
        &self,
        printer_name: &str,
        dpi_x: u32,
        dpi_y: u32,
    ) -> Result<LoadedDocumentInfo> {
        let img = test_page::generate_test_page_image(printer_name, dpi_x, dpi_y);
        let id = Uuid::new_v4().to_string();
        let file_name = "CopyTool_打印测试页.png".to_string();
        let temp_path = self.temp_dir.join(format!("testpage_{}.png", id));
        img.save(&temp_path)?;
        let raw_bytes = std::fs::read(&temp_path)?;
        let sha256 = compute_bytes_sha256(&raw_bytes);
        let file_size_bytes = raw_bytes.len() as u64;

        let doc = ImageDocument::from_rgba(img);
        let pages = doc.pages();

        let info = LoadedDocumentInfo {
            id: id.clone(),
            file_name,
            source_path: temp_path,
            kind: DocumentKind::Image,
            page_count: pages.len(),
            pages,
            sha256,
            file_size_bytes,
            warning: None,
            thumbnail_data_url: None,
            is_likely_invoice: false,
            is_spreadsheet: false,
            loaded_at: Utc::now(),
        };

        let mut guard = self.docs.lock().unwrap();
        guard.insert(
            id,
            StoredDoc {
                info: info.clone(),
                backend: DocBackend::Image(Arc::new(doc)),
                temp_guard: None,
            },
        );
        Ok(info)
    }

    /// Merge multiple queued documents (e.g. 2 ID-card photos or mixed PDFs/images) into ONE multi-page document.
    pub fn merge_documents(&self, doc_ids: &[String], title: &str) -> Result<LoadedDocumentInfo> {
        if doc_ids.len() < 2 {
            bail!("至少需要 2 个文档才能合并拼版");
        }

        let mut merged_handles: Vec<(SingleDocHandle, usize)> = Vec::new();
        let mut merged_pages: Vec<PageMeta> = Vec::new();
        let mut guards: Vec<Arc<TempFileGuard>> = Vec::new();
        let mut total_size = 0u64;
        let mut hash_concat = String::new();

        {
            let guard = self.docs.lock().unwrap();
            for did in doc_ids {
                let stored = guard
                    .get(did)
                    .ok_or_else(|| anyhow!("合并失败：部分文档已不存在"))?;
                total_size += stored.info.file_size_bytes;
                hash_concat.push_str(&stored.info.sha256);
                if let Some(tg) = &stored.temp_guard {
                    guards.push(Arc::clone(tg));
                }

                match &stored.backend {
                    DocBackend::Image(img) => {
                        for p in &stored.info.pages {
                            merged_pages.push(PageMeta {
                                index: merged_pages.len(),
                                width_pt: p.width_pt,
                                height_pt: p.height_pt,
                            });
                            merged_handles.push((SingleDocHandle::Image(Arc::clone(img)), 0));
                        }
                    }
                    DocBackend::Pdf {
                        pdf_path, pages, ..
                    } => {
                        for (idx, p) in pages.iter().enumerate() {
                            merged_pages.push(PageMeta {
                                index: merged_pages.len(),
                                width_pt: p.width_pt,
                                height_pt: p.height_pt,
                            });
                            merged_handles.push((
                                SingleDocHandle::Pdf {
                                    pdf_path: pdf_path.clone(),
                                    meta: p.clone(),
                                    page_index: idx,
                                },
                                idx,
                            ));
                        }
                    }
                    DocBackend::Text(txt) => {
                        for (idx, p) in stored.info.pages.iter().enumerate() {
                            merged_pages.push(PageMeta {
                                index: merged_pages.len(),
                                width_pt: p.width_pt,
                                height_pt: p.height_pt,
                            });
                            merged_handles.push((SingleDocHandle::Text(Arc::clone(txt)), idx));
                        }
                    }
                    DocBackend::Merged {
                        pages,
                        _guards: sub_guards,
                    } => {
                        for g in sub_guards {
                            guards.push(Arc::clone(g));
                        }
                        for (i, (h, p_idx)) in pages.iter().enumerate() {
                            let meta = stored
                                .info
                                .pages
                                .get(i)
                                .cloned()
                                .unwrap_or(PageMeta {
                                    index: merged_pages.len(),
                                    width_pt: 595.28,
                                    height_pt: 841.89,
                                });
                            merged_pages.push(PageMeta {
                                index: merged_pages.len(),
                                width_pt: meta.width_pt,
                                height_pt: meta.height_pt,
                            });
                            merged_handles.push((h.clone(), *p_idx));
                        }
                    }
                }
            }
        }

        let id = Uuid::new_v4().to_string();
        let sha256 = compute_bytes_sha256(hash_concat.as_bytes());
        let info = LoadedDocumentInfo {
            id: id.clone(),
            file_name: title.to_string(),
            source_path: self.temp_dir.join(format!("merged_{}.virtual", id)),
            kind: DocumentKind::Pdf,
            page_count: merged_pages.len(),
            pages: merged_pages,
            sha256,
            file_size_bytes: total_size,
            warning: None,
            thumbnail_data_url: None,
            is_likely_invoice: false,
            is_spreadsheet: false,
            loaded_at: Utc::now(),
        };

        let mut guard = self.docs.lock().unwrap();
        guard.insert(
            id,
            StoredDoc {
                info: info.clone(),
                backend: DocBackend::Merged {
                    pages: merged_handles,
                    _guards: guards,
                },
                temp_guard: None,
            },
        );
        Ok(info)
    }

    pub fn get_info(&self, doc_id: &str) -> Option<LoadedDocumentInfo> {
        let guard = self.docs.lock().unwrap();
        guard.get(doc_id).map(|d| d.info.clone())
    }

    pub fn remove_doc(&self, doc_id: &str) {
        self.docs.lock().unwrap().remove(doc_id);
        self.preview_cache
            .lock()
            .unwrap()
            .retain(|(id, _, _), _| id != doc_id);
    }

    pub fn clear_all(&self) {
        self.docs.lock().unwrap().clear();
        self.preview_cache.lock().unwrap().clear();
    }

    /// Generate a small crisp PNG thumbnail (max 88×116) for the first page of a document.
    pub fn render_thumbnail_png(&self, doc_id: &str) -> Option<Vec<u8>> {
        self.render_page_thumbnail_png(doc_id, 0)
    }

    /// Generate a small crisp PNG thumbnail for any specific 0-based page index (for visual page selector).
    pub fn render_page_thumbnail_png(&self, doc_id: &str, page_index: usize) -> Option<Vec<u8>> {
        let raw = self.render_raw_page_cached(doc_id, page_index, 64).ok()?;
        let max_w = 96.0f32;
        let max_h = 128.0f32;
        let scale = (max_w / raw.width().max(1) as f32).min(max_h / raw.height().max(1) as f32);
        let tw = (raw.width() as f32 * scale).round().max(1.0) as u32;
        let th = (raw.height() as f32 * scale).round().max(1.0) as u32;
        let thumb = image::imageops::resize(&*raw, tw, th, FilterType::Triangle);

        let mut out = Vec::new();
        let enc = image::codecs::png::PngEncoder::new_with_quality(
            Cursor::new(&mut out),
            image::codecs::png::CompressionType::Fast,
            image::codecs::png::FilterType::Sub,
        );
        enc.write_image(
            thumb.as_raw(),
            thumb.width(),
            thumb.height(),
            image::ExtendedColorType::Rgba8,
        )
        .ok()?;
        Some(out)
    }

    /// Cached version for fast interactive previews (<= 150 DPI).
    pub fn render_raw_page_cached(
        &self,
        doc_id: &str,
        page_index: usize,
        target_dpi: u32,
    ) -> Result<Arc<RgbaImage>> {
        let key = (doc_id.to_string(), page_index, target_dpi);
        if let Some(hit) = self.preview_cache.lock().unwrap().get(&key) {
            return Ok(Arc::clone(hit));
        }

        let img = Arc::new(self.render_raw_page(doc_id, page_index, target_dpi)?);
        let mut cache = self.preview_cache.lock().unwrap();
        if cache.len() >= MAX_PREVIEW_CACHE_ENTRIES {
            // Simple bounded clear keeps RAM tiny
            cache.clear();
        }
        cache.insert(key, Arc::clone(&img));
        Ok(img)
    }

    /// Render a single raw document page to an RGBA image targeting approximately `target_dpi`.
    pub fn render_raw_page(
        &self,
        doc_id: &str,
        page_index: usize,
        target_dpi: u32,
    ) -> Result<RgbaImage> {
        let handle = {
            let guard = self.docs.lock().unwrap();
            let stored = guard
                .get(doc_id)
                .ok_or_else(|| anyhow!("文档不存在或已被移除"))?;
            match &stored.backend {
                DocBackend::Image(img) => (SingleDocHandle::Image(Arc::clone(img)), page_index),
                DocBackend::Pdf {
                    pdf_path, pages, ..
                } => {
                    let meta = pages
                        .get(page_index)
                        .ok_or_else(|| anyhow!("页码越界"))?
                        .clone();
                    (
                        SingleDocHandle::Pdf {
                            pdf_path: pdf_path.clone(),
                            meta,
                            page_index,
                        },
                        page_index,
                    )
                }
                DocBackend::Text(txt) => (SingleDocHandle::Text(Arc::clone(txt)), page_index),
                DocBackend::Merged { pages, .. } => pages
                    .get(page_index)
                    .cloned()
                    .ok_or_else(|| anyhow!("合并文档页码越界"))?,
            }
        };

        match handle.0 {
            SingleDocHandle::Image(img) => img.render_page(0),
            SingleDocHandle::Pdf {
                pdf_path,
                meta,
                page_index: p_idx,
            } => {
                let width_px = ((meta.width_pt / 72.0) * target_dpi as f32)
                    .round()
                    .clamp(64.0, 5200.0) as u32;
                let height_px = ((meta.height_pt / 72.0) * target_dpi as f32)
                    .round()
                    .clamp(64.0, 7200.0) as u32;
                self.pdf_worker
                    .render_page(&pdf_path, p_idx, width_px, height_px)
            }
            SingleDocHandle::Text(txt) => txt.render_page(handle.1, target_dpi),
        }
    }
}

fn detect_likely_invoice(file_name: &str, pages: &[PageMeta]) -> bool {
    let lower = file_name.to_ascii_lowercase();
    let name_hit = file_name.contains("发票")
        || file_name.contains("电票")
        || file_name.contains("数电")
        || lower.contains("invoice")
        || lower.contains("dzfp")
        || lower.contains("fapiao");
    if name_hit && pages.len() <= 4 {
        return true;
    }
    // Standard Chinese PDF electronic invoice is ~210x140mm (aspect ratio ~1.45 - 1.65, width ~595pt, height ~396pt)
    if let Some(first) = pages.first() {
        if pages.len() <= 2 && first.height_pt > 100.0 {
            let ratio = first.width_pt / first.height_pt;
            if (1.38..=1.72).contains(&ratio) && first.width_pt >= 450.0 && first.height_pt <= 460.0 {
                return true;
            }
        }
    }
    false
}

fn detect_kind(path: &Path, ext: &str) -> DocumentKind {
    if let Ok(mut f) = std::fs::File::open(path) {
        use std::io::Read;
        let mut head = [0u8; 16];
        if let Ok(n) = f.read(&mut head) {
            if n >= 4 && &head[0..4] == b"%PDF" {
                return DocumentKind::Pdf;
            }
            if n >= 8 && &head[0..8] == b"\x89PNG\r\n\x1a\n" {
                return DocumentKind::Image;
            }
            if n >= 3 && head[0] == 0xFF && head[1] == 0xD8 && head[2] == 0xFF {
                return DocumentKind::Image;
            }
        }
    }

    match ext {
        "pdf" => DocumentKind::Pdf,
        "jpg" | "jpeg" | "png" | "webp" | "bmp" | "gif" | "tif" | "tiff" | "ico" => {
            DocumentKind::Image
        }
        "doc" | "docx" | "rtf" | "wps" | "xls" | "xlsx" | "et" | "ppt" | "pptx" | "dps" => {
            DocumentKind::Office
        }
        "html" | "htm" => DocumentKind::Html,
        _ => DocumentKind::Text,
    }
}
