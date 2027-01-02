#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod hot_folder;
mod lan_transfer;
mod wechat_watch;

use base64::Engine;
use chrono::Utc;
use copytool_convert::compose::compose_sheet_with_rotations;
use copytool_convert::DocumentManager;
use copytool_core::{
    resolve_print_pages_filtered, AppConfig, ConfigStore, HistoryEntry, HistoryStore,
    LoadedDocumentInfo, PrintProgressEvent, PrintSettings, PrinterInfo, PrinterMarginsMm,
    SafetyGuard,
};
use copytool_print_win::{
    allow_uipi_drag_drop, enumerate_printers, force_window_foreground, is_context_menu_registered,
    is_launch_on_startup, is_running_as_admin, print_document_gdi, read_clipboard_files,
    register_context_menu, relaunch_as_admin, remove_window_dwm_frame_and_shadow,
    set_launch_on_startup, set_window_topmost, unregister_context_menu, PrintJobOptions,
};
use hot_folder::HotFolderWatcher;
use image::ImageEncoder;
use lan_transfer::{LanTransferServer, LanTransferStatus};
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, Size, State, WebviewUrl, WebviewWindowBuilder,
    WindowEvent,
};
use uuid::Uuid;
use wechat_watch::{
    detect_wechat_file_dirs, list_recent_wechat_files as scan_recent_wechat, WeChatFileEntry,
    WeChatStatus, WeChatWatcher,
};

