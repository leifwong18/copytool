use anyhow::{anyhow, Result};
use copytool_core::PageMeta;
use image::RgbaImage;
use pdfium_render::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;

enum PdfRequest {
    Inspect {
        path: PathBuf,
        reply: mpsc::Sender<Result<Vec<PageMeta>>>,
    },
    Render {
        path: PathBuf,
        page_index: usize,
        width_px: u32,
        height_px: u32,
        reply: mpsc::Sender<Result<RgbaImage>>,
    },
}

pub struct PdfWorker {
    tx: mpsc::Sender<PdfRequest>,
    available: Arc<AtomicBool>,
}

impl PdfWorker {
    pub fn start(search_dirs: Vec<PathBuf>) -> Self {
        let (tx, rx) = mpsc::channel::<PdfRequest>();
        let available = Arc::new(AtomicBool::new(false));
        let avail_clone = Arc::clone(&available);

        let (ready_tx, ready_rx) = mpsc::channel::<bool>();

        thread::Builder::new()
            .name("copytool-pdfium".to_string())
            .spawn(move || {
                let pdfium = load_pdfium(&search_dirs);
                let is_ok = pdfium.is_ok();
                avail_clone.store(is_ok, Ordering::SeqCst);
                let _ = ready_tx.send(is_ok);

                let pdfium = match pdfium {
                    Ok(p) => p,
                    Err(err) => {
                        tracing::error!("PDFium 初始化失败: {}", err);
                        while let Ok(req) = rx.recv() {
                            match req {
                                PdfRequest::Inspect { reply, .. } => {
                                    let _ = reply.send(Err(anyhow!(
                                        "PDF 渲染引擎 (pdfium.dll) 未就绪: {}",
                                        err
                                    )));
                                }
                                PdfRequest::Render { reply, .. } => {
                                    let _ = reply.send(Err(anyhow!(
                                        "PDF 渲染引擎 (pdfium.dll) 未就绪: {}",
                                        err
                                    )));
                                }
                            }
                        }
                        return;
                    }
                };

                while let Ok(req) = rx.recv() {
                    match req {
                        PdfRequest::Inspect { path, reply } => {
                            let res = (|| -> Result<Vec<PageMeta>> {
                                let doc = pdfium
                                    .load_pdf_from_file(&path, None)
                                    .map_err(|e| anyhow!("PDF 加载失败: {:?}", e))?;
                                let mut pages = Vec::with_capacity(doc.pages().len() as usize);
                                for (idx, page) in doc.pages().iter().enumerate() {
                                    pages.push(PageMeta {
                                        index: idx,
                                        width_pt: page.width().value,
                                        height_pt: page.height().value,
                                    });
                                }
                                if pages.is_empty() {
                                    return Err(anyhow!("PDF 文档不包含任何页面"));
                                }
                                Ok(pages)
                            })();
                            let _ = reply.send(res);
                        }
                        PdfRequest::Render {
                            path,
                            page_index,
                            width_px,
                            height_px,
                            reply,
                        } => {
                            let res = (|| -> Result<RgbaImage> {
                                let doc = pdfium
                                    .load_pdf_from_file(&path, None)
                                    .map_err(|e| anyhow!("PDF 加载失败: {:?}", e))?;
                                let page = doc
                                    .pages()
                                    .get(page_index as u16)
                                    .map_err(|e| anyhow!("获取第 {} 页失败: {:?}", page_index + 1, e))?;

                                let render_config = PdfRenderConfig::new()
                                    .set_target_width(width_px as i32)
                                    .set_maximum_height(height_px as i32)
                                    .render_form_data(true)
                                    .render_annotations(true)
                                    .use_print_quality(true)
                                    .set_clear_color(PdfColor::WHITE);

                                let bitmap = page
                                    .render_with_config(&render_config)
                                    .map_err(|e| anyhow!("PDF 渲染失败: {:?}", e))?;
                                Ok(bitmap.as_image().to_rgba8())
                            })();
                            let _ = reply.send(res);
                        }
                    }
                }
            })
            .expect("failed to spawn pdfium worker thread");

        let _ = ready_rx.recv();
        Self { tx, available }
    }

    pub fn is_available(&self) -> bool {
        self.available.load(Ordering::SeqCst)
    }

    pub fn inspect_pdf(&self, path: &Path) -> Result<Vec<PageMeta>> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.tx
            .send(PdfRequest::Inspect {
                path: path.to_path_buf(),
                reply: reply_tx,
            })
            .map_err(|_| anyhow!("PDF 引擎线程已退出"))?;
        reply_rx
            .recv()
            .map_err(|_| anyhow!("PDF 引擎无响应"))?
    }

    pub fn render_page(
        &self,
        path: &Path,
        page_index: usize,
        width_px: u32,
        height_px: u32,
    ) -> Result<RgbaImage> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.tx
            .send(PdfRequest::Render {
                path: path.to_path_buf(),
                page_index,
                width_px,
                height_px,
                reply: reply_tx,
            })
            .map_err(|_| anyhow!("PDF 引擎线程已退出"))?;
        reply_rx
            .recv()
            .map_err(|_| anyhow!("PDF 引擎无响应"))?
    }
}

fn load_pdfium(search_dirs: &[PathBuf]) -> Result<Pdfium> {
    for dir in search_dirs {
        let candidate = Pdfium::pdfium_platform_library_name_at_path(dir);
        if candidate.exists() {
            if let Ok(bindings) = Pdfium::bind_to_library(&candidate) {
                tracing::info!("已加载 PDFium: {}", candidate.display());
                return Ok(Pdfium::new(bindings));
            }
        }
    }

    if let Ok(bindings) = Pdfium::bind_to_system_library() {
        tracing::info!("已从系统路径加载 PDFium");
        return Ok(Pdfium::new(bindings));
    }

    Err(anyhow!(
        "未在以下目录找到 pdfium.dll: {:?}",
        search_dirs
    ))
}
