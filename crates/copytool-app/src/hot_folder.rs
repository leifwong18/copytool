use copytool_convert::DocumentManager;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

pub struct HotFolderWatcher {
    watcher: Mutex<Option<RecommendedWatcher>>,
    watched_path: Mutex<Option<PathBuf>>,
}

impl Default for HotFolderWatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl HotFolderWatcher {
    pub fn new() -> Self {
        Self {
            watcher: Mutex::new(None),
            watched_path: Mutex::new(None),
        }
    }

    pub fn update(&self, app: &AppHandle, enabled: bool, folder: Option<&str>) {
        let target = if enabled {
            folder
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .filter(|p| p.exists() && p.is_dir())
        } else {
            None
        };

        let mut prev_path = self.watched_path.lock().unwrap();
        if *prev_path == target {
            return;
        }
        *prev_path = target.clone();
        drop(prev_path);

        let mut watcher_guard = self.watcher.lock().unwrap();
        *watcher_guard = None;

        let Some(dir) = target else {
            tracing::info!("热文件夹监控已关闭");
            return;
        };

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

            let mut ready_paths = Vec::new();
            let now = Instant::now();
            {
                let mut map = recent.lock().unwrap();
                map.retain(|_, ts| now.duration_since(*ts) < Duration::from_secs(6));
                for p in ev.paths {
                    if !p.is_file() || !is_watchable_file(&p) {
                        continue;
                    }
                    if let Some(prev) = map.get(&p) {
                        if now.duration_since(*prev) < Duration::from_secs(3) {
                            continue;
                        }
                    }
                    map.insert(p.clone(), now);
                    ready_paths.push(p);
                }
            }

            if !ready_paths.is_empty() {
                let app_clone = app_handle.clone();
                std::thread::spawn(move || {
                    // Brief settle delay so Explorer/browsers finish flushing the new file
                    std::thread::sleep(Duration::from_millis(450));
                    let strs: Vec<String> = ready_paths
                        .into_iter()
                        .filter(|p| p.exists() && p.is_file())
                        .map(|p| p.to_string_lossy().into_owned())
                        .collect();
                    if !strs.is_empty() {
                        let _ = app_clone.emit("incoming-files", strs);
                    }
                });
            }
        });

        match res {
            Ok(mut w) => {
                if let Err(err) = w.watch(&dir, RecursiveMode::NonRecursive) {
                    tracing::error!("启动热文件夹监控失败: {}", err);
                } else {
                    tracing::info!("正在监控热文件夹: {}", dir.display());
                    *watcher_guard = Some(w);
                }
            }
            Err(err) => {
                tracing::error!("创建文件系统监听器失败: {}", err);
            }
        }
    }
}

fn is_watchable_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
        return false;
    };
    if name.starts_with("~$") || name.starts_with('.') {
        return false;
    }
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    DocumentManager::is_supported_extension(&ext)
}
