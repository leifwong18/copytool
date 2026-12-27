use chrono::{DateTime, Utc};
use copytool_convert::DocumentManager;
use copytool_print_win::read_wechat_registry_path;
use directories::UserDirs;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeChatFileEntry {
    pub path: String,
    pub file_name: String,
    pub ext: String,
    pub size_bytes: u64,
    pub modified_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeChatStatus {
    pub detected_dirs: Vec<String>,
    pub watch_enabled: bool,
    pub auto_print: bool,
    pub custom_dir: Option<String>,
}

/// Automatically discovers WeChat PC 3.x (`WeChat Files\...\FileStorage\File`)
/// and WeChat PC 4.0 (`xwechat_files\...\msg\file`) received-file directories.
pub fn detect_wechat_file_dirs(custom_dir: Option<&str>) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();

    if let Some(custom) = custom_dir.map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(custom);
        if p.exists() && p.is_dir() {
            let expanded = resolve_wechat_root(&p);
            if !expanded.is_empty() {
                return expanded;
            }
            return vec![p];
        }
    }

    if let Some(reg_path) = read_wechat_registry_path() {
        roots.push(reg_path.clone());
        roots.push(reg_path.join("WeChat Files"));
        roots.push(reg_path.join("xwechat_files"));
    }

    if let Some(ud) = UserDirs::new() {
        if let Some(docs) = ud.document_dir() {
            roots.push(docs.join("xwechat_files"));
            roots.push(docs.join("WeChat Files"));
        }
        let home_docs = ud.home_dir().join("Documents");
        roots.push(home_docs.join("xwechat_files"));
        roots.push(home_docs.join("WeChat Files"));
    }

    // Common non-C drive locations people move WeChat Files to
    for drive in ["D:\\", "E:\\"] {
        roots.push(PathBuf::from(drive).join("xwechat_files"));
        roots.push(PathBuf::from(drive).join("WeChat Files"));
    }

    let mut found: Vec<PathBuf> = Vec::new();
    for root in roots {
        if !root.exists() || !root.is_dir() {
            continue;
        }
        for dir in resolve_wechat_root(&root) {
            if !found.iter().any(|x| x.eq_ignore_ascii_case(&dir)) {
                found.push(dir);
            }
        }
    }
    found
}

fn resolve_wechat_root(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();

    // Direct match: user pointed straight to an account folder or file folder
    let direct_v4 = root.join("msg").join("file");
    if direct_v4.is_dir() {
        out.push(direct_v4);
    }
    let direct_v3 = root.join("FileStorage").join("File");
    if direct_v3.is_dir() {
        out.push(direct_v3);
    }

    // Standard root: contains one or more wxid_* account subfolders
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let sub = entry.path();
            if !sub.is_dir() {
                continue;
            }
            let name = sub
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            if name == "all_users" || name == "all users" || name == "backup" || name == "applet" {
                continue;
            }
            let v4 = sub.join("msg").join("file");
            if v4.is_dir() {
                out.push(v4);
            }
            let v3 = sub.join("FileStorage").join("File");
            if v3.is_dir() {
                out.push(v3);
            }
        }
    }

    out
}

trait PathEqIgnoreCase {
    fn eq_ignore_ascii_case(&self, other: &Path) -> bool;
}

impl PathEqIgnoreCase for PathBuf {
    fn eq_ignore_ascii_case(&self, other: &Path) -> bool {
        self.to_string_lossy()
            .eq_ignore_ascii_case(&other.to_string_lossy())
    }
}

/// Scans detected WeChat file directories recursively (up to depth 3) and returns the newest printable files.
pub fn list_recent_wechat_files(custom_dir: Option<&str>, limit: usize) -> Vec<WeChatFileEntry> {
    let dirs = detect_wechat_file_dirs(custom_dir);
    let mut collected: Vec<(SystemTime, WeChatFileEntry)> = Vec::new();

    for dir in dirs {
        scan_dir_recursive(&dir, 0, 3, &mut collected);
    }

    collected.sort_by_key(|a| std::cmp::Reverse(a.0));
    collected
        .into_iter()
        .take(limit)
        .map(|(_, entry)| entry)
        .collect()
}

