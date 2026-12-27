use anyhow::{anyhow, bail, Result};
use copytool_convert::compose::{
    compose_sheet_with_rotations, compute_nup_content_size, is_visually_blank,
};
use copytool_convert::DocumentManager;
use copytool_core::{
    resolve_print_pages_filtered, ColorMode, DuplexMode, Orientation, PrintSettings,
    PrinterMarginsMm,
};
use image::RgbaImage;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::printers::{query_printer_info, to_wide_null};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::Graphics::Gdi::{
    CreateDCW, DeleteDC, GetDeviceCaps, StretchDIBits, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DEVMODEW, DIB_RGB_COLORS, DMCOLOR_COLOR, DMCOLOR_MONOCHROME, DMDUP_HORIZONTAL, DMDUP_SIMPLEX,
    DMDUP_VERTICAL, DMORIENT_LANDSCAPE, DMORIENT_PORTRAIT, DM_COLOR, DM_COPIES, DM_DUPLEX,
    DM_IN_BUFFER, DM_ORIENTATION, DM_OUT_BUFFER, DM_PAPERSIZE, HORZRES, LOGPIXELSX, LOGPIXELSY,
    PHYSICALHEIGHT, PHYSICALOFFSETX, PHYSICALOFFSETY, PHYSICALWIDTH, SRCCOPY, VERTRES,
};
use windows::Win32::Graphics::Printing::{ClosePrinter, DocumentPropertiesW, OpenPrinterW};
use windows::Win32::Storage::Xps::{AbortDoc, EndDoc, EndPage, StartDocW, StartPage, DOCINFOW};

