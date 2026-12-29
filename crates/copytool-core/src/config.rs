use crate::models::PrintSettings;
use anyhow::Result;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

fn default_true() -> bool {
    true
}

fn default_preview_dpi() -> u32 {
    120
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    /// Auto-print upon dropping files
    #[serde(default = "default_true")]
    pub auto_print_enabled: bool,
    /// Countdown seconds before auto-print fires (0 = immediate, default 3)
    #[serde(default = "default_countdown")]
    pub auto_print_countdown_secs: u32,
    /// Safety guardrail: if document exceeds this page count, pause auto-print for confirmation
    #[serde(default = "default_max_pages")]
    pub auto_print_max_pages_guard: usize,
    /// Duplicate print protection window in seconds
    #[serde(default = "default_dup_secs")]
    pub duplicate_guard_secs: u64,
    /// Theme preference: "system" | "light" | "dark"
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Hot folder path (optional auto-print watched directory)
    #[serde(default)]
    pub hot_folder_path: Option<String>,
    #[serde(default)]
    pub hot_folder_enabled: bool,
    /// Remembered print preferences
    #[serde(default)]
    pub last_print_settings: PrintSettings,
    /// Force main window always on top (强制前台置顶)
    #[serde(default)]
    pub always_on_top: bool,
    /// Force-activate window to foreground whenever new files arrive (来件强制弹出前台)
    #[serde(default = "default_true")]
    pub force_foreground_on_incoming: bool,
    /// Keep window always on top in mini mode
    #[serde(default = "default_true")]
    pub mini_always_on_top: bool,
    /// Minimize to system tray instead of exiting when clicking close button
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    /// Play subtle sound feedback on completion
    #[serde(default = "default_true")]
    pub sound_feedback: bool,
    /// Automatically remove printed document from queue after printing succeeds
    #[serde(default)]
    pub auto_clear_after_print: bool,
    /// Interactive preview DPI (96 = fast, 120 = balanced, 160 = crisp)
    #[serde(default = "default_preview_dpi")]
    pub preview_dpi: u32,
    /// Show hardware printable margin dashed guide by default
    #[serde(default = "default_true")]
    pub show_margin_guide: bool,
    /// Enable WeChat received-file auto watcher (微信发文件自动捕捉)
    #[serde(default)]
    pub wechat_watch_enabled: bool,
    /// When WeChat receives a new file, automatically trigger auto-print countdown (if false, only notify & list)
    #[serde(default)]
    pub wechat_auto_print: bool,
    /// Optional custom WeChat Files root directory override
    #[serde(default)]
    pub wechat_custom_dir: Option<String>,
    /// Show the translucent desktop Floating Ball (桌面悬浮球)
    #[serde(default)]
    pub floating_ball_enabled: bool,
    /// Automatically request Windows UAC administrator elevation on startup when enabled
    #[serde(default)]
    pub request_admin_on_startup: bool,
    /// Disable WebView2 hardware GPU acceleration on startup for PCs with broken/legacy GPU drivers
    #[serde(default)]
    pub hardware_gpu_disabled: bool,
}

fn default_countdown() -> u32 {
    3
}
fn default_max_pages() -> usize {
    20
}
fn default_dup_secs() -> u64 {
    10
}
fn default_theme() -> String {
    "system".to_string()
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            auto_print_enabled: true,
            auto_print_countdown_secs: 3,
            auto_print_max_pages_guard: 20,
            duplicate_guard_secs: 10,
            theme: "system".to_string(),
            hot_folder_path: None,
            hot_folder_enabled: false,
            last_print_settings: PrintSettings::default(),
            always_on_top: false,
            force_foreground_on_incoming: true,
            mini_always_on_top: true,
            close_to_tray: true,
            sound_feedback: true,
            auto_clear_after_print: false,
            preview_dpi: 120,
            show_margin_guide: true,
            wechat_watch_enabled: false,
            wechat_auto_print: false,
            wechat_custom_dir: None,
            floating_ball_enabled: false,
            request_admin_on_startup: false,
            hardware_gpu_disabled: false,
        }
    }
}

pub struct ConfigStore {
    path: PathBuf,
}

impl ConfigStore {
    pub fn default_store() -> Self {
        let dir = ProjectDirs::from("com", "copytool", "CopyTool")
            .map(|d| d.config_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            path: dir.join("config.json"),
        }
    }

    pub fn config_dir(&self) -> PathBuf {
        self.path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."))
    }

    pub fn data_dir() -> PathBuf {
        ProjectDirs::from("com", "copytool", "CopyTool")
            .map(|d| d.data_local_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."))
    }

    pub fn load(&self) -> AppConfig {
        if let Ok(raw) = fs::read_to_string(&self.path) {
            let clean = raw.trim_start_matches('\u{feff}');
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(clean) {
                return cfg;
            }
        }
        AppConfig::default()
    }

    pub fn save(&self, cfg: &AppConfig) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(cfg)?;
        fs::write(&self.path, json)?;
        Ok(())
    }
}