fn scan_dir_recursive(
    dir: &Path,
    depth: usize,
    max_depth: usize,
    out: &mut Vec<(SystemTime, WeChatFileEntry)>,
) {
    if depth > max_depth {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_dir_recursive(&path, depth + 1, max_depth, out);
        } else if path.is_file() && is_printable_wechat_file(&path) {
            if let Ok(meta) = entry.metadata() {
                let len = meta.len();
                // Ignore empty 0-byte placeholders or massive non-document blobs (>80 MB)
                if len == 0 || len > 80 * 1024 * 1024 {
                    continue;
                }
                let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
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
                out.push((
                    modified,
                    WeChatFileEntry {
                        path: path.to_string_lossy().into_owned(),
                        file_name,
                        ext,
                        size_bytes: len,
                        modified_at: DateTime::<Utc>::from(modified),
                    },
                ));
            }
        }
    }
}

pub fn is_printable_wechat_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
        return false;
    };
    if name.starts_with("~$") || name.starts_with('.') || name.ends_with(".tmp") {
        return false;
    }
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    DocumentManager::is_supported_extension(&ext)
}

pub struct WeChatWatcher {
    watcher: Mutex<Option<RecommendedWatcher>>,
    watched_dirs: Mutex<Vec<PathBuf>>,
}

impl Default for WeChatWatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl WeChatWatcher {
    pub fn new() -> Self {
        Self {
            watcher: Mutex::new(None),
            watched_dirs: Mutex::new(Vec::new()),
        }
    }

    pub fn update(&self, app: &AppHandle, enabled: bool, custom_dir: Option<&str>) {
        let targets = if enabled {
            detect_wechat_file_dirs(custom_dir)
        } else {
            Vec::new()
        };

        {
            let mut prev = self.watched_dirs.lock().unwrap();
            if *prev == targets {
                return;
            }
            *prev = targets.clone();
        }

        let mut watcher_guard = self.watcher.lock().unwrap();
        *watcher_guard = None;

        if targets.is_empty() {
            tracing::info!("微信文件监听已关闭或未检测到微信文件目录");
            return;
        }

        let app_handle = app.clone();
        let recent: Arc<Mutex<HashMap<PathBuf, Instant>>> = Arc::new(Mutex::new(HashMap::new()));

        let res = notify::recommended_watcher(move |event: notify::Result<Event>| {
            let Ok(ev) = event else { return };
            let relevant = matches!(
                ev.kind,
                EventKind::Create(_) | EventKind::Modify(_)
            );
            if !relevant {
                return;
            }

            let mut ready = Vec::new();
            let now = Instant::now();
            {
                let mut map = recent.lock().unwrap();
                map.retain(|_, ts| now.duration_since(*ts) < Duration::from_secs(12));
                for p in ev.paths {
                    if !p.is_file() || !is_printable_wechat_file(&p) {
                        continue;
                    }
                    if let Some(prev_ts) = map.get(&p) {
                        if now.duration_since(*prev_ts) < Duration::from_secs(5) {
                            continue;
                        }
                    }
                    map.insert(p.clone(), now);
                    ready.push(p);
                }
            }

            if !ready.is_empty() {
                let app_clone = app_handle.clone();
                std::thread::spawn(move || {
                    // Wait until WeChat finishes flushing the file (size stops changing)
                    let mut settled = Vec::new();
                    for p in ready {
                        if wait_for_file_stable(&p) {
                            settled.push(p.to_string_lossy().into_owned());
                        }
                    }
                    if !settled.is_empty() {
                        let _ = app_clone.emit("wechat-new-files", settled);
                    }
                });
            }
        });

        match res {
            Ok(mut w) => {
                let mut active = 0usize;
                for dir in &targets {
                    if let Err(err) = w.watch(dir, RecursiveMode::Recursive) {
                        tracing::warn!("监听微信目录 {} 失败: {}", dir.display(), err);
                    } else {
                        tracing::info!("正在递归监听微信文件目录: {}", dir.display());
                        active += 1;
                    }
                }
                if active > 0 {
                    *watcher_guard = Some(w);
                }
            }
            Err(err) => {
                tracing::error!("创建微信文件监听器失败: {}", err);
            }
        }
    }
}

fn wait_for_file_stable(path: &Path) -> bool {
    let mut prev_len: Option<u64> = None;
    for _ in 0..8 {
        std::thread::sleep(Duration::from_millis(320));
        let Ok(meta) = std::fs::metadata(path) else {
            return false;
        };
        let len = meta.len();
        if len > 0 && prev_len == Some(len) {
            return true;
        }
        prev_len = Some(len);
    }
    std::fs::metadata(path).map(|m| m.len() > 0).unwrap_or(false)
}