struct AppState {
    docs: Arc<DocumentManager>,
    config_store: ConfigStore,
    config: Mutex<AppConfig>,
    history_store: HistoryStore,
    safety: Mutex<SafetyGuard>,
    printers_cache: Mutex<Vec<PrinterInfo>>,
    active_cancel: Mutex<Option<Arc<AtomicBool>>>,
    hot_folder: HotFolderWatcher,
    wechat_watcher: WeChatWatcher,
    lan_server: LanTransferServer,
    startup_files: Mutex<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DuplicateWarningDto {
    doc_id: String,
    file_name: String,
    seconds_ago: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LoadFilesResult {
    loaded: Vec<LoadedDocumentInfo>,
    errors: Vec<String>,
    duplicate_warnings: Vec<DuplicateWarningDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PreviewResponse {
    image_data_url: String,
    sheet_index: usize,
    total_sheets: usize,
    selected_page_count: usize,
    paper_width_mm: f32,
    paper_height_mm: f32,
    is_landscape: bool,
    margin_left_mm: f32,
    margin_top_mm: f32,
    margin_right_mm: f32,
    margin_bottom_mm: f32,
    crop_needed: bool,
    page_range_error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SystemCapabilities {
    pdfium_available: bool,
    context_menu_registered: bool,
    launch_on_startup: bool,
    is_admin: bool,
    app_version: String,
    config_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BallSyncPayload {
    status: String, // "idle" | "countdown" | "printing" | "done" | "wechat_alert"
    label: String,
    countdown_secs: Option<f32>,
    countdown_pct: Option<f32>,
    printer_name: String,
    wechat_watch_enabled: bool,
    auto_print_enabled: bool,
}

fn attach_thumbnail(docs: &DocumentManager, info: &mut LoadedDocumentInfo) {
    if let Some(png) = docs.render_thumbnail_png(&info.id) {
        let b64 = base64::engine::general_purpose::STANDARD.encode(png);
        info.thumbnail_data_url = Some(format!("data:image/png;base64,{}", b64));
    }
}

fn bring_main_window_to_front(app: &AppHandle, keep_topmost: bool) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_always_on_top(keep_topmost);
        let _ = win.set_focus();
        if let Ok(hwnd) = win.hwnd() {
            force_window_foreground(hwnd.0 as isize, keep_topmost);
        }
    }
}

/// Reliably shuts down CopyTool on Windows without hanging inside Win32 `WM_CLOSE` or
/// being kept alive by WebView2 secondary windows, PDFium, or loaded Win32 printer driver DLLs.
fn shutdown_app(app: AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        if let Some(flag) = state.active_cancel.lock().unwrap().as_ref() {
            flag.store(true, Ordering::SeqCst);
        }
        state.lan_server.stop();
        state.hot_folder.update(&app, false, None);
        state.wechat_watcher.update(&app, false, None);
    }

    for (_, win) in app.webview_windows() {
        let _ = win.hide();
    }

    std::thread::spawn(move || {
        app.exit(0);
        // Fallback hard exit in case WebView2 / third-party printer driver DLL keeps tao alive
        std::thread::sleep(std::time::Duration::from_millis(250));
        std::process::exit(0);
    });
}

fn ensure_floating_ball_window(app: &AppHandle, visible: bool) -> Result<bool, String> {
    if let Some(ball) = app.get_webview_window("ball") {
        if visible {
            let _ = ball.show();
            let _ = ball.set_always_on_top(true);
            if let Ok(hwnd) = ball.hwnd() {
                allow_uipi_drag_drop(hwnd.0 as isize);
                remove_window_dwm_frame_and_shadow(hwnd.0 as isize);
                set_window_topmost(hwnd.0 as isize, true);
            }
        } else {
            let _ = ball.hide();
        }
        return Ok(visible);
    }

    if !visible {
        return Ok(false);
    }

    // Compute default docking position near right-bottom edge of primary monitor
    let (pos_x, pos_y) = app
        .primary_monitor()
        .ok()
        .flatten()
        .map(|m| {
            let scale = m.scale_factor();
            let sw = m.size().width as f64 / scale;
            let sh = m.size().height as f64 / scale;
            ((sw - 144.0).max(80.0), (sh - 220.0).max(80.0))
        })
        .unwrap_or((1120.0, 560.0));

    let win = WebviewWindowBuilder::new(
        app,
        "ball",
        WebviewUrl::App("index.html?mode=ball".into()),
    )
    .title("CopyTool 悬浮球")
    .inner_size(120.0, 120.0)
    .position(pos_x, pos_y)
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .focused(false)
    .build()
    .map_err(|e| format!("创建桌面悬浮球失败: {}", e))?;

    if let Ok(hwnd) = win.hwnd() {
        allow_uipi_drag_drop(hwnd.0 as isize);
        remove_window_dwm_frame_and_shadow(hwnd.0 as isize);
        set_window_topmost(hwnd.0 as isize, true);
    }
    let _ = win.show();

    Ok(true)
}

#[tauri::command]
fn get_capabilities(state: State<'_, AppState>) -> SystemCapabilities {
    SystemCapabilities {
        pdfium_available: state.docs.is_pdfium_available(),
        context_menu_registered: is_context_menu_registered(),
        launch_on_startup: is_launch_on_startup(),
        is_admin: is_running_as_admin(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        config_dir: state.config_store.config_dir().to_string_lossy().into_owned(),
    }
}

#[tauri::command]
async fn relaunch_as_admin_cmd(app: AppHandle) -> Result<(), String> {
    if is_running_as_admin() {
        return Ok(());
    }
    let exe = std::env::current_exe().map_err(|e| format!("无法获取程序路径: {}", e))?;
    relaunch_as_admin(&exe, &["--no-auto-elevate".to_string()])
        .map_err(|e| e.to_string())?;
    // Exit current unelevated instance so single-instance hands over cleanly
    shutdown_app(app);
    Ok(())
}

#[tauri::command]
async fn list_printers(state: State<'_, AppState>) -> Result<Vec<PrinterInfo>, String> {
    let printers = tokio::task::spawn_blocking(enumerate_printers)
        .await
        .map_err(|e| format!("枚举打印机线程异常: {}", e))?
        .map_err(|e| e.to_string())?;
    *state.printers_cache.lock().unwrap() = printers.clone();
    Ok(printers)
}

#[tauri::command]
fn get_config(state: State<'_, AppState>) -> AppConfig {
    state.config.lock().unwrap().clone()
}

#[tauri::command]
async fn save_config(
    app: AppHandle,
    state: State<'_, AppState>,
    config: AppConfig,
) -> Result<(), String> {
    state
        .config_store
        .save(&config)
        .map_err(|e| format!("保存配置失败: {}", e))?;

    let prev = {
        let mut guard = state.config.lock().unwrap();
        let old = guard.clone();
        *guard = config.clone();
        old
    };

    if prev.hot_folder_enabled != config.hot_folder_enabled
        || prev.hot_folder_path != config.hot_folder_path
    {
        state.hot_folder.update(
            &app,
            config.hot_folder_enabled,
            config.hot_folder_path.as_deref(),
        );
    }

    if prev.wechat_watch_enabled != config.wechat_watch_enabled
        || prev.wechat_custom_dir != config.wechat_custom_dir
    {
        state.wechat_watcher.update(
            &app,
            config.wechat_watch_enabled,
            config.wechat_custom_dir.as_deref(),
        );
    }

    if prev.always_on_top != config.always_on_top {
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.set_always_on_top(config.always_on_top);
            if let Ok(hwnd) = win.hwnd() {
                set_window_topmost(hwnd.0 as isize, config.always_on_top);
            }
        }
    }

    if prev.floating_ball_enabled != config.floating_ball_enabled {
        let _ = ensure_floating_ball_window(&app, config.floating_ball_enabled);
    }

    Ok(())
}

#[tauri::command]
async fn reset_config(app: AppHandle, state: State<'_, AppState>) -> Result<AppConfig, String> {
    let fresh = AppConfig::default();
    save_config(app, state, fresh.clone()).await?;
    Ok(fresh)
}

#[tauri::command]
async fn set_always_on_top(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<bool, String> {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_always_on_top(enabled);
        if let Ok(hwnd) = win.hwnd() {
            if enabled {
                force_window_foreground(hwnd.0 as isize, true);
            } else {
                set_window_topmost(hwnd.0 as isize, false);
            }
        }
    }
    let mut cfg = state.config.lock().unwrap();
    cfg.always_on_top = enabled;
    let _ = state.config_store.save(&cfg);
    Ok(enabled)
}

#[tauri::command]
async fn set_floating_ball(
    app: AppHandle,
    state: State<'_, AppState>,
    visible: bool,
    hide_main: Option<bool>,
) -> Result<bool, String> {
    let actual = ensure_floating_ball_window(&app, visible)?;
    {
        let mut cfg = state.config.lock().unwrap();
        cfg.floating_ball_enabled = actual;
        let _ = state.config_store.save(&cfg);
    }
    if actual && hide_main.unwrap_or(false) {
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.hide();
        }
    }
    let _ = app.emit("floating-ball-changed", actual);
    Ok(actual)
}

#[tauri::command]
async fn open_main_from_ball(
    app: AppHandle,
    state: State<'_, AppState>,
    action: Option<String>,
) -> Result<(), String> {
    let keep_topmost = state.config.lock().unwrap().always_on_top;
    bring_main_window_to_front(&app, keep_topmost);
    if let Some(act) = action {
        let _ = app.emit("main-action", act);
    }
    Ok(())
}

#[tauri::command]
fn ball_trigger_files(app: AppHandle, paths: Vec<String>) {
    if !paths.is_empty() {
        let _ = app.emit("ball-incoming-files", paths);
    }
}

#[tauri::command]
fn ball_trigger_paste(app: AppHandle) {
    let _ = app.emit("main-action", "paste-clipboard");
}

#[tauri::command]
fn ball_trigger_cancel(app: AppHandle) {
    let _ = app.emit("main-action", "cancel-countdown");
}

#[tauri::command]
fn ball_sync_state(app: AppHandle, payload: BallSyncPayload) {
    let _ = app.emit("ball-state", payload);
}

#[tauri::command]
fn get_wechat_status(state: State<'_, AppState>) -> WeChatStatus {
    let cfg = state.config.lock().unwrap();
    let dirs = detect_wechat_file_dirs(cfg.wechat_custom_dir.as_deref())
        .into_iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    WeChatStatus {
        detected_dirs: dirs,
        watch_enabled: cfg.wechat_watch_enabled,
        auto_print: cfg.wechat_auto_print,
        custom_dir: cfg.wechat_custom_dir.clone(),
    }
}

#[tauri::command]
async fn list_recent_wechat_files(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> Result<Vec<WeChatFileEntry>, String> {
    let custom = state.config.lock().unwrap().wechat_custom_dir.clone();
    let max_items = limit.unwrap_or(20).clamp(1, 60);
    tokio::task::spawn_blocking(move || scan_recent_wechat(custom.as_deref(), max_items))
        .await
        .map_err(|e| format!("扫描微信文件失败: {}", e))
}

#[tauri::command]
async fn force_foreground(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let keep_topmost = state.config.lock().unwrap().always_on_top;
    bring_main_window_to_front(&app, keep_topmost);
    Ok(())
}

#[tauri::command]
fn get_pending_startup_files(state: State<'_, AppState>) -> Vec<String> {
    let mut guard = state.startup_files.lock().unwrap();
    std::mem::take(&mut *guard)
}

#[tauri::command]
async fn load_files(
    app: AppHandle,
    state: State<'_, AppState>,
    paths: Vec<String>,
    silent_background: Option<bool>,
) -> Result<LoadFilesResult, String> {
    let missing_paths: Vec<String> = paths
        .iter()
        .filter(|s| !Path::new(s).exists())
        .map(|s| {
            Path::new(s)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(s)
                .to_string()
        })
        .collect();
    let expanded = expand_paths(&paths);
    if expanded.is_empty() {
        let msg = if !missing_paths.is_empty() {
            format!("原文件已不存在或已被移动: {}", missing_paths[0])
        } else {
            "拖入的文件或文件夹中没有可打印的支持格式".to_string()
        };
        return Ok(LoadFilesResult {
            loaded: Vec::new(),
            errors: vec![msg],
            duplicate_warnings: Vec::new(),
        });
    }

    let docs = Arc::clone(&state.docs);
    let (loaded, errors) = tokio::task::spawn_blocking(move || {
        let mut loaded = Vec::new();
        let mut errors = Vec::new();
        for p in expanded {
            match docs.load_file(&p) {
                Ok(mut info) => {
                    attach_thumbnail(&docs, &mut info);
                    loaded.push(info);
                }
                Err(e) => errors.push(format!(
                    "{}: {}",
                    p.file_name().and_then(|s| s.to_str()).unwrap_or("文件"),
                    e
                )),
            }
        }
        (loaded, errors)
    })
    .await
    .map_err(|e| format!("解析文件任务中断: {}", e))?;

    let (dup_window, force_fg, keep_topmost) = {
        let cfg = state.config.lock().unwrap();
        (
            cfg.duplicate_guard_secs,
            cfg.force_foreground_on_incoming,
            cfg.always_on_top,
        )
    };

    if !loaded.is_empty() && force_fg && !silent_background.unwrap_or(false) {
        bring_main_window_to_front(&app, keep_topmost);
    }

    let mut duplicate_warnings = Vec::new();
    if dup_window > 0 {
        let mut guard = state.safety.lock().unwrap();
        for doc in &loaded {
            let chk = guard.check_duplicate(&doc.sha256, dup_window);
            if chk.is_duplicate {
                duplicate_warnings.push(DuplicateWarningDto {
                    doc_id: doc.id.clone(),
                    file_name: doc.file_name.clone(),
                    seconds_ago: chk.seconds_since_last.unwrap_or(0),
                });
            }
        }
    }

    Ok(LoadFilesResult {
        loaded,
        errors,
        duplicate_warnings,
    })
}

#[tauri::command]
async fn paste_clipboard(state: State<'_, AppState>) -> Result<LoadFilesResult, String> {
    let docs = Arc::clone(&state.docs);
    let (loaded, errors) =
        tokio::task::spawn_blocking(move || -> anyhow::Result<(Vec<LoadedDocumentInfo>, Vec<String>)> {
            // 1. Highest priority: Windows CF_HDROP copied files (e.g. Right-click -> Copy in WeChat PC or Explorer!)
            let copied_files = read_clipboard_files();
            if !copied_files.is_empty() {
                let expanded = expand_paths(
                    &copied_files
                        .into_iter()
                        .map(|p| p.to_string_lossy().into_owned())
                        .collect::<Vec<_>>(),
                );
                let mut ok_docs = Vec::new();
                let mut errs = Vec::new();
                for p in expanded {
                    match docs.load_file(&p) {
                        Ok(mut info) => {
                            attach_thumbnail(&docs, &mut info);
                            ok_docs.push(info);
                        }
                        Err(e) => errs.push(format!(
                            "{}: {}",
                            p.file_name().and_then(|s| s.to_str()).unwrap_or("文件"),
                            e
                        )),
                    }
                }
                if !ok_docs.is_empty() || !errs.is_empty() {
                    return Ok((ok_docs, errs));
                }
            }

            let mut clipboard = arboard::Clipboard::new()
                .map_err(|e| anyhow::anyhow!("无法读取系统剪贴板: {}", e))?;

            // 2. Clipboard screenshot image (e.g. WeChat Alt+A screenshot or copied image)
            let mut single = if let Ok(img) = clipboard.get_image() {
                let rgba = image::RgbaImage::from_raw(
                    img.width as u32,
                    img.height as u32,
                    img.bytes.into_owned(),
                )
                .ok_or_else(|| anyhow::anyhow!("剪贴板图片格式异常"))?;
                docs.load_clipboard_image(rgba)?
            } else if let Ok(text) = clipboard.get_text() {
                let trimmed = text.trim().trim_matches('"');
                if !trimmed.is_empty() && !trimmed.contains('\n') {
                    let candidate = Path::new(trimmed);
                    if candidate.exists() && candidate.is_file() {
                        docs.load_file(candidate)?
                    } else {
                        docs.load_clipboard_text(&text)?
                    }
                } else if !text.trim().is_empty() {
                    docs.load_clipboard_text(&text)?
                } else {
                    anyhow::bail!("剪贴板为空，可在微信中右键复制文件/图片或截图后再粘贴");
                }
            } else {
                anyhow::bail!("剪贴板为空，可在微信中右键复制文件/图片或截图后再粘贴");
            };

            attach_thumbnail(&docs, &mut single);
            Ok((vec![single], Vec::new()))
        })
        .await
        .map_err(|e| format!("剪贴板任务失败: {}", e))?
        .map_err(|e| e.to_string())?;

    Ok(LoadFilesResult {
        loaded,
        errors,
        duplicate_warnings: Vec::new(),
    })
}

#[tauri::command]
async fn merge_documents(
    state: State<'_, AppState>,
    doc_ids: Vec<String>,
    title: String,
) -> Result<LoadedDocumentInfo, String> {
    let docs = Arc::clone(&state.docs);
    tokio::task::spawn_blocking(move || -> anyhow::Result<LoadedDocumentInfo> {
        let mut merged = docs.merge_documents(&doc_ids, &title)?;
        attach_thumbnail(&docs, &mut merged);
        Ok(merged)
    })
    .await
    .map_err(|e| format!("合并文档线程异常: {}", e))?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn load_test_page(
    state: State<'_, AppState>,
    printer_name: String,
) -> Result<LoadedDocumentInfo, String> {
    let (dpi_x, dpi_y) = {
        let cache = state.printers_cache.lock().unwrap();
        cache
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(&printer_name))
            .map(|p| (p.dpi_x, p.dpi_y))
            .unwrap_or((300, 300))
    };

    let docs = Arc::clone(&state.docs);
    tokio::task::spawn_blocking(move || -> anyhow::Result<LoadedDocumentInfo> {
        let mut info = docs.load_test_page(&printer_name, dpi_x, dpi_y)?;
        attach_thumbnail(&docs, &mut info);
        Ok(info)
    })
    .await
    .map_err(|e| format!("生成测试页失败: {}", e))?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_page_thumbnails(
    state: State<'_, AppState>,
    doc_id: String,
    max_pages: Option<usize>,
) -> Result<Vec<String>, String> {
    let docs = Arc::clone(&state.docs);
    let cap = max_pages.unwrap_or(60).clamp(1, 120);
    tokio::task::spawn_blocking(move || -> anyhow::Result<Vec<String>> {
        let info = docs
            .get_info(&doc_id)
            .ok_or_else(|| anyhow::anyhow!("文档不存在"))?;
        let count = info.page_count.min(cap);
        let mut out = Vec::with_capacity(count);
        for idx in 0..count {
            if let Some(png) = docs.render_page_thumbnail_png(&doc_id, idx) {
                let b64 = base64::engine::general_purpose::STANDARD.encode(png);
                out.push(format!("data:image/png;base64,{}", b64));
            } else {
                out.push(String::new());
            }
        }
        Ok(out)
    })
    .await
    .map_err(|e| format!("缩略图渲染异常: {}", e))?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn start_lan_transfer(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<LanTransferStatus, String> {
    state.lan_server.start(app).await
}

#[tauri::command]
fn stop_lan_transfer(state: State<'_, AppState>) -> LanTransferStatus {
    state.lan_server.stop()
}

#[tauri::command]
fn get_lan_transfer_status(state: State<'_, AppState>) -> LanTransferStatus {
    state.lan_server.status()
}

#[tauri::command]
fn remove_document(state: State<'_, AppState>, doc_id: String) {
    state.docs.remove_doc(&doc_id);
}

#[tauri::command]
fn clear_documents(state: State<'_, AppState>) {
    state.docs.clear_all();
}

#[tauri::command]
async fn render_preview(
    state: State<'_, AppState>,
    doc_id: String,
    sheet_index: usize,
    settings: PrintSettings,
) -> Result<PreviewResponse, String> {
    let docs = Arc::clone(&state.docs);
    let preview_dpi = state.config.lock().unwrap().preview_dpi.clamp(72, 200);
    let hw_margins = {
        let cache = state.printers_cache.lock().unwrap();
        cache
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(&settings.printer_name))
            .map(|p| p.hardware_margins_mm.clone())
            .unwrap_or_else(PrinterMarginsMm::default)
    };

    tokio::task::spawn_blocking(move || -> anyhow::Result<PreviewResponse> {
        let doc_info = docs
            .get_info(&doc_id)
            .ok_or_else(|| anyhow::anyhow!("文档不存在"))?;

        let (selected_pages, page_range_error) = match resolve_print_pages_filtered(
            &settings.page_range,
            doc_info.page_count,
            settings.page_subset,
            settings.reverse_order,
            &settings.excluded_pages,
        ) {
            Ok(pages) if pages.is_empty() => (
                (0..doc_info.page_count).collect(),
                Some("当前选页或奇偶页筛选后无剩余可打印页面".to_string()),
            ),
            Ok(pages) => (pages, None),
            Err(err) => ((0..doc_info.page_count).collect(), Some(err)),
        };

        if selected_pages.is_empty() {
            anyhow::bail!("没有可预览的页面");
        }

        let per_sheet = settings.n_up.per_sheet();
        let chunks: Vec<Vec<usize>> = selected_pages
            .chunks(per_sheet)
            .map(|c| c.to_vec())
            .collect();

        let total_sheets = chunks.len();
        let clamped_idx = sheet_index.min(total_sheets.saturating_sub(1));
        let page_group = &chunks[clamped_idx];

        let mut raw_pages = Vec::with_capacity(page_group.len());
        let mut page_rots = Vec::with_capacity(page_group.len());
        for &p_idx in page_group {
            let cached = docs.render_raw_page_cached(&doc_id, p_idx, preview_dpi)?;
            raw_pages.push((*cached).clone());
            let extra_rot = settings
                .per_page_rotations
                .get(&(p_idx + 1))
                .copied()
                .unwrap_or(0);
            page_rots.push(extra_rot);
        }

        let composed = compose_sheet_with_rotations(
            &raw_pages,
            &page_rots,
            &settings,
            &hw_margins,
            preview_dpi,
            preview_dpi,
            Some((clamped_idx + 1, total_sheets)),
        );

        let mut png_bytes = Vec::new();
        {
            let encoder = image::codecs::png::PngEncoder::new_with_quality(
                Cursor::new(&mut png_bytes),
                image::codecs::png::CompressionType::Fast,
                image::codecs::png::FilterType::Sub,
            );
            encoder.write_image(
                composed.image.as_raw(),
                composed.image.width(),
                composed.image.height(),
                image::ExtendedColorType::Rgba8,
            )?;
        }

        let b64 = base64::engine::general_purpose::STANDARD.encode(&png_bytes);
        let p = composed.placement;

        Ok(PreviewResponse {
            image_data_url: format!("data:image/png;base64,{}", b64),
            sheet_index: clamped_idx,
            total_sheets,
            selected_page_count: selected_pages.len(),
            paper_width_mm: p.paper.width_mm,
            paper_height_mm: p.paper.height_mm,
            is_landscape: p.paper.is_landscape,
            margin_left_mm: p.paper.margin_left_mm,
            margin_top_mm: p.paper.margin_top_mm,
            margin_right_mm: p.paper.margin_right_mm,
            margin_bottom_mm: p.paper.margin_bottom_mm,
            crop_needed: p.crop_needed,
            page_range_error,
        })
    })
    .await
    .map_err(|e| format!("预览渲染线程异常: {}", e))?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn print_document(
    app: AppHandle,
    state: State<'_, AppState>,
    doc_id: String,
    settings: PrintSettings,
) -> Result<HistoryEntry, String> {
    let doc_info = state
        .docs
        .get_info(&doc_id)
        .ok_or_else(|| "文档不存在或已被移除".to_string())?;

    let job_uuid = Uuid::new_v4().to_string();
    let cancel_flag = Arc::new(AtomicBool::new(false));
    {
        let mut guard = state.active_cancel.lock().unwrap();
        *guard = Some(Arc::clone(&cancel_flag));
    }

    let docs = Arc::clone(&state.docs);
    let opts = PrintJobOptions {
        doc_id: doc_id.clone(),
        job_name: format!("CopyTool - {}", doc_info.file_name),
        settings: settings.clone(),
        output_file: None,
    };
    let app_clone = app.clone();
    let job_id_clone = job_uuid.clone();
    let file_name_clone = doc_info.file_name.clone();
    let doc_id_clone = doc_id.clone();

    let result = tokio::task::spawn_blocking(move || {
        print_document_gdi(
            &docs,
            &opts,
            Some(cancel_flag),
            |current_page, total_pages, msg| {
                let _ = app_clone.emit(
                    "print-progress",
                    PrintProgressEvent {
                        job_id: job_id_clone.clone(),
                        doc_id: doc_id_clone.clone(),
                        file_name: file_name_clone.clone(),
                        current_page,
                        total_pages,
                        stage: "printing".to_string(),
                        message: msg.to_string(),
                        finished: false,
                        error: None,
                    },
                );
            },
        )
    })
    .await
    .map_err(|e| format!("打印线程异常: {}", e))?;

    {
        let mut guard = state.active_cancel.lock().unwrap();
        *guard = None;
    }

    match result {
        Ok(outcome) => {
            state
                .safety
                .lock()
                .unwrap()
                .record_print(doc_info.sha256.clone());

            let entry = HistoryEntry {
                id: job_uuid.clone(),
                file_name: doc_info.file_name.clone(),
                source_path: doc_info.source_path.to_string_lossy().into_owned(),
                sha256: doc_info.sha256.clone(),
                printer_name: settings.printer_name.clone(),
                page_count: outcome.printed_sheets.max(1),
                copies: settings.copies,
                color_mode: settings.color_mode,
                duplex: settings.duplex,
                n_up: settings.n_up,
                status: "completed".to_string(),
                error_message: None,
                printed_at: Utc::now(),
            };
            let _ = state.history_store.push(entry.clone());

            let _ = app.emit(
                "print-progress",
                PrintProgressEvent {
                    job_id: job_uuid,
                    doc_id,
                    file_name: doc_info.file_name,
                    current_page: outcome.printed_sheets,
                    total_pages: outcome.printed_sheets,
                    stage: "completed".to_string(),
                    message: "已成功发送至打印机".to_string(),
                    finished: true,
                    error: None,
                },
            );

            Ok(entry)
        }
        Err(err) => {
            let err_msg = err.to_string();
            let entry = HistoryEntry {
                id: job_uuid.clone(),
                file_name: doc_info.file_name.clone(),
                source_path: doc_info.source_path.to_string_lossy().into_owned(),
                sha256: doc_info.sha256.clone(),
                printer_name: settings.printer_name.clone(),
                page_count: doc_info.page_count,
                copies: settings.copies,
                color_mode: settings.color_mode,
                duplex: settings.duplex,
                n_up: settings.n_up,
                status: "failed".to_string(),
                error_message: Some(err_msg.clone()),
                printed_at: Utc::now(),
            };
            let _ = state.history_store.push(entry);

            let _ = app.emit(
                "print-progress",
                PrintProgressEvent {
                    job_id: job_uuid,
                    doc_id,
                    file_name: doc_info.file_name,
                    current_page: 0,
                    total_pages: doc_info.page_count,
                    stage: "failed".to_string(),
                    message: err_msg.clone(),
                    finished: true,
                    error: Some(err_msg.clone()),
                },
            );

            Err(err_msg)
        }
    }
}

#[tauri::command]
fn cancel_active_print(state: State<'_, AppState>) {
    if let Some(flag) = state.active_cancel.lock().unwrap().as_ref() {
        flag.store(true, Ordering::SeqCst);
    }
}

#[tauri::command]
fn get_history(state: State<'_, AppState>) -> Vec<HistoryEntry> {
    state.history_store.load()
}

#[tauri::command]
fn clear_history(state: State<'_, AppState>) -> Result<(), String> {
    state
        .history_store
        .clear()
        .map_err(|e| format!("清空历史失败: {}", e))
}

#[tauri::command]
fn set_context_menu(enabled: bool) -> Result<bool, String> {
    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        register_context_menu(&exe).map_err(|e| e.to_string())?;
    } else {
        unregister_context_menu().map_err(|e| e.to_string())?;
    }
    Ok(is_context_menu_registered())
}

#[tauri::command]
fn toggle_launch_on_startup(enabled: bool) -> Result<bool, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    set_launch_on_startup(&exe, enabled).map_err(|e| e.to_string())?;
    Ok(is_launch_on_startup())
}

#[tauri::command]
fn open_config_dir(state: State<'_, AppState>) -> Result<(), String> {
    let dir = state.config_store.config_dir();
    let _ = std::fs::create_dir_all(&dir);
    Command::new("explorer.exe")
        .arg(&dir)
        .spawn()
        .map_err(|e| format!("无法打开配置目录: {}", e))?;
    Ok(())
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") {
        return Err("仅允许打开安全的 https:// 链接".to_string());
    }
    Command::new("explorer.exe")
        .arg(trimmed)
        .spawn()
        .map_err(|e| format!("无法打开链接: {}", e))?;
    Ok(())
}

#[tauri::command]
async fn set_mini_mode(
    app: AppHandle,
    state: State<'_, AppState>,
    mini: bool,
    always_on_top: bool,
) -> Result<(), String> {
    let Some(win) = app.get_webview_window("main") else {
        return Ok(());
    };
    let main_topmost = state.config.lock().unwrap().always_on_top;
    if mini {
        let _ = win.unmaximize();
        let _ = win.set_min_size(Some(Size::Logical(LogicalSize::new(360.0, 420.0))));
        let _ = win.set_max_size(Some(Size::Logical(LogicalSize::new(520.0, 720.0))));
        let _ = win.set_size(Size::Logical(LogicalSize::new(380.0, 460.0)));
        let pin = always_on_top || main_topmost;
        let _ = win.set_always_on_top(pin);
        if let Ok(hwnd) = win.hwnd() {
            set_window_topmost(hwnd.0 as isize, pin);
        }
    } else {
        let _ = win.set_max_size(None::<Size>);
        let _ = win.set_min_size(Some(Size::Logical(LogicalSize::new(960.0, 640.0))));
        let _ = win.set_always_on_top(main_topmost);
        if let Ok(hwnd) = win.hwnd() {
            set_window_topmost(hwnd.0 as isize, main_topmost);
        }
        let _ = win.set_size(Size::Logical(LogicalSize::new(1180.0, 770.0)));
        let _ = win.center();
    }
    Ok(())
}

fn expand_paths(raw: &[String]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for s in raw {
        let p = PathBuf::from(s);
        if p.is_file() {
            out.push(p);
        } else if p.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&p) {
                for entry in entries.flatten() {
                    let child = entry.path();
                    if child.is_file() {
                        let ext = child
                            .extension()
                            .and_then(|e| e.to_str())
                            .map(|e| e.to_ascii_lowercase())
                            .unwrap_or_default();
                        if DocumentManager::is_supported_extension(&ext) {
                            out.push(child);
                        }
                    }
                }
            }
        }
    }
    out
}

