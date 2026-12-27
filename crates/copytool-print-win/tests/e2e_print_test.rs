use copytool_convert::compose::{compose_sheet, is_visually_blank};
use copytool_convert::DocumentManager;
use copytool_core::{ColorMode, DuplexMode, MarginPreset, NUpMode, Orientation, PrintSettings, ScaleMode};
use copytool_print_win::{enumerate_printers, print_document_gdi, PrintJobOptions};
use image::{Rgba, RgbaImage};
use std::path::PathBuf;

fn pdfium_dirs() -> Vec<PathBuf> {
    vec![PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("assets")
        .join("pdfium")
        .join("bin")]
}

#[test]
fn test_enumerate_real_windows_printers() {
    let printers = enumerate_printers().expect("enumerate_printers should succeed on Windows");
    assert!(
        !printers.is_empty(),
        "Windows should report at least one printer (e.g. Microsoft Print to PDF)"
    );
    for p in &printers {
        assert!(!p.name.is_empty());
        assert!(!p.paper_sizes.is_empty());
        assert!(p.dpi_x >= 72 && p.dpi_y >= 72);
    }
}

#[test]
fn test_gbk_text_and_image_and_pdf_roundtrip_print_to_pdf() {
    let docs = DocumentManager::new(pdfium_dirs());
    assert!(
        docs.is_pdfium_available(),
        "pdfium.dll must be discovered in assets/pdfium/bin"
    );

    let temp_dir = std::env::temp_dir().join("copytool_e2e_test");
    let _ = std::fs::create_dir_all(&temp_dir);

    // 1. Create a real GBK-encoded Chinese text file (verifies anti-garbled encoding detection!)
    let gbk_path = temp_dir.join("chinese_gbk_test.txt");
    let sample_text = "CopyTool 智能打印端到端测试文档\r\n这是一段使用 GBK 编码保存的中文测试内容。\r\n验证自动识别编码与 Windows 字体渲染无乱码！\r\n1234567890 ABCDEFG";
    let (gbk_bytes, _, _) = encoding_rs::GBK.encode(sample_text);
    std::fs::write(&gbk_path, gbk_bytes).unwrap();

    let txt_info = docs.load_file(&gbk_path).expect("load GBK txt");
    assert_eq!(txt_info.page_count, 1);
    let txt_raw = docs
        .render_raw_page(&txt_info.id, 0, 150)
        .expect("render GBK txt page");
    assert!(!is_visually_blank(&txt_raw), "rendered Chinese text page must not be blank");

    // 2. Create a wide color PNG test image (verifies auto-landscape & grayscale composition)
    let img_path = temp_dir.join("wide_photo.png");
    let mut img = RgbaImage::from_pixel(640, 360, Rgba([245, 248, 255, 255]));
    for y in 60..300 {
        for x in 80..560 {
            img.put_pixel(x, y, Rgba([37, 99, 235, 255]));
        }
    }
    img.save(&img_path).unwrap();

    let img_info = docs.load_file(&img_path).expect("load PNG");
    let img_raw = docs.render_raw_page(&img_info.id, 0, 150).unwrap();

    let bw_settings = PrintSettings {
        color_mode: ColorMode::Grayscale,
        orientation: Orientation::Auto,
        scale_mode: ScaleMode::Fit,
        margin_preset: MarginPreset::Normal,
        ..Default::default()
    };
    let composed = compose_sheet(std::slice::from_ref(&img_raw), &bw_settings, &Default::default(), 150, 150);
    assert!(
        composed.placement.paper.is_landscape,
        "wide photo should auto-select landscape orientation"
    );
    // Verify grayscale conversion made R == G == B on every pixel
    for p in composed.image.pixels() {
        assert_eq!(p[0], p[1]);
        assert_eq!(p[1], p[2]);
    }

    // Verify 2-up composition works cleanly
    let nup_settings = PrintSettings {
        n_up: NUpMode::Two,
        color_mode: ColorMode::HighContrastBw,
        ..Default::default()
    };
    let nup_sheet = compose_sheet(&[img_raw.clone(), img_raw], &nup_settings, &Default::default(), 150, 150);
    assert!(!is_visually_blank(&nup_sheet.image));

    // 3. Real Win32 GDI print to Microsoft Print to PDF -> output file -> re-load with PDFium!
    let printers = enumerate_printers().unwrap();
    if let Some(pdf_printer) = printers
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case("Microsoft Print to PDF"))
    {
        let out_pdf = temp_dir.join("copytool_gdi_output.pdf");
        let _ = std::fs::remove_file(&out_pdf);

        let print_settings = PrintSettings {
            printer_name: pdf_printer.name.clone(),
            paper_code: 9,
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
            skip_blank_pages: true,
            extra_rotation_deg: 0,
            ..Default::default()
        };

        let opts = PrintJobOptions {
            doc_id: txt_info.id.clone(),
            job_name: "CopyTool E2E Test".to_string(),
            settings: print_settings,
            output_file: Some(out_pdf.clone()),
        };

        let mut progress_calls = 0usize;
        let outcome = print_document_gdi(&docs, &opts, None, |_, _, _| {
            progress_calls += 1;
        })
        .expect("GDI print to Microsoft Print to PDF should succeed");

        assert_eq!(outcome.printed_sheets, 1);
        assert!(progress_calls >= 1);
        assert!(out_pdf.exists(), "output PDF must exist on disk");
        let pdf_len = std::fs::metadata(&out_pdf).unwrap().len();
        assert!(pdf_len > 1000, "generated PDF should be non-trivial ({} bytes)", pdf_len);

        // Now load the generated PDF back via PDFium and render page 0!
        let pdf_info = docs.load_file(&out_pdf).expect("PDFium should parse generated PDF");
        assert_eq!(pdf_info.page_count, 1);
        let pdf_rendered = docs
            .render_raw_page(&pdf_info.id, 0, 150)
            .expect("PDFium should render page 0");
        assert!(!is_visually_blank(&pdf_rendered), "rendered PDF page must contain printed text");
    }

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_merge_id_card_two_up_and_calibration_test_page() {
    let docs = DocumentManager::new(pdfium_dirs());

    // 1. Test printer calibration sheet generation + thumbnail
    let tp = docs
        .load_test_page("Test Printer", 600, 600)
        .expect("generate calibration test page");
    assert_eq!(tp.page_count, 1);
    let thumb = docs
        .render_thumbnail_png(&tp.id)
        .expect("thumbnail PNG should be generated");
    assert!(thumb.len() > 200);

    // 2. Test merging 2 separate images (ID card front + back) into 1 multi-page document
    let front = RgbaImage::from_pixel(400, 250, Rgba([220, 235, 255, 255]));
    let back = RgbaImage::from_pixel(400, 250, Rgba([255, 235, 220, 255]));
    let doc1 = docs.load_clipboard_image(front).unwrap();
    let doc2 = docs.load_clipboard_image(back).unwrap();

    let merged = docs
        .merge_documents(&[doc1.id.clone(), doc2.id.clone()], "身份证正反面")
        .expect("merge 2 images should succeed");
    assert_eq!(merged.page_count, 2);

    // Verify merged document still renders cleanly even after removing the originals!
    docs.remove_doc(&doc1.id);
    docs.remove_doc(&doc2.id);

    let p0 = docs.render_raw_page_cached(&merged.id, 0, 120).unwrap();
    let p1 = docs.render_raw_page_cached(&merged.id, 1, 120).unwrap();
    assert_eq!(p0.dimensions(), (400, 250));
    assert_eq!(p1.dimensions(), (400, 250));

    let settings = PrintSettings {
        n_up: NUpMode::Two,
        orientation: Orientation::Portrait,
        ..Default::default()
    };
    let sheet = compose_sheet(&[(*p0).clone(), (*p1).clone()], &settings, &Default::default(), 150, 150);
    assert!(!sheet.placement.paper.is_landscape);
    assert!(!is_visually_blank(&sheet.image));
}

#[test]
fn test_advanced_settings_watermark_subset_reverse_and_enhancements() {
    use copytool_convert::compose::compose_sheet_with_meta;
    use copytool_core::{resolve_print_pages, PageSubset, PrintQuality};

    assert_eq!(
        resolve_print_pages("", 5, PageSubset::Odd, false).unwrap(),
        vec![0, 2, 4]
    );
    assert_eq!(
        resolve_print_pages("", 5, PageSubset::Even, true).unwrap(),
        vec![3, 1]
    );
    assert_eq!(PrintQuality::High.max_dpi(), 600);

    let blank_white = RgbaImage::from_pixel(400, 560, Rgba([255, 255, 255, 255]));
    let settings = PrintSettings {
        brightness: -10,
        contrast: 20,
        watermark_text: "内部资料".to_string(),
        watermark_opacity: 25,
        show_page_numbers: true,
        mirror_horizontal: true,
        ..Default::default()
    };
    let composed = compose_sheet_with_meta(
        &[blank_white],
        &settings,
        &Default::default(),
        120,
        120,
        Some((1, 3)),
    );
    assert!(
        !is_visually_blank(&composed.image),
        "watermark + page number overlay must be visible on sheet"
    );
}
