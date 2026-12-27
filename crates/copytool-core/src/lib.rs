pub mod config;
pub mod history;
pub mod layout;
pub mod models;
pub mod safety;

pub use config::{AppConfig, ConfigStore};
pub use history::{HistoryEntry, HistoryStore};
pub use layout::{compute_page_placement, PagePlacement, PaperGeometry};
pub use models::*;
pub use safety::{DuplicateCheck, SafetyGuard};