fn collect_pdfium_search_dirs(app: &AppHandle) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(res_dir) = app.path().resource_dir() {
        dirs.push(res_dir.clone());
        dirs.push(res_dir.join("pdfium"));
        dirs.push(res_dir.join("pdfium").join("bin"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            dirs.push(parent.to_path_buf());
            dirs.push(parent.join("resources"));
            dirs.push(parent.join("pdfium").join("bin"));
        }
    }
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    dirs.push(
        manifest_dir
            .join("..")
            .join("..")
            .join("assets")
            .join("pdfium")
            .join("bin"),
    );
    dirs
}

fn extract_cli_file_args(args: &[String]) -> Vec<String> {
    args.iter()
        .skip(1)
        .filter(|a| !a.starts_with('-'))
        .filter(|a| Path::new(a).exists())
        .cloned()
        .collect()
}

fn main() {
    let raw_args: Vec<String> = std::env::args().collect();
    let skip_auto_elevate = raw_args.iter().any(|a| a == "--no-auto-elevate");
    let safe_mode_cli = raw_args.iter().any(|a| a == "--safe-mode");
    let initial_cli_files = extract_cli_file_args(&raw_args);
    let pre_cfg = ConfigStore::default_store().load();

    // Prevent WebView2 from routing Tauri's local `http://ipc.localhost` / `http://tauri.localhost`
    // requests through a Windows system HTTP proxy (e.g. Clash/VPN), which otherwise causes a ~20s
    // startup stall before Tauri falls back to postMessage IPC.
    // Also honor `--safe-mode` or `hardware_gpu_disabled` to bypass broken Windows GPU drivers.
    let mut wv_args =
        std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").unwrap_or_default();
    if !wv_args.contains("--no-proxy-server") {
        wv_args = if wv_args.trim().is_empty() {
            "--no-proxy-server".to_string()
        } else {
            format!("{} --no-proxy-server", wv_args.trim())
        };
    }
    if (safe_mode_cli || pre_cfg.hardware_gpu_disabled) && !wv_args.contains("--disable-gpu") {
        wv_args = format!(
            "{} --disable-gpu --disable-gpu-compositing",
            wv_args.trim()
        );
    }
    // Safety: Called single-threaded at process startup before spawning any worker threads.
    unsafe {
        std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", wv_args);
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,copytool=debug".into()),
        )
        .init();

    // If user enabled "启动时自动请求管理员权限", elevate once before launching Tauri
    if !skip_auto_elevate && !is_running_as_admin() && pre_cfg.request_admin_on_startup {
        if let Ok(exe) = std::env::current_exe() {
            let mut forward_args = vec!["--no-auto-elevate".to_string()];
            if safe_mode_cli {
                forward_args.push("--safe-mode".to_string());
            }
            forward_args.extend(initial_cli_files.iter().cloned());
            if relaunch_as_admin(&exe, &forward_args).is_ok() {
                return;
            }
        }
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            let files = extract_cli_file_args(&argv);
            let keep_topmost = app
                .try_state::<AppState>()
                .map(|s| s.config.lock().unwrap().always_on_top)
                .unwrap_or(false);
            bring_main_window_to_front(app, keep_topmost);
            if !files.is_empty() {
                let _ = app.emit("incoming-files", files);
            }
        }))
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let close_to_tray = window
                        .app_handle()
                        .try_state::<AppState>()
                        .map(|s| s.config.lock().unwrap().close_to_tray)
                        .unwrap_or(true);
                    if close_to_tray {
                        let _ = window.hide();
                    } else {
                        shutdown_app(window.app_handle().clone());
                    }
                }
            }
        })
        .setup(move |app| {
            let handle = app.handle().clone();
            let search_dirs = collect_pdfium_search_dirs(&handle);
            let docs = Arc::new(DocumentManager::new(search_dirs));
            let config_store = ConfigStore::default_store();
            let config = config_store.load();
            let initial_topmost = config.always_on_top;
            let initial_ball = config.floating_ball_enabled;
            let history_store = HistoryStore::default_store();
            let hot_folder = HotFolderWatcher::new();
            hot_folder.update(
                &handle,
                config.hot_folder_enabled,
                config.hot_folder_path.as_deref(),
            );
            let wechat_watcher = WeChatWatcher::new();
            wechat_watcher.update(
                &handle,
                config.wechat_watch_enabled,
                config.wechat_custom_dir.as_deref(),
            );

            app.manage(AppState {
                docs,
                config_store,
                config: Mutex::new(config),
                history_store,
                safety: Mutex::new(SafetyGuard::new()),
                printers_cache: Mutex::new(Vec::new()),
                active_cancel: Mutex::new(None),
                hot_folder,
                wechat_watcher,
                lan_server: LanTransferServer::new(),
                startup_files: Mutex::new(initial_cli_files.clone()),
            });

            if let Some(win) = app.get_webview_window("main") {
                if let Ok(hwnd) = win.hwnd() {
                    allow_uipi_drag_drop(hwnd.0 as isize);
                    if initial_topmost {
                        let _ = win.set_always_on_top(true);
                        set_window_topmost(hwnd.0 as isize, true);
                    }
                }
            }

            if initial_ball {
                let _ = ensure_floating_ball_window(&handle, true);
            }

            let show_item =
                MenuItem::with_id(app, "show", "弹出主窗口（强制前台）", true, None::<&str>)?;
            let ball_item =
                MenuItem::with_id(app, "toggle_ball", "显示/隐藏桌面悬浮球", true, None::<&str>)?;
            let pin_item =
                MenuItem::with_id(app, "toggle_pin", "切换主窗口强制前台置顶", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "彻底退出 CopyTool", true, None::<&str>)?;
            let tray_menu = Menu::with_items(app, &[&show_item, &ball_item, &pin_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&tray_menu)
                .tooltip("CopyTool · 微信/文件拖入即打")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        let keep_topmost = app
                            .try_state::<AppState>()
                            .map(|s| s.config.lock().unwrap().always_on_top)
                            .unwrap_or(false);
                        bring_main_window_to_front(app, keep_topmost);
                    }
                    "toggle_ball" => {
                        if let Some(state) = app.try_state::<AppState>() {
                            let next = {
                                let mut cfg = state.config.lock().unwrap();
                                cfg.floating_ball_enabled = !cfg.floating_ball_enabled;
                                let _ = state.config_store.save(&cfg);
                                cfg.floating_ball_enabled
                            };
                            let app_clone = app.clone();
                            tauri::async_runtime::spawn(async move {
                                let _ = ensure_floating_ball_window(&app_clone, next);
                                let _ = app_clone.emit("floating-ball-changed", next);
                            });
                        }
                    }
                    "toggle_pin" => {
                        if let Some(state) = app.try_state::<AppState>() {
                            let next = {
                                let mut cfg = state.config.lock().unwrap();
                                cfg.always_on_top = !cfg.always_on_top;
                                let _ = state.config_store.save(&cfg);
                                cfg.always_on_top
                            };
                            bring_main_window_to_front(app, next);
                            let _ = app.emit("always-on-top-changed", next);
                        }
                    }
                    "quit" => {
                        shutdown_app(app.clone());
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        let keep_topmost = app
                            .try_state::<AppState>()
                            .map(|s| s.config.lock().unwrap().always_on_top)
                            .unwrap_or(false);
                        bring_main_window_to_front(app, keep_topmost);
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _ = tray_builder.build(app);

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_capabilities,
            list_printers,
            get_config,
            save_config,
            reset_config,
            set_always_on_top,
            set_floating_ball,
            open_main_from_ball,
            ball_trigger_files,
            ball_trigger_paste,
            ball_trigger_cancel,
            ball_sync_state,
            get_wechat_status,
            list_recent_wechat_files,
            force_foreground,
            get_pending_startup_files,
            load_files,
            paste_clipboard,
            merge_documents,
            load_test_page,
            remove_document,
            clear_documents,
            get_page_thumbnails,
            start_lan_transfer,
            stop_lan_transfer,
            get_lan_transfer_status,
            render_preview,
            print_document,
            cancel_active_print,
            get_history,
            clear_history,
            set_context_menu,
            toggle_launch_on_startup,
            relaunch_as_admin_cmd,
            open_config_dir,
            open_external_url,
            set_mini_mode,
        ])
        .run(tauri::generate_context!())
        .expect("error while running CopyTool");
}