#[derive(Debug, Clone)]
pub struct PrintJobOptions {
    pub doc_id: String,
    pub job_name: String,
    pub settings: PrintSettings,
    /// Optional output file path (useful for automated verification with Microsoft Print to PDF!)
    pub output_file: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct PrintOutcome {
    pub win32_job_id: i32,
    pub printed_sheets: usize,
    pub skipped_blank_pages: usize,
}

/// High-compatibility streaming GDI printing pipeline.
/// Renders one sheet at a time at the printer's physical DPI (capped safely at 600 DPI)
/// and immediately drops the page buffer after `EndPage`, keeping RAM usage low even on huge PDFs.
pub fn print_document_gdi<F>(
    doc_mgr: &DocumentManager,
    opts: &PrintJobOptions,
    cancel_flag: Option<Arc<AtomicBool>>,
    mut on_progress: F,
) -> Result<PrintOutcome>
where
    F: FnMut(usize, usize, &str),
{
    let doc_info = doc_mgr
        .get_info(&opts.doc_id)
        .ok_or_else(|| anyhow!("要打印的文档已不存在"))?;

    let printer_info = query_printer_info(&opts.settings.printer_name)?;
    let selected_indices = resolve_print_pages_filtered(
        &opts.settings.page_range,
        doc_info.page_count,
        opts.settings.page_subset,
        opts.settings.reverse_order,
        &opts.settings.excluded_pages,
    )
    .map_err(|e| anyhow!(e))?;

    if selected_indices.is_empty() {
        bail!("当前奇偶页或页码筛选条件下没有可打印的页面");
    }

    // Group pages according to N-up setting (1, 2, or 4 pages per physical sheet)
    let per_sheet = opts.settings.n_up.per_sheet();
    let chunks: Vec<Vec<usize>> = selected_indices
        .chunks(per_sheet)
        .map(|c| c.to_vec())
        .collect();

    // Determine initial orientation for DEVMODE using exact same rotation + N-up geometry as compose.rs
    let first_idx = selected_indices[0];
    let first_meta = &doc_info.pages[first_idx];
    let first_extra_rot = opts
        .settings
        .per_page_rotations
        .get(&(first_idx + 1))
        .copied()
        .unwrap_or(0);
    let total_rot = (opts.settings.extra_rotation_deg + first_extra_rot) % 360;
    let (rot_w, rot_h) = if total_rot % 180 == 90 {
        (first_meta.height_pt, first_meta.width_pt)
    } else {
        (first_meta.width_pt, first_meta.height_pt)
    };
    let (nup_w, nup_h) = compute_nup_content_size(rot_w, rot_h, opts.settings.n_up);
    let is_landscape_first = match opts.settings.orientation {
        Orientation::Portrait => false,
        Orientation::Landscape => true,
        Orientation::Auto => nup_w > nup_h * 1.05,
    };

    // Handle collated vs uncollated multi-copy loops cleanly when software copies are needed.
    // Whenever software loops handle copies, force driver dmCopies = 1 so copies never multiply twice!
    let software_copy_loops = if (printer_info.is_virtual || !opts.settings.collate)
        && opts.settings.copies > 1
    {
        opts.settings.copies
    } else {
        1
    };

    let devmode_buf = build_devmode(&opts.settings, is_landscape_first, software_copy_loops > 1)?;

    let driver_w = to_wide_null("WINSPOOL");
    let printer_w = to_wide_null(&opts.settings.printer_name);

    unsafe {
        let devmode_ptr = if devmode_buf.is_empty() {
            None
        } else {
            Some(devmode_buf.as_ptr() as *const DEVMODEW)
        };

        let hdc = CreateDCW(
            PCWSTR(driver_w.as_ptr()),
            PCWSTR(printer_w.as_ptr()),
            PCWSTR::null(),
            devmode_ptr,
        );
        if hdc.is_invalid() {
            bail!(
                "无法连接打印机 '{}'，请确认打印机在线且驱动正常",
                opts.settings.printer_name
            );
        }

        // Guard ensures DeleteDC always runs
        struct DcGuard(windows::Win32::Graphics::Gdi::HDC);
        impl Drop for DcGuard {
            fn drop(&mut self) {
                unsafe {
                    let _ = DeleteDC(self.0);
                }
            }
        }
        let _dc_guard = DcGuard(hdc);

        let dev_dpi_x = GetDeviceCaps(hdc, LOGPIXELSX).max(96) as u32;
        let dev_dpi_y = GetDeviceCaps(hdc, LOGPIXELSY).max(96) as u32;
        let phys_w = GetDeviceCaps(hdc, PHYSICALWIDTH).max(1);
        let phys_h = GetDeviceCaps(hdc, PHYSICALHEIGHT).max(1);
        let off_x = GetDeviceCaps(hdc, PHYSICALOFFSETX).max(0);
        let off_y = GetDeviceCaps(hdc, PHYSICALOFFSETY).max(0);
        let horz = GetDeviceCaps(hdc, HORZRES).max(1);
        let vert = GetDeviceCaps(hdc, VERTRES).max(1);

        // Match user print quality preset (Draft 150 / Standard 300 / High 600 DPI)
        let max_dpi = opts.settings.print_quality.max_dpi();
        let render_dpi_x = dev_dpi_x.clamp(150, max_dpi);
        let render_dpi_y = dev_dpi_y.clamp(150, max_dpi);

        let hw_margins = PrinterMarginsMm {
            left: (off_x as f32 / dev_dpi_x as f32 * 25.4).clamp(0.0, 30.0),
            top: (off_y as f32 / dev_dpi_y as f32 * 25.4).clamp(0.0, 30.0),
            right: ((phys_w - off_x - horz).max(0) as f32 / dev_dpi_x as f32 * 25.4)
                .clamp(0.0, 30.0),
            bottom: ((phys_h - off_y - vert).max(0) as f32 / dev_dpi_y as f32 * 25.4)
                .clamp(0.0, 30.0),
        };

        let doc_name_w = to_wide_null(&opts.job_name);
        let output_w = opts
            .output_file
            .as_ref()
            .map(|p| to_wide_null(&p.to_string_lossy()));

        let doc_info_w = DOCINFOW {
            cbSize: std::mem::size_of::<DOCINFOW>() as i32,
            lpszDocName: PCWSTR(doc_name_w.as_ptr()),
            lpszOutput: match &output_w {
                Some(w) => PCWSTR(w.as_ptr()),
                None => PCWSTR::null(),
            },
            lpszDatatype: PCWSTR::null(),
            fwType: 0,
        };

        let job_id = StartDocW(hdc, &doc_info_w);
        if job_id <= 0 {
            bail!(
                "创建打印任务失败 (错误码 {})，请检查打印机是否就绪",
                job_id
            );
        }

        let total_sheets = chunks.len();
        let mut printed_sheets = 0usize;
        let mut skipped_blank_pages = 0usize;

        let sheet_schedule: Vec<(usize, &Vec<usize>)> = if !opts.settings.collate
            && software_copy_loops > 1
        {
            // Uncollated: 1-1-1, 2-2-2...
            let mut list = Vec::with_capacity(chunks.len() * software_copy_loops as usize);
            for (idx, group) in chunks.iter().enumerate() {
                for _ in 0..software_copy_loops {
                    list.push((idx, group));
                }
            }
            list
        } else {
            // Collated: 1-2-3, 1-2-3...
            let mut list = Vec::with_capacity(chunks.len() * software_copy_loops as usize);
            for _ in 0..software_copy_loops {
                for (idx, group) in chunks.iter().enumerate() {
                    list.push((idx, group));
                }
            }
            list
        };

        let total_outputs = sheet_schedule.len();
        for (out_idx, (sheet_idx, page_group)) in sheet_schedule.into_iter().enumerate() {
            if let Some(flag) = &cancel_flag {
                if flag.load(Ordering::SeqCst) {
                    let _ = AbortDoc(hdc);
                    bail!("打印任务已被用户取消");
                }
            }

            on_progress(
                out_idx + 1,
                total_outputs,
                &format!(
                    "正在渲染并发送第 {} / {} 张...",
                    out_idx + 1,
                    total_outputs
                ),
            );

            let mut raw_pages = Vec::with_capacity(page_group.len());
            let mut page_rots = Vec::with_capacity(page_group.len());
            for &p_idx in page_group {
                let raw = doc_mgr.render_raw_page(&opts.doc_id, p_idx, render_dpi_x)?;
                if opts.settings.skip_blank_pages && is_visually_blank(&raw) {
                    skipped_blank_pages += 1;
                    continue;
                }
                let extra_rot = opts
                    .settings
                    .per_page_rotations
                    .get(&(p_idx + 1))
                    .copied()
                    .unwrap_or(0);
                raw_pages.push(raw);
                page_rots.push(extra_rot);
            }

            if raw_pages.is_empty() {
                continue;
            }

            let composed = compose_sheet_with_rotations(
                &raw_pages,
                &page_rots,
                &opts.settings,
                &hw_margins,
                render_dpi_x,
                render_dpi_y,
                Some((sheet_idx + 1, total_sheets)),
            );
            // Drop raw_pages immediately to keep memory minimal
            drop(raw_pages);

            // Match physical DC orientation if single page differs from DC orientation
            let sheet_img = if (composed.image.width() > composed.image.height())
                != (phys_w > phys_h)
            {
                image::imageops::rotate90(&composed.image)
            } else {
                composed.image
            };

            if StartPage(hdc) <= 0 {
                let _ = AbortDoc(hdc);
                bail!("打印机开始新页失败，可能已缺纸或脱机");
            }

            let bgra = rgba_to_bgra(&sheet_img);
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: sheet_img.width() as i32,
                    biHeight: -(sheet_img.height() as i32), // top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                bmiColors: [Default::default()],
            };

            // Map full physical paper coordinates into GDI printable origin (-off_x, -off_y)
            let res = StretchDIBits(
                hdc,
                -off_x,
                -off_y,
                phys_w,
                phys_h,
                0,
                0,
                sheet_img.width() as i32,
                sheet_img.height() as i32,
                Some(bgra.as_ptr() as *const _),
                &bmi,
                DIB_RGB_COLORS,
                SRCCOPY,
            );

            if res == 0 {
                let _ = EndPage(hdc);
                let _ = AbortDoc(hdc);
                bail!("向打印机传输图像数据失败");
            }

            if EndPage(hdc) <= 0 {
                let _ = AbortDoc(hdc);
                bail!("结束打印页失败，请检查打印机状态");
            }

            printed_sheets += 1;
        }

        if EndDoc(hdc) <= 0 {
            bail!("提交打印作业结束标志失败");
        }

        Ok(PrintOutcome {
            win32_job_id: job_id,
            printed_sheets,
            skipped_blank_pages,
        })
    }
}

fn rgba_to_bgra(img: &RgbaImage) -> Vec<u8> {
    let raw = img.as_raw();
    let mut out = vec![0u8; raw.len()];
    for (src, dst) in raw
        .as_chunks::<4>()
        .0
        .iter()
        .zip(out.as_chunks_mut::<4>().0.iter_mut())
    {
        dst[0] = src[2]; // B
        dst[1] = src[1]; // G
        dst[2] = src[0]; // R
        dst[3] = 255;
    }
    out
}

fn build_devmode(
    settings: &PrintSettings,
    is_landscape: bool,
    software_handles_copies: bool,
) -> Result<Vec<u8>> {
    let printer_w = to_wide_null(&settings.printer_name);

    unsafe {
        let mut hprinter = HANDLE::default();
        if OpenPrinterW(PCWSTR(printer_w.as_ptr()), &mut hprinter, None).is_err() {
            return Ok(Vec::new());
        }

        struct PrinterGuard(HANDLE);
        impl Drop for PrinterGuard {
            fn drop(&mut self) {
                unsafe {
                    let _ = ClosePrinter(self.0);
                }
            }
        }
        let _guard = PrinterGuard(hprinter);

        let needed = DocumentPropertiesW(
            HWND::default(),
            hprinter,
            PCWSTR(printer_w.as_ptr()),
            None,
            None,
            0,
        );
        if needed <= 0 {
            return Ok(Vec::new());
        }

        let mut buf = vec![0u8; needed as usize];
        let dm_ptr = buf.as_mut_ptr() as *mut DEVMODEW;
        let ret = DocumentPropertiesW(
            HWND::default(),
            hprinter,
            PCWSTR(printer_w.as_ptr()),
            Some(dm_ptr),
            None,
            DM_OUT_BUFFER.0,
        );
        if ret < 0 {
            return Ok(Vec::new());
        }

        {
            let dm = &mut *dm_ptr;
            dm.Anonymous1.Anonymous1.dmOrientation = if is_landscape {
                DMORIENT_LANDSCAPE as i16
            } else {
                DMORIENT_PORTRAIT as i16
            };
            dm.dmFields |= DM_ORIENTATION;

            if settings.paper_code > 0 {
                dm.Anonymous1.Anonymous1.dmPaperSize = settings.paper_code;
                dm.dmFields |= DM_PAPERSIZE;
            }

            // If software loops handle copies (virtual printer or uncollated), force driver dmCopies = 1
            // so copies are never multiplied twice!
            let driver_copies = if software_handles_copies {
                1
            } else {
                settings.copies.clamp(1, 999) as i16
            };
            dm.Anonymous1.Anonymous1.dmCopies = driver_copies;
            dm.dmFields |= DM_COPIES;

            dm.dmColor = match settings.color_mode {
                ColorMode::Color => DMCOLOR_COLOR,
                ColorMode::Grayscale | ColorMode::HighContrastBw => DMCOLOR_MONOCHROME,
            };
            dm.dmFields |= DM_COLOR;

            dm.dmDuplex = match settings.duplex {
                DuplexMode::Simplex => DMDUP_SIMPLEX,
                DuplexMode::LongEdge => DMDUP_VERTICAL,
                DuplexMode::ShortEdge => DMDUP_HORIZONTAL,
            };
            dm.dmFields |= DM_DUPLEX;
        }

        // Validate updated DEVMODE with the driver
        let _ = DocumentPropertiesW(
            HWND::default(),
            hprinter,
            PCWSTR(printer_w.as_ptr()),
            Some(dm_ptr),
            Some(dm_ptr as *const DEVMODEW),
            (DM_IN_BUFFER | DM_OUT_BUFFER).0,
        );

        Ok(buf)
    }
}
